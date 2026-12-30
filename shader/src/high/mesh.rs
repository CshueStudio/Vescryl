// SPDX-License-Identifier: MPL-2.0
use super::*;
use glam::{Vec2, Vec3};
use jni_sys::{jclass, jobject, JNIEnv};
use std::sync::Mutex;

pub(super) struct Batch {
    pub origin: Vec3,
    pub vertices: Vec<u32>,
    pub opaque: i32,
    pub water: i32,
    pub layout: gpu::clusters::Layout,
}
// Workers from a previous level may finish after the render thread switches worlds.
pub(super) static PENDING: Mutex<(i32, Vec<(i64, Batch)>)> = Mutex::new((0, Vec::new()));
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
    epoch: i32,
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
        let layout = gpu::clusters::prepare(&mut vertices[..opaque as usize * 8], ids, offset);
        let mut pending = PENDING.lock().unwrap();
        if pending.0 != epoch {
            return Ok(());
        }
        pending.1.push((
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
            eprintln!("[Vescryl] Mesh error: {e}");
            -1
        }
        Err(_) => -1,
    }
}
pub const MAX_QUADS: usize = 65536;
pub unsafe fn index(g: &Context, vao: gl::VertexArray) -> Res<gl::Buffer> {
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
    Ok(index)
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
