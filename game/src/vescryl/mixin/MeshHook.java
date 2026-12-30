// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.*;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.api.vertex.VertexFormat;
import java.util.Map;
import net.minecraft.client.renderer.SectionBufferBuilderPack;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import vescryl.VertexBatch;

@Mixin(SectionCompiler.class)
abstract class MeshHook {
  @Redirect(
      method = "getOrBeginLayer",
      at = @At(value = "NEW", target = "com/mojang/blaze3d/vertex/BufferBuilder"))
  private BufferBuilder vescrylBuilder(
      ByteBufferBuilder buffer,
      PrimitiveTopology topology,
      VertexFormat format,
      Map<ChunkSectionLayer, BufferBuilder> layers,
      SectionBufferBuilderPack pack,
      ChunkSectionLayer layer) {
    BufferBuilder dst = new BufferBuilder(buffer, topology, format);
    VertexBatch.begin(dst, layer);
    return dst;
  }

  // A fluid can use the solid buffer. Preserve primitive order across writers.
  @Inject(method = "lambda$compile$2", at = @At("RETURN"))
  private void vescrylFluid(CallbackInfoReturnable<VertexConsumer> ci) {
    if (ci.getReturnValue() instanceof BufferBuilder dst) VertexBatch.flushBefore(dst, false);
  }

  @Redirect(
      method = "compile",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lcom/mojang/blaze3d/vertex/BufferBuilder;build()Lcom/mojang/blaze3d/vertex/MeshData;"))
  private MeshData vescrylFinish(BufferBuilder dst) {
    VertexBatch.flushBefore(dst, true);
    return dst.build();
  }
}
