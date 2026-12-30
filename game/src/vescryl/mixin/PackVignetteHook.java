// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.gui.Hud;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Added only for a shader profile which handles its own vignette. */
@Mixin(Hud.class)
abstract class PackVignetteHook {
    @Unique private boolean vescrylVignetteLogged;
    @Inject(method="extractVignette",at=@At("HEAD"),cancellable=true)
    private void vescrylPackVignette(CallbackInfo ci) {
        if(!vescrylVignetteLogged){
            vescrylVignetteLogged=true;
            System.out.println("LAB pack_vignette=shader_only");
        }
        ci.cancel();
    }
}
