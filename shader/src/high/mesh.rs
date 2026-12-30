// SPDX-License-Identifier: MPL-2.0
use super::*;
use glam::{Vec2, Vec3};
use jni_sys::{jclass, jobject, JNIEnv};
use std::{collections::HashMap, sync::Mutex};

pub(super) struct Batch {
    pub origin: Vec3,
    pub vertices: Vec<u32>,
    pub opaque: i32,
    pub water: i32,
    pub layout: Option<v9::clusters::Layout>,
}
pub(super) static PENDING: Mutex<Vec<(i64, Batch)>> = Mutex::new(Vec::new());
pub unsafe fn bytes<'a>(env: *mut JNIEnv, buf: jobject) -> Res<&'a [u8]> {
    if buf.is_null() {
        return Ok(&[]);
    }
    let api = &**env;
    let size = api.GetDirectBufferCapacity.unwrap()(env, buf);
    let ptr = api.GetDirectBufferAddress.unwrap()(env, buf);
    if ptr.is_null() || !(0..=33554432).contains(&size) {
        return Err("expected direct buffer".into());
    }
    Ok(std::slice::from_raw_parts(ptr.cast(), size as usize))
}
pub fn normal(v: Vec3, w: i8) -> u32 {
    let [x, y, z] = v.to_array().map(|c| (c * 127.).round() as i8);
    u32::from_ne_bytes([x as u8, y as u8, z as u8, w as u8])
}
// Minecraft BLOCK vertices have 7 words. Reconstruct per-face normal, tangent,
// UV midpoint and shader material while the worker still owns the mesh.
fn expand(src: &[u8], ids: &[u8], offset: Vec3, water: bool, out: &mut Vec<u32>) -> Res<i32> {
    if !src.len().is_multiple_of(112) {
        return Err(format!("invalid layer {}", src.len()));
    }
    for quad in src.as_chunks::<112>().0 {
        let v = quad.as_chunks::<4>().0;
        let f = |k: usize| f32::from_ne_bytes(v[k]);
        let pos = |k: usize| Vec3::new(f(k * 7), f(k * 7 + 1), f(k * 7 + 2));
        let uv = |k: usize| Vec2::new(f(k * 7 + 4), f(k * 7 + 5));
        let e1 = pos(1) - pos(0);
        let e2 = pos(3) - pos(0);
        let n = e1.cross(e2).normalize_or_zero();
        let a = uv(1) - uv(0);
        let b = uv(3) - uv(0);
        let sign = a.perp_dot(b).signum();
        let tangent = ((e1 * b.y - e2 * a.y) * sign).normalize_or_zero();
        let mid = (uv(0) + uv(1) + uv(2) + uv(3)) * 0.25;
        let p = ((pos(0) + pos(1) + pos(2) + pos(3)) * 0.25 - n * 0.01)
            .clamp(Vec3::ZERO, Vec3::splat(15.999))
            .as_uvec3();
        let k = 2 * (p.x + p.y * 16 + p.z * 256) as usize;
        let mut mat = u16::from_ne_bytes([ids[k], ids[k + 1]]);
        if water && mat < 32000 {
            mat = 32000;
        }
        for i in 0..4 {
            let world = pos(i) + offset;
            // Indigo's separate-AO hook supplies the fourth channel.
            let rgba = v[7 * i + 3];
            out.extend_from_slice(&[
                world.x.to_bits(),
                world.y.to_bits(),
                world.z.to_bits(),
                u32::from_ne_bytes(rgba),
                f(7 * i + 4).to_bits(),
                f(7 * i + 5).to_bits(),
                u32::from_ne_bytes(v[7 * i + 6]),
                normal(n, 0),
                normal(tangent, (sign * 127.) as i8),
                mid.x.to_bits(),
                mid.y.to_bits(),
                (mat as f32).to_bits(),
            ]);
        }
    }
    Ok((src.len() / 112 * 6) as i32)
}
#[no_mangle]
unsafe extern "system" fn Java_vescryl_High_mesh(
    env: *mut JNIEnv,
    _: jclass,
    key: i64,
    x: i32,
    y: i32,
    z: i32,
    materials: jobject,
    a: jobject,
    b: jobject,
    c: jobject,
) -> i32 {
    let result = std::panic::catch_unwind(|| -> Res<()> {
        let ids = bytes(env, materials)?;
        if ids.len() != 8192 {
            return Err("material buffer".into());
        }
        let offset = Vec3::new(x as f32, y as f32, z as f32) * 16.;
        let (a, b, c) = (bytes(env, a)?, bytes(env, b)?, bytes(env, c)?);
        let mut vertices = Vec::with_capacity((a.len() + b.len() + c.len()) / 28 * 12);
        let opaque = expand(a, ids, offset, false, &mut vertices)?
            + expand(b, ids, offset, false, &mut vertices)?;
        let water = expand(c, ids, offset, true, &mut vertices)?;
        static V10: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let layout = (*V10.get_or_init(|| Path::new("high/v10").is_file()))
            .then(|| v9::clusters::prepare(&mut vertices[..opaque as usize * 8], ids, offset));
        PENDING.lock().unwrap().push((
            key,
            Batch {
                origin: offset + Vec3::splat(8.),
                vertices,
                layout,
                opaque,
                water,
            },
        ));
        Ok(())
    });
    match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => {
            eprintln!("LAB mesh_error={e}");
            -1
        }
        Err(_) => -1,
    }
}
#[derive(Clone, Copy)]
struct Draw {
    vao: gl::VertexArray,
    buf: gl::Buffer,
    origin: Vec3,
    opaque: i32,
    water: i32,
}
impl Draw {
    unsafe fn delete(self, g: &Context) {
        g.delete_vertex_array(self.vao);
        g.delete_buffer(self.buf);
    }
}
pub struct Meshes {
    pub index: gl::Buffer,
    map: HashMap<i64, Draw>,
    pending: Vec<(i64, Batch)>,
    world: Vec<Draw>,
    light: Vec<Draw>,
    pub missing: usize,
    pub uploaded: u64,
}
pub const MAX_QUADS: usize = 65536;
impl Meshes {
    pub unsafe fn new(g: &Context, vao: gl::VertexArray) -> Res<Self> {
        let index = g.create_buffer()?;
        g.bind_vertex_array(Some(vao));
        g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(index));
        let indices: Vec<u32> = (0..MAX_QUADS as u32)
            .flat_map(|i| [0, 1, 2, 2, 3, 0].map(|j| i * 4 + j))
            .collect();
        g.buffer_data_u8_slice(
            gl::ELEMENT_ARRAY_BUFFER,
            bytemuck::cast_slice(&indices),
            gl::STATIC_DRAW,
        );
        Ok(Self {
            index,
            map: HashMap::new(),
            pending: vec![],
            world: vec![],
            light: vec![],
            missing: 0,
            uploaded: 0,
        })
    }
    pub unsafe fn update(&mut self, g: &Context, scene: &[u8], eye: Vec3) -> Res<()> {
        std::mem::swap(&mut self.pending, &mut PENDING.lock().unwrap());
        for (key, b) in self.pending.drain(..) {
            if let Some(prev) = self.map.remove(&key) {
                prev.delete(g);
            }
            if b.vertices.is_empty() {
                continue;
            }
            if b.vertices.len() > MAX_QUADS * 48 {
                return Err("section too large".into());
            }
            let vao = g.create_vertex_array()?;
            let buf = g.create_buffer()?;
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(self.index));
            g.bind_buffer(gl::ARRAY_BUFFER, Some(buf));
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(&b.vertices),
                gl::STATIC_DRAW,
            );
            layout(g);
            self.map.insert(
                key,
                Draw {
                    vao,
                    buf,
                    origin: b.origin,
                    opaque: b.opaque,
                    water: b.water,
                },
            );
            self.uploaded += 1;
        }
        self.light.clear();
        self.map.retain(|_, d| {
            let delta = (d.origin - eye).abs();
            let range = delta.x.max(delta.z);
            if range > 224. {
                d.delete(g);
                return false;
            }
            if range < 176. && delta.y < 192. {
                self.light.push(*d);
            }
            true
        });
        self.world.clear();
        self.missing = 0;
        for key in scene.as_chunks::<8>().0 {
            if let Some(d) = self.map.get(&i64::from_ne_bytes(*key)) {
                self.world.push(*d);
            } else {
                self.missing += 1;
            }
        }
        Ok(())
    }
    pub unsafe fn draw(&self, g: &Context, shadow: bool, water: bool) -> usize {
        let draws = if shadow { &self.light } else { &self.world };
        let mut count = 0;
        for i in 0..draws.len() {
            let d = draws[if water { draws.len() - 1 - i } else { i }];
            let (n, offset) = if water {
                (d.water, 4 * d.opaque)
            } else {
                (d.opaque, 0)
            };
            if n > 0 {
                g.bind_vertex_array(Some(d.vao));
                g.draw_elements(gl::TRIANGLES, n, gl::UNSIGNED_INT, offset);
                count += 1;
            }
        }
        count
    }
    pub unsafe fn delete(self, g: &Context) {
        for d in self.map.into_values() {
            d.delete(g);
        }
        g.delete_buffer(self.index);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quad_format() {
        let mut v = [0f32; 28];
        for (i, (x, y)) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)]
            .into_iter()
            .enumerate()
        {
            v[i * 7] = x;
            v[i * 7 + 1] = y;
            v[i * 7 + 4] = x;
            v[i * 7 + 5] = y;
        }
        let mut ids = [0u8; 8192];
        ids[..2].copy_from_slice(&10132_u16.to_ne_bytes());
        let mut out = Vec::new();
        assert_eq!(
            expand(bytemuck::cast_slice(&v), &ids, Vec3::ONE, false, &mut out).unwrap(),
            6
        );
        assert_eq!(out.len(), 48);
        assert_eq!(out[7].to_ne_bytes(), [0, 0, 127, 0]);
        assert_eq!(f32::from_bits(out[11]), 10132.);
        assert_eq!(f32::from_bits(out[9]), 0.5);
    }
}

pub unsafe fn layout(g: &Context) {
    for (i, (n, t, normalized, off)) in [
        (3, gl::FLOAT, false, 0),
        (4, gl::UNSIGNED_BYTE, true, 12),
        (2, gl::FLOAT, false, 16),
        (2, gl::UNSIGNED_SHORT, false, 24),
        (3, gl::BYTE, true, 28),
        (4, gl::BYTE, true, 32),
        (2, gl::FLOAT, false, 36),
        (1, gl::FLOAT, false, 44),
    ]
    .into_iter()
    .enumerate()
    {
        g.enable_vertex_attrib_array(i as u32);
        g.vertex_attrib_pointer_f32(i as u32, n, t, normalized, 48, off);
    }
}
