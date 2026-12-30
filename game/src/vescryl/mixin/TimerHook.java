// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.Budget;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class TimerHook {
    @Inject(method="render()V",at=@At("HEAD"))
    private void vescrylStart(CallbackInfo ci) { Budget.open(); }
    @Inject(method="render()V",at=@At("RETURN"))
    private void vescrylEnd(CallbackInfo ci) { Budget.close(); }
}
