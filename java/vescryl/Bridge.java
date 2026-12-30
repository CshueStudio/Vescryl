// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;

final class Bridge {
    private Bridge() {}
    static { System.loadLibrary("vescryl_core"); }
    static native int update(ByteBuffer cache, int changes);
    static native int emit(ByteBuffer arena, int quads);
    static native long lease(long bytes);
    static native int recycle(long address);
    static native long poolStat(int key);
    static native int ping(int value);
    static native int cell(int v, int a, int b, int c, int d, int e, int f);

    // Positions and lengths use 32-bit words. Inputs must be native-order,
    // direct, separately owned buffers, writable whenever used as scratch.
    static native int direct(ByteBuffer src, ByteBuffer dst, int offset, int len, int mode);
    static native int arrays(int[] input, int[] output, ByteBuffer src, ByteBuffer dst,
                             int offset, int len, int mode);
}
