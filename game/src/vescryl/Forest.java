// SPDX-License-Identifier: MPL-2.0
package vescryl;

import com.mojang.renderpearl.backend.opengl.GlTexture;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.client.Minecraft;
import static org.lwjgl.opengl.GL45.*;

/** Fixed 1080p lab pass, run after world/UI rendering and before presentation.
 * Use our own VAO, texture and framebuffer. Restore the GL state the engine tracks. */
public final class Forest {
    public static int draws;
    private static int vao, program, source, target, fbo, width, height;
    private static final ByteBuffer mask=ByteBuffer.allocateDirect(4);
    private static int shader(int kind,String src) {
        int shader=glCreateShader(kind);
        glShaderSource(shader,src);
        glCompileShader(shader);
        if (glGetShaderi(shader,GL_COMPILE_STATUS)!=GL_TRUE)
            throw new IllegalStateException(glGetShaderInfoLog(shader));
        return shader;
    }
    private static void init() throws IOException {
        String pack=System.getProperty("vescryl.finalPack");
        int vs,fs;
        if (pack!=null) {
            var src=new FinalPack().load(Path.of(pack));
            vs=shader(GL_VERTEX_SHADER,src.vertex());
            fs=shader(GL_FRAGMENT_SHADER,src.fragment());
        } else {
            var effect=Files.readString(Path.of("forest.glsl"));
            vs=shader(GL_VERTEX_SHADER,"""
                #version 450 core
                void main(){
                    gl_Position=vec4(gl_VertexID==1?3.0:-1.0,gl_VertexID==2?3.0:-1.0,0.0,1.0);
                }
                """);
            fs=shader(GL_FRAGMENT_SHADER,"""
                #version 450 core
                layout(binding=0) uniform sampler2D colortex0;
                layout(location=0) out vec4 frag;
                """+effect+"\nvoid main(){ frag=vec4(forest(ivec2(gl_FragCoord.xy)),1.0); }");
        }
        program=glCreateProgram();
        glAttachShader(program,vs); glAttachShader(program,fs);
        glLinkProgram(program);
        glDeleteShader(vs); glDeleteShader(fs);
        if (glGetProgrami(program,GL_LINK_STATUS)!=GL_TRUE)
            throw new IllegalStateException(glGetProgramInfoLog(program));
        if (pack!=null) {
            int sampler=glGetUniformLocation(program,"colortex0");
            if (sampler<0) throw new IllegalStateException("missing colortex0");
            glProgramUniform1i(program,sampler,0);
            for (int i=0;i<glGetProgrami(program,GL_ACTIVE_UNIFORMS);i++)
                if (!"colortex0".equals(glGetActiveUniformName(program,i)))
                    throw new IllegalArgumentException("pack needs additional Iris uniforms");
            System.out.println("LAB final_pack="+pack+" linked=true");
        }
        vao=glCreateVertexArrays(); fbo=glCreateFramebuffers();
    }
    private static final int[] caps={GL_DEPTH_TEST,GL_BLEND,GL_SCISSOR_TEST,GL_STENCIL_TEST,GL_CULL_FACE,GL_FRAMEBUFFER_SRGB};
    private static final int[] oldView=new int[4];
    public static void draw() {
        var mc=Minecraft.getInstance();
        if (mc.level==null || mc.player==null) return;
        var main=mc.gameRenderer.mainRenderTarget();
        int tex=((GlTexture)main.getColorTexture()).glId();
        if (program==0) try { init(); } catch (IOException e) { throw new UncheckedIOException(e); }
        if (tex!=target || width!=main.width || height!=main.height) {
            target=tex; width=main.width; height=main.height;
            if (source!=0) glDeleteTextures(source);
            source=glCreateTextures(GL_TEXTURE_2D);
            int format=glGetTextureLevelParameteri(tex,0,GL_TEXTURE_INTERNAL_FORMAT);
            glTextureStorage2D(source,1,format,width,height);
            glTextureParameteri(source,GL_TEXTURE_MIN_FILTER,GL_NEAREST);
            glTextureParameteri(source,GL_TEXTURE_MAG_FILTER,GL_NEAREST);
            glNamedFramebufferTexture(fbo,GL_COLOR_ATTACHMENT0,tex,0);
            if (glCheckNamedFramebufferStatus(fbo,GL_FRAMEBUFFER)!=GL_FRAMEBUFFER_COMPLETE)
                throw new IllegalStateException("postprocess framebuffer incomplete");
        }
        int oldProgram=glGetInteger(GL_CURRENT_PROGRAM),oldVao=glGetInteger(GL_VERTEX_ARRAY_BINDING);
        int oldFbo=glGetInteger(GL_DRAW_FRAMEBUFFER_BINDING),unit=glGetInteger(GL_ACTIVE_TEXTURE);
        glActiveTexture(GL_TEXTURE0);
        int oldTex=glGetInteger(GL_TEXTURE_BINDING_2D),sampler=glGetInteger(GL_SAMPLER_BINDING);
        glGetIntegerv(GL_VIEWPORT,oldView);
        glGetBooleanv(GL_COLOR_WRITEMASK,mask);
        int flags=0;
        for (int i=0;i<caps.length;i++) if (glIsEnabled(caps[i])) {
            flags|=1<<i; glDisable(caps[i]);
        }
        glColorMask(true,true,true,true);
        glCopyImageSubData(tex,GL_TEXTURE_2D,0,0,0,0,source,GL_TEXTURE_2D,0,0,0,0,width,height,1);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,fbo);
        glViewport(0,0,width,height);
        glBindTexture(GL_TEXTURE_2D,source); glBindSampler(0,0);
        glBindVertexArray(vao); glUseProgram(program);
        glDrawArrays(GL_TRIANGLES,0,3);
        glUseProgram(oldProgram); glBindVertexArray(oldVao);
        glBindTexture(GL_TEXTURE_2D,oldTex); glBindSampler(0,sampler);
        glActiveTexture(unit);
        glBindFramebuffer(GL_DRAW_FRAMEBUFFER,oldFbo);
        glViewport(oldView[0],oldView[1],oldView[2],oldView[3]);
        glColorMask(mask.get(0)!=0,mask.get(1)!=0,mask.get(2)!=0,mask.get(3)!=0);
        for (int i=0;i<caps.length;i++) if ((flags&(1<<i))!=0) glEnable(caps[i]);
        draws++;
    }
    // Read back just once at the end of warm-up, outside both measured spans.
    public static int changed(ByteBuffer pixels) {
        if (source==0) return 0;
        var input=ByteBuffer.allocateDirect(pixels.capacity());
        glGetTextureImage(source,0,GL_RGBA,GL_UNSIGNED_BYTE,input);
        int changed=0;
        for (int i=0;i<input.capacity();i+=4*73)
            if (((input.getInt(i)^pixels.getInt(i))&0xffffff00)!=0) changed++;
        if (changed<100 || glGetError()!=GL_NO_ERROR)
            throw new IllegalStateException("invalid postprocess output");
        return changed;
    }
}
