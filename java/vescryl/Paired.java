// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.lang.management.ManagementFactory;
import java.util.Arrays;
import java.util.Locale;
import java.util.SplittableRandom;
import java.util.function.IntSupplier;

/** Alternate paths within one JVM. Timers include scheduling delays. */
public final class Paired {
    static volatile int sink;

    private record Path(String name, IntSupplier op, long[] times) {
        Path(String name, IntSupplier op, int samples) { this(name, op, new long[samples]); }

        void report(int sections) {
            Arrays.sort(times);
            System.out.printf(Locale.ROOT, "%d,%s,%d,%.3f,%.3f,%.3f,%.3f%n", sections, name,
                    times.length, pct(.5), pct(.95), pct(.99), pct(1.0));
        }

        double pct(double fraction) {
            return times[(int)Math.ceil(times.length * fraction) - 1] / 1e3;
        }
    }

    static long collections() {
        return ManagementFactory.getGarbageCollectorMXBeans().stream()
                .mapToLong(b -> Math.max(0, b.getCollectionCount())).sum();
    }

    static void measure(int sections, int samples) {
        Frames f = new Frames();
        f.sections = sections;
        f.setup();
        try {
            // Warm both Java branches before measuring even very large batches.
            if (sections == 1) {
                for (int k=0; k<16000; k++) {
                    sink = f.javaHeap();
                    sink = f.jniPerCell();
                }
            }
            Path[] paths = {
                new Path("javaCopy", f::javaCopy, samples),
                new Path("packOnly", f::packOnly, samples),
                new Path("javaHeap", f::javaHeap, samples),
                new Path("jniPerCell", f::jniPerCell, samples),
                new Path("copyRoundTrip", f::copyRoundTrip, samples),
                new Path("rustDirect", f::rustDirect, samples),
                new Path("rustPerSection", f::rustPerSection, samples),
                new Path("rustStaged", f::rustStaged, samples),
                new Path("rustArrays", f::rustArrays, samples),
                new Path("javaParallel", f::javaParallel, samples),
                new Path("rustParallel", f::rustParallel, samples),
                new Path("rustStagedParallel", f::rustStagedParallel, samples),
                new Path("rustArraysParallel", f::rustArraysParallel, samples)
            };
            Path[] shuffled = paths.clone();
            SplittableRandom order = new SplittableRandom(0x5eed);
            long startGc = 0;
            for (int i = -Math.max(128, 2048 / sections); i < samples; i++) {
                if (i == 0) startGc = collections();
                for (int k = shuffled.length; k > 1; k--) {
                    int j = order.nextInt(k);
                    Path tmp = shuffled[k-1];
                    shuffled[k-1] = shuffled[j];
                    shuffled[j] = tmp;
                }
                for (Path path : shuffled) {
                    long start = System.nanoTime();
                    int value = path.op.getAsInt();
                    long dt = System.nanoTime() - start;
                    sink = value;
                    if (i >= 0) path.times[i] = dt;
                }
            }
            System.err.printf("%d sections, %d measured GC collections%n", sections, collections() - startGc);
            for (Path path : paths) path.report(sections);
        } finally {
            f.stop();
        }
    }

    public static void main(String[] args) {
        int samples = Integer.parseInt(args[0]);
        if (samples <= 0) throw new IllegalArgumentException("samples must be positive");
        System.out.println("sections,method,samples,p50_us,p95_us,p99_us,max_us");
        for (int n : new int[]{1,16,64}) measure(n,samples);
    }
}
