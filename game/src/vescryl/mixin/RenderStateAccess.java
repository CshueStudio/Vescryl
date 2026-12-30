// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.client.renderer.rendertype.*;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(RenderType.class)
public interface RenderStateAccess {
  @Accessor("state")
  RenderSetup vescrylState();
}
