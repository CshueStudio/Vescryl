// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunkSection;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;
import vescryl.Delta;

@Mixin(LevelChunkSection.class)
abstract class ChangeHook implements Delta.Owner {
  @Unique private Delta vescrylCache;

  public Delta vescrylDelta() {
    if (vescrylCache == null) vescrylCache = new Delta();
    return vescrylCache;
  }

  @Inject(
      method =
          "setBlockState(IIILnet/minecraft/world/level/block/state/BlockState;Z)Lnet/minecraft/world/level/block/state/BlockState;",
      at = @At("RETURN"))
  private void vescrylEdit(
      int x, int y, int z, BlockState next, boolean lock, CallbackInfoReturnable<BlockState> ci) {
    if (vescrylCache != null && next.isSolidRender() != ci.getReturnValue().isSolidRender())
      vescrylCache.edit(x, y, z, next);
  }

  @Inject(method = "read", at = @At("HEAD"))
  private void vescrylReload(CallbackInfo ci) {
    if (vescrylCache != null) vescrylCache.reset();
  }
}
