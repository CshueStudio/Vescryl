// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.*;
import java.nio.file.*;
import java.io.*;
import java.util.*;
import com.mojang.renderpearl.backend.opengl.GlTexture;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.client.renderer.texture.TextureAtlas;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/** Scene parameters and active materials travel in shared buffers. No per-draw JNI calls. */
public final class High {
    public static final boolean V8=Boolean.getBoolean("vescryl.v8");
    public static final java.util.concurrent.atomic.LongAdder bypassed=new java.util.concurrent.atomic.LongAdder();
    public static int blockId(BlockState s){
        int i=Block.getId(s);
        return i>=0 && i<ids.length?Short.toUnsignedInt(ids[i]):0;
    }
    public static final boolean ON=Boolean.getBoolean("vescryl.high");
    private static final ByteBuffer scene=direct(256+8*16384);
    private static final ThreadLocal<ByteBuffer> materials=ThreadLocal.withInitial(()->direct(8192));
    private static final short[] ids=ON?load():null;
    static { if (ON) System.loadLibrary("vescryl_shader"); }
    private static ByteBuffer direct(int bytes) {return ByteBuffer.allocateDirect(bytes).order(ByteOrder.nativeOrder());}
    private static native int mesh(long key,int x,int y,int z,ByteBuffer ids,ByteBuffer a,ByteBuffer b,ByteBuffer c);
    private static native int render(ByteBuffer scene,int count,int color,int depth,int atlas,int probe);
    public static native void release();
    private static native int checkpoint(int reset);
    private static <T extends Comparable<T>> String propertyValue(BlockState s,net.minecraft.world.level.block.state.properties.Property<T> p){
        return p.getName(s.getValue(p));
    }
    private static short[] resolveMaterials() throws IOException {
        var rules=new MaterialRules(Files.readAllLines(Path.of("high/blocks")));
        short[] table=new short[Block.BLOCK_STATE_REGISTRY.size()];
        int mapped=0;
        var properties=new HashMap<String,String>();
        for(var state:Block.BLOCK_STATE_REGISTRY){
            properties.clear();
            for(var p:state.getProperties()) properties.put(p.getName(),propertyValue(state,p));
            var key=BuiltInRegistries.BLOCK.getKey(state.getBlock());
            int material=rules.resolve(key.toString(),properties);
            if(material==0)continue;
            table[Block.getId(state)]=(short)material;
            mapped++;
        }
        System.out.println("LAB material_states="+mapped);
        return table;
    }
    private static short[] load() {
        var entries=new HashMap<String,ArrayList<String[]>>();
        try {
            if(LiveScene.ON)return resolveMaterials();
            for(String line:Files.readAllLines(Path.of("high/blocks"))) {
                if (!line.startsWith("block.") || !line.contains("=")) continue;
                var r=line.split("=",2);
                for(String key:r[1].split("\\s+")) {
                    var parts=key.replaceFirst("^minecraft:","").split(":");
                    if (parts.length==0 || parts[0].isEmpty()) continue;
                    String block=parts[0];
                    // Namespace precedes optional key=value state predicates.
                    if(Climate.ON && parts.length>1 && !parts[1].contains("=")){
                        block+=":"+parts[1];
                        parts=Arrays.copyOfRange(parts,1,parts.length);
                    }
                    parts[0]=r[0].substring(6);
                    entries.computeIfAbsent(block,s->new ArrayList<>()).add(parts);
                }
            }
        } catch(IOException e) { throw new UncheckedIOException(e); }
        short[] table=new short[Block.BLOCK_STATE_REGISTRY.size()];
        int mapped=0;
        for(var state:Block.BLOCK_STATE_REGISTRY) {
            var name=BuiltInRegistries.BLOCK.getKey(state.getBlock());
            boolean vanilla=name.getNamespace().equals("minecraft");
            if(!vanilla && !Climate.ON) continue;
            var rules=entries.get(vanilla?name.getPath():name.toString());
            if (rules==null) continue;
            String props=state.toString();
            rule: for(var rule:rules) {
                for(int i=1;i<rule.length;i++) if (!props.contains(rule[i])) continue rule;
                table[Block.getId(state)]=(short)Integer.parseInt(rule[0]); mapped++; break;
            }
        }
        System.out.println("LAB material_states="+mapped);
        return table;
    }
    public static void material(int index,BlockState state) {
        materials.get().putShort(index*2,(short)blockId(state));
    }
    private static ByteBuffer buf(SectionCompiler.Results result,ChunkSectionLayer layer) {
        var m=result.renderedLayers.get(layer);
        if(m==null)return null;
        var v=m.vertexBuffer();
        return v.remaining()==v.capacity()?v:v.slice();
    }
    public static void submit(SectionPos p,SectionCompiler.Results r) {
        if(mesh(p.asLong(),p.x(),p.y(),p.z(),materials.get(),buf(r,ChunkSectionLayer.SOLID),
               buf(r,ChunkSectionLayer.CUTOUT),buf(r,ChunkSectionLayer.TRANSLUCENT))<0)
            throw new IllegalStateException("invalid direct mesh data");
    }
    public static int redirects;
    private static final com.sun.management.ThreadMXBean VM=java.lang.management.ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
    private static long heap;
    private static int frames;
    private static boolean probe;
    private static int verified;
    public static void arm() { if(verified==0) probe=true; }
    public static boolean ready() {return verified>0;}
    public static void reset() { heap=0;frames=redirects=0;bypassed.reset();if(V8)ModelBridge.fallback=0;if(checkpoint(1)!=0)throw new IllegalStateException("no renderer"); }
    public static void check(int n) {
        if (checkpoint(0)!=n||frames!=n||redirects!=n||verified==0) throw new IllegalStateException("invalid high flight "+frames+" "+redirects+" "+n);
    }
    public static String stats() {return " high_frames="+frames+" native_draw_frames="+redirects+" validated_pixels="+verified+" high_heap_bytes="+heap+(V8?" bypassed="+bypassed.sum()+" model_fallback="+ModelBridge.fallback:"");}
    public static void draw(GameRenderer gr) {
        long before=VM.getCurrentThreadAllocatedBytes();
        var mc=Minecraft.getInstance();
        var main=gr.mainRenderTarget();
        var cs=gr.gameRenderState().levelRenderState.cameraRenderState;
        var atlas=mc.getTextureManager().getTexture(TextureAtlas.LOCATION_BLOCKS).getTexture();
        if (!cs.viewRotationMatrix.isFinite() || !cs.projectionMatrix.isFinite() || Math.abs(cs.projectionMatrix.m11())<0.001f) {
            if(verified>0) throw new IllegalStateException("invalid camera during flight");
            return;
        }
        cs.viewRotationMatrix.get(0,scene);cs.projectionMatrix.get(64,scene);
        scene.putFloat(128,(float)cs.pos.x).putFloat(132,(float)cs.pos.y).putFloat(136,(float)cs.pos.z);
        scene.putInt(140,main.width).putInt(144,main.height).putInt(148,atlas.getWidth(0)).putInt(152,atlas.getHeight(0));
        if(Climate.ON){
            scene.putInt(160,11).putFloat(164,Climate.angle(mc)).putFloat(168,mc.level.getRainLevel(1));
            scene.putFloat(172,Climate.factor).putFloat(176,Climate.wetness);
            scene.putInt(180,(int)(mc.level.getOverworldClockTime()%24000L));
            var sky=gr.gameRenderState().levelRenderState.skyRenderState.skyColor;
            if(sky!=null)scene.putFloat(184,sky.x()).putFloat(188,sky.y()).putFloat(192,sky.z());
            if(LiveScene.ON) LiveScene.write(scene,mc);
        }
        var list=mc.levelRenderer.visibleSections();
        int n=0;
        for(int i=0;i<list.size();i++){
            var section=list.get(i);
            if (section.sectionMesh.get() instanceof CompiledSectionMesh)
                scene.putLong(256+8*n++,section.getSectionNode());
        }
        if(probe) System.out.println("LAB section_probe visible="+list.size()+" compiled="+n+" builds="+Trial.compiled.sum()+" frames="+frames);
        int result=render(scene,n,((GlTexture)main.getColorTexture()).glId(),((GlTexture)main.getDepthTexture()).glId(),
                          ((GlTexture)atlas).glId(),probe?1:0);
        if(result<0)throw new IllegalStateException("high render failed");
        if(probe){verified=result;probe=false;if(verified==0)throw new IllegalStateException("no terrain");}
        long after=VM.getCurrentThreadAllocatedBytes();
        if (before<0 || after<before) throw new IllegalStateException("no VM allocation counter");
        heap+=after-before;
        frames++;
    }
}
