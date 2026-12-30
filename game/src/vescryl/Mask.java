// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.*;
import net.minecraft.client.renderer.chunk.RenderSectionRegion;
import net.minecraft.core.*;
import net.minecraft.world.level.block.*;
import net.minecraft.world.level.block.state.BlockState;

/** One reusable section per compiler thread. The JNI call is synchronous. */
public final class Mask {
    private static final int N = 4096;
    private static final ThreadLocal<Mask> LOCAL = ThreadLocal.withInitial(Mask::new);
    private final ByteBuffer solid = ByteBuffer.allocateDirect(4*N).order(ByteOrder.nativeOrder());
    private final ByteBuffer faces = ByteBuffer.allocateDirect(4*N).order(ByteOrder.nativeOrder());
    private final BlockState[] states = new BlockState[N];
    private final BlockPos.MutableBlockPos cursor = new BlockPos.MutableBlockPos();
    private int current, count;

    public static Mask get() { return LOCAL.get(); }
    public void prepare(SectionPos pos, RenderSectionRegion region) {
        long t = System.nanoTime();
        int x = pos.minBlockX(), y = pos.minBlockY(), z = pos.minBlockZ();
        count = 0;
        for (int i=0;i<N;i++) {
            var state = region.getBlockState(cursor.set(x+(i&15),y+((i>>4)&15),z+(i>>8)));
            states[i] = state;
            solid.putInt(i*4,state.isSolidRender()?1:0);
        }
        long p = System.nanoTime();
        if (Bridge.direct(solid,faces,0,N,1)!=N) throw new IllegalStateException("invalid shared buffer");
        long e = System.nanoTime();
        Trial.packNs.add(p-t);
        Trial.nativeNs.add(e-p);
        Trial.calls.increment();
    }

    public BlockState lookup(BlockPos pos) {
        current = (pos.getX()&15) | ((pos.getY()&15)<<4) | ((pos.getZ()&15)<<8);
        return states[current];
    }

    public RenderShape shape(BlockState state) {
        // Only skip plain terrain cubes in the stock resource pack. Unfamiliar
        // models, section borders, fluids and block entities keep the normal path.
        if (states[current]==state && solid.getInt(current*4)!=0 && faces.getInt(current*4)==0) {
            if (terrain(state)) {
                count++;
                return RenderShape.INVISIBLE;
            }
        }
        return state.getRenderShape();
    }
    static boolean terrain(BlockState state) {
        Block b=state.getBlock();
        return b==Blocks.STONE || b==Blocks.DEEPSLATE || b==Blocks.DIRT || b==Blocks.GRAVEL
            || b==Blocks.ANDESITE || b==Blocks.GRANITE || b==Blocks.DIORITE || b==Blocks.TUFF
            || b==Blocks.SAND || b==Blocks.SANDSTONE;
    }
    public void finish() { Trial.hidden.add(count); }
}
