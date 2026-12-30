// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.util.ArrayDeque;
import java.util.function.Consumer;
import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.Screenshot;

/** HDR Mod 3.2.7 stores just one conversion texture for all captures.
 * Start the next request only on a later render frame after its cleanup callback. */
public final class Readbacks {
    private static final ArrayDeque<Runnable> pending=new ArrayDeque<>();
    private static volatile boolean busy;
    public static boolean defer(RenderTarget target,int scale,Consumer<NativeImage> sink) {
        if(!busy) return false;
        pending.addLast(()->Screenshot.takeScreenshot(target,scale,sink));
        System.out.println("LAB queued_capture="+pending.size());
        return true;
    }
    public static Consumer<NativeImage> start(Consumer<NativeImage> sink) {
        busy=true;
        return image->{try {sink.accept(image);} finally {busy=false;}};
    }
    static void drain() {
        if(!busy && !pending.isEmpty()) pending.removeFirst().run();
    }
}
