// SPDX-License-Identifier: MPL-2.0
//! Linux OpenGL lab backend. The caller owns both main textures and the
//! current context. All GL work, including explicit disposal, stays on its thread.
mod pack;
mod program;
mod state;
use glow::{self as gl, Context, HasContext};
use program::{Frame, Stage};
use std::{
    cell::RefCell, ffi::c_void, num::NonZeroU32, panic::catch_unwind, path::Path, time::Instant,
};

struct Engine {
    g: Context,
    _library: libloading::Library,
    stages: Vec<Stage>,
    vao: gl::VertexArray,
    color_sampler: gl::Sampler,
    depth_sampler: gl::Sampler,
    scratch: Vec<(gl::Texture, gl::Framebuffer)>,
    output: gl::Framebuffer,
    size: (i32, i32),
    start: Instant,
    previous: Instant,
    number: i32,
}

unsafe fn sampler(g: &Context, filter: u32) -> Result<gl::Sampler, String> {
    let s = g.create_sampler()?;
    for key in [gl::TEXTURE_MAG_FILTER, gl::TEXTURE_MIN_FILTER] {
        g.sampler_parameter_i32(s, key, filter as i32);
    }
    for key in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
        g.sampler_parameter_i32(s, key, gl::CLAMP_TO_EDGE as i32);
    }
    Ok(s)
}
unsafe fn complete(g: &Context) -> Result<(), String> {
    let code = g.check_framebuffer_status(gl::FRAMEBUFFER);
    if code != gl::FRAMEBUFFER_COMPLETE {
        return Err(format!("framebuffer incomplete {code:#x}"));
    }
    Ok(())
}
unsafe fn check(g: &Context) -> Result<(), String> {
    let code = g.get_error();
    if code != gl::NO_ERROR {
        return Err(format!("GL error {code:#x}"));
    }
    Ok(())
}
fn changed_rgb(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(x, y)| x[..3] != y[..3])
        .count()
}
impl Engine {
    unsafe fn init() -> Result<Self, String> {
        let passes = pack::load(Path::new("pack.zip"))?;
        let library = libloading::Library::new("libGL.so.1").map_err(|e| e.to_string())?;
        let g = Context::from_loader_function_cstr(|s| {
            library
                .get::<*const c_void>(s.to_bytes_with_nul())
                .map(|p| *p)
                .unwrap_or(std::ptr::null())
        });
        println!(
            "LAB shader_device={} gl={}",
            g.get_parameter_string(gl::RENDERER),
            g.get_parameter_string(gl::VERSION)
        );
        let mut stages = Vec::new();
        for pass in passes {
            match Stage::compile(&g, pass) {
                Ok(s) => stages.push(s),
                Err(e) => {
                    for s in stages {
                        s.delete(&g);
                    }
                    return Err(e);
                }
            }
        }
        let now = Instant::now();
        Ok(Self {
            vao: g.create_vertex_array()?,
            output: g.create_framebuffer()?,
            color_sampler: sampler(&g, gl::LINEAR)?,
            depth_sampler: sampler(&g, gl::NEAREST)?,
            scratch: Vec::new(),
            g,
            _library: library,
            stages,
            size: (0, 0),
            start: now,
            previous: now,
            number: 0,
        })
    }
    unsafe fn resize(&mut self, w: i32, h: i32) -> Result<(), String> {
        let g = &self.g;
        let _saved = state::State::<2>::borrow(g);
        self.size = (0, 0);
        for (t, b) in self.scratch.drain(..) {
            g.delete_framebuffer(b);
            g.delete_texture(t);
        }
        for _ in 0..self.stages.len().min(2) {
            let t = g.create_texture()?;
            let b = g.create_framebuffer()?;
            self.scratch.push((t, b));
            g.bind_texture(gl::TEXTURE_2D, Some(t));
            let unpack = g.get_parameter_buffer(gl::PIXEL_UNPACK_BUFFER_BINDING);
            g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, None);
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::RGBA16F as i32,
                w,
                h,
                0,
                gl::RGBA,
                gl::HALF_FLOAT,
                gl::PixelUnpackData::Slice(None),
            );
            g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, unpack);
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(b));
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                Some(t),
                0,
            );
            complete(g)?;
        }
        check(g)?;
        self.size = (w, h);
        Ok(())
    }
    unsafe fn render(
        &mut self,
        color: gl::Texture,
        depth: gl::Texture,
        w: i32,
        h: i32,
        probe: bool,
    ) -> Result<i32, String> {
        if self.size != (w, h) {
            self.resize(w, h)?;
        }
        let g = &self.g;
        let saved = state::State::<2>::borrow(g);
        let now = Instant::now();
        let frame = Frame {
            width: w,
            height: h,
            number: self.number,
            elapsed: now - self.start,
            delta: now - self.previous,
        };
        self.previous = now;
        self.number = (self.number + 1) % 720720;
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.output));
        g.framebuffer_texture_2d(
            gl::FRAMEBUFFER,
            gl::COLOR_ATTACHMENT0,
            gl::TEXTURE_2D,
            Some(color),
            0,
        );
        if probe || frame.number == 0 {
            complete(g)?;
        }
        let mut before = Vec::new();
        let mut min_z = 1.0_f32;
        let mut max_z = 0.0_f32;
        if probe {
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::TEXTURE_2D,
                Some(depth),
                0,
            );
            complete(g)?;
            before = state::pixels(g, w, h, false);
            let z = state::pixels(g, w, h, true);
            for v in z.as_chunks::<4>().0 {
                let d = f32::from_ne_bytes(*v);
                if !(0.0..=1.0).contains(&d) {
                    return Err("invalid depth".into());
                }
                min_z = min_z.min(d);
                max_z = max_z.max(d);
            }
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::TEXTURE_2D,
                None,
                0,
            );
            check(g)?;
        }
        g.viewport(0, 0, w, h);
        g.bind_vertex_array(Some(self.vao));
        g.active_texture(gl::TEXTURE1);
        g.bind_texture(gl::TEXTURE_2D, Some(depth));
        g.bind_sampler(1, Some(self.depth_sampler));
        g.active_texture(gl::TEXTURE0);
        g.bind_sampler(0, Some(self.color_sampler));
        let mut input = color;
        let mut previous_rgb: Option<Vec<u8>> = None;
        for (i, stage) in self.stages.iter().enumerate() {
            let (target, fbo) = self.scratch[i % 2];
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fbo));
            g.bind_texture(gl::TEXTURE_2D, Some(input));
            stage.draw(g, &frame);
            if probe {
                let next = state::pixels(g, w, h, false);
                check(g)?;
                let delta = changed_rgb(previous_rgb.as_deref().unwrap_or(&before), &next);
                println!("LAB shader_stage={i} changed_rgb={delta}");
                previous_rgb = Some(next);
            }
            input = target;
        }
        // Read from the last scratch FBO. The original color was never sampled
        // by an operation that writes it, even when the pack has just one pass.
        g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, Some(self.output));
        g.blit_framebuffer(0, 0, w, h, 0, 0, w, h, gl::COLOR_BUFFER_BIT, gl::NEAREST);
        let mut changed = 0;
        if probe {
            g.bind_framebuffer(gl::READ_FRAMEBUFFER, Some(self.output));
            let after = state::pixels(g, w, h, false);
            changed = changed_rgb(&before, &after);
        }
        g.framebuffer_texture_2d(
            gl::DRAW_FRAMEBUFFER,
            gl::COLOR_ATTACHMENT0,
            gl::TEXTURE_2D,
            None,
            0,
        );
        drop(saved);
        if probe || frame.number == 0 {
            check(g)?;
        }
        if probe {
            println!("LAB shader_probe passes={} changed_rgb={changed} pixels={} depth_min={min_z} depth_max={max_z}",self.stages.len(),w*h);
            if min_z >= max_z {
                return Err("constant world depth".into());
            }
        }
        Ok(changed as i32)
    }
    unsafe fn dispose(self) {
        let g = &self.g;
        for (t, b) in self.scratch {
            g.delete_framebuffer(b);
            g.delete_texture(t);
        }
        for s in self.stages {
            s.delete(g);
        }
        g.delete_vertex_array(self.vao);
        g.delete_framebuffer(self.output);
        g.delete_sampler(self.color_sampler);
        g.delete_sampler(self.depth_sampler);
    }
}
thread_local! {static ENGINE:RefCell<Option<Engine>>=const{RefCell::new(None)};}
fn texture(id: i32) -> Result<gl::Texture, String> {
    NonZeroU32::new(id as u32)
        .map(gl::NativeTexture)
        .ok_or_else(|| "missing texture".into())
}
#[no_mangle]
pub extern "system" fn Java_vescryl_RustShader_frame(
    _env: *mut c_void,
    _class: *mut c_void,
    color: i32,
    depth: i32,
    w: i32,
    h: i32,
    probe: i32,
) -> i32 {
    match catch_unwind(|| {
        ENGINE.with_borrow_mut(|slot| unsafe {
            if !(1..=16384).contains(&w) || !(1..=16384).contains(&h) || color == depth {
                return Err("invalid world textures".into());
            }
            if slot.is_none() {
                *slot = Some(Engine::init()?);
            }
            slot.as_mut()
                .unwrap()
                .render(texture(color)?, texture(depth)?, w, h, probe != 0)
        })
    }) {
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            eprintln!("LAB shader_error={e}");
            -1
        }
        Err(_) => -1,
    }
}
#[no_mangle]
pub extern "system" fn Java_vescryl_RustShader_release(_env: *mut c_void, _class: *mut c_void) {
    let _ = catch_unwind(|| {
        ENGINE.with_borrow_mut(|slot| {
            if let Some(engine) = slot.take() {
                unsafe { engine.dispose() }
            }
        })
    });
}
mod high;
