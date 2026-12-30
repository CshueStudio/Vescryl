// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.chunk.ChunkSectionsToRender;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(ChunkSectionsToRender.class)
abstract class NativeGroupHook {
  @Inject(
      method = {"renderGroup", "renderOit"},
      at = @At("HEAD"),
      cancellable = true)
  private void vescrylRustPass(CallbackInfo ci) {
    if (vescryl.High.active()) ci.cancel();
  }
}
