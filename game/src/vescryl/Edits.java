// SPDX-License-Identifier: MPL-2.0
package vescryl;

import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;

/** Deterministic, client-only terrain changes in the isolated test world.
 * The server's frozen copy is untouched. Explicit remesh requests follow. */
final class Edits {
    private static final int COUNT=64;
    private static final BlockPos[] cells=new BlockPos[COUNT];
    private static final BlockState[] original=new BlockState[COUNT];
    static int prepare(Minecraft mc) {
        int i=0, signature=1;
        for (int y=72;y<=78;y++) for (int z=83;z<=92;z++) for (int x=99;x<=108;x++) {
            var pos=new BlockPos(x,y,z);
            var state=mc.level.getBlockState(pos);
            if (!Mask.terrain(state) || !state.isSolidRender()) continue;
            cells[i]=pos;
            original[i]=state;
            signature=31*signature+pos.hashCode();
            if (++i==COUNT) return signature;
        }
        throw new IllegalStateException("insufficient solid terrain in edit region");
    }
    static void apply(Minecraft mc,int pulse) {
        var chunk=mc.level.getChunk(6,5);
        var section=chunk.getSection(chunk.getSectionIndex(72));
        for (int i=0;i<COUNT;i++) {
            var p=cells[i];
            var air=Blocks.AIR.defaultBlockState();
            boolean remove=(pulse&1)==0;
            var old=section.setBlockState(p.getX()&15,p.getY()&15,p.getZ()&15,remove?air:original[i]);
            if (old!=(remove?original[i]:air)) throw new IllegalStateException("edit scene drift");
        }
    }
}
