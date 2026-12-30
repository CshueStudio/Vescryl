// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.VertexSorting;
import vescryl.Trial;
import net.minecraft.client.renderer.SectionBufferBuilderPack;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.core.SectionPos;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(SectionCompiler.class)
abstract class CompileHook {
    @Inject(method="compile", at=@At("RETURN"))
    private void vescrylCompile(SectionPos pos, RenderSectionRegion region, VertexSorting sorting,
                            SectionBufferBuilderPack pack, CallbackInfoReturnable<SectionCompiler.Results> ci) {
        if (vescryl.High.ON) vescryl.High.submit(pos,ci.getReturnValue());
        Trial.complete();
        if (Trial.CHECK) Trial.checkMesh(pos,ci.getReturnValue());
    }
}
