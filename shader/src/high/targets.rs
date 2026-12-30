// SPDX-License-Identifier: MPL-2.0
use super::*;
use gl::Texture as Tex;
const SIDE: i32 = 2048;
pub const SHADOW: (i32, i32) = (SIDE, SIDE);
pub const FULL: (i32, i32) = (1920, 1080);
pub const HALF: (i32, i32) = (960, 540);
// Keep the game's output texture out of the framebuffer cache. Its
// lifetime belongs to the external client, all other attachments are stable.
#[derive(Default)]
struct Graph {
    sets: std::collections::HashMap<[Option<Tex>; 6], gl::Framebuffer>,
    hits: u64,
    builds: u64,
    depth_copies: u64,
}
pub struct Textures {
    graph: Option<std::cell::RefCell<Graph>>,
    pub fb: gl::Framebuffer,
    pub front: [Tex; 14],
    pub back: [Tex; 14],
    pub depth: [Tex; 2],
    pub shadow: [Tex; 2],
    pub shadow_rgb: [Tex; 2],
    pub noise: Tex,
    pub cloud: Tex,
    pub linear: gl::Sampler,
    pub nearest: gl::Sampler,
    pub compare: gl::Sampler,
    pub repeat: gl::Sampler,
    pub mip: gl::Sampler,
    pub atlas: gl::Sampler,
    all: Vec<Tex>,
}
unsafe fn picture(g: &Context, file: &str) -> Res<Tex> {
    let decoder = png::Decoder::new(std::fs::File::open(file).map_err(|e| e.to_string())?);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    let ty = match info.color_type {
        png::ColorType::Rgba => gl::RGBA,
        png::ColorType::Rgb => gl::RGB,
        _ => return Err("unsupported PNG".into()),
    };
    let tex = g.create_texture()?;
    g.bind_texture(gl::TEXTURE_2D, Some(tex));
    g.tex_image_2d(
        gl::TEXTURE_2D,
        0,
        gl::RGBA8 as i32,
        info.width as i32,
        info.height as i32,
        0,
        ty,
        gl::UNSIGNED_BYTE,
        gl::PixelUnpackData::Slice(Some(&pixels)),
    );
    Ok(tex)
}
impl Textures {
    pub unsafe fn new(g: &Context) -> Res<Self> {
        let fb = g.create_framebuffer()?;
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(fb));
        let mut all = vec![];
        let mut allocate = |size: (i32, i32), fmt: u32, mip: bool| -> Res<Tex> {
            let t = g.create_texture()?;
            all.push(t);
            g.bind_texture(gl::TEXTURE_2D, Some(t));
            g.tex_storage_2d(
                gl::TEXTURE_2D,
                if mip { 11 } else { 1 },
                fmt,
                size.0,
                size.1,
            );
            if fmt != gl::DEPTH_COMPONENT32F {
                g.framebuffer_texture_2d(
                    gl::FRAMEBUFFER,
                    gl::COLOR_ATTACHMENT0,
                    gl::TEXTURE_2D,
                    Some(t),
                    0,
                );
                crate::complete(g)?;
                g.clear_buffer_f32_slice(gl::COLOR, 0, &[0.; 4]);
            }
            Ok(t)
        };
        let mut pair = |sz, fmt| -> Res<[Tex; 2]> {
            Ok([allocate(sz, fmt, false)?, allocate(sz, fmt, false)?])
        };
        let depth = pair(FULL, gl::DEPTH_COMPONENT32F)?;
        let shadow = pair(SHADOW, gl::DEPTH_COMPONENT32F)?;
        let shadow_rgb = pair(SHADOW, gl::RGBA8)?;
        let mut front = [depth[0]; 14];
        let mut back = front;
        for (i, fmt) in [
            (0, gl::R11F_G11F_B10F),
            (1, gl::RGB8_SNORM),
            (2, gl::RGB16F),
            (3, gl::RGBA8),
            (4, gl::RGBA8_SNORM),
            (5, gl::RGBA8),
            (6, gl::RGB8),
            (7, gl::RGBA16F),
            (12, gl::RGBA8),
            (13, gl::R8),
        ] {
            let dim = if matches!(i, 1 | 7) { HALF } else { FULL };
            front[i] = allocate(dim, fmt, matches!(i, 0 | 5))?;
            if !matches!(i, 6 | 12 | 13) {
                back[i] = allocate(dim, fmt, matches!(i, 0 | 5))?;
            }
        }
        let linear = crate::sampler(g, gl::LINEAR)?;
        let nearest = crate::sampler(g, gl::NEAREST)?;
        let compare = crate::sampler(g, gl::LINEAR)?;
        g.sampler_parameter_i32(
            compare,
            gl::TEXTURE_COMPARE_MODE,
            gl::COMPARE_REF_TO_TEXTURE as i32,
        );
        g.sampler_parameter_i32(compare, gl::TEXTURE_COMPARE_FUNC, gl::LEQUAL as i32);
        let repeat = crate::sampler(g, gl::LINEAR)?;
        for key in [gl::TEXTURE_WRAP_S, gl::TEXTURE_WRAP_T] {
            g.sampler_parameter_i32(repeat, key, gl::REPEAT as i32);
        }
        let mip = crate::sampler(g, gl::LINEAR)?;
        let atlas = crate::sampler(g, gl::NEAREST)?;
        g.sampler_parameter_i32(mip, gl::TEXTURE_MIN_FILTER, gl::LINEAR_MIPMAP_LINEAR as i32);
        g.sampler_parameter_i32(
            atlas,
            gl::TEXTURE_MIN_FILTER,
            gl::NEAREST_MIPMAP_LINEAR as i32,
        );
        let noise = picture(g, "high/noise.png")?;
        let cloud = picture(g, "high/cloud-water.png")?;
        all.extend([noise, cloud]);
        crate::check(g)?;
        Ok(Self {
            graph: Path::new("high/v10").is_file().then(Default::default),
            fb,
            front,
            back,
            depth,
            shadow,
            shadow_rgb,
            linear,
            nearest,
            compare,
            repeat,
            mip,
            atlas,
            noise,
            cloud,
            all,
        })
    }
    pub unsafe fn bind(
        &self,
        g: &Context,
        colors: &[Tex],
        depth: Option<Tex>,
        dim: (i32, i32),
        check: bool,
    ) -> Res<()> {
        let external = colors.len() == 1 && depth.is_none() && !self.all.contains(&colors[0]);
        let mut fb = self.fb;
        let mut fresh = false;
        if let Some(graph) = self.graph.as_ref().filter(|_| !external) {
            let mut state = graph.borrow_mut();
            let mut key = [None; 6];
            for (i, &tex) in colors.iter().enumerate() {
                key[i] = Some(tex);
            }
            key[5] = depth;
            if let Some(&target) = state.sets.get(&key) {
                state.hits += 1;
                g.bind_framebuffer(gl::FRAMEBUFFER, Some(target));
                g.viewport(0, 0, dim.0, dim.1);
                if check {
                    crate::complete(g)?;
                }
                return Ok(());
            }
            fb = g.create_framebuffer()?;
            state.sets.insert(key, fb);
            state.builds += 1;
            fresh = true;
        }
        g.bind_framebuffer(gl::FRAMEBUFFER, Some(fb));
        let slots = [
            gl::COLOR_ATTACHMENT0,
            gl::COLOR_ATTACHMENT1,
            gl::COLOR_ATTACHMENT2,
            gl::COLOR_ATTACHMENT3,
            gl::COLOR_ATTACHMENT4,
        ];
        for (i, slot) in slots.into_iter().enumerate() {
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                slot,
                gl::TEXTURE_2D,
                colors.get(i).copied(),
                0,
            );
        }
        g.framebuffer_texture_2d(
            gl::FRAMEBUFFER,
            gl::DEPTH_ATTACHMENT,
            gl::TEXTURE_2D,
            depth,
            0,
        );
        g.draw_buffers(&slots[..colors.len()]);
        g.viewport(0, 0, dim.0, dim.1);
        if check || fresh {
            crate::complete(g)?;
        }
        Ok(())
    }
    pub unsafe fn copy_depth(&self, g: &Context, shadow: bool) {
        let (tex, sz) = if shadow {
            (self.shadow[1], SHADOW)
        } else {
            (self.depth[1], FULL)
        };
        if let Some(graph) = &self.graph {
            let src = if shadow {
                self.shadow[0]
            } else {
                self.depth[0]
            };
            g.copy_image_sub_data(
                src,
                gl::TEXTURE_2D,
                0,
                0,
                0,
                0,
                tex,
                gl::TEXTURE_2D,
                0,
                0,
                0,
                0,
                sz.0,
                sz.1,
                1,
            );
            graph.borrow_mut().depth_copies += 1;
            return;
        }
        g.active_texture(gl::TEXTURE0 + 15);
        g.bind_texture(gl::TEXTURE_2D, Some(tex));
        g.copy_tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, 0, 0, 0, sz.0, sz.1);
    }
    pub fn checkpoint(&self, reset: bool) {
        if let Some(graph) = &self.graph {
            let mut s = graph.borrow_mut();
            if reset {
                s.hits = 0;
                s.builds = 0;
                s.depth_copies = 0;
            } else {
                println!(
                    "LAB v10_graph hits={} builds={} sets={} depth_copies={}",
                    s.hits,
                    s.builds,
                    s.sets.len(),
                    s.depth_copies
                );
            }
        }
    }
    pub unsafe fn delete(self, g: &Context) {
        if let Some(graph) = self.graph {
            for fb in graph.into_inner().sets.into_values() {
                g.delete_framebuffer(fb);
            }
        }
        g.delete_framebuffer(self.fb);
        for t in self.all {
            g.delete_texture(t);
        }
        for s in [
            self.linear,
            self.nearest,
            self.compare,
            self.repeat,
            self.mip,
            self.atlas,
        ] {
            g.delete_sampler(s);
        }
    }
}
