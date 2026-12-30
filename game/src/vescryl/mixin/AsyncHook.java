// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;

@Mixin(LevelRenderer.class)
abstract class AsyncHook {
    @Redirect(method="compileSections",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/chunk/SectionRenderDispatcher$RenderSection;compileSync(Lnet/minecraft/client/renderer/chunk/RenderSectionRegion;)V"))
    private void vescrylAsync(SectionRenderDispatcher.RenderSection section, RenderSectionRegion region) {
        section.compileAsync(region);
    }
}
