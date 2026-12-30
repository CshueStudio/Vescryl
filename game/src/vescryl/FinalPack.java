// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.*;
import java.util.regex.*;
import java.util.zip.ZipFile;

/** Small Iris-format loader for colour-only final passes. Unsupported scene,
 * shadow, compute and multi-pass programs must go through the full Iris backend.
 * Read directly from the archive and expand only shader-local text includes. */
final class FinalPack {
    record Sources(String vertex, String fragment) {}
    private static final Pattern INCLUDE=Pattern.compile("(?m)^\\h*#include\\h+\"([^\"\\r\\n]+)\"\\h*$");
    private int remaining=1<<20;
    private String read(ZipFile zip,String name, Set<String> active) throws IOException {
        if (!name.startsWith("shaders/") || name.contains("..") || !active.add(name) || active.size()>24)
            throw new IOException("invalid or recursive include "+name);
        var entry=zip.getEntry(name);
        if (entry==null || entry.isDirectory()) throw new IOException("missing shader "+name);
        String source;
        try (var in=zip.getInputStream(entry)) {
            byte[] bytes=in.readNBytes(remaining+1);
            remaining-=bytes.length;
            if (remaining<0) throw new IOException("shader exceeds 1 MiB");
            source=new String(bytes,StandardCharsets.UTF_8).replace("\r\n","\n");
        }
        var matcher=INCLUDE.matcher(source);
        var result=new StringBuilder();
        while (matcher.find()) {
            String item=matcher.group(1);
            String file=item.startsWith("/")?"shaders"+item:name.substring(0,name.lastIndexOf('/')+1)+item;
            matcher.appendReplacement(result,Matcher.quoteReplacement(read(zip,file,active)));
        }
        active.remove(name);
        return matcher.appendTail(result).toString();
    }
    private String adapt(String text,boolean vertex) {
        String body=text.replaceFirst("(?m)^\\h*#version[^\\n]*","")
            .replaceAll("\\bvarying\\b",vertex?"out":"in")
            .replaceAll("\\btexture2D\\b","texture")
            .replaceAll("\\bgl_FragColor\\b","labColor")
            .replaceAll("\\bgl_FragData\\s*\\[0\\]","labColor")
            .replaceAll("\\bftransform\\s*\\(\\s*\\)","labPosition()")
            .replaceAll("\\bgl_MultiTexCoord0\\b","labTexCoord()");
        return "#version 450 core\n"+(vertex?"""
            vec4 labTexCoord() {
                return vec4(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0,0.0,1.0);
            }
            vec4 labPosition() { return vec4(labTexCoord().xy*2.0-1.0,0.0,1.0); }
            """:(body.contains("labColor")?"layout(location=0) out vec4 labColor;\n":""))+body;
    }
    Sources load(Path file) throws IOException {
        try (var zip=new ZipFile(file.toFile())) {
            var entries=zip.entries();
            while (entries.hasMoreElements()) {
                String name=entries.nextElement().getName();
                if (name.startsWith("shaders/") && name.matches(".*\\.(vsh|fsh|gsh|csh|tcs|tes)$")
                       && !name.equals("shaders/final.vsh") && !name.equals("shaders/final.fsh"))
                    throw new IOException("requires full Iris renderer: "+name);
            }
            String v=read(zip,"shaders/final.vsh",new HashSet<>());
            String f=read(zip,"shaders/final.fsh",new HashSet<>());
            if (!f.contains("colortex0")) throw new IOException("expected a colortex0 colour pass");
            return new Sources(adapt(v,true),adapt(f,false));
        }
    }
}
