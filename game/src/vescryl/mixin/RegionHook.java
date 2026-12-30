// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.*;
import vescryl.Delta;

@Mixin(RenderSectionRegion.class)
abstract class RegionHook implements Delta.Region {
  @Shadow
  protected abstract SectionCopy getSection(int x, int y, int z);

  public SectionCopy vescrylSection(int x, int y, int z) {
    return getSection(x, y, z);
  }
}
