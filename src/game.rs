// SPDX-License-Identifier: MPL-2.0
//! Minecraft lab. Direct storage is Java-owned and exclusive for each call.
//! Both kernels operate on checked slices and retain no external addresses.
use super::*;

const MASK: usize = N / 8;
const CHANGES: usize = 256;
const CACHE_BYTES: usize = N + MASK + 2 * CHANGES;

fn recompute(solid: &[u8], hidden: &mut [u8], i: usize) {
    let interior = (1..15).contains(&(i & 15))
        && (1..15).contains(&((i >> 4) & 15))
        && (1..15).contains(&(i >> 8));
    let closed = interior
        && (solid[i]
            & solid[i - 1]
            & solid[i + 1]
            & solid[i - 16]
            & solid[i + 16]
            & solid[i - 256]
            & solid[i + 256])
            != 0;
    let bit = 1 << (i & 7);
    hidden[i / 8] = (hidden[i / 8] & !bit) | if closed { bit } else { 0 };
}

fn update(cache: &mut [u8], count: i32) -> bool {
    if cache.len() != CACHE_BYTES || !(-1..=CHANGES as i32).contains(&count) {
        return false;
    }
    let (solid, tail) = cache.split_at_mut(N);
    let (hidden, positions) = tail.split_at_mut(MASK);
    if count == -1 {
        for i in 0..N {
            recompute(solid, hidden, i);
        }
        return true;
    }
    for p in positions.as_chunks::<2>().0.iter().take(count as usize) {
        let i = u16::from_ne_bytes(*p) as usize;
        if i >= N {
            return false;
        }
        recompute(solid, hidden, i);
        for stride in [1, 16, 256] {
            let axis = (i / stride) & 15;
            if axis > 0 {
                recompute(solid, hidden, i - stride);
            }
            if axis < 15 {
                recompute(solid, hidden, i + stride);
            }
        }
    }
    true
}

#[no_mangle]
unsafe extern "system" fn Java_vescryl_Bridge_update(
    env: *mut JNIEnv,
    _: jclass,
    buf: jobject,
    n: jint,
) -> jint {
    if buf.is_null() {
        return -1;
    }
    let api = &**env;
    if api.GetDirectBufferCapacity.unwrap()(env, buf) != CACHE_BYTES as i64 {
        return -1;
    }
    let ptr = api.GetDirectBufferAddress.unwrap()(env, buf).cast::<u8>();
    if ptr.is_null() {
        return -1;
    }
    if update(slice::from_raw_parts_mut(ptr, CACHE_BYTES), n) {
        1
    } else {
        -1
    }
}

// Compact the Indigo stream in place. One worker owns the arena through
// command recording, conversion and upload to the final game-owned builder.
// Inputs have 8 words per vertex, including a normal. BLOCK consumes 7.
// We read a complete vertex before overwriting its source. The write cursor
// never advances past unread data, so no second buffer is needed.
const BATCH: usize = 512;
const WORDS: usize = BATCH * 4 * 8;

fn emit(arena: &mut [u32], quads: usize) -> Option<usize> {
    if arena.len() != WORDS || quads > BATCH {
        return None;
    }
    let mut write = 0;
    for read in (0..quads * 32).step_by(8) {
        let mut vertex = [0u32; 7];
        vertex.copy_from_slice(&arena[read..read + 7]);
        let c = vertex[3];
        vertex[3] = (c & 0xff00_ff00) | ((c & 255) << 16) | ((c >> 16) & 255);
        arena[write..write + 7].copy_from_slice(&vertex);
        write += 7;
    }
    Some(write * 4)
}

#[no_mangle]
unsafe extern "system" fn Java_vescryl_Bridge_emit(
    env: *mut JNIEnv,
    _: jclass,
    buf: jobject,
    len: jint,
) -> jint {
    let Some(ptr) = address(env, buf, 0, WORDS as jint) else {
        return -1;
    };
    emit(
        slice::from_raw_parts_mut(ptr.cast::<u32>(), WORDS),
        len as usize,
    )
    .map_or(-1, |bytes| bytes as jint)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_updates_match_fresh_reference() {
        let mut cache = vec![0; CACHE_BYTES];
        cache[..N].fill(1);
        assert!(update(&mut cache, -1));
        let mut masks = [0; N];
        for n in [1, 7, 64, 256, 128, 3, 1, 217] {
            for j in 0..n {
                let i = (j * 223 + 123 * (n - 1)) % N;
                cache[i] ^= 1;
                let off = N + MASK + 2 * j;
                cache[off..off + 2].copy_from_slice(&(i as u16).to_ne_bytes());
            }
            assert!(update(&mut cache, n as i32));
            let solid: [i32; N] = std::array::from_fn(|i| cache[i] as i32);
            section(&solid, &mut masks);
            for i in 0..N {
                assert_eq!(
                    (cache[N + i / 8] >> (i & 7)) & 1 != 0,
                    solid[i] != 0 && masks[i] == 0
                );
            }
        }
        cache[N + MASK + 1] = 255;
        cache[N + MASK] = 255;
        assert!(!update(&mut cache, 1));
        assert!(!update(&mut cache, 257));
    }
    #[test]
    fn vertex_layout_and_limits() {
        let mut a = vec![0; WORDS];
        for (i, v) in a.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            v[0] = i as u32;
            v[3] = 0xff123456;
            v[6] = 0x00f000c0;
            v[7] = 0xddccffaa;
        }
        assert_eq!(emit(&mut a, BATCH), Some(BATCH * 112));
        for (i, v) in a[..BATCH * 28].as_chunks::<7>().0.iter().enumerate() {
            assert_eq!(v, &[i as u32, 0, 0, 0xff563412, 0, 0, 0x00f000c0]);
        }
        assert_eq!(emit(&mut a, BATCH + 1), None);
        assert_eq!(emit(&mut a[..WORDS - 1], 1), None);
    }
}
