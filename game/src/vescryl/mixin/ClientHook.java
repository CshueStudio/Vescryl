// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Trial;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Minecraft.class)
abstract class ClientHook {
    @Inject(method="runTick", at=@At("RETURN"))
    private void vescrylFrame(boolean tick, CallbackInfo ci) {
        Trial.frame((Minecraft)(Object)this);
    }
}
