// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.chunk.ChunkSectionLayer;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;

@Mixin(LevelRenderer.class)
abstract class LayerHook {
  @Unique private ChunkSectionLayer[] vescrylLayersCache;

  @Redirect(
      method = "extractSectionDrawGroups",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lnet/minecraft/client/renderer/chunk/ChunkSectionLayer;values()[Lnet/minecraft/client/renderer/chunk/ChunkSectionLayer;"))
  private ChunkSectionLayer[] vescrylLayers() {
    if (vescrylLayersCache == null) vescrylLayersCache = ChunkSectionLayer.values();
    return vescrylLayersCache;
  }
}
