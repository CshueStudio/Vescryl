// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.renderer.feature.RenderTypeFeatureRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import vescryl.ModelBridge;

@Mixin(RenderTypeFeatureRenderer.class)
abstract class ModelVertexHook {
  @Inject(method = "getVertexBuilder", at = @At("HEAD"), cancellable = true)
  private void vescrylModel(CallbackInfoReturnable<VertexConsumer> ci) {
    if (ModelBridge.builder != null) ci.setReturnValue(ModelBridge.builder);
  }
}
