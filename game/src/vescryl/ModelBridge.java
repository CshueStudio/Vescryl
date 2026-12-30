// SPDX-License-Identifier: MPL-2.0
package vescryl;
import java.io.*;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import vescryl.mixin.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.feature.ModelFeatureRenderer;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.client.renderer.blockentity.state.BlockEntityRenderState;
import net.minecraft.core.registries.BuiltInRegistries;
import com.mojang.blaze3d.vertex.*;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import com.mojang.renderpearl.backend.opengl.GlTexture;

/** Intercept only supported, textured world model submissions on the render thread. */
public final class ModelBridge {
    private static final Map<String,Integer> ids=new HashMap<>();
    private static final ByteBufferBuilder storage=new ByteBufferBuilder(65536);
    public static BufferBuilder builder;
    public static boolean world;
    // Animated model submissions can carry a Float instead of the block state.
    // Associate them by identity for this render frame only.
    public static BlockEntityRenderState block;
    private static final IdentityHashMap<Object,BlockEntityRenderState> owners=new IdentityHashMap<>();
    public static void remember(Object submit){owners.put(submit,block);}
    public static void end(){world=false;block=null;owners.clear();}
    private static int texture,id,kind;
    public static int fallback;
    static {
        try {
            for(String line:Files.readAllLines(Path.of("high/entities"))){
                if(!line.startsWith("entity.")||!line.contains("="))continue;
                String[] fields=line.split("=",2);
                for(String key:fields[1].split("\\s+"))
                    ids.put(key.replaceFirst("^minecraft:",""),Integer.valueOf(fields[0].substring(7)));
            }
        } catch(IOException e){throw new UncheckedIOException(e);}
    }
    private static native int submit(int tex,int id,int kind,ByteBuffer data);
    public static void start(ModelFeatureRenderer.Submit<?> s) {
        if(!world)return;
        fallback++;
        var r=s.renderType();
        if(r.format()!=DefaultVertexFormat.ENTITY||r.primitiveTopology()!=PrimitiveTopology.QUADS
           ||r.isOutline()||s.sheetedDecalPose()!=null)return;
        var state=((RenderStateAccess)r).vescrylState();
        Object sampler=((TextureMapAccess)(Object)state).vescrylTextures().get("Sampler0");
        if(!(sampler instanceof BindingAccess tex))return;
        if(s.state() instanceof EntityRenderState es && es.entityType!=null){
            var type=BuiltInRegistries.ENTITY_TYPE.getKey(es.entityType);
            id=ids.getOrDefault(Climate.ON && !type.getNamespace().equals("minecraft")?type.toString():type.getPath(),-1);
            kind=r.hasBlending()?1:0;
        }else{
            BlockEntityRenderState bs=s.state() instanceof BlockEntityRenderState b?b:owners.get(s);
            if(bs==null||bs.blockPos==null)return;
            id=High.blockId(Minecraft.getInstance().level.getBlockState(bs.blockPos));
            kind=2;
        }
        var gl=Minecraft.getInstance().getTextureManager().getTexture(tex.vescrylLocation()).getTexture();
        if(!(gl instanceof GlTexture t)||t.glId()==0)return;
        texture=t.glId();
        builder=new BufferBuilder(storage,r.primitiveTopology(),r.format());
        fallback--;
    }
    public static void finish(){
        if(builder==null)return;
        try(var data=builder.build()){
            if(data==null)return;
            ByteBuffer b=data.vertexBuffer();
            if(submit(texture,id,kind,b.remaining()==b.capacity()?b:b.slice())!=0)
                throw new IllegalStateException("model submission");
        } finally {builder=null;storage.clear();}
    }
    public static void close(){storage.close();}
}
