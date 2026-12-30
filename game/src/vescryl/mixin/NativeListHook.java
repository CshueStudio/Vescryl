// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.util.EnumMap;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import vescryl.High;

/** Leave vanilla frame-graph scheduling intact. Rust owns terrain commands. */
@Mixin(LevelRenderer.class)
abstract class NativeListHook {
  @Unique
  private final ChunkSectionsToRender vescrylEmpty =
      new ChunkSectionsToRender.DrawIndirect(null, new EnumMap<>(ChunkSectionLayer.class), 0, null);

  @Inject(
      method = {"prepareChunkRendersIndirect", "prepareChunkRenders"},
      at = @At("HEAD"),
      cancellable = true)
  private void vescrylList(CallbackInfoReturnable<ChunkSectionsToRender> ci) {
    if (High.active()) ci.setReturnValue(vescrylEmpty);
  }
}
