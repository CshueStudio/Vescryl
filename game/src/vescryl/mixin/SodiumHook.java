// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Trial;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets="net.caffeinemc.mods.sodium.client.render.chunk.compile.tasks.ChunkBuilderMeshingTask",remap=false)
abstract class SodiumHook {
    @Inject(method="execute(Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildContext;Lnet/caffeinemc/mods/sodium/client/util/task/CancellationToken;)Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildOutput;", at=@At("RETURN"))
    private void vescrylCompile(CallbackInfoReturnable<?> ci) {
        if (ci.getReturnValue() != null) Trial.complete();
    }
}
