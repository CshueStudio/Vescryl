// SPDX-License-Identifier: MPL-2.0
// OpenGL 4.5, Reimagined High across vanilla dimensions. Reuse the worker
// output, texture pack, model draws and frame graph.
use super::*;
use glam::{Mat4, Vec3};
use std::collections::HashMap;
mod bindings;
pub mod clusters;
pub mod reflection;
mod stream;
pub use bindings::Bindings;
use stream::{Space, Stream};
type MultiDraw = unsafe extern "system" fn(u32, u32, *const std::ffi::c_void, i32, i32);
type Command = [u32; 8];
const STRIDE: usize = std::mem::size_of::<Command>();
const MAX_COMMANDS: usize = 131072;
const TILE_BYTES: i32 = 1024 * 1024 * 4;
const NEAR: usize = 0;
const FAR: usize = 1;
const WATER: usize = 2;
const FIXED: usize = 3;
const MOVING: usize = 4;
const LIQUID: usize = 5;
struct Chunk {
    layout: clusters::Layout,
    center: Vec3,
    offset: usize,
    size: usize,
    opaque: u32,
    water: u32,
    fixed: u32,
}
impl Chunk {
    fn cmd(&self, count: u32, first: u32) -> Command {
        let [x, y, z] = self.center.to_array().map(f32::to_bits);
        [count, 1, first, (self.offset / 48) as u32, 0, x, y, z]
    }
}
// Use the same contiguous vertices for the world and both shadow batches.
fn animated(mat: u32) -> bool {
    matches!(mat, 10005 | 10009 | 10017 | 10021 | 10068 | 11009 | 30000..)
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
pub struct Gpu {
    vao: gl::VertexArray,
    vertices: gl::Buffer,
    indirect: gl::Buffer,
    tiles: gl::Buffer,
    reduce: gl::Program,
    cull: gl::Program,
    multi: MultiDraw,
    pool: Space,
    stream: Stream,
    world: HashMap<i64, Chunk>,
    pending: Vec<(i64, mesh::Batch)>,
    commands: [Vec<Command>; 6],
    first: [usize; 6],
}
impl Gpu {
    pub unsafe fn new(g: &Context, driver: &platform::Driver, index: gl::Buffer) -> Res<Self> {
        let _bindings = Bindings::save(g);
        let multi = std::mem::transmute::<*const std::ffi::c_void, MultiDraw>(
            driver.required(c"glMultiDrawElementsIndirect")?,
        );
        let vao = g.create_vertex_array()?;
        let vertices = storage(g, stream::CAPACITY as i32)?;
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(index));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(vertices));
        mesh::layout(g);
        let indirect = storage(g, (MAX_COMMANDS * STRIDE) as i32)?;
        let tiles = storage(g, TILE_BYTES)?;
        let reduce = compute(g, include_str!("reduce.comp"))?;
        let cull = compute(g, include_str!("meshlet.comp"))?;
        let stream = Stream::new(g)?;
        crate::check(g)?;
        Ok(Self {
            vao,
            vertices,
            indirect,
            tiles,
            reduce,
            cull,
            multi,
            pool: Space::new(),
            stream,
            world: HashMap::new(),
            pending: vec![],
            commands: std::array::from_fn(|_| Vec::new()),
            first: [0; 6],
        })
    }
    pub unsafe fn update(&mut self, g: &Context, scene: &[u8], c: &inputs::Camera) -> Res<()> {
        let eye = c.eye;
        std::mem::swap(&mut self.pending, &mut mesh::PENDING.lock().unwrap().1);
        for (key, data) in self.pending.drain(..) {
            if let Some(prev) = self.world.remove(&key) {
                self.pool.free(prev.offset, prev.size);
            }
            if data.vertices.is_empty() {
                continue;
            }
            if data.vertices.len() > mesh::MAX_QUADS * 48 {
                return Err("section too large".into());
            }
            let fixed = data.layout.fixed;
            let bytes = bytemuck::cast_slice(&data.vertices);
            let size = bytes.len().next_multiple_of(stream::PAGE);
            let offset = self.pool.take(size)?;
            self.stream.copy(g, self.vertices, offset, bytes)?;
            self.world.insert(
                key,
                Chunk {
                    center: data.origin,
                    offset,
                    size,
                    opaque: data.opaque as u32,
                    water: data.water as u32,
                    fixed,
                    layout: data.layout,
                },
            );
        }
        for list in &mut self.commands {
            list.clear();
        }
        self.world.retain(|_, d| {
            let delta = (d.center - eye).abs();
            let dist = delta.x.max(delta.z);
            let light = dist < 176. && delta.y < 192.;
            if dist > c.range {
                self.pool.free(d.offset, d.size);
                return false;
            }
            if light {
                if d.fixed > 0 {
                    self.commands[FIXED].push(d.cmd(d.fixed, 0));
                }
                let mut end = d.opaque;
                if delta.x * delta.x + delta.z * delta.z > clusters::LOD2 {
                    end = d.layout.shell;
                }
                if end > d.fixed {
                    self.commands[MOVING].push(d.cmd(end - d.fixed, d.fixed));
                }
                if d.water > 0 {
                    self.commands[LIQUID].push(d.cmd(d.water, d.opaque));
                }
            }
            true
        });
        for key in scene.as_chunks::<8>().0 {
            if let Some(d) = self.world.get(&i64::from_ne_bytes(*key)) {
                if d.opaque > 0 {
                    let slot = if (d.center - eye).length_squared() < 88. * 88. {
                        NEAR
                    } else {
                        FAR
                    };
                    if slot == FAR {
                        let l = &d.layout;
                        let lod = (d.center - eye).length_squared() >= clusters::LOD2;
                        let end = if lod { l.shell } else { d.opaque };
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
            }
        }
        self.commands[WATER].reverse();
        self.commands[LIQUID].reverse();
        g.memory_barrier(gl::BUFFER_UPDATE_BARRIER_BIT);
        let mut pos = 0;
        let mut parts: [&[u8]; 6] = [&[]; 6];
        for (i, list) in self.commands.iter().enumerate() {
            self.first[i] = pos;
            if pos + list.len() > MAX_COMMANDS {
                return Err("indirect command overflow".into());
            }
            parts[i] = bytemuck::cast_slice(list);
            pos += list.len();
        }
        self.stream.gather(g, self.indirect, 0, &parts)?;
        for (i, buf) in [self.indirect, self.tiles].into_iter().enumerate() {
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
        }
        n
    }
    pub unsafe fn shadow(
        &mut self,
        g: &Context,
        t: &Textures,
        p: &programs::Program,
        c: &inputs::Camera,
        prev: &inputs::Camera,
        check: bool,
    ) -> Res<usize> {
        t.bind(g, &t.shadow_rgb, Some(t.shadow[0]), SHADOW, check)?;
        g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
        for i in 0..2 {
            g.clear_buffer_f32_slice(gl::COLOR, i, &[1.; 4]);
        }
        p.use_for(g, t, c, prev)?;
        let count = self.draw(g, FIXED);
        Ok(count + self.draw(g, MOVING))
    }
    pub unsafe fn liquids(&mut self, g: &Context, shadow: bool) -> usize {
        self.draw(g, if shadow { LIQUID } else { WATER })
    }
    unsafe fn filter(
        &self,
        g: &Context,
        vp: Mat4,
        camera: &inputs::Camera,
        start: usize,
        n: usize,
        depth: bool,
    ) {
        let eye = camera.eye;
        let size = camera.size;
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
        g.uniform_2_f32(loc(8).as_ref(), size.0 as f32, size.1 as f32);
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
    ) -> Res<usize> {
        let vp = c.proj * c.view;
        self.filter(g, vp, c, 0, self.commands[NEAR].len(), false);
        p.use_for(g, t, c, prev)?;
        let near = self.draw(g, NEAR);
        // Reduce the current frame's near depth before touching the far batch.
        // Compute doesn't rasterize to the framebuffer that owns this texture.
        g.active_texture(gl::TEXTURE0 + 15);
        g.bind_texture(gl::TEXTURE_2D, Some(t.depth[0]));
        g.bind_sampler(15, Some(t.nearest));
        g.use_program(Some(self.reduce));
        g.dispatch_compute(
            (c.size.0 as u32).div_ceil(64),
            (c.size.1 as u32).div_ceil(64),
            1,
        );
        g.memory_barrier(gl::SHADER_STORAGE_BARRIER_BIT);
        self.filter(
            g,
            vp,
            c,
            self.first[FAR],
            self.commands[FAR].len() + self.commands[WATER].len(),
            true,
        );
        // Compute used texture unit 15 only. Programs retain their uniforms.
        if p.uniforms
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
        Ok(near + far)
    }
    pub unsafe fn delete(self, g: &Context) {
        self.stream.delete(g);
        g.delete_vertex_array(self.vao);
        for buf in [self.indirect, self.vertices, self.tiles] {
            g.delete_buffer(buf);
        }
        for p in [self.cull, self.reduce] {
            g.delete_program(p);
        }
    }
}
