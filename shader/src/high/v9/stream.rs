// SPDX-License-Identifier: MPL-2.0
// The mapped upload buffer is CPU-visible. Rendering reads only from local
// GPU storage. Copy commands and draws on the same GL queue stay ordered.
use super::*;
const BYTES: usize = 16 * 1024 * 1024;
const SLOTS: usize = 4;
pub const PAGE: usize = 3072; // 16 quads, baseVertex always integral
pub const CAPACITY: usize = 768 * 1024 * 1024;
pub struct Stream {
    id: gl::Buffer,
    ptr: *mut u8,
    page: usize,
    used: usize,
    fences: [Option<gl::Fence>; SLOTS],
    pub waits: u64,
    pub transfers: u64,
    pub total: u64,
}
impl Stream {
    pub unsafe fn new(g: &Context) -> Res<Self> {
        let id = g.create_buffer()?;
        g.bind_buffer(gl::COPY_READ_BUFFER, Some(id));
        let flags = gl::MAP_WRITE_BIT | gl::MAP_PERSISTENT_BIT | gl::MAP_COHERENT_BIT;
        let bytes = (BYTES * SLOTS) as i32;
        g.buffer_storage(gl::COPY_READ_BUFFER, bytes, None, flags);
        let ptr = g.map_buffer_range(gl::COPY_READ_BUFFER, 0, bytes, flags);
        if ptr.is_null() {
            return Err("persistent upload map failed".into());
        }
        Ok(Self {
            id,
            ptr,
            page: 0,
            used: 0,
            fences: [None; SLOTS],
            waits: 0,
            transfers: 0,
            total: 0,
        })
    }
    pub unsafe fn copy(
        &mut self,
        g: &Context,
        dest: gl::Buffer,
        offset: usize,
        src: &[u8],
    ) -> Res<()> {
        self.gather(g, dest, offset, &[src])
    }
    pub unsafe fn gather(
        &mut self,
        g: &Context,
        dest: gl::Buffer,
        offset: usize,
        segments: &[&[u8]],
    ) -> Res<()> {
        let bytes: usize = segments.iter().map(|s| s.len()).sum();
        if bytes == 0 {
            return Ok(());
        }
        if bytes > BYTES {
            return Err("upload exceeds ring page".into());
        }
        if self.used + bytes > BYTES {
            self.fences[self.page] = Some(g.fence_sync(gl::SYNC_GPU_COMMANDS_COMPLETE, 0)?);
            self.page = (self.page + 1) % SLOTS;
            self.used = 0;
            if let Some(f) = self.fences[self.page].take() {
                let mut status = g.client_wait_sync(f, 0, 0);
                if status == gl::TIMEOUT_EXPIRED {
                    self.waits += 1;
                    status = g.client_wait_sync(f, gl::SYNC_FLUSH_COMMANDS_BIT, 1_000_000_000);
                }
                g.delete_sync(f);
                if !matches!(status, gl::ALREADY_SIGNALED | gl::CONDITION_SATISFIED) {
                    return Err("upload fence failed".into());
                }
            }
        }
        let addr = self.page * BYTES + self.used;
        let mut at = addr;
        for src in segments {
            std::ptr::copy_nonoverlapping(src.as_ptr(), self.ptr.add(at), src.len());
            at += src.len();
        }
        g.bind_buffer(gl::COPY_READ_BUFFER, Some(self.id));
        g.bind_buffer(gl::COPY_WRITE_BUFFER, Some(dest));
        g.copy_buffer_sub_data(
            gl::COPY_READ_BUFFER,
            gl::COPY_WRITE_BUFFER,
            addr as i32,
            offset as i32,
            bytes as i32,
        );
        self.used += bytes.next_multiple_of(64);
        self.transfers += 1;
        self.total += bytes as u64;
        Ok(())
    }
    pub unsafe fn delete(self, g: &Context) {
        for f in self.fences.into_iter().flatten() {
            g.delete_sync(f);
        }
        g.bind_buffer(gl::COPY_READ_BUFFER, Some(self.id));
        g.unmap_buffer(gl::COPY_READ_BUFFER);
        g.delete_buffer(self.id);
    }
}

pub struct Space {
    holes: std::collections::BTreeMap<usize, usize>,
}
impl Space {
    pub fn new() -> Self {
        Self {
            holes: [(0, CAPACITY)].into(),
        }
    }
    pub fn take(&mut self, len: usize) -> Res<usize> {
        debug_assert!(len > 0 && len.is_multiple_of(PAGE));
        let (&offset, &n) = self
            .holes
            .iter()
            .find(|(_, n)| **n >= len)
            .ok_or("terrain heap exhausted")?;
        self.holes.remove(&offset);
        if n > len {
            self.holes.insert(offset + len, n - len);
        }
        Ok(offset)
    }
    pub fn free(&mut self, mut off: usize, mut len: usize) {
        if let Some(n) = self.holes.remove(&(off + len)) {
            len += n;
        }
        if let Some((&a, &b)) = self.holes.range(..off).next_back() {
            assert!(a + b <= off);
            if a + b == off {
                off = a;
                len += b;
                self.holes.remove(&a);
            }
        }
        assert!(self.holes.insert(off, len).is_none());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coalesces_both_neighbors() {
        let mut heap = Space::new();
        let a = heap.take(PAGE).unwrap();
        let b = heap.take(3 * PAGE).unwrap();
        let c = heap.take(PAGE).unwrap();
        heap.free(a, PAGE);
        heap.free(c, PAGE);
        heap.free(b, 3 * PAGE);
        assert_eq!(heap.take(CAPACITY).unwrap(), 0);
        assert!(heap.take(PAGE).is_err());
    }
}
