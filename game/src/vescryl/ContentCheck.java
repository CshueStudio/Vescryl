// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.*;
import java.nio.file.*;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;

/** Check what the player actually received. Preallocate all route probes before timing. */
final class ContentCheck {
    static final boolean ON=Boolean.getBoolean("vescryl.v13");
    private record Probe(BlockPos pos,String id) {}
    private static Probe[] probes;
    private static int blocks,entities;

    static void load(Minecraft mc) {
        try {
            var lines=Files.readAllLines(Path.of("fixtures.txt"));
            if(lines.isEmpty() || lines.size()%8!=0)throw new IllegalArgumentException("invalid platform count");
            probes=new Probe[lines.size()];
            int k=0;
            for(String line:lines){
                var f=line.split(" ");
                probes[k++]=new Probe(new BlockPos(Integer.parseInt(f[0]),Integer.parseInt(f[1]),Integer.parseInt(f[2])),f[3]);
            }
            visit(mc,0);
        } catch(IOException e) { throw new UncheckedIOException(e); }
    }
    static void visit(Minecraft mc,int platform) {
        int per=probes.length/8;
        for(int i=per*platform;i<per*(platform+1);i++){
            var probe=probes[i];
            var state=mc.level.getBlockState(probe.pos);
            var key=BuiltInRegistries.BLOCK.getKey(state.getBlock());
            if(!probe.id.equals(key.toString()))throw new IllegalStateException("Expected "+probe+" but received "+key);
            if(state.hasBlockEntity()){
                if(mc.level.getBlockEntity(probe.pos)==null)throw new IllegalStateException("Missing block entity "+probe);
                entities++;
            }
            blocks++;
        }
    }
    static void report(){
        if(blocks!=probes.length)throw new IllegalStateException("Did not verify all platforms");
        System.out.println("LAB content blocks="+blocks+" block_entities="+entities);
    }
}
