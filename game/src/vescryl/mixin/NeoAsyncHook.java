// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.util.List;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;

/** Pass all AddSectionGeometryEvent callbacks through to the worker. */
@Mixin(LevelRenderer.class)
abstract class NeoAsyncHook {
    @Redirect(method="compileSections",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/chunk/SectionRenderDispatcher$RenderSection;compileSync(Lnet/minecraft/client/renderer/chunk/RenderSectionRegion;Ljava/util/List;)V"))
    private void vescrylAsync(SectionRenderDispatcher.RenderSection section, RenderSectionRegion region,List<?> extra) {
        ((NeoSectionAccess)section).vescrylCompileAsync(region,extra);
    }
}
