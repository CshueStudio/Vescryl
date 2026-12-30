// SPDX-License-Identifier: MPL-2.0
use super::*;
pub type Clip = unsafe extern "system" fn(u32, u32);
pub struct Restore<'a> {
    g: &'a Context,
    _state: crate::state::State<'a, 16>,
    array: Option<gl::Buffer>,
    unpack: Option<gl::Buffer>,
    flags: [u32; 11],
    write: bool,
    range: [f32; 2],
    clip: Clip,
    unpack_fields: [i32; 4],
}
const FIELDS: [u32; 4] = [
    gl::UNPACK_ALIGNMENT,
    gl::UNPACK_ROW_LENGTH,
    gl::UNPACK_SKIP_ROWS,
    gl::UNPACK_SKIP_PIXELS,
];
impl<'a> Restore<'a> {
    pub unsafe fn save(g: &'a Context, clip: Clip) -> Self {
        let mut range = [0.; 2];
        g.get_parameter_f32_slice(gl::DEPTH_RANGE, &mut range);
        let _state = crate::state::State::borrow(g);
        let array = g.get_parameter_buffer(gl::ARRAY_BUFFER_BINDING);
        let unpack = g.get_parameter_buffer(gl::PIXEL_UNPACK_BUFFER_BINDING);
        let flags = [
            gl::DEPTH_FUNC,
            gl::CLIP_ORIGIN,
            gl::CLIP_DEPTH_MODE,
            gl::FRONT_FACE,
            gl::CULL_FACE_MODE,
            gl::BLEND_SRC_RGB,
            gl::BLEND_DST_RGB,
            gl::BLEND_SRC_ALPHA,
            gl::BLEND_DST_ALPHA,
            gl::BLEND_EQUATION_RGB,
            gl::BLEND_EQUATION_ALPHA,
        ]
        .map(|key| g.get_parameter_i32(key) as u32);
        let write = g.get_parameter_bool(gl::DEPTH_WRITEMASK);
        let unpack_fields = FIELDS.map(|key| g.get_parameter_i32(key));
        for (key, val) in FIELDS.into_iter().zip([1, 0, 0, 0]) {
            g.pixel_store_i32(key, val);
        }
        g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, None);
        clip(gl::LOWER_LEFT, gl::NEGATIVE_ONE_TO_ONE);
        g.depth_range_f32(0., 1.);
        g.depth_mask(true);
        g.depth_func(gl::LEQUAL);
        g.cull_face(gl::BACK);
        g.front_face(gl::CCW);
        g.blend_equation(gl::FUNC_ADD);
        Self {
            g,
            _state,
            array,
            unpack,
            flags,
            write,
            range,
            clip,
            unpack_fields,
        }
    }
}
impl Drop for Restore<'_> {
    fn drop(&mut self) {
        unsafe {
            let g = self.g;
            let [func, origin, mode, front, cull, src, dst, a, b, eq, alpha] = self.flags;
            g.bind_buffer(gl::ARRAY_BUFFER, self.array);
            g.bind_buffer(gl::PIXEL_UNPACK_BUFFER, self.unpack);
            for (key, val) in FIELDS.into_iter().zip(self.unpack_fields) {
                g.pixel_store_i32(key, val);
            }
            (self.clip)(origin, mode);
            g.depth_range_f32(self.range[0], self.range[1]);
            g.depth_mask(self.write);
            g.depth_func(func);
            g.front_face(front);
            g.cull_face(cull);
            g.blend_equation_separate(eq, alpha);
            g.blend_func_separate(src, dst, a, b);
        }
    }
}
