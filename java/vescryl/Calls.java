// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import org.openjdk.jmh.annotations.*;

@State(Scope.Thread)
public class Calls {
    int value;
    ByteBuffer src = ByteBuffer.allocateDirect(16384);
    ByteBuffer dst = ByteBuffer.allocateDirect(16384);

    @Benchmark public int javaIncrement() { return ++value; }
    @Benchmark public int jniIncrement() { return value = Bridge.ping(value); }
    @Benchmark public int jniBuffers() { return Bridge.direct(src, dst, 0, 4096, 0); }
}
