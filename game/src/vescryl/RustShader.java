// SPDX-License-Identifier: MPL-2.0
package vescryl;

import com.mojang.renderpearl.backend.opengl.GlTexture;
import java.lang.management.ManagementFactory;
import net.minecraft.client.renderer.GameRenderer;

/** Executes the entire post chain in a single call. Shader validation only. */
public final class RustShader {
    private static final com.sun.management.ThreadMXBean VM =
        ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
    static { System.loadLibrary("vescryl_shader"); }
    private static native int frame(int color, int depth, int width, int height, int probe);
    private static native void release();
    private static int frames;
    private static long heap;
    static int changed = -1;
    static boolean probe;
    static void reset() { frames=0; heap=0; }
    static String report(int expected) {
        if (frames!=expected) throw new IllegalStateException("shader frame count mismatch");
        return " shader_frames="+frames+" shader_heap_bytes="+heap;
    }
    public static void run(GameRenderer renderer) {
        long before=VM.getCurrentThreadAllocatedBytes();
        var target=renderer.mainRenderTarget();
        int changedPixels=frame(((GlTexture)target.getColorTexture()).glId(),
                                ((GlTexture)target.getDepthTexture()).glId(),
                                target.width,target.height,probe?1:0);
        long after=VM.getCurrentThreadAllocatedBytes();
        if (before<0 || after<before) throw new IllegalStateException("Java allocation counter unavailable");
        if (changedPixels<0) throw new IllegalStateException("Rust post-processing error");
        if (probe) { changed=changedPixels; probe=false; }
        heap+=after-before;
        frames++;
    }
    public static void close() { release(); }
}
