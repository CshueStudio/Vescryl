// SPDX-License-Identifier: MPL-2.0
package vescryl;

import net.fabricmc.api.ModInitializer;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockBehaviour;

/** Optional fixture. Registers blocks only in the separate content test JVM.
 * Their paths collide with vanilla keys but their shader mappings must not. */
public final class ContentProbe implements ModInitializer {
    static final boolean ON=Boolean.getBoolean("vescryl.contentProbe");
    private static Block aliased,unmapped;
    private static Block make(String path) {
        var key=ResourceKey.create(Registries.BLOCK,Identifier.fromNamespaceAndPath("lab_probe",path));
        return Registry.register(BuiltInRegistries.BLOCK,key,new Block(BlockBehaviour.Properties.ofFullCopy(Blocks.STONE).setId(key)));
    }
    @Override public void onInitialize(){
        if(!ON)throw new IllegalStateException("unexpected fixture");
        aliased=make("stone");
        unmapped=make("diamond_block");
    }
    static void place(Minecraft mc) {
        int plain=High.blockId(Blocks.STONE.defaultBlockState());
        int expected=High.blockId(Blocks.DIAMOND_BLOCK.defaultBlockState());
        int mapped=High.blockId(aliased.defaultBlockState());
        int fallback=High.blockId(unmapped.defaultBlockState());
        if(plain==0||expected==0||mapped!=expected||mapped==plain||fallback!=0)
            throw new IllegalStateException("namespaced material lookup failed");
        for(int x=92;x<100;x++)for(int y=116;y<119;y++){
            var block=x<96?aliased:unmapped;
            var pos=new BlockPos(x,y,45);
            if(!mc.level.setBlock(pos,block.defaultBlockState(),Block.UPDATE_CLIENTS)
                    ||mc.level.getBlockState(pos).getBlock()!=block)
                throw new IllegalStateException("block placement failed");
        }
        System.out.println("LAB content_probe blocks=24 vanilla="+plain+" mapped="+mapped+" fallback="+fallback);
    }
}
