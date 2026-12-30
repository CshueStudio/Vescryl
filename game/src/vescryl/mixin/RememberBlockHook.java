// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.feature.ModelFeatureRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import vescryl.ModelBridge;

@Mixin(ModelFeatureRenderer.Submit.class)
abstract class RememberBlockHook {
  @Inject(method = "<init>", at = @At("RETURN"))
  private void vescrylRemember(CallbackInfo ci) {
    if (ModelBridge.block != null) ModelBridge.remember(this);
  }
}
