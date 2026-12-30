// SPDX-License-Identifier: MPL-2.0
import jdk.jfr.consumer.*;
import java.nio.file.Path;
import java.util.*;

/** Rank weighted JVM allocation samples. Run outside measured trials. */
class Allocation {
    public static void main(String[] args) throws Exception {
        var weights = new HashMap<String,Long>();
        long total = 0;
        try (var file = new RecordingFile(Path.of(args[0]))) {
            while (file.hasMoreEvents()) {
                var event = file.readEvent();
                if (!event.getEventType().getName().equals("jdk.ObjectAllocationSample")
                        || !"Render thread".equals(event.getThread().getJavaName())) continue;
                String key = event.getClass("objectClass").getName().replaceAll(".*[.]","")+" ";
                int i = 0;
                if (event.getStackTrace()!=null) for (var frame:event.getStackTrace().getFrames()) {
                    var method = frame.getMethod();
                    String cls = method.getType().getName();
                    if (cls.startsWith("net.minecraft.") || cls.startsWith("com.mojang.")) {
                        key += cls.replaceAll(".*[.]","")+"."+method.getName()+"@"+frame.getLineNumber()+" ";
                        if (++i==3) break;
                    }
                }
                long n = event.getLong("weight");
                total += n;
                weights.merge(key,n,Long::sum);
            }
        }
        final long all = total;
        weights.entrySet().stream().sorted(Map.Entry.<String,Long>comparingByValue().reversed())
            .limit(16).forEach(e->System.out.printf(Locale.ROOT,"%4.1f%% %s%n",100.*e.getValue()/all,e.getKey().strip()));
    }
}
