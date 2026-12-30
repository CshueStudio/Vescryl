// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import java.util.ArrayList;
import vescryl.Metrics;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.DynamicGpuData.ChunkSectionInfo;
import net.minecraft.client.renderer.DynamicGpuData.IndexedDraw;
import net.minecraft.client.renderer.chunk.ChunkSectionsToRender;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Render-thread scratch for the 26.3 indirect draw path. The temporary lists
 * are synchronously consumed by DynamicGpuData. Never reuse return-value
 * lists holding GpuMultiDrawIndexedIndirect objects or any live GPU memory. */
@Mixin(LevelRenderer.class)
abstract class DrawHook {
    @Unique private final ChunkSectionInfo[] vescrylInfo=new ChunkSectionInfo[4096];
    @Unique private final IndexedDraw[] vescrylDraws=new IndexedDraw[8192];
    @Unique private final ArrayList<ChunkSectionInfo> vescrylSections=new ArrayList<>();
    @Unique private final ArrayList<ArrayList<IndexedDraw>> vescrylGroups=new ArrayList<>();
    @Unique private int vescrylInfoIndex,vescrylDrawIndex,vescrylGroupIndex;
    @Unique private boolean vescrylIndirect;

    @Redirect(method="prepareChunkRendersIndirect",at=@At(value="NEW",target="java/util/ArrayList",ordinal=0))
    private ArrayList<ChunkSectionInfo> vescrylBegin() {
        vescrylInfoIndex=vescrylDrawIndex=vescrylGroupIndex=0;
        vescrylSections.clear();
        vescrylIndirect=true;
        return vescrylSections;
    }

    @Inject(method="prepareChunkRendersIndirect",at=@At("RETURN"))
    private void vescrylEnd(CallbackInfoReturnable<ChunkSectionsToRender> ci) {
        vescrylIndirect=false;
    }

    @Redirect(method="extractSectionDrawGroups",at=@At(value="NEW",target="java/util/ArrayList"),allow=1)
    private ArrayList<IndexedDraw> vescrylGroup() {
        if (!vescrylIndirect || vescrylGroupIndex>=32) return new ArrayList<>();
        if (vescrylGroupIndex==vescrylGroups.size()) vescrylGroups.add(new ArrayList<>());
        var group=vescrylGroups.get(vescrylGroupIndex++);
        group.clear();
        return group;
    }

    @Redirect(method="extractSectionDrawGroups",at=@At(value="NEW",target="net/minecraft/client/renderer/DynamicGpuData$ChunkSectionInfo"))
    private ChunkSectionInfo vescrylInfo(int x,int y,int z,float visibility) {
        if (!vescrylIndirect || vescrylInfoIndex>=vescrylInfo.length) return new ChunkSectionInfo(x,y,z,visibility);
        int slot=vescrylInfoIndex++;
        var old=vescrylInfo[slot];
        if (old!=null && old.x()==x && old.y()==y && old.z()==z
            && Float.floatToRawIntBits(old.visibility())==Float.floatToRawIntBits(visibility)) {
            Metrics.commandsReused++;
            return old;
        }
        Metrics.commandsCreated++;
        return vescrylInfo[slot]=new ChunkSectionInfo(x,y,z,visibility);
    }

    @Redirect(method="extractSectionDrawGroups",at=@At(value="NEW",target="net/minecraft/client/renderer/DynamicGpuData$IndexedDraw"))
    private IndexedDraw vescrylDraw(int indices,int instances,int first,int vertex,int base) {
        if (!vescrylIndirect || vescrylDrawIndex>=vescrylDraws.length)
            return new IndexedDraw(indices,instances,first,vertex,base);
        int slot=vescrylDrawIndex++;
        var old=vescrylDraws[slot];
        if (old!=null && old.indexCount()==indices && old.instanceCount()==instances
            && old.firstIndex()==first && old.baseVertex()==vertex && old.baseInstance()==base) {
            Metrics.commandsReused++;
            return old;
        }
        Metrics.commandsCreated++;
        return vescrylDraws[slot]=new IndexedDraw(indices,instances,first,vertex,base);
    }
}
