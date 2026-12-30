// SPDX-License-Identifier: MPL-2.0
package vescryl;
import java.io.*;
import java.nio.channels.FileChannel;
import java.nio.file.*;
import net.minecraft.client.Minecraft;
import net.minecraft.world.phys.Vec3;
import com.mojang.renderpearl.backend.opengl.GlTexture;
import static org.lwjgl.opengl.GL45.*;

/** Dedicated recording flights only. Read the final Minecraft framebuffer into
 * a ring of pack buffers so GPU readback can run several captures ahead. */
final class Movie {
    static final boolean ON=Boolean.getBoolean("vescryl.movie");
    private static final int BYTES=1920*1080*4, FPS=60;
    private static final int[] ids=new int[6];
    private static FileChannel out;
    private static PrintWriter trace;
    private static int submitted,drained;
    private static long next;
    static void start(){
        try {
            out=FileChannel.open(Path.of("movie.rgba"),StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE);
            trace=new PrintWriter("movie.csv");
            trace.println("index,n,elapsed_ns,x,y,z");
        } catch(IOException e){throw new UncheckedIOException(e);}
        glCreateBuffers(ids);
        for(int id:ids)glNamedBufferData(id,BYTES,GL_STREAM_READ);
    }
    private static void write(){
        int id=ids[drained%ids.length];
        var bytes=glMapNamedBufferRange(id,0,BYTES,GL_MAP_READ_BIT);
        if(bytes==null)throw new IllegalStateException("PBO mapping failed");
        try {
            while(bytes.hasRemaining())out.write(bytes);
        } catch(IOException e){throw new UncheckedIOException(e);}
        finally {if(!glUnmapNamedBuffer(id))throw new IllegalStateException("invalid PBO");}
        drained++;
    }
    static void grab(Minecraft mc,Vec3 cam,int n,long ns){
        if(ns*FPS<next*1_000_000_000L)return;
        next=ns*FPS/1_000_000_000L+1;
        var target=mc.gameRenderer.mainRenderTarget();
        if(target.width!=1920||target.height!=1080)throw new IllegalStateException("size changed");
        var tex=(GlTexture)target.getColorTexture();
        if(submitted-drained==ids.length)write();
        int saved=glGetInteger(GL_PIXEL_PACK_BUFFER_BINDING);
        glBindBuffer(GL_PIXEL_PACK_BUFFER,ids[submitted%ids.length]);
        glGetTextureImage(tex.glId(),0,GL_RGBA,GL_UNSIGNED_BYTE,BYTES,0L);
        glBindBuffer(GL_PIXEL_PACK_BUFFER,saved);
        trace.println(submitted+","+n+","+ns+","+cam.x+","+cam.y+","+cam.z);
        submitted++;
    }
    static void end(){
        while(drained<submitted)write();
        glDeleteBuffers(ids);
        trace.close();
        if(trace.checkError())throw new IllegalStateException("incomplete movie trace");
        try {out.close();}catch(IOException e){throw new UncheckedIOException(e);}
        System.out.println("LAB captured="+submitted);
    }
}
