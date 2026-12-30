// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.*;
import java.lang.management.ManagementFactory;
import java.util.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.MoverType;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import org.lwjgl.sdl.SDLVideo;

/** Fixed 20 Hz spectator route. Only the initial placement is a server teleport.
 * Vanilla interpolation, sendChanges, chunk streaming and rendering stay active. */
public final class Flight {
    public static int loaded,drops;
    private static final int PERIOD=480, TICKS=PERIOD*Integer.getInteger("vescryl.laps",2);
    private static final long SEC=1_000_000_000L;
    private static final long[] frames=new long[360000], time=new long[TICKS+1];
    private static final double[] xs=new double[TICKS+1],ys=new double[TICKS+1],zs=new double[TICKS+1];
    private static final int[] arrivals=new int[TICKS+1], evictions=new int[TICKS+1], builds=new int[TICKS+1], rendered=new int[TICKS+1];
    private static int phase,tick,n,initialDraws,initialLoaded,initialDrop,missing,initialChunks;
    private static long uptime;
    private static long start,last,gcTime,gcCount,heap;
    private static final StringBuilder report=new StringBuilder();
    private static final com.sun.management.ThreadMXBean VM=ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
    private static double travel,camTravel,maxStep;
    private static Vec3 lastCam;
    private static boolean hidden;
    private static final boolean diagnostics=Boolean.getBoolean("vescryl.compat");
    private static int lastSample=-1,holdTicks;
    private static boolean landmark(){return tick>=240 && tick%120==0 && lastSample!=tick;}
    // Captures block the render thread. Diagnostic flights are not FPS runs.
    private static void environment(Minecraft mc,int t) {
        if (lastSample==t) return;
        lastSample=t;
        var gr=mc.gameRenderer;
        var state=gr.gameRenderState().levelRenderState;
        var f=state.cameraRenderState.fogData.color;
        var sky=state.skyRenderState.skyColor;
        System.out.println("LAB environment tick="+t+" gamma="+mc.options.gamma().get()
            +" fog="+f.x()+","+f.y()+","+f.z()+" sky="+sky.x()+","+sky.y()+","+sky.z()
            +" moon="+state.skyRenderState.moonPhase+" medium="+state.cameraRenderState.fogType
            +" camera="+gr.mainCamera().position());
        SceneAudit.sample(t);
        if(t>0 && t<TICKS) Trial.sampleTarget(mc,"at"+t);
    }
    private static Class<?> screenClass;
    private static void log(String line) {
        System.out.println("LAB "+line);
        report.append(line).append('\n');
    }
    private static long gc(boolean ms) {
        long r=0;
        for (var b:ManagementFactory.getGarbageCollectorMXBeans())
            r+=ms?b.getCollectionTime():b.getCollectionCount();
        return r;
    }
    private static void snapshot(LocalPlayer p) {
        xs[tick]=p.getX();ys[tick]=p.getY();zs[tick]=p.getZ();
        arrivals[tick]=loaded-initialLoaded;evictions[tick]=drops-initialDrop;
        builds[tick]=Trial.compiled.intValue();rendered[tick]=n;
        time[tick]=System.nanoTime()-start;
    }
    public static void step(LocalPlayer p) {
        if (phase!=2) return;
        if (diagnostics && landmark()) {
            // Settle at identical poses even when multiple player ticks share a frame.
            p.setDeltaMovement(Vec3.ZERO);
            holdTicks++;
            return;
        }
        if (tick>=TICKS) return;
        if (!p.isSpectator()) throw new IllegalStateException("spectator mode required");
        double a=(++tick)*2*Math.PI/PERIOD;
        double x=96+96*(1-Math.cos(a)), y=122+9*Math.sin(2*a), z=32+96*Math.sin(a);
        Vec3 delta=new Vec3(x-p.getX(),y-p.getY(),z-p.getZ());
        maxStep=Math.max(maxStep,delta.length());
        if (maxStep>1.5) throw new IllegalStateException("route drift "+maxStep);
        p.setDeltaMovement(Vec3.ZERO);
        p.move(MoverType.SELF,delta);
        p.setYRot((float)(-360.0*tick/PERIOD)); p.setXRot((float)(27+7*Math.sin(a)));
        if (p.distanceToSqr(x,y,z)>1e-8) throw new IllegalStateException("obstructed spectator");
        travel+=delta.length();
        if (Minecraft.getInstance().level.getChunkSource().getChunk((int)Math.floor(x/16),(int)Math.floor(z/16),ChunkStatus.FULL,false)==null) missing++;
        if(Climate.ON) Climate.advance(Minecraft.getInstance(),tick);
        if(ContentCheck.ON && tick<PERIOD && tick%60==0) ContentCheck.visit(Minecraft.getInstance(),tick/60);
        snapshot(p);
    }
    public static void frame(Minecraft mc) {
        Readbacks.drain();
        if(Boolean.getBoolean("vescryl.azure") && phase==0 && mc.gui.screen()!=null && screenClass!=mc.gui.screen().getClass()){screenClass=mc.gui.screen().getClass();System.out.println("LAB startup_screen="+screenClass);}
        if (!hidden) { hidden=SDLVideo.SDL_HideWindow(mc.getWindow().handle()); log("windowHidden="+hidden); }
        if (phase==3) return;
        Budget.update();
        long now=System.nanoTime();
        if (mc.level==null || mc.player==null || mc.gui.screen()!=null || mc.gui.overlay()!=null || Trial.draws<1) {
            if (phase==2) throw new IllegalStateException("flight interrupted");
            return;
        }
        if (phase==2 && mc.getFramerateLimitTracker().getFramerateLimit()<260)
            throw new IllegalStateException("frame limit engaged in flight");
        if (phase<2) {
            if (mc.player.distanceToSqr(96,122,32)>.01) return;
            if (phase==0) {
                if(Boolean.getBoolean("vescryl.contentProbe"))ContentProbe.place(mc);
                if (Climate.ON && Boolean.getBoolean("vescryl.v13")) Climate.advance(mc,0);
                phase=1; start=now; log("warmup");
            }
            long warm=Boolean.getBoolean("vescryl.fml")?18:12;
            if (High.ON && now-start>=(warm-3)*SEC && !High.ready()) {High.arm();return;}
            if (now-start<warm*SEC) return;
            if (High.ON) High.reset();
            if (ContentCheck.ON) ContentCheck.load(mc);
            Trial.verifyShaders(); Trial.sampleTarget(mc);
            if(diagnostics)environment(mc,0);
            var window=mc.getWindow();
            log("scene size="+window.getWidth()+"x"+window.getHeight()+" distance="+mc.options.renderDistance().get()
                +" cap="+mc.getFramerateLimitTracker().getFramerateLimit()+" vsync="+mc.options.enableVsync().get()+" yaw="+mc.player.getYRot()+" pitch="+mc.player.getXRot());
            initialDraws=Trial.draws;
            initialLoaded=loaded; initialDrop=drops; initialChunks=mc.level.getChunkSource().getLoadedChunksCount();
            Trial.compiled.reset(); Trial.calls.reset(); Trial.hidden.reset(); Forest.draws=0;
            Metrics.reset(); Pipeline.reset(); RustPool.begin(); Budget.beginRun();
            gcTime=gc(true);gcCount=gc(false);
            lastCam=mc.gameRenderer.mainCamera().position();
            if(Movie.ON)Movie.start();
            log("flight_start");
            uptime=ManagementFactory.getRuntimeMXBean().getUptime();
            heap=VM.getCurrentThreadAllocatedBytes();
            start=last=System.nanoTime(); phase=2;
            if(Climate.ON) Climate.advance(mc,0);
            snapshot(mc.player);
            return;
        }
        frames[n++]=now-last;last=now;
        var cam=mc.gameRenderer.mainCamera().position();
        if(Movie.ON)Movie.grab(mc,cam,n,now-start);
        camTravel+=cam.distanceTo(lastCam); lastCam=cam;
        if(diagnostics && landmark()){
            if(holdTicks<2)return;
            environment(mc,tick);
            holdTicks=0;
        }
        if (tick<TICKS) return;
        long bytes=VM.getCurrentThreadAllocatedBytes()-heap;
        int worldDraws=Trial.draws-initialDraws;
        if (worldDraws!=n || mc.player.distanceToSqr(96,122,32)>.01 || camTravel<travel*.95)
            throw new IllegalStateException("invalid world frames or camera distance "+worldDraws+" "+n+" "+camTravel);
        if(ContentCheck.ON) ContentCheck.report();
        log("measurement start_ms="+uptime+" end_ms="+ManagementFactory.getRuntimeMXBean().getUptime());
        if(Movie.ON)Movie.end();
        if (High.ON) High.check(n);
        log("flight frames="+n+" draws="+worldDraws+" ns="+(now-start)+" ticks="+tick+" loaded="+(loaded-initialLoaded)
            +" drops="+(drops-initialDrop)+" start_chunks="+initialChunks+" end_chunks="+mc.level.getChunkSource().getLoadedChunksCount()
            +" missing="+missing+" travel_mm="+Math.round(1000*travel)+" camera_mm="+Math.round(1000*camTravel)
            +" max_step_mm="+Math.round(maxStep*1000)+" compiled="+Trial.compiled.sum()+" calls="+Trial.calls.sum()
            +" hidden="+Trial.hidden.sum()+" post_draws="+Forest.draws+" main_bytes="+bytes
            +" gc_count="+(gc(false)-gcCount)+" gc_ms="+(gc(true)-gcTime)+Metrics.report()+Pipeline.report()+RustPool.stats()+Budget.stats()+(High.ON?High.stats():""));
        Trial.verifyShaders();
        if(Climate.ON) Trial.sampleTarget(mc,"end");
        try {
            try (var out=new DataOutputStream(new BufferedOutputStream(new FileOutputStream("flight.bin")))) {
                for (int k=0;k<n;k++) out.writeLong(frames[k]);
            }
            try (var csv=new PrintWriter("path.csv")) {
                csv.println("tick,x,y,z,ns,frames,received,evicted,compiled");
                for (int i=0;i<=tick;i++) csv.println(i+","+xs[i]+","+ys[i]+","+zs[i]+","+time[i]+","+rendered[i]+","+arrivals[i]+","+evictions[i]+","+builds[i]);
            }
            if(Climate.ON) Climate.export(tick);
            log("finished");
            try (var out=new PrintWriter("report.txt")) { out.print(report); }
        } catch(IOException e) { throw new UncheckedIOException(e); }
        phase=3; mc.stop();
    }
}
