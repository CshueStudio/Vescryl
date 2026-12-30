// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.nio.ByteBuffer;
import java.util.concurrent.locks.ReentrantLock;
import vescryl.Pipeline;
import net.minecraft.client.renderer.chunk.*;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;

@Mixin(SectionRenderDispatcher.RenderSection.class)
abstract class DestinationHook implements Pipeline.Destination {
    @Shadow @Final SectionRenderDispatcher this$0;
    @Shadow protected abstract boolean addSectionBuffersToUberBuffer(ChunkSectionLayer layer,CompiledSectionMesh mesh,ByteBuffer v,ByteBuffer i);
    @org.spongepowered.asm.mixin.gen.Invoker("checkSectionMesh") public abstract void vescrylReady(CompiledSectionMesh m);
    @Unique private volatile Object vescrylToken;
    public Pipeline vescrylPipe() { return ((Pipeline.Owner)this$0).vescrylPipe(); }
    public boolean vescrylCurrent(Object token) { return token==vescrylToken; }
    public boolean vescrylStage(ChunkSectionLayer layer,CompiledSectionMesh m,ByteBuffer v,ByteBuffer i) {
        return addSectionBuffersToUberBuffer(layer,m,v,i);
    }
    @Inject(method="createCompileTask",at=@At("RETURN"))
    private void vescrylNewTask(CallbackInfoReturnable<?> ci) { vescrylToken=ci.getReturnValue(); }
    @Inject(method="resortTransparency",at=@At("HEAD"),cancellable=true)
    private void vescrylSkipUnusedIndexBuffer(CallbackInfo ci){if(vescryl.High.V8)ci.cancel();}
    @Inject(method="cancelTasks",at=@At("HEAD"))
    private void vescrylInvalidate(CallbackInfo ci) { vescrylToken=null; }
    @Redirect(method="addSectionBuffersToUberBuffer",at=@At(value="INVOKE",target="Ljava/util/concurrent/locks/ReentrantLock;lock()V"))
    private void vescrylWait(ReentrantLock lock) {
        long t=System.nanoTime();
        lock.lock();
        long ns=System.nanoTime()-t;
        if (com.mojang.blaze3d.systems.RenderSystem.isOnRenderThread()) Pipeline.stageNs.add(ns);
        else Pipeline.workerNs.add(ns);
    }
}
