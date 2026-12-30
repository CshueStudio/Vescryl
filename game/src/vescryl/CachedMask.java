// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.core.*;
import net.minecraft.world.level.block.RenderShape;
import net.minecraft.world.level.block.state.BlockState;

public final class CachedMask {
    private static final ThreadLocal<CachedMask> LOCAL=ThreadLocal.withInitial(CachedMask::new);
    private final byte[] hidden=new byte[512];
    private final ByteBuffer scratch=Delta.buffer();
    private final BlockPos.MutableBlockPos cursor=new BlockPos.MutableBlockPos();
    private SectionCopy copy;
    private int current,count;

    public static CachedMask get() { return LOCAL.get(); }
    public void prepare(SectionPos pos,RenderSectionRegion region) {
        long t=System.nanoTime();
        copy=((Delta.Region)region).vescrylSection(pos.x(),pos.y(),pos.z());
        Delta.Snapshot snapshot=(Delta.Snapshot)copy;
        Delta cache=snapshot.vescrylSource();
        count=0;
        if (cache==null || !cache.read(snapshot.vescrylRevision(),pos,copy,cursor,hidden)) {
            // The snapshot predates a real edit. Never publish stale state to the owner.
            Metrics.stale.increment();
            Delta.seed(scratch,pos,copy,cursor);
            Delta.update(scratch,-1);
            scratch.get(4096,hidden,0,512);
        }
        Trial.packNs.add(System.nanoTime()-t);
    }

    public boolean compiling() {return copy!=null;}
    public BlockState lookup(BlockPos pos) {
        current=(pos.getX()&15)|((pos.getY()&15)<<4)|((pos.getZ()&15)<<8);
        var state=copy.getBlockState(pos);
        if(High.ON) High.material(current,state);
        return state;
    }
    public RenderShape shape(BlockState state) {
        if ((hidden[current>>3] & (1<<(current&7)))!=0 && Mask.terrain(state)) {
            count++;
            return RenderShape.INVISIBLE;
        }
        return state.getRenderShape();
    }
    public void finish() { Trial.hidden.add(count); copy=null; }
}
