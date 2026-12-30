// SPDX-License-Identifier: MPL-2.0
use crate::pack::Pass;
use glow::{self as gl, Context, HasContext};
use std::time::Duration;

pub struct Stage {
    program: gl::Program,
    uniforms: Vec<(gl::UniformLocation, Input)>,
}
enum Input {
    Color,
    Depth,
    Width,
    Height,
    Aspect,
    Time,
    Delta,
    Frame,
}
pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub elapsed: Duration,
    pub delta: Duration,
    pub number: i32,
}
impl Stage {
    pub unsafe fn compile(g: &Context, pass: Pass) -> Result<Self, String> {
        let program = g.create_program()?;
        let result = Self::link(g, program, &pass);
        if result.is_err() {
            g.delete_program(program);
        }
        result.map_err(|e| format!("{}: {e}", pass.name))
    }
    unsafe fn link(g: &Context, program: gl::Program, pass: &Pass) -> Result<Self, String> {
        for (kind, src) in [
            (gl::VERTEX_SHADER, &pass.vertex),
            (gl::FRAGMENT_SHADER, &pass.fragment),
        ] {
            let s = g.create_shader(kind)?;
            g.shader_source(s, src);
            g.compile_shader(s);
            if !g.get_shader_compile_status(s) {
                let msg = g.get_shader_info_log(s);
                g.delete_shader(s);
                return Err(msg);
            }
            g.attach_shader(program, s);
            g.delete_shader(s);
        }
        g.link_program(program);
        if !g.get_program_link_status(program) {
            return Err(g.get_program_info_log(program));
        }
        let mut uniforms = Vec::new();
        let mut has_color = false;
        for i in 0..g.get_active_uniforms(program) {
            let u = g
                .get_active_uniform(program, i)
                .ok_or("uniform enumeration failed")?;
            let input = match (u.name.as_str(), u.utype) {
                ("colortex0" | "gcolor", gl::SAMPLER_2D) => {
                    has_color = true;
                    Input::Color
                }
                ("depthtex0", gl::SAMPLER_2D) => Input::Depth,
                ("viewWidth", gl::FLOAT) => Input::Width,
                ("viewHeight", gl::FLOAT) => Input::Height,
                ("aspectRatio", gl::FLOAT) => Input::Aspect,
                ("frameTimeCounter", gl::FLOAT) => Input::Time,
                ("frameTime", gl::FLOAT) => Input::Delta,
                ("frameCounter", gl::INT) => Input::Frame,
                _ => return Err(format!("unsupported input {} (type {})", u.name, u.utype)),
            };
            let location = g
                .get_uniform_location(program, &u.name)
                .ok_or("missing uniform")?;
            uniforms.push((location, input));
        }
        if !has_color {
            return Err("missing main color sampler".into());
        }
        println!(
            "LAB shader_linked={} uniforms={} depth={}",
            pass.name,
            uniforms.len(),
            uniforms.iter().any(|(_, u)| matches!(u, Input::Depth))
        );
        Ok(Self { program, uniforms })
    }
    pub unsafe fn draw(&self, g: &Context, f: &Frame) {
        g.use_program(Some(self.program));
        for (loc, var) in &self.uniforms {
            let loc = Some(loc);
            match var {
                Input::Color => g.uniform_1_i32(loc, 0),
                Input::Depth => g.uniform_1_i32(loc, 1),
                Input::Width => g.uniform_1_f32(loc, f.width as f32),
                Input::Height => g.uniform_1_f32(loc, f.height as f32),
                Input::Aspect => g.uniform_1_f32(loc, f.width as f32 / f.height as f32),
                Input::Time => g.uniform_1_f32(loc, (f.elapsed.as_secs_f64() % 3600.) as f32),
                Input::Delta => g.uniform_1_f32(loc, f.delta.as_secs_f32()),
                Input::Frame => g.uniform_1_i32(loc, f.number),
            }
        }
        g.draw_arrays(gl::TRIANGLES, 0, 3);
    }
    pub unsafe fn delete(self, g: &Context) {
        g.delete_program(self.program);
    }
}
