// SPDX-License-Identifier: MPL-2.0
//! Complementary Reimagined High renderer.
mod platform;
mod programs;
use glow::{self as gl, Context, HasContext};
const SCENE_HEADER: usize = 304;
type Res<T> = Result<T, String>;

mod climate;
mod gpu;
mod guard;
mod inputs;
mod mesh;
mod models;
mod targets;
use guard::{Clip, Restore};
use jni_sys::{jclass, jobject, JNIEnv};
use std::{cell::RefCell, time::Instant};
use targets::{Textures, SHADOW};

struct High {
    g: Context,
    _driver: platform::Driver,
    clip: Clip,
    empty: gl::VertexArray,
    stages: Vec<programs::Program>,
    textures: Textures,
    images: [Vec<u8>; 2],
    index: gl::Buffer,
    models: models::Models,
    gpu: gpu::Gpu,
    sun: glam::Vec3,
    entities: gl::Program,
    start: Instant,
    last: Instant,
    previous: Option<inputs::Camera>,
    frame: i32,
    clear_aux: bool,
}
// Unsupported features stay with Minecraft. Discard its sky and place opaque
// fragments into our depth buffer before terrain lighting and reflections.
const ENTITY_VS: &str = "#version 450 core
void main(){gl_Position=vec4(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.,0.,1.);}";
const ENTITY_FS: &str = "#version 450 core
layout(binding=0)uniform sampler2D mcColor;
layout(binding=1)uniform sampler2D mcDepth;
layout(location=0)out vec4 color;
void main(){ivec2 p=ivec2(gl_FragCoord.xy);float z=texelFetch(mcDepth,p,0).x;
if(z<=0.000001) discard;
gl_FragDepth=clamp(1.-z,0.,1.);
color=vec4(texelFetch(mcColor,p,0).rgb,1.);}";
unsafe fn screen(g: &Context, vao: gl::VertexArray) {
    g.bind_vertex_array(Some(vao));
    g.draw_arrays(gl::TRIANGLES, 0, 3);
}
impl High {
    unsafe fn new(full: (i32, i32), bytes: &[u8]) -> Res<Self> {
        let (g, driver) = platform::Driver::current()?;
        let clip = std::mem::transmute::<*const std::ffi::c_void, Clip>(
            driver.required(c"glClipControl")?,
        );
        let guard = Restore::save(&g, clip);
        let mut sources = programs::Sources(bytes);
        let images = [sources.take()?.to_vec(), sources.take()?.to_vec()];
        let stages = programs::load(&g, &mut sources)?;
        let empty = g.create_vertex_array()?;
        let entities = programs::link(&g, ENTITY_VS, ENTITY_FS)?;
        let textures = Textures::new(&g, full, &images)?;
        let index = mesh::index(&g, empty)?;
        let models = models::Models::new(&g, index)?;
        // The supported High profile uses a zero-degree sunPathRotation in all three worlds.
        let sun = glam::Vec3::Y;
        let gpu = gpu::Gpu::new(&g, &driver, index)?;
        drop(guard);
        crate::check(&g)?;
        let now = Instant::now();
        Ok(Self {
            g,
            _driver: driver,
            clip,
            empty,
            entities,
            stages,
            textures,
            images,
            index,
            models,
            gpu,
            sun,
            start: now,
            last: now,
            frame: 0,
            previous: None,
            clear_aux: false,
        })
    }
    unsafe fn draw(
        &mut self,
        data: &[u8],
        color: gl::Texture,
        depth: gl::Texture,
        atlas: gl::Texture,
    ) -> Res<i32> {
        let now = Instant::now();
        let g = &self.g;
        let t = &mut self.textures;
        let saved = Restore::save(g, self.clip);
        let dt = now.duration_since(self.last).as_secs_f32();
        let smooth = self
            .previous
            .map_or(0.016, |p| p.smooth + (dt - p.smooth) * 0.1);
        let c = inputs::Camera::decode(
            data,
            atlas,
            (now - self.start).as_secs_f32(),
            self.frame,
            smooth,
            self.sun,
        )?;
        if t.full != c.size {
            let resized = Textures::new(g, c.size, &self.images)?;
            std::mem::replace(t, resized).delete(g);
            self.previous = None;
            self.clear_aux = false;
        }
        let check = self.previous.is_none();
        let bindings = gpu::Bindings::save(g);
        let gpu = &mut self.gpu;
        gpu.update(g, &data[SCENE_HEADER..], &c)?;
        let prev = self.previous.unwrap_or(c);
        self.models.update(g);
        if check {
            crate::check(g).map_err(|e| format!("mesh: {e}"))?;
        }
        // The rest of the pack's G-buffers persist until their producing pass.
        let targets = [t.front[3], t.front[13]];
        let n = if self.clear_aux { 2 } else { 1 };
        t.bind(g, &targets[..n], None, t.full, check)?;
        for i in 0..n {
            g.clear_buffer_f32_slice(gl::COLOR, i as u32, &[0.; 4]);
        }
        self.clear_aux = self.models.has_translucent();

        for (index, p) in self.stages[..12].iter().enumerate() {
            match index {
                0 => {
                    g.enable(gl::DEPTH_TEST);
                    gpu.shadow(g, t, p, &c, &prev, check)?;
                    self.models.draw(g, p, t, (&c, &prev), 3, check)?;
                    t.copy_depth(g, true);
                    gpu.liquids(g, true);
                    g.disable(gl::DEPTH_TEST);
                }
                1 => {
                    t.bind(g, &[t.front[0]], Some(t.depth[0]), t.full, check)?;
                    g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
                    g.clear_buffer_f32_slice(gl::COLOR, 0, &[0.; 4]);
                    p.use_for(g, t, &c, &prev)?;
                    screen(g, self.empty);
                }
                2 => {
                    t.bind(
                        g,
                        &[t.front[0], t.front[6], t.front[4]],
                        Some(t.depth[0]),
                        t.full,
                        check,
                    )?;
                    g.clear_buffer_f32_slice(gl::COLOR, 1, &[0.; 4]);
                    g.clear_buffer_f32_slice(gl::COLOR, 2, &[0.; 4]);
                    g.enable(gl::DEPTH_TEST);
                    g.enable(gl::CULL_FACE);
                    gpu.terrain(g, t, p, &c, &prev)?;
                    g.disable(gl::CULL_FACE);
                    for k in [0, 2] {
                        self.models
                            .draw(g, &self.stages[12 + k], t, (&c, &prev), k, check)?;
                    }

                    t.bind(g, &[t.front[0]], Some(t.depth[0]), t.full, check)?;
                    g.use_program(Some(self.entities));
                    for (unit, tex) in [color, depth].into_iter().enumerate() {
                        g.active_texture(gl::TEXTURE0 + unit as u32);
                        g.bind_texture(gl::TEXTURE_2D, Some(tex));
                        g.bind_sampler(unit as u32, Some(t.nearest));
                    }
                    screen(g, self.empty);
                    t.copy_depth(g, false);
                    g.disable(gl::DEPTH_TEST);
                }
                4 => {
                    t.bind(
                        g,
                        &[t.front[0], t.front[3]],
                        Some(t.depth[0]),
                        t.full,
                        check,
                    )?;
                    p.use_for(g, t, &c, &prev)?;
                    g.enable(gl::DEPTH_TEST);
                    g.enable(gl::BLEND);
                    g.enable(gl::CULL_FACE);
                    g.blend_func_separate(
                        gl::SRC_ALPHA,
                        gl::ONE_MINUS_SRC_ALPHA,
                        gl::ONE,
                        gl::ONE_MINUS_SRC_ALPHA,
                    );
                    gpu.liquids(g, false);
                    g.disable(gl::CULL_FACE);
                    self.models
                        .draw(g, &self.stages[13], t, (&c, &prev), 1, check)?;
                    g.disable(gl::BLEND);
                    g.disable(gl::DEPTH_TEST);
                    g.disable(gl::CULL_FACE);
                }
                11 => {
                    t.bind(g, &[color], None, t.full, check)?;
                    p.use_for(g, t, &c, &prev)?;
                    screen(g, self.empty);
                    g.framebuffer_texture_2d(
                        gl::FRAMEBUFFER,
                        gl::COLOR_ATTACHMENT0,
                        gl::TEXTURE_2D,
                        None,
                        0,
                    );
                }
                _ => {
                    let size = match index {
                        5 => (t.full.0 / 2, t.full.1 / 2),
                        7 => (t.full.0 * 2 / 5, t.full.1 * 2 / 5),
                        _ => t.full,
                    };
                    let mut outputs = [t.back[0]; 3];
                    for (i, &j) in p.targets.iter().enumerate() {
                        outputs[i] = t.back[j];
                    }
                    t.bind(g, &outputs[..p.targets.len()], None, size, check)?;
                    p.use_for(g, t, &c, &prev)?;
                    screen(g, self.empty);
                    for &j in &p.targets {
                        std::mem::swap(&mut t.front[j], &mut t.back[j]);
                    }
                }
            }

            if check {
                crate::check(g).map_err(|e| format!("{}: {e}", p.name))?;
            }
        }

        drop(bindings);
        drop(saved);
        crate::check(g).map_err(|e| format!("restore: {e}"))?;
        self.previous = Some(c);
        self.frame += 1;
        self.last = now;
        Ok(0)
    }
    unsafe fn close(self) {
        let g = &self.g;
        self.gpu.delete(g);
        self.models.delete(g);
        for stage in self.stages {
            g.delete_program(stage.id);
        }
        g.delete_program(self.entities);
        g.delete_buffer(self.index);
        self.textures.delete(g);
        g.delete_vertex_array(self.empty);
    }
}
thread_local! {static WORLD:RefCell<Option<High>>=const{RefCell::new(None)};}
#[no_mangle]
unsafe extern "system" fn Java_vescryl_High_start(
    env: *mut JNIEnv,
    _: jclass,
    buffer: jobject,
    width: i32,
    height: i32,
) -> i32 {
    let result = std::panic::catch_unwind(|| {
        WORLD.with_borrow_mut(|slot| -> Res<()> {
            if slot.is_some() || !(16..=8192).contains(&width) || !(16..=8192).contains(&height) {
                return Err("Invalid shader initialization".into());
            }
            *slot = Some(High::new((width, height), mesh::bytes(env, buffer)?)?);
            Ok(())
        })
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => {
            eprintln!("[Vescryl] Shader initialization failed: {e}");
            -1
        }
        Err(_) => -1,
    }
}
#[no_mangle]
unsafe extern "system" fn Java_vescryl_High_render(
    env: *mut JNIEnv,
    _: jclass,
    buf: jobject,
    count: i32,
    color: i32,
    depth: i32,
    atlas: i32,
) -> i32 {
    let result = std::panic::catch_unwind(|| {
        WORLD.with_borrow_mut(|slot| -> Res<i32> {
            if !(0..=16384).contains(&count) {
                return Err("section count".into());
            }
            let data = mesh::bytes(env, buf)?
                .get(..SCENE_HEADER + 8 * count as usize)
                .ok_or("scene data")?;
            slot.as_mut().ok_or("Renderer not initialized")?.draw(
                data,
                crate::texture(color)?,
                crate::texture(depth)?,
                crate::texture(atlas)?,
            )
        })
    });
    match result {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            eprintln!("[Vescryl] Shader error: {e}");
            -1
        }
        Err(_) => -1,
    }
}
#[no_mangle]
extern "system" fn Java_vescryl_High_release(_: *mut JNIEnv, _: jclass, epoch: i32) {
    let _ = std::panic::catch_unwind(|| {
        *mesh::PENDING.lock().unwrap() = (epoch, Vec::new());
        models::clear();
        WORLD.with_borrow_mut(|slot| {
            if let Some(renderer) = slot.take() {
                unsafe { renderer.close() }
            }
        })
    });
}
