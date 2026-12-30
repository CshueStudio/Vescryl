// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.Flight;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Minecraft.class)
abstract class FlightHook {
    @Inject(method="runTick",at=@At("RETURN"))
    private void vescrylFrame(boolean tick, CallbackInfo ci) { Flight.frame((Minecraft)(Object)this); }
}
