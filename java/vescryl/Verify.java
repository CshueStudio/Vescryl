// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import java.nio.IntBuffer;
import java.util.Arrays;
import java.util.function.IntSupplier;

public class Verify {
    static void require(boolean ok) { if (!ok) throw new AssertionError(); }
    static void compare(Frames f, String name, IntSupplier run, int[] expected, boolean direct) {
        int pos = f.length;
        f.offset = 0;
        IntBuffer result = f.out.asIntBuffer();
        for (int i = pos - 1; i <= pos + f.length; i++) {
            f.dst[i] = -999;
            result.put(i, -999);
        }
        require(run.getAsInt() == expected[0]);
        require(f.dst[pos-1] == -999 && f.dst[pos+f.length] == -999);
        require(result.get(pos-1) == -999 && result.get(pos+f.length) == -999);
        for (int i = 0; i < f.length; i++) {
            int got = direct ? result.get(pos+i) : f.dst[pos+i];
            if (got != expected[i]) throw new AssertionError(name + " index " + i);
        }
    }

    public static void main(String[] args) {
        require(Bridge.ping(41) == 42);
        for (int size : new int[]{1,16,64}) {
            Frames f = new Frames();
            f.sections = size;
            f.setup();
            try {
                int n = f.length;
                f.offset = 0;
                f.javaHeap();
                int[] expected = Arrays.copyOfRange(f.dst,n,2*n);
                compare(f,"per-cell",f::jniPerCell,expected,false);
                compare(f,"java4",f::javaParallel,expected,false);
                compare(f,"direct",f::rustDirect,expected,true);
                compare(f,"direct4",f::rustParallel,expected,true);
                compare(f,"per-section",f::rustPerSection,expected,true);
                // Poison the staging input, so missing input transfers fail.
                for (int i=n; i<2*n; i++) f.view.put(i, -1);
                compare(f,"staged",f::rustStaged,expected,true);
                compare(f,"staged4",f::rustStagedParallel,expected,true);
                for (int i=n; i<2*n; i++) f.view.put(i, -1);
                compare(f,"heapCopy",f::javaCopy,Arrays.copyOfRange(f.src,n,2*n),false);
                f.offset = 0;
                require(f.packOnly() == f.src[n]);
                for (int i=n; i<2*n; i++) require(f.view.get(i) == f.src[i]);
                for (int i=n; i<2*n; i++) f.view.put(i, -1);
                compare(f,"copy",f::copyRoundTrip,Arrays.copyOfRange(f.src,n,2*n),false);
                compare(f,"arrays",f::rustArrays,expected,false);
                compare(f,"arrays4",f::rustArraysParallel,expected,false);
                require(Bridge.direct(f.in,f.in,0,n,1) == -1);
                require(Bridge.direct(f.in,f.out,0,n-1,1) == -1);
                require(Bridge.direct(f.in,f.out,-1,n,1) == -1);
                require(Bridge.direct(f.in,f.out,f.src.length,n,1) == -1);
                require(Bridge.direct(ByteBuffer.allocate(n*4),f.out,0,n,1) == -1);
                require(Bridge.arrays(new int[3],f.dst,f.in,f.out,0,n,1) == -1);
                System.out.println("OK  " + size + " sections, " + n + " cells, hash " + Arrays.hashCode(expected));
            } finally {
                f.stop();
            }
        }
    }
}
