// SPDX-License-Identifier: MPL-2.0
package vescryl;

import static org.lwjgl.opengl.GL45.*;

/** Sparse timestamp pairs. Never wait on a query result. All arms sample
 * identical points. The GPU span includes any GPU idle time within a pass. */
public final class Budget {
    private static final int[] begin=new int[8], end=new int[8];
    private static int write,read,outstanding,frame;
    private static boolean active;
    private static long last,gpu=900000,avg=1000000;
    private static int penalty,previous;
    public static int sections=2,uploads=6,bytes=1048576;
    public static long samples,gpuSum,reduced,adjustments,backend,byteTotal,sectionTotal,frames;
    public static int min=99,max;
    public static void open() {
        if (begin[0]==0) { glGenQueries(begin); glGenQueries(end); }
        if (outstanding>0 && glGetQueryObjecti(end[read],GL_QUERY_RESULT_AVAILABLE)!=0) {
            long d=glGetQueryObjectui64(end[read],GL_QUERY_RESULT)-glGetQueryObjectui64(begin[read],GL_QUERY_RESULT);
            outstanding--;
            read=(read+1)&7;
            if (d>0 && d<200_000_000L) {
                gpu=(gpu*7+d)/8;
                gpuSum+=d; samples++;
            }
        }
        active=(frame++&7)==0 && outstanding<8;
        if (active) glQueryCounter(begin[write],GL_TIMESTAMP);
    }
    public static void close() {
        if (active) {
            glQueryCounter(end[write],GL_TIMESTAMP);
            write=(write+1)&7; outstanding++; active=false;
        }
    }
    public static void update() {
        long now=System.nanoTime(),dt=now-last;
        last=now;
        if (dt<=0 || dt>250_000_000L) return;
        if (dt>Math.max(3_000_000L,avg*2)) penalty=4;
        avg=(avg*31+Math.min(16_000_000L,dt))/32;
        boolean busy=gpu*100>=avg*84;
        int target=Math.clamp((avg+480_000)/610_000,1,6);
        // Scale work per frame with elapsed time. A recent hitch or a busy
        // GPU reduces dispatch and upload pressure, but never stops progress.
        if (busy) target=Math.max(1,target-1);
        if (penalty>0) { penalty--; target=1; reduced++; }
        sections=target;
        uploads=Math.min(10,2+target*2);
        bytes=262144*Math.clamp(target+(busy?0:2),2,8);
        if (previous!=target) adjustments++;
        previous=target; frames++; byteTotal+=bytes; sectionTotal+=target;
        min=Math.min(min,target); max=Math.max(max,target);
    }
    public static void beginRun() {
        samples=gpuSum=reduced=adjustments=backend=byteTotal=sectionTotal=frames=0;
        min=99; max=0;
    }
    public static String stats() {
        return " gpu_samples="+samples+" gpu_total_ns="+gpuSum+" budget_frames="+frames
           +" min_budget="+min+" max_budget="+max+" budget_total="+sectionTotal+" budget_bytes="+byteTotal
           +" budget_changes="+adjustments+" backed_off="+reduced+" compat_calls="+backend;
    }
}
