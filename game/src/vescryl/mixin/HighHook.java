// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.High;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class HighHook {
    @Inject(method="renderLevel",at=@At("HEAD"))
    private void vescrylOpen(CallbackInfo ci){if(High.V8)vescryl.ModelBridge.world=true;}
    @Inject(method="renderLevel",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/GameRenderer;render3dHud(Lnet/minecraft/client/renderer/state/level/CameraRenderState;Lnet/minecraft/client/renderer/state/level/PlayerRenderState;Lnet/minecraft/client/renderer/state/OptionsRenderState;Z)V"))
    private void vescrylHigh(CallbackInfo ci) { if(High.V8)vescryl.ModelBridge.end(); High.draw((GameRenderer)(Object)this); }
    @Inject(method="close",at=@At("HEAD"))
    private void vescrylClose(CallbackInfo ci) { if(High.V8)vescryl.ModelBridge.close();High.release(); }
}
