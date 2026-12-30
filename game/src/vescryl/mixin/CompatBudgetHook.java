// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.Budget;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;

/** Respect Sodium's own lower bound on available staging space. Do not alter
 * its unlimited/full update path or Iris' extended vertex layout. */
@Mixin(targets="net.caffeinemc.mods.sodium.client.render.chunk.RenderSectionManager",remap=false)
abstract class CompatBudgetHook {
    @ModifyArg(method="updateChunks",index=1,at=@At(value="INVOKE",target="Lnet/caffeinemc/mods/sodium/client/render/chunk/compile/estimation/LimitedResourceBudget;<init>(JJ)V"))
    private long vescrylBytes(long cap) { Budget.backend++; return Math.min(cap,(long)Budget.bytes); }
}
