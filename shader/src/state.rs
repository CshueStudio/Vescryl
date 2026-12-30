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

// Only called for the explicit compatibility probe. Never read back normal frames.
pub unsafe fn pixels(g: &Context, w: i32, h: i32, depth: bool) -> Vec<u8> {
    read_rgba_or_depth(g, w, h, depth, false)
}
pub unsafe fn read_rgba_or_depth(
    g: &Context,
    w: i32,
    h: i32,
    depth: bool,
    signed: bool,
) -> Vec<u8> {
    let mut data = vec![0; w as usize * h as usize * 4];
    let buffer = g.get_parameter_buffer(gl::PIXEL_PACK_BUFFER_BINDING);
    g.bind_buffer(gl::PIXEL_PACK_BUFFER, None);
    let fields = [
        gl::PACK_ALIGNMENT,
        gl::PACK_ROW_LENGTH,
        gl::PACK_SKIP_ROWS,
        gl::PACK_SKIP_PIXELS,
        gl::PACK_SWAP_BYTES,
    ];
    let prev = fields.map(|key| g.get_parameter_i32(key));
    for (key, value) in fields.into_iter().zip([1, 0, 0, 0, 0]) {
        g.pixel_store_i32(key, value);
    }
    let (format, ty) = if depth {
        (gl::DEPTH_COMPONENT, gl::FLOAT)
    } else {
        (gl::RGBA, if signed { gl::BYTE } else { gl::UNSIGNED_BYTE })
    };
    g.read_pixels(
        0,
        0,
        w,
        h,
        format,
        ty,
        gl::PixelPackData::Slice(Some(&mut data)),
    );
    for (key, value) in fields.into_iter().zip(prev) {
        g.pixel_store_i32(key, value);
    }
    g.bind_buffer(gl::PIXEL_PACK_BUFFER, buffer);
    data
}
