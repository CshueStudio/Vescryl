// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import it.unimi.dsi.fastutil.longs.Long2ObjectOpenHashMap;
import org.lwjgl.system.MemoryUtil;

/** Only the lease owner may use its direct view. Do not expose the buffers to
 * gameplay code. The library retains up to 64 MiB of idle CPU staging space. */
public final class RustPool {
    public static final boolean ON=Boolean.getBoolean("vescryl.adaptive");
    private static final Long2ObjectOpenHashMap<ByteBuffer> VIEWS=new Long2ObjectOpenHashMap<>();
    private static long start,hits;
    public static long reserve(long n) {
        long ptr=Bridge.lease(n);
        if (ptr==0) throw new OutOfMemoryError("mesh lease "+n);
        return ptr;
    }
    public static int release(long ptr) {
        int state=Bridge.recycle(ptr);
        if (state<0) throw new IllegalStateException("invalid mesh lease");
        return state;
    }
    public static synchronized ByteBuffer acquire(int n) {
        long ptr=reserve(n);
        ByteBuffer view=VIEWS.get(ptr);
        if (view==null) {
            int size=Math.max(256,Integer.highestOneBit(Math.max(2,n)-1)<<1);
            view=MemoryUtil.memByteBuffer(ptr,size);
            VIEWS.put(ptr,view);
        }
        return view.clear();
    }
    public static synchronized void recycle(ByteBuffer view) {
        long ptr=MemoryUtil.memAddress(view,0);
        if (release(ptr)==0) VIEWS.remove(ptr);
    }
    public static void begin() {
        if (ON) { start=Bridge.poolStat(0); hits=Bridge.poolStat(1); }
    }
    public static String stats() {
        return " leases="+(ON?Bridge.poolStat(0)-start:0)+" recycled="+(ON?Bridge.poolStat(1)-hits:0)
            +" idle_bytes="+(ON?Bridge.poolStat(2):0)+" in_use_bytes="+(ON?Bridge.poolStat(3):0)
            +" pool_high="+(ON?Bridge.poolStat(4):0);
    }
}
