// SPDX-License-Identifier: MPL-2.0
package vescryl;

import net.minecraft.client.renderer.chunk.*;
import java.nio.ByteBuffer;
import java.util.ArrayDeque;
import java.util.concurrent.atomic.LongAdder;

/** One dispatcher, many CPU producers, one render-thread consumer.
 * Vanilla closes MeshData immediately after the redirect. Own the bytes
 * until the render thread has copied them into its normal staging buffer. */
public final class Pipeline {
    public interface Owner { Pipeline vescrylPipe(); }
    public interface Destination extends Owner {
        void vescrylReady(CompiledSectionMesh mesh);
        boolean vescrylCurrent(Object token);
        boolean vescrylStage(ChunkSectionLayer layer, CompiledSectionMesh mesh, ByteBuffer v, ByteBuffer i);
    }
    private static final int LAYERS=ChunkSectionLayer.values().length;
    public static final int COUNT=6, BYTES=1024*1024;
    private static final int RETAIN=64;
    private final ArrayDeque<Slot> ready=new ArrayDeque<>(), free=new ArrayDeque<>();
    private volatile boolean closed;
    private boolean draining;
    private int live;
    public static final LongAdder lockNs=new LongAdder(), stageNs=new LongAdder(), workerNs=new LongAdder(), copies=new LongAdder(),
        copyNs=new LongAdder(), queued=new LongAdder(), dropped=new LongAdder(), queueWait=new LongAdder();
    public static long worstLock, submitNs, uploads, uploadBytes, maxBytes, peakQueue, maxBatch, latest, oversize;
    public static int frames, selected, motion;
    public static final long[] submitTimes=new long[12];
    public static void reset() {
        worstLock=submitNs=uploads=uploadBytes=maxBytes=peakQueue=maxBatch=latest=oversize=0;
        frames=selected=motion=0;
        lockNs.reset(); workerNs.reset(); stageNs.reset(); copies.reset(); copyNs.reset(); queued.reset(); dropped.reset(); queueWait.reset();
    }
    public static String report() {
        return " lock_ns="+lockNs.sum()+" worst_lock_ns="+worstLock+" worker_lock_ns="+workerNs.sum()
            +" stage_lock_ns="+stageNs.sum()+" copy_ns="+copyNs.sum()+" copied="+copies.sum()+" queued="+queued.sum()+" dropped="+dropped.sum()
            +" queue_wait_ns="+queueWait.sum()+" uploaded="+uploads+" upload_bytes="+uploadBytes
            +" peak_bytes="+maxBytes+" peak_batch="+maxBatch+" peak_queue="+peakQueue+" oversized="+oversize
            +" submit_ns="+submitNs+" scheduled="+selected+" schedule_frames="+frames+" motion="+motion;
    }
    public static final class Slot {
        private final ByteBuffer[] data=new ByteBuffer[LAYERS*2];
        private final ChunkSectionLayer[] layers=new ChunkSectionLayer[LAYERS];
        private Destination destination;
        private Object token;
        private CompiledSectionMesh mesh;
        private int size,count;
        private long published;
        private void copy(int k,ByteBuffer src) {
            var buf=data[k];
            if (src==null) {
                if (buf!=null) buf.clear().limit(0);
                return;
            }
            int n=src.remaining();
            size+=n;
            if (RustPool.ON) data[k]=buf=RustPool.acquire(n);
            else if (buf==null || buf.capacity()<n)
                data[k]=buf=ByteBuffer.allocateDirect(Math.max(256,Integer.highestOneBit(n-1)<<1));
            buf.clear().put(0,src,src.position(),n).limit(n);
        }
        public void add(ChunkSectionLayer layer, CompiledSectionMesh m, ByteBuffer v, ByteBuffer i) {
            long start=System.nanoTime();
            mesh=m;
            layers[count]=layer;
            if(High.V8) {
                // Rust owns the vertex data. Keep just enough metadata to notify the
                // visibility graph on the render thread under the dispatcher lock.
                High.bypassed.add((long)v.remaining()+(i==null?0:i.remaining()));
                count++;
                return;
            }
            copy(count*2,v);
            copy(count*2+1,i);
            count++;
            copies.increment(); copyNs.add(System.nanoTime()-start);
        }
        private void stage() {
            if(High.V8){
                for(int k=0;k<count;k++){
                    mesh.setVertexBufferUploaded(layers[k]);
                    mesh.setIndexBufferUploaded(layers[k]);
                }
                destination.vescrylReady(mesh);
                return;
            }
            for (int k=0;k<count;k++) {
                var v=data[k*2];
                var i=data[k*2+1];
                if (!destination.vescrylStage(layers[k],mesh,v,i!=null && i.hasRemaining()?i:null))
                    throw new IllegalStateException("terrain staging exhausted");
            }
        }
    }
    public synchronized boolean busy() { return ready.size()>=4*COUNT; }
    public synchronized Slot take(Destination dst,Object token) {
        Slot s=free.pollFirst();
        if (s==null) s=new Slot();
        s.destination=dst; s.token=token;
        return s;
    }
    public synchronized void publish(Slot s) {
        if (closed || !s.destination.vescrylCurrent(s.token)) { dropped.increment(); recycle(s); return; }
        s.published=System.nanoTime();
        ready.addLast(s);
        queued.increment();
    }
    private synchronized void recycle(Slot s) {
        if (RustPool.ON) for (int k=0;k<s.count*2;k++) {
            if (s.data[k]!=null) {
                RustPool.recycle(s.data[k]);
                s.data[k]=null;
            }
        }
        s.mesh=null; s.destination=null; s.token=null; s.count=s.size=0;
        if (!closed && free.size()<RETAIN) free.addLast(s);
    }
    public synchronized void close() {
        closed=true;
        free.clear();
        while (!ready.isEmpty()) recycle(ready.removeFirst());
    }
    // Called with the normal dispatcher copy lock held. Never hold the
    // producer queue monitor across a GPU driver call.
    public void drain() {
        if (draining) return;
        draining=true;
        int total=0,batch=0;
        int limit=RustPool.ON?Budget.uploads:COUNT, cap=RustPool.ON?Budget.bytes:BYTES;
        try {
            while (batch<limit) {
                Slot slot;
                synchronized (this) {
                    peakQueue=Math.max(peakQueue,ready.size());
                    slot=ready.peekFirst();
                    if (slot==null || (batch>0 && total+slot.size>cap)) break;
                    ready.removeFirst();
                }
                try {
                    if (!slot.destination.vescrylCurrent(slot.token)) { dropped.increment(); continue; }
                    if (slot.size>cap) oversize++;
                    queueWait.add(System.nanoTime()-slot.published);
                    slot.stage();
                    total+=slot.size;
                    batch++;
                } finally { recycle(slot); }
            }
            if(!High.V8) uploads+=batch; uploadBytes+=total;
            maxBatch=Math.max(batch,maxBatch); maxBytes=Math.max(total,maxBytes);
            live=batch;
        } finally { draining=false; }
    }
    public void flushed(long start) {
        if (live>0 && !draining) {
            latest=System.nanoTime();
            submitNs+=latest-start;
            live=0;
        }
    }
}
