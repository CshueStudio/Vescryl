// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.MouseHandler;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MouseHandler.class)
abstract class MouseHook {
    @Inject(method="grabMouse", at=@At("HEAD"), cancellable=true)
    private void vescrylNoGrab(CallbackInfo ci) { ci.cancel(); }
}
