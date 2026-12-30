// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import vescryl.High;

@Mixin(GameRenderer.class)
abstract class HighHook {
  @Inject(method = "renderLevel", at = @At("HEAD"))
  private void vescrylOpen(CallbackInfo ci) {
    High.begin((GameRenderer) (Object) this);
  }

  @Inject(
      method = "renderLevel",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lnet/minecraft/client/renderer/GameRenderer;render3dHud(Lnet/minecraft/client/renderer/state/level/CameraRenderState;Lnet/minecraft/client/renderer/state/level/PlayerRenderState;Lnet/minecraft/client/renderer/state/OptionsRenderState;Z)V"))
  private void vescrylHigh(CallbackInfo ci) {
    High.draw((GameRenderer) (Object) this);
  }

  @Inject(method = "setLevel", at = @At("HEAD"))
  private void vescrylLeave(CallbackInfo ci) {
    High.leave();
  }

  @Inject(method = "close", at = @At("HEAD"))
  private void vescrylClose(CallbackInfo ci) {
    High.close();
  }
}
