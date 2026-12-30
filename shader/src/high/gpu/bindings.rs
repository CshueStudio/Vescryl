// SPDX-License-Identifier: MPL-2.0
use super::*;
use std::num::NonZeroU32;
const BINDINGS: [(u32, u32); 5] = [
    (gl::COPY_READ_BUFFER, gl::COPY_READ_BUFFER_BINDING),
    (gl::COPY_WRITE_BUFFER, gl::COPY_WRITE_BUFFER_BINDING),
    (gl::DRAW_INDIRECT_BUFFER, gl::DRAW_INDIRECT_BUFFER_BINDING),
    (gl::SHADER_STORAGE_BUFFER, gl::SHADER_STORAGE_BUFFER_BINDING),
    (gl::QUERY_BUFFER, gl::QUERY_BUFFER_BINDING),
];
pub struct Bindings<'a> {
    g: &'a Context,
    buffers: [Option<gl::Buffer>; 5],
    slots: [(Option<gl::Buffer>, i32, i32); 3],
}
impl<'a> Bindings<'a> {
    pub unsafe fn save(g: &'a Context) -> Self {
        let buffers = BINDINGS.map(|(_, binding)| g.get_parameter_buffer(binding));
        if buffers[4].is_some() {
            g.bind_buffer(gl::QUERY_BUFFER, None);
        }
        let slots = [0, 1, 2].map(|i| {
            let b = NonZeroU32::new(
                g.get_parameter_indexed_i32(gl::SHADER_STORAGE_BUFFER_BINDING, i) as u32,
            )
            .map(gl::NativeBuffer);
            if b.is_none() {
                return (None, 0, 0);
            }
            (
                b,
                g.get_parameter_indexed_i64(gl::SHADER_STORAGE_BUFFER_START, i) as i32,
                g.get_parameter_indexed_i64(gl::SHADER_STORAGE_BUFFER_SIZE, i) as i32,
            )
        });
        Self { g, buffers, slots }
    }
}
impl Drop for Bindings<'_> {
    fn drop(&mut self) {
        unsafe {
            for (i, (b, start, n)) in self.slots.into_iter().enumerate() {
                if n > 0 {
                    self.g
                        .bind_buffer_range(gl::SHADER_STORAGE_BUFFER, i as u32, b, start, n);
                } else {
                    self.g
                        .bind_buffer_base(gl::SHADER_STORAGE_BUFFER, i as u32, b);
                }
            }
            for ((target, _), buffer) in BINDINGS.into_iter().zip(self.buffers) {
                self.g.bind_buffer(target, buffer);
            }
        }
    }
}
