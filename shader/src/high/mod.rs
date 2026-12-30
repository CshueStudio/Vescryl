// SPDX-License-Identifier: MPL-2.0
//! Fixed-profile Overworld compatibility layer for the pinned unmodified pack.
mod programs;
use glow::{self as gl, Context, HasContext};
use std::path::Path;
type Res<T> = Result<T, String>;

unsafe fn context() -> Res<(Context, libloading::Library)> {
    let lib = libloading::Library::new("libGL.so.1").map_err(|e| e.to_string())?;
    let g = Context::from_loader_function_cstr(|s| {
        lib.get::<*const std::ffi::c_void>(s.to_bytes_with_nul())
            .map(|p| *p)
            .unwrap_or(std::ptr::null())
    });
    Ok((g, lib))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires high-cache, NVIDIA and GLFW on X11"]
    fn link_active_profile() {
        unsafe {
            let lib = libloading::Library::new("libglfw.so.3").unwrap();
            let init = lib
                .get::<unsafe extern "C" fn() -> i32>(b"glfwInit")
                .unwrap();
            let hints = lib
                .get::<unsafe extern "C" fn(i32, i32)>(b"glfwWindowHint")
                .unwrap();
            let create = lib
                .get::<unsafe extern "C" fn(i32, i32, *const i8, usize, usize) -> usize>(
                    b"glfwCreateWindow",
                )
                .unwrap();
            let activate = lib
                .get::<unsafe extern "C" fn(usize)>(b"glfwMakeContextCurrent")
                .unwrap();
            assert_ne!(init(), 0);
            hints(0x20004, 0);
            let w = create(20, 20, c"test".as_ptr(), 0, 0);
            assert_ne!(w, 0);
            activate(w);
            let (g, _lib) = context().unwrap();
            let stages = programs::load(&g, Path::new("../build/mc/high-cache")).unwrap();
            assert_eq!(stages.len(), 12);
            for pack in ["v8-high", "v8-unbound"] {
                let dir = Path::new("../build/mc").join(pack);
                if dir.exists() {
                    let stages = programs::load(&g, &dir).unwrap();
                    assert_eq!(stages.len(), 15);
                }
            }
            lib.get::<unsafe extern "C" fn()>(b"glfwTerminate").unwrap()();
        }
    }
}
mod climate;
mod guard;
mod inputs;
mod mesh;
mod models;
mod targets;
mod v9;
use guard::{Clip, Restore};
use jni_sys::{jclass, jobject, JNIEnv};
use std::{cell::RefCell, time::Instant};
use targets::{Textures, FULL, HALF, SHADOW};

struct High {
    g: Context,
    _lib: libloading::Library,
    clip: Clip,
    empty: gl::VertexArray,
    stages: Vec<programs::Program>,
    textures: Textures,
    meshes: mesh::Meshes,
    models: models::Models,
    gpu: Option<v9::Gpu>,
    sun: glam::Vec3,
    entities: gl::Program,
    start: Instant,
    last: Instant,
    previous: Option<inputs::Camera>,
    frame: i32,
    geometry: u64,
    shadows: u64,
    water: u64,
    unavailable: u64,
    full_frames: u64,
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
unsafe fn depth_count(g: &Context, (w, h): (i32, i32)) -> usize {
    crate::state::pixels(g, w, h, true)
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|z| f32::from_ne_bytes(**z) < 0.9999999)
        .count()
}
unsafe fn color_count(g: &Context, attachment: u32) -> usize {
    g.read_buffer(gl::COLOR_ATTACHMENT0 + attachment);
    let n = crate::state::read_rgba_or_depth(g, FULL.0, FULL.1, false, attachment == 2)
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[..3] != [0, 0, 0])
        .count();
    g.read_buffer(gl::COLOR_ATTACHMENT0);
    n
}
impl High {
    unsafe fn new() -> Res<Self> {
        let (g, lib) = context()?;
        let clip = *lib
            .get::<Clip>(b"glClipControl")
            .map_err(|e| e.to_string())?;
        let guard = Restore::save(&g, clip);
        let profile = std::fs::read_to_string("high/profile").map_err(|e| e.to_string())?;
        println!("LAB high_profile={}", profile.trim());
        let stages = programs::load(&g, Path::new("high"))?;
        let empty = g.create_vertex_array()?;
        let entities = programs::link(&g, ENTITY_VS, ENTITY_FS)?;
        let textures = Textures::new(&g)?;
        let meshes = mesh::Meshes::new(&g, empty)?;
        let models = models::Models::new(&g, meshes.index)?;
        let rotation = std::fs::read_to_string("high/rotation")
            .unwrap_or_else(|_| "0".into())
            .trim()
            .parse::<f32>()
            .map_err(|_| "invalid rotation")?
            .to_radians();
        let sun = glam::Vec3::new(0., rotation.cos(), -rotation.sin());
        let gpu = if Path::new("high/v9").exists() {
            if (rotation != 0. && !Path::new("high/v11").exists()) || stages.len() != 15 {
                return Err("V9 requires Reimagined HIGH".into());
            }
            Some(v9::Gpu::new(&g, &lib, meshes.index)?)
        } else {
            None
        };
        drop(guard);
        crate::check(&g)?;
        let now = Instant::now();
        Ok(Self {
            g,
            _lib: lib,
            clip,
            empty,
            entities,
            stages,
            textures,
            meshes,
            models,
            gpu,
            sun,
            start: now,
            last: now,
            frame: 0,
            previous: None,
            geometry: 0,
            shadows: 0,
            water: 0,
            unavailable: 0,
            full_frames: 0,
            clear_aux: false,
        })
    }
    unsafe fn draw(
        &mut self,
        data: &[u8],
        color: gl::Texture,
        depth: gl::Texture,
        atlas: gl::Texture,
        probe: bool,
    ) -> Res<i32> {
        let now = Instant::now();
        let g = &self.g;
        let t = &mut self.textures;
        let saved = Restore::save(g, self.clip);
        let dt = now.duration_since(self.last).as_secs_f32();
        let smooth = self
            .previous
            .map_or(0.016, |p| p.smooth + (dt - p.smooth) * 0.1);
        let mut c = inputs::Camera::decode(
            data,
            atlas,
            (now - self.start).as_secs_f32(),
            self.frame,
            smooth,
            self.sun,
        )?;
        let check = probe || self.frame == 0;
        let bindings = self.gpu.as_ref().map(|_| v9::Bindings::save(g));
        if let Some(gpu) = &mut self.gpu {
            gpu.update(g, &data[256..], &mut c, &mut self.meshes)?;
        } else {
            self.meshes.update(g, &data[256..], c.eye)?;
        }
        let prev = self.previous.unwrap_or(c);
        self.models.update(g);
        if check {
            crate::check(g).map_err(|e| format!("mesh: {e}"))?;
        }
        let mut verified = 0;
        let mut shadow_pixels = 0;
        let mut solid = 0;
        let mut shadow_draws = 0;
        let mut water_draws = 0;
        // The rest of the pack's G-buffers persist until their producing pass.
        if self.gpu.as_ref().is_some_and(|gpu| gpu.v10) {
            let targets = [t.front[3], t.front[13]];
            let n = if self.clear_aux { 2 } else { 1 };
            t.bind(g, &targets[..n], None, FULL, check)?;
            for i in 0..n {
                g.clear_buffer_f32_slice(gl::COLOR, i as u32, &[0.; 4]);
            }
            self.clear_aux = self.models.has_translucent();
        } else {
            t.bind(
                g,
                &[t.front[3], t.front[12], t.front[13]],
                None,
                FULL,
                check,
            )?;
            for i in 0..3 {
                g.clear_buffer_f32_slice(gl::COLOR, i, &[0.; 4]);
            }
        }
        if let Some(gpu) = &mut self.gpu {
            gpu.mark(g);
        }
        for (index, p) in self.stages[..12].iter().enumerate() {
            match index {
                0 => {
                    g.enable(gl::DEPTH_TEST);
                    if let Some(gpu) = &mut self.gpu {
                        shadow_draws = gpu.shadow(g, t, p, &c, &prev, self.empty, check)?;
                    } else {
                        t.bind(g, &t.shadow_rgb, Some(t.shadow[0]), SHADOW, check)?;
                        g.clear_buffer_f32_slice(gl::DEPTH, 0, &[1.]);
                        for i in 0..2 {
                            g.clear_buffer_f32_slice(gl::COLOR, i, &[1.; 4]);
                        }
                        p.use_for(g, t, &c, &prev)?;
                        shadow_draws = self.meshes.draw(g, true, false);
                    }
                    self.models.draw(g, p, t, &c, &prev, 3, check)?;
                    t.copy_depth(g, true);
                    if let Some(gpu) = &mut self.gpu {
                        gpu.liquids(g, true);
                    } else {
                        self.meshes.draw(g, true, true);
                    }
                    if probe {
                        shadow_pixels = depth_count(g, SHADOW);
                    }
                    g.disable(gl::DEPTH_TEST);
                }
                1 => {
                    t.bind(g, &[t.front[0]], Some(t.depth[0]), FULL, check)?;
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
                        FULL,
                        check,
                    )?;
                    g.clear_buffer_f32_slice(gl::COLOR, 1, &[0.; 4]);
                    g.clear_buffer_f32_slice(gl::COLOR, 2, &[0.; 4]);
                    g.enable(gl::DEPTH_TEST);
                    g.enable(gl::CULL_FACE);
                    if let Some(gpu) = &mut self.gpu {
                        solid = gpu.terrain(g, t, p, &c, &prev, probe)?;
                    } else {
                        p.use_for(g, t, &c, &prev)?;
                        solid = self.meshes.draw(g, false, false);
                    }
                    g.disable(gl::CULL_FACE);
                    if probe {
                        verified = depth_count(g, FULL);
                        let material = color_count(g, 1);
                        let normal = color_count(g, 2);
                        println!("LAB high_probe depth={verified} material={material} normal={normal} shadow={shadow_pixels} solid_draws={solid} shadow_draws={shadow_draws} missing={} eye={:?} atlas={:?}",self.meshes.missing,c.eye,c.dims);
                        if material < 20000
                            || normal < 20000
                            || shadow_pixels < 5000
                            || verified < 20000
                        {
                            return Err("empty G-buffer or shadow map".into());
                        }
                    }
                    if self.stages.len() == 15 {
                        for k in [0, 2] {
                            self.models
                                .draw(g, &self.stages[12 + k], t, &c, &prev, k, check)?;
                        }
                    }
                    if let Some(gpu) = &mut self.gpu {
                        gpu.mark(g);
                    }
                    t.bind(g, &[t.front[0]], Some(t.depth[0]), FULL, check)?;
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
                    t.bind(g, &[t.front[0], t.front[3]], Some(t.depth[0]), FULL, check)?;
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
                    water_draws = if let Some(gpu) = &mut self.gpu {
                        let draws = gpu.liquids(g, false);
                        if probe {
                            gpu.verify_water(g)?;
                        }
                        gpu.mark(g);
                        draws
                    } else {
                        self.meshes.draw(g, false, true)
                    };
                    g.disable(gl::CULL_FACE);
                    if self.stages.len() == 15 {
                        self.models
                            .draw(g, &self.stages[13], t, &c, &prev, 1, check)?;
                    }
                    g.disable(gl::BLEND);
                    g.disable(gl::DEPTH_TEST);
                    g.disable(gl::CULL_FACE);
                }
                11 => {
                    t.bind(g, &[color], None, FULL, check)?;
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
                        5 => HALF,
                        7 => (768, 432),
                        _ => FULL,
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
            if let Some(gpu) = &mut self.gpu {
                gpu.mark(g);
            }
            if check {
                crate::check(g).map_err(|e| format!("{}: {e}", p.name))?;
            }
        }
        if let Some(gpu) = &mut self.gpu {
            gpu.end();
        }
        drop(bindings);
        drop(saved);
        crate::check(g).map_err(|e| format!("restore: {e}"))?;
        self.previous = Some(c);
        self.frame += 1;
        self.last = now;
        if probe {
            self.geometry = 0;
            self.shadows = 0;
            self.water = 0;
            self.unavailable = 0;
            self.full_frames = 0;
        } else if self.frame > 1 {
            self.geometry += solid as u64;
            self.shadows += shadow_draws as u64;
            self.water += water_draws as u64;
            self.unavailable += self.meshes.missing as u64;
            if solid > 0 && shadow_draws > 0 {
                self.full_frames += 1;
            }
        }
        Ok(verified as i32)
    }
    unsafe fn close(self) {
        let g = &self.g;
        println!(
            "LAB high_summary frames={} solid={} shadow={} translucent={} missing={} uploads={}",
            self.full_frames,
            self.geometry,
            self.shadows,
            self.water,
            self.unavailable,
            self.meshes.uploaded
        );
        if let Some(gpu) = self.gpu {
            gpu.delete(g);
        }
        self.models.delete(g);
        for stage in self.stages {
            g.delete_program(stage.id);
        }
        g.delete_program(self.entities);
        self.meshes.delete(g);
        self.textures.delete(g);
        g.delete_vertex_array(self.empty);
    }
}
thread_local! {static WORLD:RefCell<Option<High>>=const{RefCell::new(None)};}
#[no_mangle]
unsafe extern "system" fn Java_vescryl_High_render(
    env: *mut JNIEnv,
    _: jclass,
    buf: jobject,
    count: i32,
    color: i32,
    depth: i32,
    atlas: i32,
    probe: i32,
) -> i32 {
    let result = std::panic::catch_unwind(|| {
        WORLD.with_borrow_mut(|slot| -> Res<i32> {
            if !(0..=16384).contains(&count) {
                return Err("section count".into());
            }
            let data = mesh::bytes(env, buf)?
                .get(..256 + 8 * count as usize)
                .ok_or("scene data")?;
            if slot.is_none() {
                *slot = Some(High::new()?);
            }
            slot.as_mut().unwrap().draw(
                data,
                crate::texture(color)?,
                crate::texture(depth)?,
                crate::texture(atlas)?,
                probe != 0,
            )
        })
    });
    match result {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            eprintln!("LAB high_error={e}");
            -1
        }
        Err(_) => -1,
    }
}
#[no_mangle]
extern "system" fn Java_vescryl_High_release(_: *mut JNIEnv, _: jclass) {
    let _ = std::panic::catch_unwind(|| {
        WORLD.with_borrow_mut(|slot| {
            if let Some(renderer) = slot.take() {
                unsafe { renderer.close() }
            }
        })
    });
}
// Reset after warm-up. Only runs with terrain and shadow draws in every
// measured world frame are accepted by the flight harness.
#[no_mangle]
extern "system" fn Java_vescryl_High_checkpoint(_: *mut JNIEnv, _: jclass, reset: i32) -> i32 {
    std::panic::catch_unwind(||WORLD.with_borrow_mut(|slot|{
        let Some(r)=slot.as_mut() else{return -1;};
        r.textures.checkpoint(reset!=0);
        if let Some(gpu)=&mut r.gpu{
            unsafe{
                if reset!=0{gpu.reset(&r.g);}
                else if let Err(e)=gpu.report(&r.g){eprintln!("LAB high_error={e}");return -1;}
            }
        }
        if reset!=0{
            r.geometry=0;r.shadows=0;r.water=0;r.unavailable=0;r.full_frames=0;r.meshes.uploaded=0;r.models.draws=[0;4];r.models.quads=0;return 0;
        }
        let [opaque,trans,block,shadow]=r.models.draws;
        println!("LAB model_measured opaque={opaque} translucent={trans} block={block} shadows={shadow} quads={}",r.models.quads);
        println!("LAB high_measured frames={} solid={} shadow={} translucent={} missing={} uploads={}",
        r.full_frames,r.geometry,r.shadows,r.water,r.unavailable,r.meshes.uploaded);
        r.full_frames as i32
    })).unwrap_or(-1)
}
