// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.RustPool;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;

/** Keep Sodium's allocation lifetime and leak tracking. Replace the matching
 * raw allocation/free pair together, only on the explicit Iris backend. */
@Mixin(targets="net.caffeinemc.mods.sodium.client.util.NativeBuffer",remap=false)
abstract class CompatPoolHook {
    @Redirect(method="allocate",at=@At(value="INVOKE",target="Lorg/lwjgl/system/MemoryUtil;nmemAlloc(J)J"))
    private static long vescrylReserve(long n) { return RustPool.reserve(n); }
    @Redirect(method="deallocate",at=@At(value="INVOKE",target="Lorg/lwjgl/system/MemoryUtil;nmemFree(J)V"))
    private static void vescrylReturn(long address) { RustPool.release(address); }
}
