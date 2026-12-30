// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Trial;
import net.minecraft.client.renderer.LevelRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(LevelRenderer.class)
abstract class RenderHook {
    @Inject(method="render", at=@At("HEAD"))
    private void vescrylRender(CallbackInfo ci) { Trial.draws++; }
}
