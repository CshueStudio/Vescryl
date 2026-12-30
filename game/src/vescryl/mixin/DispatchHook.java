// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Pipeline;
import net.minecraft.client.renderer.chunk.SectionRenderDispatcher;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(SectionRenderDispatcher.class)
abstract class DispatchHook implements Pipeline.Owner {
    @Unique private final Pipeline vescrylPipeline=new Pipeline();
    @Unique private long vescrylTime;
    public Pipeline vescrylPipe() { return vescrylPipeline; }
    @Inject(method="lock",at=@At("HEAD"))
    private void beforeLock(CallbackInfo ci) { vescrylTime=System.nanoTime(); }
    @Inject(method="lock",at=@At("RETURN"))
    private void afterLock(CallbackInfo ci) {
        long wait=System.nanoTime()-vescrylTime;
        Pipeline.lockNs.add(wait);
        Pipeline.worstLock=Math.max(wait,Pipeline.worstLock);
    }
    @Inject(method="uploadTerrainBuffersToGpu",at=@At("HEAD"))
    private void beforeSubmit(CallbackInfo ci) { vescrylTime=System.nanoTime(); vescrylPipeline.drain(); }
    @Inject(method="uploadTerrainBuffersToGpu",at=@At("RETURN"))
    private void afterSubmit(CallbackInfo ci) { vescrylPipeline.flushed(vescrylTime); }
    @Inject(method="dispose",at=@At("HEAD"))
    private void vescrylDispose(CallbackInfo ci) { vescrylPipeline.close(); }
}
