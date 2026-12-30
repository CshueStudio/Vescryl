// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.util.ARGB;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import vescryl.CachedMask;

/** Complementary requests separateAo. Carry it in the fourth vertex channel. */
@Mixin(
    targets = "net.fabricmc.fabric.impl.client.indigo.renderer.render.AltModelBlockRendererImpl",
    remap = false)
abstract class SeparateAoHook {
  @Redirect(
      method = "shadeQuad",
      at = @At(value = "INVOKE", target = "Lnet/minecraft/util/ARGB;scaleRGB(IF)I"),
      require = 2)
  private int vescrylAo(int rgb, float ao) {
    if (!CachedMask.get().compiling()) return ARGB.scaleRGB(rgb, ao);
    return (rgb & 0xffffff) | (Math.clamp(Math.round(255f * ao), 0, 255) << 24);
  }
}
