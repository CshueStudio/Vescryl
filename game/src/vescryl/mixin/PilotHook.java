// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.Flight;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LocalPlayer.class)
abstract class PilotHook {
    @Inject(method="tick",at=@At("RETURN"))
    private void vescrylPilot(CallbackInfo ci) { Flight.step((LocalPlayer)(Object)this); }
}
