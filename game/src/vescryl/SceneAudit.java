// SPDX-License-Identifier: MPL-2.0
package vescryl;

import static org.lwjgl.opengl.GL20.*;
import java.util.LinkedHashMap;

/** Read-only check of the last uniforms bound by the actual GL programs.
 * Used only at stationary diagnostic frames, never in timed comparisons. */
final class SceneAudit {
    private static final String[] KEYS={
        "fogColor","skyColor","sunAngle","rainStrength","rainFactor","wetness",
        "moonPhase","worldTime","worldDay","screenBrightness","nightVision",
        "eyeBrightness","eyeBrightnessM","eyeBrightnessM2","inDry","inRainy","inSnowy",
        "inPaleGarden","inSulfurCaves","isEyeInWater","far","near","cloudHeight"};
    static void sample(int tick) {
        // Only full-screen lighting and composite programs run on every frame.
        // Entity programs can still contain inputs from much earlier in the flight.
        var values=new LinkedHashMap<String,String>();
        var data=new float[16];
        for (int id=1;id<=4096;id++){
            if (!glIsProgram(id) || glGetProgrami(id,GL_LINK_STATUS)==0)continue;
            int screen=glGetUniformLocation(id,"viewWidth");
            if(screen<0)continue;
            glGetUniformfv(id,screen,data);
            if(data[0]!=1920)continue;
            if(glGetUniformLocation(id,"rainFactor")<0 ||
               glGetUniformLocation(id,"colortex0")<0 ||
               glGetUniformLocation(id,"shadowtex0")<0)continue;
            for(String key:KEYS){
                int loc=glGetUniformLocation(id,key);
                if(loc<0) continue;
                glGetUniformfv(id,loc,data);
                String value=key.endsWith("Color")?data[0]+","+data[1]+","+data[2]:
                    key.equals("eyeBrightness")?data[0]+","+data[1]:Float.toString(data[0]);
                values.putIfAbsent(key,value);
            }
        }
        var line=new StringBuilder("LAB uniforms tick=").append(tick);
        values.forEach((k,v)->line.append(' ').append(k).append('=').append(v));
        System.out.println(line);
    }
}
