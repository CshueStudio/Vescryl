// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.blockentity.BlockEntityRenderDispatcher;
import net.minecraft.client.renderer.blockentity.state.BlockEntityRenderState;
import net.minecraft.client.renderer.state.level.CameraRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import vescryl.ModelBridge;

@Mixin(BlockEntityRenderDispatcher.class)
abstract class BlockModelHook {
  @Inject(method = "submit", at = @At("HEAD"))
  private void vescrylBlockBegin(
      BlockEntityRenderState bs,
      PoseStack pose,
      SubmitNodeCollector collector,
      CameraRenderState cam,
      CallbackInfo ci) {
    if (ModelBridge.world) ModelBridge.block = bs;
  }

  @Inject(method = "submit", at = @At("RETURN"))
  private void vescrylBlockEnd(CallbackInfo ci) {
    ModelBridge.block = null;
  }
}
