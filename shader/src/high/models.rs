// SPDX-License-Identifier: MPL-2.0
// Camera-relative Minecraft ENTITY vertices. One dynamic upload feeds both shadow
// and geometry passes. The direct buffer only belongs to us during the JNI call.
use super::*;
use glam::{Vec2, Vec3};
struct Batch {
    tex: gl::Texture,
    id: i32,
    kind: usize,
    first: i32,
    count: i32,
    overlay: u32,
}
#[derive(Default)]
struct Queue {
    vertices: Vec<u32>,
    batches: Vec<Batch>,
}
thread_local! {static QUEUE:RefCell<Queue>=RefCell::default();}
impl Queue {
    fn push(&mut self, src: &[u8], tex: gl::Texture, id: i32, kind: usize) -> Res<()> {
        if !src.len().is_multiple_of(144) || kind > 2 || src.is_empty() {
            return Err("invalid entity layout".into());
        }
        let first = self.vertices.len() / 48;
        let count = src.len() / 144;
        if first + count > mesh::MAX_QUADS {
            return Err("model overflow".into());
        }
        let word = |b: &[u8]| u32::from_ne_bytes(b[..4].try_into().unwrap());
        let overlay = word(&src[24..]);
        self.batches.push(Batch {
            tex,
            id,
            kind,
            first: first as i32,
            count: count as i32,
            overlay,
        });
        for q in src.chunks_exact(144) {
            let f = |i: usize| f32::from_bits(word(&q[i * 4..]));
            let pos = |i| Vec3::new(f(i), f(i + 1), f(i + 2));
            let uv = |i: usize| Vec2::new(f(i + 4), f(i + 5));
            let (a, b) = (uv(9) - uv(0), uv(18) - uv(0));
            let sign = a.perp_dot(b).signum();
            let tangent =
                (((pos(9) - pos(0)) * b.y - (pos(18) - pos(0)) * a.y) * sign).normalize_or_zero();
            let mid = (uv(0) + uv(9) + uv(18) + uv(27)) * 0.25;
            for v in q.chunks_exact(36) {
                self.vertices.extend([
                    word(v),
                    word(&v[4..]),
                    word(&v[8..]),
                    word(&v[12..]),
                    word(&v[16..]),
                    word(&v[20..]),
                    word(&v[28..]),
                    word(&v[32..]),
                    mesh::normal(tangent, (sign * 127.) as i8),
                    mid.x.to_bits(),
                    mid.y.to_bits(),
                    0,
                ]);
            }
        }
        Ok(())
    }
}
#[no_mangle]
unsafe extern "system" fn Java_vescryl_ModelBridge_submit(
    env: *mut JNIEnv,
    _: jclass,
    tex: i32,
    id: i32,
    kind: i32,
    buf: jobject,
) -> i32 {
    match std::panic::catch_unwind(|| {
        QUEUE.with_borrow_mut(|q| {
            q.push(
                mesh::bytes(env, buf)?,
                crate::texture(tex)?,
                id,
                kind as usize,
            )
        })
    }) {
        Ok(Ok(())) => 0,
        _ => -1,
    }
}
pub struct Models {
    vao: gl::VertexArray,
    vbo: gl::Buffer,
    data: Queue,
    pub draws: [u64; 4],
    pub quads: u64,
}
impl Models {
    pub unsafe fn new(g: &Context, index: gl::Buffer) -> Res<Self> {
        let vao = g.create_vertex_array()?;
        let vbo = g.create_buffer()?;
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(index));
        g.bind_buffer(gl::ARRAY_BUFFER, Some(vbo));
        mesh::layout(g);
        Ok(Self {
            vao,
            vbo,
            data: Queue::default(),
            draws: [0; 4],
            quads: 0,
        })
    }
    pub unsafe fn update(&mut self, g: &Context) {
        self.data.vertices.clear();
        self.data.batches.clear();
        QUEUE.with_borrow_mut(|q| std::mem::swap(q, &mut self.data));
        if self.data.batches.is_empty() {
            return;
        }
        g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
        g.buffer_data_u8_slice(
            gl::ARRAY_BUFFER,
            bytemuck::cast_slice(&self.data.vertices),
            gl::STREAM_DRAW,
        );
        self.quads += (self.data.vertices.len() / 48) as u64;
    }
    pub fn has_translucent(&self) -> bool {
        self.data.batches.iter().any(|b| b.kind == 1)
    }
    pub unsafe fn draw(
        &mut self,
        g: &Context,
        p: &programs::Program,
        t: &Textures,
        c: &inputs::Camera,
        prev: &inputs::Camera,
        kind: usize,
        check: bool,
    ) -> Res<()> {
        let shadow = kind == 3;
        if !self.data.batches.iter().any(|b| shadow || b.kind == kind) {
            return Ok(());
        }
        if !shadow {
            let colors = p.targets.iter().map(|&i| t.front[i]);
            let mut out = [t.front[0]; 5];
            for (slot, tex) in out.iter_mut().zip(colors) {
                *slot = tex;
            }
            t.bind(g, &out[..p.targets.len()], Some(t.depth[0]), FULL, check)?;
            p.use_for(g, t, c, prev)?;
        }
        let (mut id, mut eye, mut color) = (None, None, None);
        for (name, _, loc) in &p.uniforms {
            match name.as_str() {
                "labEye" => eye = Some(loc),
                "entityId" | "blockEntityId" => id = Some(loc),
                "entityColor" => color = Some(loc),
                _ => {}
            }
        }
        // Active uniforms need not be returned in name order.
        let unit = p
            .uniforms
            .iter()
            .take_while(|u| u.0 != "tex")
            .filter(|u| matches!(u.1, gl::SAMPLER_2D | gl::SAMPLER_2D_SHADOW))
            .count() as u32;
        g.uniform_3_f32(eye, 0., 0., 0.);
        g.bind_vertex_array(Some(self.vao));
        g.active_texture(gl::TEXTURE0 + unit);
        g.bind_sampler(unit, Some(t.nearest));
        for b in &self.data.batches {
            if !shadow && kind != b.kind {
                continue;
            }
            g.bind_texture(gl::TEXTURE_2D, Some(b.tex));
            g.uniform_1_i32(id, b.id);
            if b.overlay >> 16 == 3 {
                g.uniform_4_f32(color, 1., 0., 0., 0.3);
            } else {
                g.uniform_4_f32(color, 1., 1., 1., (b.overlay & 15) as f32 / 15.);
            }
            g.draw_elements(gl::TRIANGLES, b.count * 6, gl::UNSIGNED_INT, b.first * 24);
            self.draws[kind] += 1;
        }
        if shadow {
            p.use_for(g, t, c, prev)?;
        }
        Ok(())
    }
    pub unsafe fn delete(self, g: &Context) {
        g.delete_buffer(self.vbo);
        g.delete_vertex_array(self.vao);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_space_quad_keeps_light_overlay_and_winding() {
        let mut q = Queue::default();
        let mut src = vec![];
        let tex = crate::texture(1).unwrap();
        for (x, y) in [(0f32, 0f32), (1., 0.), (1., 1.), (0., 1.)] {
            src.extend([
                x.to_bits(),
                y.to_bits(),
                (-7f32).to_bits(),
                0xabcdef12,
                x.to_bits(),
                y.to_bits(),
                3 << 16,
                0x00f000f0,
                0x007f0000,
            ]);
        }
        let raw = bytemuck::cast_slice(&src);
        assert!(q.push(&raw[1..], tex, 0, 0).is_err());
        assert!(q.push(raw, tex, 0, 3).is_err());
        q.push(raw, tex, 50008, 0).unwrap();
        q.push(raw, tex, 50008, 1).unwrap();
        assert_eq!(q.vertices.len(), 96);
        assert_eq!(q.batches[0].overlay, 3 << 16);
        assert_eq!(q.batches[1].first, 1);
        assert_eq!(q.vertices[2], (-7f32).to_bits());
        assert_eq!(q.vertices[3], 0xabcdef12);
        assert_eq!(q.vertices[6], 0x00f000f0);
        assert_eq!(q.vertices[7], 0x007f0000);
        assert_eq!(q.vertices[8].to_ne_bytes(), [127, 0, 0, 127]);
        assert_eq!(q.vertices[9..11], [0.5f32.to_bits(); 2]);
    }
}
