// SPDX-License-Identifier: MPL-2.0
//! CPU-side staging blocks owned by the Rust library. All users must release
//! through the same pool, after their final read. No JNI reference is retained.
use jni_sys::{jclass, jint, jlong, JNIEnv};
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const CACHE: usize = 64 << 20;
const BINS: usize = 24; // cache 256 B through 8 MiB
#[derive(Default)]
struct Pool {
    idle: [Vec<usize>; BINS],
    live: HashMap<usize, usize>,
    cached: usize,
    checked_out: usize,
    hits: u64,
    count: u64,
    high: usize,
}

fn layout(size: usize) -> Layout {
    Layout::from_size_align(size, 64).unwrap()
}
impl Pool {
    fn get(&mut self, n: i64) -> usize {
        if !(0..=i32::MAX as i64).contains(&n) {
            return 0;
        }
        let size = (n as usize).max(256).next_power_of_two();
        let bin = size.trailing_zeros() as usize;
        let addr = if let Some(addr) = self.idle.get_mut(bin).and_then(Vec::pop) {
            self.cached -= size;
            self.hits += 1;
            addr
        } else {
            // Never expose uninitialised memory. A reused lease has unspecified
            // contents. Clients always supply the exact initialized payload length.
            unsafe { alloc_zeroed(layout(size)) as usize }
        };
        if addr != 0 {
            self.live.insert(addr, size);
            self.checked_out += size;
            self.high = self.high.max(self.checked_out);
            self.count += 1;
        }
        addr
    }

    // The caller must relinquish all views before it allows another lease.
    fn put(&mut self, addr: usize) -> i32 {
        let Some(size) = self.live.remove(&addr) else {
            return -1;
        };
        self.checked_out -= size;
        let bin = size.trailing_zeros() as usize;
        if bin < BINS && self.cached + size <= CACHE {
            self.idle[bin].push(addr);
            self.cached += size;
            1
        } else {
            unsafe { dealloc(addr as *mut u8, layout(size)) };
            0
        }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        for (bin, free) in self.idle.iter_mut().enumerate() {
            for addr in free.drain(..) {
                unsafe { dealloc(addr as *mut u8, layout(1 << bin)) };
            }
        }
    }
}

static POOL: LazyLock<Mutex<Pool>> = LazyLock::new(|| Mutex::new(Pool::default()));

#[no_mangle]
extern "system" fn Java_vescryl_Bridge_lease(_: *mut JNIEnv, _: jclass, bytes: jlong) -> jlong {
    POOL.lock().map_or(0, |mut p| p.get(bytes) as jlong)
}

#[no_mangle]
extern "system" fn Java_vescryl_Bridge_recycle(_: *mut JNIEnv, _: jclass, ptr: jlong) -> jint {
    POOL.lock().map_or(-1, |mut p| p.put(ptr as usize))
}

#[no_mangle]
extern "system" fn Java_vescryl_Bridge_poolStat(_: *mut JNIEnv, _: jclass, key: jint) -> jlong {
    POOL.lock().map_or(-1, |p| match key {
        0 => p.count as i64,
        1 => p.hits as i64,
        2 => p.cached as i64,
        3 => p.checked_out as i64,
        4 => p.high as i64,
        _ => -1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_and_reused() {
        let mut p = Pool::default();
        let a = p.get(300);
        let b = p.get(500);
        assert_ne!(a, 0);
        assert_ne!(a, b);
        assert_eq!(a % 64, 0);
        assert_eq!(p.put(a), 1);
        assert_eq!(p.put(a), -1);
        assert_eq!(p.get(512), a);
        assert_eq!(p.hits, 1);
        assert_eq!(p.put(b), 1);
        assert_eq!(p.put(a), 1);
        assert_eq!(p.checked_out, 0);
        assert_eq!(p.cached, 1024);
        assert_eq!(p.get(-1), 0);
        assert_eq!(p.get(1 << 32), 0);
    }
}
