// SPDX-License-Identifier: MPL-2.0
//! Synchronous JNI benchmark. Java owns every buffer for the entire call.
//! No address, array reference, or JNIEnv escapes a call.
use jni_sys::{jclass, jint, jintArray, jobject, JNIEnv};
use rayon::prelude::*;
use std::{mem, slice};

const SIDE: usize = 16;
const PLANE: usize = SIDE * SIDE;
const N: usize = SIDE * PLANE;

#[inline(always)]
fn faces(center: i32, a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) -> i32 {
    if center == 0 {
        0
    } else {
        (a == 0) as i32
            | (((b == 0) as i32) << 1)
            | (((c == 0) as i32) << 2)
            | (((d == 0) as i32) << 3)
            | (((e == 0) as i32) << 4)
            | (((f == 0) as i32) << 5)
    }
}

fn section(src: &[i32], dst: &mut [i32]) {
    let src: &[i32; N] = src.try_into().unwrap();
    let dst: &mut [i32; N] = dst.try_into().unwrap();
    for i in 0..N {
        let x = i % SIDE;
        let y = i / SIDE % SIDE;
        dst[i] = faces(
            src[i],
            if x == 0 { 0 } else { src[i - 1] },
            if x == SIDE - 1 { 0 } else { src[i + 1] },
            if y == 0 { 0 } else { src[i - SIDE] },
            if y == SIDE - 1 { 0 } else { src[i + SIDE] },
            if i < PLANE { 0 } else { src[i - PLANE] },
            if i >= N - PLANE { 0 } else { src[i + PLANE] },
        );
    }
}

fn run(src: &[i32], dst: &mut [i32], parallel: bool) {
    if parallel {
        src.par_chunks_exact(N)
            .zip(dst.par_chunks_exact_mut(N))
            .for_each(|(a, b)| section(a, b));
    } else {
        for (a, b) in src
            .as_chunks::<N>()
            .0
            .iter()
            .zip(dst.as_chunks_mut::<N>().0)
        {
            section(a, b);
        }
    }
}

#[no_mangle]
extern "system" fn Java_vescryl_Bridge_ping(_: *mut JNIEnv, _: jclass, n: jint) -> jint {
    n.wrapping_add(1)
}

#[no_mangle]
extern "system" fn Java_vescryl_Bridge_cell(
    _: *mut JNIEnv,
    _: jclass,
    v: jint,
    a: jint,
    b: jint,
    c: jint,
    d: jint,
    e: jint,
    f: jint,
) -> jint {
    faces(v, a, b, c, d, e, f)
}

// Only called with ByteBuffer (capacity in bytes), native byte order.
// GetDirectBufferAddress does not include the current Java buffer position.
unsafe fn address(env: *mut JNIEnv, buf: jobject, off: i32, len: i32) -> Option<*mut i32> {
    if buf.is_null() || off < 0 || len <= 0 || !(len as usize).is_multiple_of(N) {
        return None;
    }
    let api = &**env;
    let bytes = (i64::from(off) + i64::from(len)) * 4;
    if bytes > api.GetDirectBufferCapacity.unwrap()(env, buf) {
        return None;
    }
    let start = api.GetDirectBufferAddress.unwrap()(env, buf).cast::<i32>();
    if start.is_null() || !start.is_aligned() {
        return None;
    }
    Some(start.add(off as usize))
}

// Validate both ranges before creating any slice. The Java harness exclusively
// owns the writable storage and waits for all workers before reusing it.
unsafe fn pair(
    env: *mut JNIEnv,
    a: jobject,
    b: jobject,
    off: i32,
    len: i32,
) -> Option<(*mut i32, *mut i32)> {
    let src = address(env, a, off, len)?;
    let dst = address(env, b, off, len)?;
    if (src as usize).abs_diff(dst as usize) < len as usize * mem::size_of::<i32>() {
        return None;
    }
    Some((src, dst))
}

// mode 0: boundary and address validation only. 1: serial. 2: parallel.
#[no_mangle]
unsafe extern "system" fn Java_vescryl_Bridge_direct(
    env: *mut JNIEnv,
    _: jclass,
    a: jobject,
    b: jobject,
    off: jint,
    len: jint,
    mode: jint,
) -> jint {
    let Some((src, dst)) = pair(env, a, b, off, len) else {
        return -1;
    };
    if mode == 0 {
        return len;
    }
    if !(1..=2).contains(&mode) {
        return -1;
    }
    run(
        slice::from_raw_parts(src, len as usize),
        slice::from_raw_parts_mut(dst, len as usize),
        mode == 2,
    );
    len
}

// Explicit, non-pinning, two-way transfer to preallocated scratch buffers.
// mode 0 copies the input back unchanged. Other modes also compute the stencil.
#[no_mangle]
unsafe extern "system" fn Java_vescryl_Bridge_arrays(
    env: *mut JNIEnv,
    _: jclass,
    input: jintArray,
    output: jintArray,
    a: jobject,
    b: jobject,
    off: jint,
    len: jint,
    mode: jint,
) -> jint {
    if input.is_null() || output.is_null() || !(0..=2).contains(&mode) {
        return -1;
    }
    let Some((src, dst)) = pair(env, a, b, off, len) else {
        return -1;
    };
    let api = &**env;
    let size = api.GetArrayLength.unwrap();
    let Some(end) = off.checked_add(len) else {
        return -1;
    };
    if end > size(env, input) || end > size(env, output) {
        return -1;
    }
    api.GetIntArrayRegion.unwrap()(env, input, off, len, src);
    if api.ExceptionCheck.unwrap()(env) != 0 {
        return -1;
    }
    let result = if mode == 0 {
        src
    } else {
        run(
            slice::from_raw_parts(src, len as usize),
            slice::from_raw_parts_mut(dst, len as usize),
            mode == 2,
        );
        dst
    };
    api.SetIntArrayRegion.unwrap()(env, output, off, len, result);
    if api.ExceptionCheck.unwrap()(env) != 0 {
        return -1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adjacent_sections_are_independent() {
        let mut input = vec![1; N * 2];
        let mut output = vec![0; N * 2];
        input[N..].fill(0);
        input[N + 42] = 1;
        run(&input, &mut output, true);
        assert_eq!(output[0], 21);
        assert_eq!(output[N - 1], 42);
        assert_eq!(output[N + 42], 63);
        assert_eq!(output[N + 43], 0);
        assert_eq!(output[PLANE + SIDE + 1], 0);
    }
}

mod game;
mod pool;
