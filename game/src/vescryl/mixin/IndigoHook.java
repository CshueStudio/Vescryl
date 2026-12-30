// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.fabricmc.fabric.impl.client.indigo.renderer.mesh.QuadViewImpl;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import vescryl.VertexBatch;

@Mixin(value = QuadViewImpl.class, remap = false)
abstract class IndigoHook {
  @Shadow protected int[] data;
  @Shadow protected int baseIndex;

  @Inject(
      method = "buffer(ILcom/mojang/blaze3d/vertex/VertexConsumer;)V",
      at = @At("HEAD"),
      cancellable = true)
  private void vescrylEmit(int overlay, VertexConsumer dst, CallbackInfo ci) {
    // Indigo 9.1.31 stores four header words followed by 4 x 8 words.
    if (dst instanceof VertexBatch.Writer writer && writer.vescrylBatch() != null) {
      writer.vescrylBatch().add(writer, data, baseIndex + 4);
      ci.cancel();
    }
  }
}
