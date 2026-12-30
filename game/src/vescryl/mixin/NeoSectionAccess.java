// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.util.List;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

@Mixin(SectionRenderDispatcher.RenderSection.class)
public interface NeoSectionAccess {
    @Invoker("compileAsync") void vescrylCompileAsync(RenderSectionRegion region,List<?> extra);
}
