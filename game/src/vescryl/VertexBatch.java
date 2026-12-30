// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.*;
import com.mojang.blaze3d.vertex.BufferBuilder;
import net.minecraft.client.renderer.chunk.ChunkSectionLayer;

/** One direct arena per compiler thread per opaque/cutout layer. */
public final class VertexBatch {
    public interface Writer {
        boolean vescrylBlockFormat();
        void vescrylAppend(ByteBuffer buffer,int offset,int size);
        void vescrylUse(VertexBatch batch);
        VertexBatch vescrylBatch();
    }

    private static final int QUADS=512;
    private static final ThreadLocal<VertexBatch[]> LOCAL=ThreadLocal.withInitial(
        ()->new VertexBatch[]{new VertexBatch(),new VertexBatch()});
    private final ByteBuffer arena=ByteBuffer.allocateDirect(4*32*QUADS).order(ByteOrder.nativeOrder());
    private final IntBuffer words=arena.asIntBuffer();
    private int count;

    public static void begin(BufferBuilder dst,ChunkSectionLayer layer) {
        Writer writer=(Writer)dst;
        if (!writer.vescrylBlockFormat() || ByteOrder.nativeOrder()!=ByteOrder.LITTLE_ENDIAN
              || (layer!=ChunkSectionLayer.SOLID && layer!=ChunkSectionLayer.CUTOUT)) return;
        VertexBatch batch=LOCAL.get()[layer==ChunkSectionLayer.SOLID?0:1];
        batch.count=0;
        writer.vescrylUse(batch);
    }
    public void add(Writer dst,int[] data,int firstVertex) {
        words.put(count*32,data,firstVertex,32);
        if (++count==QUADS) flush(dst);
    }
    private void flush(Writer dst) {
        if (count==0) return;
        long t=System.nanoTime();
        int bytes=Bridge.emit(arena,count);
        if (bytes!=count*112) throw new IllegalStateException("invalid vertex arena");
        dst.vescrylAppend(arena,0,bytes);
        Metrics.emitNs.add(System.nanoTime()-t);
        Metrics.quads.add(count);
        Metrics.batches.increment();
        count=0;
    }
    public static void flushBefore(BufferBuilder dst,boolean release) {
        Writer writer=(Writer)dst;
        VertexBatch batch=writer.vescrylBatch();
        if (batch!=null) batch.flush(writer);
        if (release) writer.vescrylUse(null);
    }
}
