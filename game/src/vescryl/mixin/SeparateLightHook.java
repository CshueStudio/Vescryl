// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import vescryl.CachedMask;
import net.minecraft.world.level.CardinalLighting;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Only while compiling terrain. The shader computes directional shading. */
@Mixin(CardinalLighting.class)
abstract class SeparateLightHook {
    @ModifyReturnValue(method="byFace",at=@At("RETURN"))
    private float vescrylSeparate(float vanilla) {
        return CachedMask.get().compiling() ? 1.0f : vanilla;
    }
}
