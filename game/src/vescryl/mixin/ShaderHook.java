// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.RustShader;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class ShaderHook {
    @Inject(method="renderLevel",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/GameRenderer;render3dHud(Lnet/minecraft/client/renderer/state/level/CameraRenderState;Lnet/minecraft/client/renderer/state/level/PlayerRenderState;Lnet/minecraft/client/renderer/state/OptionsRenderState;Z)V"))
    private void vescrylPostProcess(CallbackInfo ci) { RustShader.run((GameRenderer)(Object)this); }

    @Inject(method="close",at=@At("HEAD"))
    private void vescrylDispose(CallbackInfo ci) { RustShader.close(); }
}
