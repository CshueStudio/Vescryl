// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.feature.ModelFeatureRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import vescryl.ModelBridge;

@Mixin(ModelFeatureRenderer.class)
abstract class ModelHook {
  @Inject(method = "prepareModel", at = @At("HEAD"))
  private void vescrylStart(ModelFeatureRenderer.Submit<?> s, CallbackInfo ci) {
    ModelBridge.start(s);
  }

  @Inject(method = "prepareModel", at = @At("RETURN"))
  private void vescrylFinish(CallbackInfo ci) {
    ModelBridge.finish();
  }
}
