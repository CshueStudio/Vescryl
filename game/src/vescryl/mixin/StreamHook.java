// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;
import vescryl.Flight;
import net.minecraft.client.multiplayer.ClientChunkCache;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

@Mixin(ClientChunkCache.class)
abstract class StreamHook {
    @Inject(method="replaceWithPacketData",at=@At("RETURN"))
    private void vescrylLoad(CallbackInfoReturnable<?> ci) { if (ci.getReturnValue()!=null) Flight.loaded++; }
    @Inject(method="drop",at=@At("HEAD"))
    private void vescrylDrop(CallbackInfo ci) { Flight.drops++; }
}
