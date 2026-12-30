// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.util.ARGB;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import vescryl.CachedMask;

/** FML terrain goes through the game's lighter, not Fabric Indigo. */
@Mixin(targets = "net.minecraft.client.renderer.block.BlockModelLighter")
abstract class FmlAoHook {
  @Redirect(
      method = {"prepareQuadAmbientOcclusion", "prepareQuadFlat"},
      at = @At(value = "INVOKE", target = "Lnet/minecraft/util/ARGB;gray(F)I"),
      require = 9)
  private int vescrylAo(float ao) {
    return CachedMask.get().compiling()
        ? (Math.clamp(Math.round(255f * ao), 0, 255) << 24) | 0xffffff
        : ARGB.gray(ao);
  }
}
