// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.ScreenEffectRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Suppress only the vanilla underwater tint, preserving fire and block overlays. */
@Mixin(ScreenEffectRenderer.class)
abstract class PackWaterHook {
  @Inject(method = "submitWater", at = @At("HEAD"), cancellable = true)
  private static void vescrylPackWater(CallbackInfo ci) {
    if (vescryl.High.active()) ci.cancel();
  }
}
