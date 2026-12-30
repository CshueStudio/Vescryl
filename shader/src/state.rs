// SPDX-License-Identifier: MPL-2.0
// GL state borrowed from Minecraft for the duration of one shader chain.
use glow::{self as gl, Context, HasContext};
const CAPS: [u32; 6] = [
    gl::DEPTH_TEST,
    gl::CULL_FACE,
    gl::BLEND,
    gl::SCISSOR_TEST,
    gl::STENCIL_TEST,
    gl::FRAMEBUFFER_SRGB,
];
type Unit = (Option<gl::Texture>, Option<gl::Sampler>);
pub struct State<'a, const N: usize> {
    g: &'a Context,
    prog: Option<gl::Program>,
    vao: Option<gl::VertexArray>,
    read: Option<gl::Framebuffer>,
    draw: Option<gl::Framebuffer>,
    viewport: [i32; 4],
    mask: [bool; 4],
    enabled: [bool; 6],
    unit: u32,
    textures: [Unit; N],
}
impl<'a, const N: usize> State<'a, N> {
    pub unsafe fn borrow(g: &'a Context) -> Self {
        let mut viewport = [0; 4];
        g.get_parameter_i32_slice(gl::VIEWPORT, &mut viewport);
        let unit = g.get_parameter_i32(gl::ACTIVE_TEXTURE) as u32;
        let textures = std::array::from_fn(|i| {
            g.active_texture(gl::TEXTURE0 + i as u32);
            (
                g.get_parameter_texture(gl::TEXTURE_BINDING_2D),
                g.get_parameter_sampler(gl::SAMPLER_BINDING),
            )
        });
        let saved = Self {
            g,
            unit,
            textures,
            viewport,
            prog: g.get_parameter_program(gl::CURRENT_PROGRAM),
            vao: g.get_parameter_vertex_array(gl::VERTEX_ARRAY_BINDING),
            read: g.get_parameter_framebuffer(gl::READ_FRAMEBUFFER_BINDING),
            draw: g.get_parameter_framebuffer(gl::DRAW_FRAMEBUFFER_BINDING),
            mask: g.get_parameter_bool_array(gl::COLOR_WRITEMASK),
            enabled: CAPS.map(|c| g.is_enabled(c)),
        };
        for c in CAPS {
            g.disable(c);
        }
        g.color_mask(true, true, true, true);
        saved
    }
}
impl<const N: usize> Drop for State<'_, N> {
    fn drop(&mut self) {
        unsafe {
            let g = self.g;
            for (i, (tex, sampler)) in self.textures.iter().copied().enumerate() {
                g.active_texture(gl::TEXTURE0 + i as u32);
                g.bind_texture(gl::TEXTURE_2D, tex);
                g.bind_sampler(i as u32, sampler);
            }
            g.active_texture(self.unit);
            g.bind_framebuffer(gl::READ_FRAMEBUFFER, self.read);
            g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, self.draw);
            g.use_program(self.prog);
            g.bind_vertex_array(self.vao);
            let [x, y, w, h] = self.viewport;
            g.viewport(x, y, w, h);
            let [r, gc, b, a] = self.mask;
            g.color_mask(r, gc, b, a);
            for (c, on) in CAPS.into_iter().zip(self.enabled) {
                if on {
                    g.enable(c);
                } else {
                    g.disable(c);
                }
            }
        }
    }
}
