// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.file.*;
import java.util.Map;
import java.util.zip.*;
import java.io.IOException;
import static java.nio.charset.StandardCharsets.UTF_8;

/** Exercise the adapter without launching Minecraft. */
public final class PackValidation {
    private static Path pack(Path p,Map<String,String> programs) throws IOException {
        try (var z=new ZipOutputStream(Files.newOutputStream(p))) {
            for (var entry:programs.entrySet()) {
                z.putNextEntry(new ZipEntry("shaders/"+entry.getKey()));
                z.write(entry.getValue().getBytes(UTF_8));
                z.closeEntry();
            }
        }
        return p;
    }
    public static void main(String[] args) throws IOException {
        Path f=Files.createTempFile("final-pass-",".zip");
        try {
            var src=new FinalPack().load(Path.of(args[0]));
            if (!src.vertex().contains("labPosition") || src.fragment().contains("#include")
                    || !src.fragment().contains("forest(ivec2")) throw new AssertionError("Forest");
            String v="void main(){ gl_Position=ftransform(); }";
            String fragment="uniform sampler2D colortex0;\n#include \"fx/pixel.glsl\"\n";
            var nested=new FinalPack().load(pack(f,Map.of("final.vsh",v,"final.fsh",fragment,
                "fx/pixel.glsl","void main(){gl_FragData[0]=texelFetch(colortex0,ivec2(gl_FragCoord.xy),0);}")));
            if (!nested.fragment().contains("labColor=texelFetch")) throw new AssertionError("relocating");
            for (var invalid:java.util.List.of(
                Map.of("final.vsh",v,"final.fsh",fragment,"fx/pixel.glsl","#include \"/final.fsh\""),
                Map.of("final.vsh",v,"final.fsh","#include \"../other.glsl\""),
                Map.of("shadow.fsh","void main(){}","final.vsh",v,"final.fsh","uniform sampler2D colortex0;"),
                Map.of("final.vsh",v,"final.fsh","uniform sampler2D depthtex0;"))) {
                try {
                    new FinalPack().load(pack(f,invalid));
                    throw new AssertionError("unexpected shader acceptance");
                } catch(IOException expected) { /* Explicitly unsupported. */ }
            }
            System.out.println("Forest, relative include, cycle/path limits, shadow and missing colour tests passed.");
        } finally { Files.deleteIfExists(f); }
    }
}
