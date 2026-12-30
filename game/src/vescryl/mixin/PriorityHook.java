// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import it.unimi.dsi.fastutil.objects.ObjectArrayList;
import vescryl.Pipeline;
import vescryl.Budget;
import vescryl.RustPool;
import net.minecraft.client.*;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.client.renderer.chunk.SectionRenderDispatcher.RenderSection;
import net.minecraft.client.renderer.extract.LevelExtractor;
import net.minecraft.core.SectionPos;
import net.minecraft.world.phys.Vec3;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;

/** Select before creating 27-neighbour snapshots. Only the vanilla loop may
 * clear dirty flags. Keep the renderer's visibility list and its order intact. */
@Mixin(LevelExtractor.class)
abstract class PriorityHook {
    @Shadow private SectionUpdateTracker sectionUpdateTracker;
    @Shadow private ClientLevel level;
    @Unique private static final int LIMIT=6;
    @Unique private final ObjectArrayList<RenderSection> vescrylPicked=new ObjectArrayList<>(LIMIT);
    @Unique private final double[] vescrylKeys=new double[LIMIT];
    @Unique private Vec3 vescrylPrev;
    @Unique private long vescrylMovingUntil;
    @Unique private double vescrylDx,vescrylDy,vescrylDz;
    @Redirect(method="extract",at=@At(value="INVOKE",target="Lnet/minecraft/client/renderer/LevelRenderer;visibleSections()Lit/unimi/dsi/fastutil/objects/ObjectArrayList;"))
    private ObjectArrayList<RenderSection> vescrylOrder(LevelRenderer renderer,DeltaTracker delta,Camera camera,float partial) {
        int limit=RustPool.ON?Budget.sections:2;
        var list=renderer.visibleSections();
        var p=camera.position();
        var dir=camera.forwardVector();
        long now=System.nanoTime();
        if (vescrylPrev!=null) {
            double dx=p.x-vescrylPrev.x,dy=p.y-vescrylPrev.y,dz=p.z-vescrylPrev.z;
            double d=dx*dx+dy*dy+dz*dz;
            if (d>1e-10 && d<1024) {
                double scale=16/Math.sqrt(d);
                vescrylDx=dx*scale; vescrylDy=dy*scale; vescrylDz=dz*scale;
                vescrylMovingUntil=now+120_000_000L;
            } else if (d>=1024) vescrylMovingUntil=0;
        }
        vescrylPrev=p;
        boolean moving=now<vescrylMovingUntil;
        double fx=p.x+dir.x()*8+(moving?vescrylDx:0),fy=p.y+dir.y()*8+(moving?vescrylDy:0),fz=p.z+dir.z()*8+(moving?vescrylDz:0);
        vescrylPicked.clear();
        for (int i=0;i<list.size();i++) {
            RenderSection section=list.get(i);
            long node=section.getSectionNode();
            var dirty=sectionUpdateTracker.getDirtyState(node);
            if (dirty==null || !dirty.isDirty()) continue;
            if (vescrylPicked.isEmpty() && ((Pipeline.Owner)section).vescrylPipe().busy()) break;
            if (section.sectionMesh.get()==CompiledSectionMesh.UNCOMPILED && !sectionUpdateTracker.hasAllNeighbors(level,node)) continue;
            double x=16*SectionPos.x(node)+8-fx,y=16*SectionPos.y(node)+8-fy,z=16*SectionPos.z(node)+8-fz;
            double score=x*x+y*y+z*z-(dirty.isDirtyFromPlayer()?1e6:0);
            int k=vescrylPicked.size();
            if (k==limit && score>=vescrylKeys[limit-1]) continue;
            if (k<limit) vescrylPicked.add(section);
            else k--;
            while (k>0 && vescrylKeys[k-1]>score) {
                vescrylKeys[k]=vescrylKeys[k-1];
                vescrylPicked.set(k,vescrylPicked.get(k-1));
                k--;
            }
            vescrylKeys[k]=score; vescrylPicked.set(k,section);
        }
        if (!vescrylPicked.isEmpty()) {
            Pipeline.selected+=vescrylPicked.size();
            Pipeline.frames++;
            if (moving) Pipeline.motion++;
        }
        return vescrylPicked;
    }
}
