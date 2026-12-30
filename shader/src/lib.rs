// SPDX-License-Identifier: MPL-2.0
mod high;
mod state;
use glow::{self as gl, Context, HasContext};
use std::num::NonZeroU32;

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

fn texture(id: i32) -> Result<gl::Texture, String> {
    NonZeroU32::new(id as u32)
        .map(gl::NativeTexture)
        .ok_or_else(|| "missing texture".into())
}
