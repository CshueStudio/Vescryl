// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.systems.RenderSystem;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** EMI's worker asks for tooltip text. Create Fly's animated key prompt needs
 * the render thread to bake glyphs under Amecs. Keep the visible tooltip intact. */
@Mixin(targets="com.zurrtum.create.client.ponder.foundation.PonderTooltipHandler",remap=false)
abstract class PonderTooltipHook {
    @Inject(method="addToTooltip",at=@At("HEAD"),cancellable=true)
    private static void vescrylPrompt(CallbackInfo ci) {
        if(!RenderSystem.isOnRenderThread())ci.cancel();
    }
}
