// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.util.concurrent.atomic.LongAdder;

public final class Metrics {
    static final LongAdder hits=new LongAdder(), seeds=new LongAdder(), partial=new LongAdder();
    static final LongAdder writes=new LongAdder(), stale=new LongAdder();
    static final LongAdder quads=new LongAdder(), batches=new LongAdder(), emitNs=new LongAdder();
    public static long reused, created, commandsReused, commandsCreated;

    public static void reset() {
        hits.reset(); seeds.reset(); partial.reset(); writes.reset(); stale.reset();
        batches.reset(); quads.reset(); emitNs.reset();
        reused=created=commandsReused=commandsCreated=0;
    }
    public static String report() {
        return " seeds="+seeds.sum()+" hits="+hits.sum()+" edits="+writes.sum()+" patches="+partial.sum()
            +" stale="+stale.sum()+" quads="+quads.sum()+" batches="+batches.sum()+" emit_ns="+emitNs.sum()
            +" reused="+reused+" created="+created
            +" cmd_reused="+commandsReused+" cmd_created="+commandsCreated;
    }
}
