// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.*;
import java.lang.management.ManagementFactory;
import java.util.*;
import java.util.concurrent.ConcurrentSkipListMap;
import java.util.concurrent.atomic.*;
import com.mojang.renderpearl.backend.opengl.GlTexture;
import org.lwjgl.opengl.GL45;
import java.nio.ByteBuffer;
import java.util.zip.CRC32C;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.chunk.SectionCompiler;
import net.minecraft.core.SectionPos;
import org.lwjgl.sdl.SDLVideo;

public final class Trial {
    private static final boolean SHADER=Boolean.getBoolean("vescryl.rustShader");
    private static final boolean MOTION = Boolean.getBoolean("vescryl.motion");
    private static int motionBase=-1;
    private static final boolean EDITS = Boolean.getBoolean("vescryl.edits");
    private static final boolean PROFILE = Boolean.getBoolean("vescryl.profile");
    public static final boolean CHECK = Boolean.getBoolean("vescryl.check");
    public static final LongAdder compiled = new LongAdder();
    public static final LongAdder calls = new LongAdder(), hidden = new LongAdder();
    public static final LongAdder packNs = new LongAdder(), nativeNs = new LongAdder();
    public static int draws;
    private static final AtomicLong latest = new AtomicLong();
    private static long pulseStart, previousCount;
    private static final long[] latency = new long[12], counts = new long[12];

    public static void complete() {
        compiled.increment();
        latest.accumulateAndGet(System.nanoTime(), Math::max);
    }

    static void verifyShaders() {
        String pack=System.getProperty("vescryl.iris");
        if (pack==null) return;
        try {
            Class<?> api=Class.forName("net.irisshaders.iris.api.v0.IrisApi");
            Object iris=api.getMethod("getInstance").invoke(null);
            boolean active=(boolean)api.getMethod("isShaderPackInUse").invoke(iris);
            String name=(String)Class.forName("net.irisshaders.iris.Iris").getMethod("getCurrentPackName").invoke(null);
            if (!active || !pack.equals(name)) throw new IllegalStateException("Iris inactive or wrong pack "+name);
            log("iris_pack="+name+" active="+active);
        } catch (ReflectiveOperationException e) { throw new IllegalStateException(e); }
    }
    static void sampleTarget(Minecraft mc) {sampleTarget(mc,"probe");}
    static void sampleTarget(Minecraft mc,String name) {
        var target = mc.gameRenderer.mainRenderTarget();
        var gl = (GlTexture)target.getColorTexture();
        var pixels = ByteBuffer.allocateDirect(target.width*target.height*4);
        // Third-party item atlases leave e.g. PACK_ROW_LENGTH=224. Preserve caller
        // state, but never let atlas strides overlap rows in a full-resolution read.
        int[] keys={GL45.GL_PACK_ROW_LENGTH,GL45.GL_PACK_SKIP_ROWS,GL45.GL_PACK_SKIP_PIXELS,GL45.GL_PACK_ALIGNMENT};
        int[] saved=Arrays.stream(keys).map(GL45::glGetInteger).toArray();
        int buffer=GL45.glGetInteger(GL45.GL_PIXEL_PACK_BUFFER_BINDING);
        try {
            GL45.glBindBuffer(GL45.GL_PIXEL_PACK_BUFFER,0);
            for(int key:keys) GL45.glPixelStorei(key,key==GL45.GL_PACK_ALIGNMENT?1:0);
            GL45.glGetTextureImage(gl.glId(),0,GL45.GL_RGBA,GL45.GL_UNSIGNED_BYTE,pixels);
        } finally {
            for(int i=0;i<keys.length;i++) GL45.glPixelStorei(keys[i],saved[i]);
            GL45.glBindBuffer(GL45.GL_PIXEL_PACK_BUFFER,buffer);
        }
        log("readback="+name+" source_stride="+saved[0]+" width="+target.width);
        if (System.getenv("LAB_CHECK_IMAGE")!=null) {
            try (var out=new java.io.FileOutputStream(name+".rgba")) {
                var copy=pixels.duplicate();
                while (copy.hasRemaining()) out.getChannel().write(copy);
            } catch (IOException e) {throw new UncheckedIOException(e);}
        }
        // Dark scenes need more than four bits per channel to distinguish black from real detail.
        var colors = new BitSet(1<<18);
        for (int i=0;i<pixels.capacity();i+=4*73) {
            int rgb = pixels.getInt(i);
            colors.set(((rgb>>>14)&0x3f000)|((rgb>>>12)&0xfc0)|((rgb>>>10)&63));
        }
        log("target="+target.width+"x"+target.height+" sampled_colors="+colors.cardinality()+" changed_rgb="+(SHADER?RustShader.changed:Forest.changed(pixels)));
        if (colors.cardinality()<32) throw new IllegalStateException("blank render target");
    }
    private static final Map<String,String> meshes = new ConcurrentSkipListMap<>();
    private static final long SEC = 1_000_000_000L;
    private static final long WARMUP = (CHECK?8:PROFILE&&!EDITS?10:15)*SEC;
    private static final long IDLE = (CHECK || (PROFILE&&!EDITS)?2:10)*SEC, REBUILD = (CHECK?4:12)*SEC;
    private static int warmed;
    private static final long[] delta = new long[200000];
    private static int phase, n, renders, pulses;
    private static long start, last, status, gcMs, gcCount;
    private static boolean hiddenWindow;
    private static final StringBuilder report = new StringBuilder();

    public static void checkMesh(SectionPos pos, SectionCompiler.Results result) {
        // Only used in separate validation runs. No vertex data leaves the client.
        var layers = new TreeMap<String,String>();
        result.renderedLayers.forEach((type,mesh) -> {
            var crc = new CRC32C();
            var bytes = mesh.vertexBuffer().duplicate();
            int size = bytes.remaining();
            crc.update(bytes);
            layers.put(type.name(),size+"@"+crc.getValue());
        });
        meshes.put(pos.x()+","+pos.y()+","+pos.z(),layers.toString());
    }

    private static void log(String msg) {
        System.out.println("LAB "+msg);
        report.append(msg).append('\n');
    }
    private static long gc(boolean ms) {
        long sum = 0;
        for (var bean : ManagementFactory.getGarbageCollectorMXBeans())
            sum += ms ? bean.getCollectionTime() : bean.getCollectionCount();
        return sum;
    }
    private static void begin(int next) {
        phase = next;
        n = pulses = 0;
        renders = draws; Forest.draws=0;
        if (SHADER) RustShader.reset();
        Metrics.reset(); Pipeline.reset();
        compiled.reset(); calls.reset(); hidden.reset(); packNs.reset(); nativeNs.reset();
        gcMs = gc(true); gcCount = gc(false);
        start = last = System.nanoTime();
    }
    private static void save(String name, long now) throws IOException {
        log(name+" frames="+n+" draws="+(draws-renders)+" ns="+(now-start)+" pulses="+pulses
            +" compiled="+compiled.sum()+" calls="+calls.sum()+" hidden="+hidden.sum()
            +" pack_ns="+packNs.sum()+" jni_ns="+nativeNs.sum()+" gc_count="+(gc(false)-gcCount)
            +" gc_ms="+(gc(true)-gcMs)+Metrics.report()+Pipeline.report()+(SHADER?RustShader.report(n):" post_draws="+Forest.draws));
        if (n!=draws-renders || n<1) throw new IllegalStateException("invalid world frame count");
        try (var out = new DataOutputStream(new BufferedOutputStream(new FileOutputStream(name+".bin")))) {
            for (int k=0;k<n;k++) out.writeLong(delta[k]);
        }
    }
    private static void recordBatch() {
        if (pulses==0) return;
        long count = compiled.sum();
        counts[pulses-1] = count-previousCount;
        previousCount = count;
        if (Pipeline.latest>pulseStart) Pipeline.submitTimes[pulses-1]=Pipeline.latest-pulseStart;
        latency[pulses-1] = latest.get()-pulseStart;
    }
    private static void pulse(Minecraft mc) {
        recordBatch();
        if (PROFILE) Profile.batch(pulses,n);
        if (CHECK && EDITS)
            log("edit_mesh_"+pulses+"="+meshes.get("6,4,5"));
        pulseStart = System.nanoTime();
        if (EDITS) Edits.apply(mc,pulses);
        // Section coordinates, inclusive. The spectator faces south (+z).
        mc.level.setSectionRangeDirty(-1,2,2,13,6,10);
        pulses++;
    }
    public static void frame(Minecraft mc) {
        if (!hiddenWindow) {
            hiddenWindow = SDLVideo.SDL_HideWindow(mc.getWindow().handle());
            log("windowHidden="+hiddenWindow);
        }
        long now = System.nanoTime();
        if (phase==3) return;
        if (MOTION && phase==0 && start!=0 && motionBase<0 && mc.player!=null
                && mc.player.distanceToSqr(109,105,32)<.01) {
            motionBase=Pipeline.motion;
            mc.level.setSectionRangeDirty(-1,2,2,13,6,10);
            log("camera_moved="+mc.player.position());
        }
        if (mc.player==null || mc.level==null || mc.gui.screen()!=null || mc.gui.overlay()!=null
                || mc.player.distanceToSqr(96,105,32)>.01 || draws==0) {
            if (phase>0) throw new IllegalStateException("scene changed");
            if (now-status>3*SEC) {
                log("waiting screen="+mc.gui.screen()+" player="+(mc.player==null?"none":mc.player.position())+" draws="+draws);
                status=now;
            }
            return;
        }
        try {
            if (phase==0) {
                if (start==0) { start=now; log("warmup"); }
                if (EDITS && !CHECK && warmed<4 && now-start>=(4+2*warmed)*SEC) {
                    mc.level.setSectionRangeDirty(-1,2,2,13,6,10);
                    warmed++;
                }
                if (SHADER && RustShader.changed<0 && now-start>=WARMUP-2*SEC) {
                    RustShader.probe=true;
                    return;
                }
                if (now-start<WARMUP) return;
                if (MOTION) {
                    if (motionBase<0 || Pipeline.motion<=motionBase) throw new IllegalStateException("no motion scheduling");
                    log("moving_priority_frames="+(Pipeline.motion-motionBase));
                }
                verifyShaders();
                sampleTarget(mc);
                if (EDITS) log("edit_signature="+Edits.prepare(mc));
                log("scene size="+mc.getWindow().getWidth()+"x"+mc.getWindow().getHeight()
                    +" cap="+mc.getFramerateLimitTracker().getFramerateLimit()
                    +" vsync="+mc.options.enableVsync().get()+" distance="+mc.options.renderDistance().get()
                    +" pos="+mc.player.position()+" yaw="+mc.player.getYRot()+" pitch="+mc.player.getXRot()
                    +" sections="+mc.levelExtractor.sectionStatistics()+" compiled="+compiled.sum()+" calls="+calls.sum());
                begin(1);
                return;
            }
            delta[n++]=now-last;
            last=now;
            if (phase==1 && now-start>=IDLE) {
                save("static",now);
                begin(2);
                pulse(mc);
            } else if (phase==2) {
                if (now-start>=REBUILD) {
                    recordBatch();
                    if (PROFILE) { Profile.batch(pulses,n); Profile.save(); }
                    save("rebuild",now);
                    if (CHECK && EDITS) log("edit_mesh_"+pulses+"="+meshes.get("6,4,5"));
                    log("completion_ns="+Arrays.toString(latency));
                    log("submission_ns="+Arrays.toString(Pipeline.submitTimes));
                    log("task_counts="+Arrays.toString(counts));
                    if (CHECK) try (var out = new PrintWriter("mesh.txt")) {
                        meshes.forEach((key,value)->out.println(key+" "+value));
                    }
                    verifyShaders();
                    log("end sections="+mc.levelExtractor.sectionStatistics());
                    log("finished");
                    try (var out = new PrintWriter("report.txt")) { out.print(report); }
                    phase=3;
                    mc.stop();
                } else if (now-start>=pulses*SEC) pulse(mc);
            }
        } catch (IOException e) { throw new UncheckedIOException(e); }
    }
}
