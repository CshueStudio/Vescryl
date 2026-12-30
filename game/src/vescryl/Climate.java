// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.*;
import java.util.Map;
import net.minecraft.client.Minecraft;
import net.minecraft.world.attribute.EnvironmentAttributes;
import net.minecraft.world.clock.ClockNetworkState;
import net.minecraft.world.clock.WorldClocks;

/** Drive both rendering paths through the local world's clock and rain state.
 * Collect readings without disk I/O while timed. */
public final class Climate {
    public static final boolean ON=Boolean.getBoolean("vescryl.climate");
    private static final int N=961;
    private static final long[] times=new long[N];
    private static final float[] angles=new float[N], rain=new float[N], wet=new float[N], smooth=new float[N];
    static float factor, wetness;
    private static final float FAST=(float)(1-Math.pow(0.5,1./60.));
    private static final float SLOW=(float)(1-Math.pow(0.5,1./180.));
    static float angle(Minecraft mc){
        float v=mc.gameRenderer.mainCamera().attributeProbe().getValue(EnvironmentAttributes.SUN_ANGLE,1.0f);
        return ((v+450f)%360f)/360f;
    }
    static void advance(Minecraft mc,int tick){
        var level=mc.level;
        // Noon to midnight, clear -> rain -> clear. Independent of wall time.
        long ticks=6000+tick*25/2;
        var key=level.registryAccess().get(WorldClocks.OVERWORLD).orElseThrow();
        level.clockManager().handleUpdates(level.getGameTime(),Map.of(key,new ClockNetworkState(ticks,0,0)));
        float strength=Math.clamp(Math.min((tick-120)/140f,(780-tick)/160f),0f,1f);
        level.setRainLevel(strength);
        level.setThunderLevel(0);
        factor+=(strength-factor)*FAST;
        wetness+=(strength-wetness)*SLOW;
        times[tick]=level.getOverworldClockTime();
        rain[tick]=level.getRainLevel(1);
        angles[tick]=angle(mc);
        wet[tick]=wetness;smooth[tick]=factor;
        if(tick%120==0)System.out.println("LAB climate tick="+tick+" clock="+times[tick]+" sun="+angles[tick]+" rain="+rain[tick]);
    }
    static void export(int tick)throws IOException{
        try(var out=new PrintWriter("climate.csv")){
            out.println("tick,clock,sun,rain,rain_factor,wetness");
            for(int i=0;i<=tick;i++)out.println(i+","+times[i]+","+angles[i]+","+rain[i]+","+smooth[i]+","+wet[i]);
        }
    }
}
