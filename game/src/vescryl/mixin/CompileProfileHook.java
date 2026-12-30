// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Profile;
import net.minecraft.client.renderer.chunk.SectionCompiler;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(SectionCompiler.class)
abstract class CompileProfileHook {
    @Inject(method="compile", at=@At("HEAD"), order=900)
    private void vescrylStart(CallbackInfoReturnable<?> ci) { Profile.start(); }

    @Inject(method="compile", at=@At("RETURN"), order=1100)
    private void vescrylEnd(CallbackInfoReturnable<?> ci) { Profile.stop(); }
}
