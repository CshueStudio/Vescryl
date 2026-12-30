// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.nio.ByteBuffer;
import vescryl.Pipeline;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(targets="net.minecraft.client.renderer.chunk.SectionRenderDispatcher$RenderSection$CompileTask")
abstract class PublishHook {
    @Unique private Pipeline.Slot vescrylSlot;
    @Unique private Pipeline vescrylPublisher;
    @Redirect(method="doTask",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/chunk/SectionRenderDispatcher$RenderSection;addSectionBuffersToUberBuffer(Lnet/minecraft/client/renderer/chunk/ChunkSectionLayer;Lnet/minecraft/client/renderer/chunk/CompiledSectionMesh;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)Z"))
    private boolean vescrylCopy(SectionRenderDispatcher.RenderSection section, ChunkSectionLayer layer,
                            CompiledSectionMesh mesh, ByteBuffer v, ByteBuffer i) {
        if (vescrylSlot==null) {
            var dest=(Pipeline.Destination)section;
            vescrylPublisher=dest.vescrylPipe();
            vescrylSlot=vescrylPublisher.take(dest,this);
        }
        vescrylSlot.add(layer,mesh,v,i);
        return true;
    }
    @Inject(method="doTask",at=@At("RETURN"))
    private void vescrylPublish(CallbackInfoReturnable<?> ci) {
        if (vescrylSlot!=null) {
            vescrylPublisher.publish(vescrylSlot);
            vescrylSlot=null;
        }
    }
}
