// SPDX-License-Identifier: MPL-2.0
package vescryl;

import com.sun.management.ThreadMXBean;
import java.io.*;
import java.lang.management.ManagementFactory;
import java.util.concurrent.atomic.LongAdder;

/** Optional diagnostic pass. CPU time excludes time descheduled by the OS. */
public final class Profile {
    private static final ThreadMXBean VM = ManagementFactory.getPlatformMXBean(ThreadMXBean.class);
    private static final ThreadLocal<Profile> LOCAL = ThreadLocal.withInitial(Profile::new);
    private static final LongAdder CPU = new LongAdder(), BYTES = new LongAdder(), TASKS = new LongAdder();
    private static final StringBuilder CSV = new StringBuilder("pulse,tasks,worker_cpu_ns,worker_heap_bytes,frames,main_cpu_ns,main_heap_bytes\n");
    private static long mainCpu, mainBytes;
    private static int frames;
    private long cpu, bytes;

    public static void start() {
        Profile m = LOCAL.get();
        m.bytes = VM.getCurrentThreadAllocatedBytes();
        m.cpu = VM.getCurrentThreadCpuTime();
        if (m.cpu<0 || m.bytes<0) throw new IllegalStateException("worker metrics unavailable");
    }
    public static void stop() {
        Profile m = LOCAL.get();
        long c = VM.getCurrentThreadCpuTime()-m.cpu, b = VM.getCurrentThreadAllocatedBytes()-m.bytes;
        CPU.add(c);
        BYTES.add(b);
        TASKS.increment();
    }
    public static void batch(int previous, int n) {
        long cpu = VM.getCurrentThreadCpuTime(), bytes = VM.getCurrentThreadAllocatedBytes();
        long work = CPU.sumThenReset(), allocated = BYTES.sumThenReset(), tasks = TASKS.sumThenReset();
        if (previous>0) CSV.append(previous).append(',').append(tasks).append(',').append(work)
            .append(',').append(allocated).append(',').append(n-frames).append(',')
            .append(cpu-mainCpu).append(',').append(bytes-mainBytes).append('\n');
        frames = n;
        mainBytes = VM.getCurrentThreadAllocatedBytes();
        mainCpu = VM.getCurrentThreadCpuTime();
    }
    public static void save() throws IOException {
        try (var out = new PrintWriter("profile.csv")) { out.print(CSV); }
    }
}
