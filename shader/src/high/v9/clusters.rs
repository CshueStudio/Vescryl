// SPDX-License-Identifier: MPL-2.0
// Worker-side opaque layout for V10. Each range is a contiguous slice of
// the shared quad index buffer, so near and shadow draws can reuse it.
use glam::Vec3;
type Quad = [u32; 48];
pub const LOD2: f32 = 120. * 120.;
const GROUPS: usize = 9;
const LIMIT: usize = 64;
#[derive(Debug)]
pub struct Group {
    pub first: u32,
    pub count: u32,
    pub center: [u32; 3],
    pub bounds: u32,
}
#[derive(Default, Debug)]
pub struct Layout {
    pub fixed: u32,
    pub shell: u32,
    pub groups: Vec<Group>,
}
fn point(q: &Quad, k: usize) -> Vec3 {
    let a = k * 12;
    Vec3::new(
        f32::from_bits(q[a]),
        f32::from_bits(q[a + 1]),
        f32::from_bits(q[a + 2]),
    )
}
fn direction(q: &Quad) -> usize {
    // A rounded normal from a sloped block is not enough for backface rejection.
    let n = q[7].to_ne_bytes();
    for a in 0..3 {
        if matches!(n[a], 127 | 129) && (1..4).all(|i| q[i * 12 + a] == q[a]) {
            return 1 + a * 2 + usize::from(n[a] == 129);
        }
    }
    0
}
fn bucket(q: &Quad, ids: &[u8], offset: Vec3) -> usize {
    let mat = f32::from_bits(q[11]) as u32;
    let dir = direction(q);
    if !super::animated(mat) {
        return dir;
    }
    if mat == 10009 && dir != 0 {
        // Only coarsen a face whose opposite cell is another leaf within the
        // same section. Section boundaries and the exposed silhouette survive.
        let a = (dir - 1) / 2;
        let mut p = (point(q, 0) + point(q, 1) + point(q, 2) + point(q, 3)) * 0.25 - offset;
        p[a] += if dir % 2 == 1 { 0.125 } else { -0.125 };
        if p.min_element() >= 0. && p.max_element() < 16. {
            let v = p.as_uvec3();
            let i = 2 * (v.x + 16 * v.y + 256 * v.z) as usize;
            if u16::from_ne_bytes([ids[i], ids[i + 1]]) == 10009 {
                return 8;
            }
        }
    }
    7
}
pub fn prepare(src: &mut [u32], ids: &[u8], offset: Vec3) -> Layout {
    let (quads, tail) = src.as_chunks_mut::<48>();
    assert!(tail.is_empty());
    let mut count = [0usize; GROUPS];
    let mut keys = Vec::with_capacity(quads.len());
    for q in &*quads {
        let k = bucket(q, ids, offset);
        count[k] += 1;
        keys.push(k as u8);
    }
    // American flag sort, no per-face allocation and no second vertex buffer.
    let mut end = count;
    for i in 1..GROUPS {
        end[i] += end[i - 1];
    }
    let mut next = std::array::from_fn::<_, GROUPS, _>(|k| end[k] - count[k]);
    for b in 0..GROUPS {
        while next[b] < end[b] {
            let i = next[b];
            let target = keys[i] as usize;
            let j = next[target];
            next[target] += 1;
            if i != j {
                quads.swap(i, j);
                keys.swap(i, j);
            }
        }
    }
    let mut groups = Vec::with_capacity(quads.len() / LIMIT + GROUPS);
    for b in 0..GROUPS {
        let start = end[b] - count[b];
        for (j, slice) in quads[start..end[b]].chunks(LIMIT).enumerate() {
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = -lo;
            for q in slice {
                for k in 0..4 {
                    let p = point(q, k);
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
            let extent = (hi - lo) * 0.5 + Vec3::splat(if b >= 7 { 1.25 } else { 0.125 });
            let mut bounds = if b >= 7 { 0 } else { b as u32 };
            for k in 0..3 {
                // Round outward in eighths. An absurd bound disables the test.
                let radius = (extent[k] * 8.).ceil() as u32;
                if radius > 255 {
                    bounds = 0;
                    break;
                }
                bounds |= radius << (8 * (k + 1));
            }
            groups.push(Group {
                first: ((start + j * LIMIT) * 6) as u32,
                count: (slice.len() * 6) as u32,
                center: ((hi + lo) * 0.5).to_array().map(f32::to_bits),
                bounds,
            });
        }
    }
    Layout {
        fixed: (end[6] * 6) as u32,
        shell: (end[7] * 6) as u32,
        groups,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn face(x: f32, mat: f32) -> Quad {
        let mut q = [0; 48];
        for (k, (y, z)) in [(0f32, 0f32), (1., 0.), (1., 1.), (0., 1.)]
            .into_iter()
            .enumerate()
        {
            let i = k * 12;
            q[i] = x.to_bits();
            q[i + 1] = y.to_bits();
            q[i + 2] = z.to_bits();
            q[i + 7] = 127;
            q[i + 11] = mat.to_bits();
        }
        q
    }
    #[test]
    fn never_strip_boundary_or_exposed_foliage() {
        let mut ids = [0u8; 8192];
        ids[2..4].copy_from_slice(&10009u16.to_ne_bytes());
        let mut src: Vec<_> = [
            face(1., 10009.),
            face(16., 10009.),
            face(3., 1.),
            face(2., 10009.),
        ]
        .into_iter()
        .flatten()
        .collect();
        let layout = prepare(&mut src, &ids, Vec3::ZERO);
        assert_eq!((layout.fixed, layout.shell), (6, 18));
        assert_eq!(src[144], 1f32.to_bits());
        assert_eq!(layout.groups[0].bounds & 255, 1);
        assert_eq!(layout.groups[1].bounds & 255, 0);
    }
    #[test]
    fn covers_all_quads_once() {
        let mut src: Vec<_> = (0..735)
            .flat_map(|i| face(1., if i % 7 == 0 { 10005. } else { 1. }))
            .collect();
        let layout = prepare(&mut src, &[0; 8192], Vec3::ZERO);
        let mut next = 0;
        for g in layout.groups {
            assert_eq!(next, g.first);
            assert!((1..=384).contains(&g.count));
            next += g.count;
        }
        assert_eq!(next, 735 * 6);
    }
}
