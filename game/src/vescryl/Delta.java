// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.*;
import net.minecraft.client.renderer.chunk.SectionCopy;
import net.minecraft.core.*;
import net.minecraft.world.level.block.state.BlockState;

/** Lifecycle follows the owning LevelChunkSection. SectionCopy is captured on
 * the game thread and handed to a worker with the matching revision. */
public final class Delta {
    public interface Owner { Delta vescrylDelta(); }
    public interface Snapshot { Delta vescrylSource(); long vescrylRevision(); }
    public interface Region { SectionCopy vescrylSection(int x, int y, int z); }

    // Byte occupancy, packed hidden bits, then 256 native-order u16 indices.
    private ByteBuffer data;
    private long revision;
    private int pending;

    public synchronized long revision() { return revision; }

    public synchronized void reset() {
        revision++;
        data=null;
        pending=0;
    }

    public synchronized void edit(int x,int y,int z,BlockState state) {
        int i=x | (y<<4) | (z<<8);
        revision++;
        if (data==null) return;
        byte value=(byte)(state.isSolidRender()?1:0);
        if (data.get(i)==value) return;
        data.put(i,value);
        if (pending==256) pending=-1;
        if (pending>=0) data.putShort(4608+2*pending++,(short)i);
        Metrics.writes.increment();
    }

    static ByteBuffer buffer() {
        return ByteBuffer.allocateDirect(5120).order(ByteOrder.nativeOrder());
    }

    static void seed(ByteBuffer data, SectionPos pos, SectionCopy copy, BlockPos.MutableBlockPos cursor) {
        int x=pos.minBlockX(), y=pos.minBlockY(), z=pos.minBlockZ();
        for (int i=0;i<4096;i++) {
            var state=copy.getBlockState(cursor.set(x+(i&15),y+((i>>4)&15),z+(i>>8)));
            data.put(i,(byte)(state.isSolidRender()?1:0));
        }
        Metrics.seeds.increment();
    }

    static void update(ByteBuffer data,int n) {
        if (n==0) { Metrics.hits.increment(); return; }
        long t=System.nanoTime();
        if (Bridge.update(data,n)!=1) throw new IllegalStateException("mask bounds");
        Trial.nativeNs.add(System.nanoTime()-t);
        Trial.calls.increment();
        if (n>0) Metrics.partial.add(n);
    }

    synchronized boolean read(long stamp, SectionPos pos, SectionCopy copy, BlockPos.MutableBlockPos cursor, byte[] out) {
        if (stamp!=revision) return false;
        if (data==null) {
            data=buffer();
            seed(data,pos,copy,cursor);
            pending=-1;
        }
        update(data,pending);
        pending=0;
        // A worker must not see further changes after releasing the monitor.
        data.get(4096,out,0,512);
        return true;
    }
}
