// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.VertexSorting;
import net.minecraft.client.renderer.SectionBufferBuilderPack;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.core.*;
import net.minecraft.world.level.block.RenderShape;
import net.minecraft.world.level.block.state.BlockState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import vescryl.CachedMask;

@Mixin(SectionCompiler.class)
abstract class DeltaHook {
  @Inject(method = "compile", at = @At("HEAD"))
  private void vescrylPrepare(
      SectionPos pos,
      RenderSectionRegion region,
      VertexSorting sorting,
      SectionBufferBuilderPack pack,
      CallbackInfoReturnable<SectionCompiler.Results> ci) {
    CachedMask.get().prepare(pos, region);
  }

  @Redirect(
      method = "compile",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lnet/minecraft/client/renderer/chunk/RenderSectionRegion;getBlockState(Lnet/minecraft/core/BlockPos;)Lnet/minecraft/world/level/block/state/BlockState;"),
      require = 1,
      allow = 1)
  private BlockState vescrylState(RenderSectionRegion region, BlockPos pos) {
    return CachedMask.get().lookup(pos);
  }

  @Redirect(
      method = "compile",
      at =
          @At(
              value = "INVOKE",
              target =
                  "Lnet/minecraft/world/level/block/state/BlockState;getRenderShape()Lnet/minecraft/world/level/block/RenderShape;"),
      require = 1,
      allow = 1)
  private RenderShape vescrylModel(BlockState state) {
    return CachedMask.get().shape(state);
  }

  @Inject(method = "compile", at = @At("RETURN"))
  private void vescrylDone(
      SectionPos pos,
      RenderSectionRegion region,
      VertexSorting sorting,
      SectionBufferBuilderPack pack,
      CallbackInfoReturnable<SectionCompiler.Results> ci) {
    CachedMask.get().finish(pos, ci.getReturnValue());
  }
}
