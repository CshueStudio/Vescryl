// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

@Mixin(targets = "net.minecraft.client.renderer.rendertype.RenderSetup$TextureBinding")
public interface BindingAccess {
  @Accessor("location")
  Identifier vescrylLocation();
}
