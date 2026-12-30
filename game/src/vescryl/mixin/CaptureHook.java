// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.platform.NativeImage;
import java.util.function.Consumer;
import vescryl.Readbacks;
import net.minecraft.client.Screenshot;
import org.spongepowered.asm.mixin.Mixin;

@Mixin(Screenshot.class)
abstract class CaptureHook {
    @WrapMethod(method="takeScreenshot(Lcom/mojang/blaze3d/pipeline/RenderTarget;ILjava/util/function/Consumer;)V")
    private static void vescrylCapture(RenderTarget target,int scale,Consumer<NativeImage> sink,Operation<Void> op) {
        if(!Readbacks.defer(target,scale,sink)) op.call(target,scale,Readbacks.start(sink));
    }
}
