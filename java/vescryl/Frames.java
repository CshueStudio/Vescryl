// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.IntBuffer;
import java.util.SplittableRandom;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.RecursiveAction;
import org.openjdk.jmh.annotations.*;

/** One operation handles a batch of independent 16³ cells.
 * Each cell has one 32-bit input and one 32-bit output. */
@State(Scope.Thread)
public class Frames {
    static final int N = 4096;
    static final int WORKERS = 4;
    @Param({"1", "16", "64"}) public int sections;
    int[] src, dst;
    ByteBuffer in, out;
    IntBuffer view;
    int length, offset;
    private ForkJoinPool pool;

    @Setup(Level.Trial)
    public void setup() {
        // Rotate through 32 MiB of source data, larger than this CPU's LLC.
        int capacity = 8 * 1024 * 1024;
        if (sections < 1 || sections > capacity / N) throw new IllegalArgumentException();
        length = sections * N;
        offset = -length;
        src = new int[capacity];
        dst = new int[capacity];
        in = ByteBuffer.allocateDirect(capacity * 4).order(ByteOrder.nativeOrder());
        out = ByteBuffer.allocateDirect(capacity * 4).order(ByteOrder.nativeOrder());
        view = in.asIntBuffer();
        SplittableRandom rng = new SplittableRandom(777);
        for (int i = 0; i < capacity; i++) {
            // Dense layers, holes, and sparse layers. No game files required.
            int height = 4 + ((i >>> 12) & 7);
            int y = (i >>> 4) & 15;
            src[i] = (y < height) ^ (rng.nextInt(16) == 0) ? rng.nextInt(1, 4096) : 0;
        }
        view.put(0, src);
        pool = new ForkJoinPool(WORKERS);
    }

    @TearDown(Level.Trial)
    public void stop() { pool.close(); }

    int next() {
        offset += length;
        if (offset > src.length - length) offset = 0;
        return offset;
    }

    static int faces(int v, int a, int b, int c, int d, int e, int f) {
        if (v == 0) return 0;
        return (a == 0 ? 1 : 0) | (b == 0 ? 2 : 0) | (c == 0 ? 4 : 0)
             | (d == 0 ? 8 : 0) | (e == 0 ? 16 : 0) | (f == 0 ? 32 : 0);
    }

    void compute(int start, int count, boolean crossPerCell) {
        int[] data = src, result = dst;
        for (int s = start; s < start + count; s += N) {
            for (int i = 0; i < N; i++) {
                int x = i & 15, y = (i >> 4) & 15, p = s + i;
                int a = x == 0 ? 0 : data[p - 1];
                int b = x == 15 ? 0 : data[p + 1];
                int c = y == 0 ? 0 : data[p - 16];
                int d = y == 15 ? 0 : data[p + 16];
                int e = i < 256 ? 0 : data[p - 256];
                int f = i >= N - 256 ? 0 : data[p + 256];
                result[p] = crossPerCell ? Bridge.cell(data[p], a,b,c,d,e,f)
                                        : faces(data[p], a,b,c,d,e,f);
            }
        }
    }

    private static void check(int result, int expected) {
        if (result != expected) throw new IllegalStateException("JNI failed");
    }

    // Destination buffers outlive the sample and are inspected by Verify.
    @Benchmark public int javaHeap() {
        int pos = next();
        compute(pos, length, false);
        return dst[pos];
    }

    @Benchmark public int jniPerCell() {
        int pos = next();
        compute(pos, length, true);
        return dst[pos];
    }

    private final class Job extends RecursiveAction {
        final int start, count;
        Job(int start, int count) { this.start = start; this.count = count; }
        protected void compute() {
            if (count <= Math.max(N, length / WORKERS)) {
                Frames.this.compute(start, count, false);
                return;
            }
            int half = count / N / 2 * N;
            invokeAll(new Job(start,half), new Job(start+half,count-half));
        }
    }

    @Benchmark public int javaParallel() {
        int pos = next();
        pool.invoke(new Job(pos, length));
        return dst[pos];
    }

    private int direct(int mode, boolean pack) {
        int pos = next();
        if (pack) view.put(pos, src, pos, length);
        check(Bridge.direct(in, out, pos, length, mode), length);
        return out.getInt(pos * 4);
    }

    @Benchmark public int rustDirect() { return direct(1, false); }
    @Benchmark public int rustParallel() { return direct(2, false); }
    @Benchmark public int rustStaged() { return direct(1, true); }
    @Benchmark public int rustStagedParallel() { return direct(2, true); }

    @Benchmark public int rustPerSection() {
        int pos = next();
        for (int i=pos; i<pos+length; i+=N) {
            check(Bridge.direct(in, out, i, N, 1), N);
        }
        return out.getInt(pos * 4);
    }

    @Benchmark public int javaCopy() {
        int pos = next();
        System.arraycopy(src, pos, dst, pos, length);
        return dst[pos];
    }

    @Benchmark public int packOnly() {
        int pos = next();
        view.put(pos, src, pos, length);
        check(Bridge.direct(in, out, pos, length, 0), length);
        return in.getInt(pos * 4);
    }

    private int arrays(int mode) {
        int pos = next();
        check(Bridge.arrays(src, dst, in, out, pos, length, mode), length);
        return dst[pos];
    }

    @Benchmark public int copyRoundTrip() { return arrays(0); }
    @Benchmark public int rustArrays() { return arrays(1); }
    @Benchmark public int rustArraysParallel() { return arrays(2); }
}
