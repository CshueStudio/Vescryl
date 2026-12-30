// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.renderpearl.api.buffers.GpuBuffer;
import net.minecraft.client.renderer.chunk.SectionRenderDispatcher;
import net.minecraft.client.renderer.chunk.SectionRenderDispatcher.RenderSectionBufferSlice;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;

@Mixin(SectionRenderDispatcher.class)
abstract class SliceHook {
  // A dispatcher-scoped, bounded cache of immutable value records. The game
  // still resolves current allocations and offsets on every draw.
  @Unique
  private final RenderSectionBufferSlice[] vescrylSlices = new RenderSectionBufferSlice[16384];

  @Redirect(
      method = "getRenderSectionSlice",
      at =
          @At(
              value = "NEW",
              target =
                  "net/minecraft/client/renderer/chunk/SectionRenderDispatcher$RenderSectionBufferSlice"))
  private RenderSectionBufferSlice vescrylSlice(
      GpuBuffer vb, long vertex, GpuBuffer ib, long index) {
    int h = (int) (vertex >> 2) ^ System.identityHashCode(vb);
    int slot = (h * 0x9e3779b9) >>> 18;
    var old = vescrylSlices[slot];
    if (old != null
        && old.vertexBuffer() == vb
        && old.indexBuffer() == ib
        && old.vertexBufferOffset() == vertex
        && old.indexBufferOffset() == index) {
      return old;
    }
    return vescrylSlices[slot] = new RenderSectionBufferSlice(vb, vertex, ib, index);
  }
}
