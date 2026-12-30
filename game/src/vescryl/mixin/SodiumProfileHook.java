// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Profile;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets="net.caffeinemc.mods.sodium.client.render.chunk.compile.tasks.ChunkBuilderMeshingTask",remap=false)
abstract class SodiumProfileHook {
    @Inject(method="execute(Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildContext;Lnet/caffeinemc/mods/sodium/client/util/task/CancellationToken;)Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildOutput;", at=@At("HEAD"), order=900)
    private void vescrylStart(CallbackInfoReturnable<?> ci) { Profile.start(); }

    @Inject(method="execute(Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildContext;Lnet/caffeinemc/mods/sodium/client/util/task/CancellationToken;)Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/ChunkBuildOutput;", at=@At("RETURN"), order=1100)
    private void vescrylEnd(CallbackInfoReturnable<?> ci) { Profile.stop(); }
}
