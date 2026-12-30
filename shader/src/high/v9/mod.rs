// SPDX-License-Identifier: MPL-2.0
// OpenGL 4.5, fixed Reimagined HIGH Overworld scene. Reuse the V8 worker
// output, texture pack, model draws and frame graph.
use super::*;
use glam::{Mat4, Vec3};
use std::collections::HashMap;
mod bindings;
pub mod clusters;
pub mod reflection;
mod stream;
mod timers;
pub use bindings::Bindings;
use stream::{Space, Stream};
type MultiDraw = unsafe extern "system" fn(u32, u32, *const std::ffi::c_void, i32, i32);
type Command = [u32; 8];
const STRIDE: usize = std::mem::size_of::<Command>();
const MAX_COMMANDS: usize = 131072;
const TILE_BYTES: i32 = 240 * 135 * 4;
const NEAR: usize = 0;
const FAR: usize = 1;
const WATER: usize = 2;
const FIXED: usize = 3;
const MOVING: usize = 4;
const LIQUID: usize = 5;
struct Chunk {
    layout: Option<clusters::Layout>,
    center: Vec3,
    offset: usize,
    size: usize,
    opaque: u32,
    water: u32,
    fixed: u32,
    light: bool,
}
impl Chunk {
    fn cmd(&self, count: u32, first: u32) -> Command {
        let [x, y, z] = self.center.to_array().map(f32::to_bits);
        [count, 1, first, (self.offset / 48) as u32, 0, x, y, z]
    }
}
// Use the same contiguous vertices for the world and both shadow batches.
// Only non-animated opaque terrain enters the static cache.
fn animated(mat: u32) -> bool {
    matches!(mat, 10005 | 10009 | 10017 | 10021 | 10068 | 11009 | 30000..)
}
fn partition(words: &mut [u32]) -> u32 {
    let (q, tail) = words.as_chunks_mut::<48>();
    assert!(tail.is_empty());
    let mut fixed = 0;
    for i in 0..q.len() {
        let material = f32::from_bits(q[i][11]) as u32;
        if !animated(material) {
            q.swap(fixed, i);
            fixed += 1;
        }
    }
    fixed as u32 * 6
}
unsafe fn compute(g: &Context, src: &str) -> Res<gl::Program> {
    let shader = g.create_shader(gl::COMPUTE_SHADER)?;
    g.shader_source(shader, src);
    g.compile_shader(shader);
    if !g.get_shader_compile_status(shader) {
        return Err(g.get_shader_info_log(shader));
    }
    let p = g.create_program()?;
    g.attach_shader(p, shader);
    g.delete_shader(shader);
    g.link_program(p);
    if !g.get_program_link_status(p) {
        return Err(g.get_program_info_log(p));
    }
    Ok(p)
}
unsafe fn storage(g: &Context, n: i32) -> Res<gl::Buffer> {
    let b = g.create_buffer()?;
    g.bind_buffer(gl::COPY_WRITE_BUFFER, Some(b));
    g.buffer_storage(gl::COPY_WRITE_BUFFER, n, None, 0);
    Ok(b)
}
#[derive(Default)]
struct Metrics {
    calls: u64,
    commands: u64,
    cache_hits: u64,
    cache_rebuilds: u64,
    saved: u64,
    vertex_bytes: u64,
    scene_commands: u64,
    peak_bytes: usize,
    frames: u64,
    meshlets: u64,
    lod_sections: u64,
    lod_quads: u64,
    far_quads: u64,
    shadow_skipped: u64,
    shadow_lod_quads: u64,
    shadow_candidates: u64,
    water_calls: u64,
}
pub struct Gpu {
    pub v10: bool,
    live_sky: bool,
    vao: gl::VertexArray,
    vertices: gl::Buffer,
    indirect: gl::Buffer,
    tiles: gl::Buffer,
    counts: gl::Buffer,
    reduce: gl::Program,
    cull: gl::Program,
    restore: gl::Program,
    multi: MultiDraw,
    cache: [gl::Texture; 3],
    anchor: Vec3,
    atlas: Option<gl::Texture>,
    dirty: bool,
    pool: Space,
    stream: Stream,
    live: usize,
    world: HashMap<i64, Chunk>,
    pending: Vec<(i64, mesh::Batch)>,
    commands: [Vec<Command>; 6],
    first: [usize; 6],
    stats: Metrics,
    timers: timers::Timers,
}
impl Gpu {
    pub unsafe fn new(g: &Context, lib: &libloading::Library, index: gl::Buffer) -> Res<Self> {
        let _bindings = Bindings::save(g);
        let multi = *lib
            .get::<MultiDraw>(b"glMultiDrawElementsIndirect")
            .map_err(|e| e.to_string())?;
        let vao = g.create_vertex_array()?;
        let vertices = storage(g, stream::CAPACITY as i32)?;
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(index));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(vertices));
        mesh::layout(g);
        let indirect = storage(g, (MAX_COMMANDS * STRIDE) as i32)?;
        let tiles = storage(g, TILE_BYTES)?;
        let counts = g.create_buffer()?;
        g.bind_buffer(gl::COPY_WRITE_BUFFER, Some(counts));
        g.buffer_data_u8_slice(gl::COPY_WRITE_BUFFER, &[0; 24], gl::DYNAMIC_READ);
        let reduce = compute(g, include_str!("reduce.comp"))?;
        let v10 = Path::new("high/v10").is_file();
        let cull = compute(
            g,
            if v10 {
                include_str!("meshlet.comp")
            } else {
                include_str!("cull.comp")
            },
        )?;
        let restore = programs::link(g, ENTITY_VS, include_str!("restore.frag"))?;
        let cache = [
            g.create_texture()?,
            g.create_texture()?,
            g.create_texture()?,
        ];
        g.active_texture(gl::TEXTURE0 + 15);
        for (i, tex) in cache.iter().enumerate() {
            g.bind_texture(gl::TEXTURE_2D, Some(*tex));
            g.tex_storage_2d(
                gl::TEXTURE_2D,
                1,
                if i == 0 {
                    gl::DEPTH_COMPONENT32F
                } else {
                    gl::RGBA8
                },
                SHADOW.0,
                SHADOW.1,
            );
        }
        let stream = Stream::new(g)?;
        let timers = timers::Timers::new(g)?;
        crate::check(g)?;
        println!("LAB v9_enabled mdi=1 compute=1 shadow_cache=1 persistent=1 timers=1");
        Ok(Self {
            v10,
            live_sky: Path::new("high/v11").is_file(),
            vao,
            vertices,
            indirect,
            tiles,
            counts,
            reduce,
            cull,
            restore,
            multi,
            cache,
            anchor: Vec3::ZERO,
            atlas: None,
            dirty: true,
            pool: Space::new(),
            stream,
            live: 0,
            world: HashMap::new(),
            pending: vec![],
            commands: std::array::from_fn(|_| Vec::new()),
            first: [0; 6],
            stats: Metrics::default(),
            timers,
        })
    }
    pub unsafe fn update(
        &mut self,
        g: &Context,
        scene: &[u8],
        c: &mut inputs::Camera,
        meshes: &mut mesh::Meshes,
    ) -> Res<()> {
        self.timers.start(g);
        self.stats.frames += 1;
        let eye = c.eye;
        let anchor = (eye / 8.).round() * 8.;
        self.dirty |= anchor != self.anchor || self.atlas != Some(c.atlas);
        self.anchor = anchor;
        self.atlas = Some(c.atlas);
        if self.live_sky != c.climate.active {
            return Err("inconsistent live sky data".into());
        }
        if self.live_sky {
            self.dirty = true;
        } else {
            c.light = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::NEG_Y, Vec3::NEG_Z)
                * Mat4::from_translation(eye - anchor);
        }
        std::mem::swap(&mut self.pending, &mut mesh::PENDING.lock().unwrap());
        for (key, mut data) in self.pending.drain(..) {
            if let Some(prev) = self.world.remove(&key) {
                self.dirty |= prev.light && prev.fixed > 0;
                self.pool.free(prev.offset, prev.size);
                self.live -= prev.size;
            }
            if data.vertices.is_empty() {
                continue;
            }
            if data.vertices.len() > mesh::MAX_QUADS * 48 {
                return Err("section too large".into());
            }
            if self.v10 != data.layout.is_some() {
                return Err("mesh layout mismatch".into());
            }
            let fixed = if let Some(l) = &data.layout {
                l.fixed
            } else {
                partition(&mut data.vertices[..data.opaque as usize * 8])
            };
            let bytes = bytemuck::cast_slice(&data.vertices);
            let size = bytes.len().next_multiple_of(stream::PAGE);
            let offset = self.pool.take(size)?;
            self.stream.copy(g, self.vertices, offset, bytes)?;
            self.live += size;
            self.stats.peak_bytes = self.live.max(self.stats.peak_bytes);
            self.stats.vertex_bytes += bytes.len() as u64;
            self.world.insert(
                key,
                Chunk {
                    center: data.origin,
                    offset,
                    size,
                    opaque: data.opaque as u32,
                    water: data.water as u32,
                    fixed,
                    light: false,
                    layout: data.layout,
                },
            );
            meshes.uploaded += 1;
        }
        for list in &mut self.commands {
            list.clear();
        }
        // At noon the light rays are vertical. Any point along one ray
        // shares x,z. Only crop the rear half-plane when all four camera
        // corner rays have positive horizontal forward projection.
        let f = c.view.inverse().transform_vector3(Vec3::NEG_Z);
        let forward = Vec3::new(f.x, 0., f.z).normalize_or_zero();
        let inv = (c.proj * c.view).inverse();
        let crop = self.v10
            && !self.live_sky
            && [-1., 1.].into_iter().all(|x| {
                [-1., 1.]
                    .into_iter()
                    .all(|y| inv.project_point3(Vec3::new(x, y, 0.)).dot(forward) > 0.001)
            });
        self.world.retain(|_, d| {
            let delta = (d.center - eye).abs();
            let dist = delta.x.max(delta.z);
            let light = dist < 176. && delta.y < 192.;
            self.dirty |= d.light != light && d.fixed > 0;
            d.light = light;
            if dist > 224. {
                self.pool.free(d.offset, d.size);
                self.live -= d.size;
                return false;
            }
            if light {
                if d.fixed > 0 {
                    self.commands[FIXED].push(d.cmd(d.fixed, 0));
                }
                let dynamic = (d.opaque > d.fixed) as u64 + (d.water > 0) as u64;
                self.stats.shadow_candidates += dynamic;
                if crop && (d.center - eye).dot(forward) < -40. {
                    self.stats.shadow_skipped += dynamic;
                } else {
                    let mut end = d.opaque;
                    if let Some(l) = &d.layout {
                        if delta.x * delta.x + delta.z * delta.z > clusters::LOD2 {
                            end = l.shell;
                            self.stats.shadow_lod_quads += ((d.opaque - end) / 6) as u64;
                        }
                    }
                    if end > d.fixed {
                        self.commands[MOVING].push(d.cmd(end - d.fixed, d.fixed));
                    }
                    if d.water > 0 {
                        self.commands[LIQUID].push(d.cmd(d.water, d.opaque));
                    }
                }
            }
            true
        });
        meshes.missing = 0;
        for key in scene.as_chunks::<8>().0 {
            if let Some(d) = self.world.get(&i64::from_ne_bytes(*key)) {
                if d.opaque > 0 {
                    let slot = if (d.center - eye).length_squared() < 88. * 88. {
                        NEAR
                    } else {
                        FAR
                    };
                    if let (FAR, Some(l)) = (slot, &d.layout) {
                        let lod = (d.center - eye).length_squared() >= clusters::LOD2;
                        let end = if lod { l.shell } else { d.opaque };
                        self.stats.far_quads += (d.opaque / 6) as u64;
                        self.stats.lod_quads += ((d.opaque - end) / 6) as u64;
                        self.stats.lod_sections += u64::from(end < d.opaque);
                        for group in &l.groups {
                            if group.first >= end {
                                break;
                            }
                            let [x, y, z] = group.center;
                            self.commands[FAR].push([
                                group.count,
                                1,
                                group.first,
                                (d.offset / 48) as u32,
                                group.bounds,
                                x,
                                y,
                                z,
                            ]);
                        }
                    } else {
                        self.commands[slot].push(d.cmd(d.opaque, 0));
                    }
                }
                if d.water > 0 {
                    self.commands[WATER].push(d.cmd(d.water, d.opaque));
                }
            } else {
                meshes.missing += 1;
            }
        }
        self.stats.meshlets += self.commands[FAR].len() as u64;
        self.commands[WATER].reverse();
        self.commands[LIQUID].reverse();
        self.stats.scene_commands += self.commands[..3].iter().map(Vec::len).sum::<usize>() as u64;
        g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
        let mut pos = 0;
        let mut parts: [&[u8]; 6] = [&[]; 6];
        for (i, list) in self.commands.iter().enumerate() {
            self.first[i] = pos;
            if i == FIXED && !self.dirty {
                continue;
            }
            if pos + list.len() > MAX_COMMANDS {
                return Err("indirect command overflow".into());
            }
            if self.v10 {
                parts[i] = bytemuck::cast_slice(list);
            } else {
                self.stream
                    .copy(g, self.indirect, pos * STRIDE, bytemuck::cast_slice(list))?;
            }
            pos += list.len();
        }
        if self.v10 {
            self.stream.gather(g, self.indirect, 0, &parts)?;
        }
        for (i, buf) in [self.indirect, self.tiles, self.counts]
            .into_iter()
            .enumerate()
        {
            g.bind_buffer_base(gl::SHADER_STORAGE_BUFFER, i as u32, Some(buf));
        }
        g.bind_buffer(gl::DRAW_INDIRECT_BUFFER, Some(self.indirect));
        Ok(())
    }
    unsafe fn draw(&mut self, g: &Context, k: usize) -> usize {
        let n = self.commands[k].len();
        if n > 0 {
            g.bind_vertex_array(Some(self.vao));
            (self.multi)(
                gl::TRIANGLES,
                gl::UNSIGNED_INT,
                (self.first[k] * STRIDE) as *const _,
                n as i32,
                STRIDE as i32,
            );
            if k == WATER {
                self.stats.water_calls += 1;
            }
            self.stats.calls += 1;
            self.stats.commands += n as u64;
        }
        n
    }
    pub unsafe fn mark(&mut self, g: &Context) {
        self.timers.mark(g);
    }
    pub fn end(&mut self) {
        self.timers.end();
    }
    pub unsafe fn shadow(
        &mut self,
        g: &Context,
        t: &Textures,
        p: &programs::Program,
        c: &inputs::Camera,
        prev: &inputs::Camera,
        empty: gl::VertexArray,
        check: bool,
    ) -> Res<usize> {
        if self.live_sky {
            // The fixed-noon shaft reconstruction and rear half-plane cull
            // cannot be used with a rotating or tilted light.
            t.bind(g, &t.shadow_rgb, Some(t.shadow[0]), SHADOW, check)?;
            g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
            for i in 0..2 {
                g.clear_buffer_f32_slice(gl::COLOR, i, &[1.; 4]);
            }
            p.use_for(g, t, c, prev)?;
            let count = self.draw(g, FIXED);
            self.stats.cache_rebuilds += 1;
            self.mark(g);
            self.mark(g);
            return Ok(count + self.draw(g, MOVING));
        }
        if self.dirty {
            t.bind(g, &self.cache[1..], Some(self.cache[0]), SHADOW, check)?;
            g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
            for i in 0..2 {
                g.clear_buffer_f32_slice(gl::COLOR, i, &[1.; 4]);
            }
            p.use_for(g, t, c, prev)?;
            self.draw(g, FIXED);
            self.stats.cache_rebuilds += 1;
            self.dirty = false;
        } else {
            self.stats.cache_hits += 1;
            self.stats.saved += self.commands[FIXED].len() as u64;
        }
        self.mark(g);
        t.bind(g, &t.shadow_rgb, Some(t.shadow[0]), SHADOW, check)?;
        g.depth_func(gl::ALWAYS);
        g.use_program(Some(self.restore));
        for (unit, tex) in self.cache.into_iter().enumerate() {
            g.active_texture(gl::TEXTURE0 + unit as u32);
            g.bind_texture(gl::TEXTURE_2D, Some(tex));
            g.bind_sampler(unit as u32, Some(t.nearest));
        }
        g.uniform_1_f32(Some(&gl::NativeUniformLocation(0)), self.anchor.y - c.eye.y);
        screen(g, empty);
        g.depth_func(gl::LEQUAL);
        self.mark(g);
        p.use_for(g, t, c, prev)?;
        let dynamic = self.draw(g, MOVING);
        // The logical solid shadow count includes cached casters. Actual MDI
        // calls, submitted commands and avoided static commands are separate.
        Ok(dynamic + self.commands[FIXED].len())
    }
    pub unsafe fn liquids(&mut self, g: &Context, shadow: bool) -> usize {
        self.draw(g, if shadow { LIQUID } else { WATER })
    }
    unsafe fn filter(&self, g: &Context, vp: Mat4, eye: Vec3, start: usize, n: usize, depth: bool) {
        if n == 0 {
            return;
        }
        let loc = |i| Some(gl::NativeUniformLocation(i));
        g.use_program(Some(self.cull));
        g.uniform_matrix_4_f32_slice(loc(0).as_ref(), false, &vp.to_cols_array());
        g.uniform_3_f32(loc(4).as_ref(), eye.x, eye.y, eye.z);
        g.uniform_1_i32(loc(5).as_ref(), start as i32);
        g.uniform_1_i32(loc(6).as_ref(), n as i32);
        g.uniform_1_i32(loc(7).as_ref(), depth as i32);
        g.dispatch_compute(n.div_ceil(64) as u32, 1, 1);
        g.memory_barrier(gl::COMMAND_BARRIER_BIT | gl::SHADER_STORAGE_BARRIER_BIT);
    }
    pub unsafe fn terrain(
        &mut self,
        g: &Context,
        t: &Textures,
        p: &programs::Program,
        c: &inputs::Camera,
        prev: &inputs::Camera,
        probe: bool,
    ) -> Res<usize> {
        let vp = c.proj * c.view;
        self.filter(g, vp, c.eye, 0, self.commands[NEAR].len(), false);
        p.use_for(g, t, c, prev)?;
        let near = self.draw(g, NEAR);
        self.mark(g);
        // Reduce the current frame's near depth before touching the far batch.
        // Compute doesn't rasterize to the framebuffer that owns this texture.
        g.active_texture(gl::TEXTURE0 + 15);
        g.bind_texture(gl::TEXTURE_2D, Some(t.depth[0]));
        g.bind_sampler(15, Some(t.nearest));
        g.use_program(Some(self.reduce));
        g.dispatch_compute(30, 17, 1);
        g.memory_barrier(gl::SHADER_STORAGE_BARRIER_BIT);
        self.filter(
            g,
            vp,
            c.eye,
            self.first[FAR],
            self.commands[FAR].len() + self.commands[WATER].len(),
            true,
        );
        self.mark(g);
        // Compute used texture unit 15 only. Programs retain their uniforms.
        if self.v10
            && p.uniforms
                .iter()
                .filter(|u| matches!(u.1, gl::SAMPLER_2D | gl::SAMPLER_2D_SHADOW))
                .count()
                <= 15
        {
            g.use_program(Some(p.id));
        } else {
            p.use_for(g, t, c, prev)?;
        }
        let far = self.draw(g, FAR);
        self.mark(g);
        if probe {
            // Redraw exactly the same pose and uniforms with all solid commands
            // enabled. Pixel-for-pixel depth agreement catches false occlusion.
            let a = crate::state::pixels(g, FULL.0, FULL.1, true);
            g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
            g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
            for k in [NEAR, FAR] {
                self.stream.copy(
                    g,
                    self.indirect,
                    self.first[k] * STRIDE,
                    bytemuck::cast_slice(&self.commands[k]),
                )?;
                self.draw(g, k);
            }
            let b = crate::state::pixels(g, FULL.0, FULL.1, true);
            let diff = a
                .chunks_exact(4)
                .zip(b.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            println!(
                "LAB v9_depth_probe compared={} differing={diff}",
                a.len() / 4
            );
            if diff != 0 {
                return Err("culled terrain differs from unculled depth".into());
            }
        }
        Ok(near + far)
    }
    // Water tests against the resolved solid depth. A depth-only replay of
    // the entire water list must not reveal a single closer surface.
    pub unsafe fn verify_water(&mut self, g: &Context) -> Res<()> {
        let a = crate::state::pixels(g, FULL.0, FULL.1, true);
        g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
        self.stream.copy(
            g,
            self.indirect,
            self.first[WATER] * STRIDE,
            bytemuck::cast_slice(&self.commands[WATER]),
        )?;
        g.color_mask(false, false, false, false);
        self.draw(g, WATER);
        g.color_mask(true, true, true, true);
        let b = crate::state::pixels(g, FULL.0, FULL.1, true);
        let diff = a
            .chunks_exact(4)
            .zip(b.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "LAB v9_water_probe compared={} differing={diff}",
            a.len() / 4
        );
        if diff != 0 {
            return Err("culled water differs from unculled depth".into());
        }
        Ok(())
    }
    pub unsafe fn reset(&mut self, g: &Context) {
        let _bindings = Bindings::save(g);
        self.timers.reset();
        self.stats = Metrics::default();
        self.stream.waits = 0;
        self.stream.transfers = 0;
        self.stream.total = 0;
        g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
        g.bind_buffer(gl::COPY_WRITE_BUFFER, Some(self.counts));
        g.buffer_sub_data_u8_slice(gl::COPY_WRITE_BUFFER, 0, &[0; 24]);
    }
    pub unsafe fn report(&mut self, g: &Context) -> Res<()> {
        let _bindings = Bindings::save(g);
        self.timers.report(g);
        g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
        let mut stats = [0u32; 6];
        g.bind_buffer(gl::COPY_READ_BUFFER, Some(self.counts));
        g.get_buffer_sub_data(
            gl::COPY_READ_BUFFER,
            0,
            bytemuck::cast_slice_mut(&mut stats),
        );
        let [tested, frustum, occluded, kept, backfaces, rejected_groups] = stats;
        // Keep the legacy count as a combined view rejection statistic.
        let view = frustum + backfaces;
        let s = &self.stats;
        println!("LAB v9_measured frames={} mdi={} commands={} scene={} tested={tested} frustum={view} occluded={occluded} kept={kept} cache_hits={} rebuilds={} saved={} copies={} bytes={} vertices_bytes={} peak={} waits={} samples={}",
            s.frames,s.calls,s.commands,s.scene_commands,s.cache_hits,s.cache_rebuilds,s.saved,self.stream.transfers,self.stream.total,s.vertex_bytes,s.peak_bytes,self.stream.waits,self.timers.samples);
        if self.v10 {
            println!("LAB v10_measured meshlets={} rejected_groups={rejected_groups} backfaces={backfaces} outside={frustum} lod_sections={} lod_quads={} far_quads={} shadow_skipped={} shadow_candidates={} shadow_lod_quads={} water_calls={}",
                s.meshlets,s.lod_sections,s.lod_quads,s.far_quads,s.shadow_skipped,s.shadow_candidates,s.shadow_lod_quads,s.water_calls);
        }
        if tested as u64 != s.scene_commands
            || tested != view + occluded + kept
            || s.cache_hits + s.cache_rebuilds != s.frames
        {
            return Err("inconsistent GPU counters".into());
        }
        crate::check(g)
    }
    pub unsafe fn delete(self, g: &Context) {
        self.stream.delete(g);
        self.timers.delete(g);
        g.delete_vertex_array(self.vao);
        for buf in [self.indirect, self.vertices, self.tiles, self.counts] {
            g.delete_buffer(buf);
        }
        for tex in self.cache {
            g.delete_texture(tex);
        }
        for p in [self.restore, self.cull, self.reduce] {
            g.delete_program(p);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_quads_stay_out_of_cache() {
        let mut src = vec![];
        for mat in [10009u32, 1, 10017, 32000, 10005, 1024, 10021, 10068, 11009] {
            let mut q = [0; 48];
            q[11] = (mat as f32).to_bits();
            src.extend(q);
        }
        assert_eq!(partition(&mut src), 12);
        assert_eq!(f32::from_bits(src[11]), 1.);
        assert_eq!(f32::from_bits(src[59]), 1024.);
        assert_eq!(STRIDE, 32);
    }
}
