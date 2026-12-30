// SPDX-License-Identifier: MPL-2.0
package vescryl;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.io.*;
import java.nio.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.regex.*;
import java.util.zip.*;

/**
 * Read the supported High profile from a user-supplied archive. No external programs or disk cache.
 */
final class ShaderPack {
  static final String FILE = "shaderpacks/vescryl/ComplementaryReimagined_r5.10.1.zip";
  private static final String SHA512 =
      "0dd864b05e7682b7321111ffce667b7599bf61f8e99a53790a5fd6911cd16809e4b8f381b5d6b316e930e14eafafe1eb8b6e69a99c51459f931078edb224321e";
  private static final List<String> STAGES =
      List.of(
          "shadow",
          "gbuffers_skybasic",
          "gbuffers_terrain",
          "deferred1",
          "gbuffers_water",
          "composite",
          "composite1",
          "composite4",
          "composite5",
          "composite6",
          "composite7",
          "final",
          "gbuffers_entities",
          "gbuffers_entities_translucent",
          "gbuffers_block");
  private final Map<String, byte[]> files = new HashMap<>();
  private final Map<String, List<String>> lines = new HashMap<>();
  private final Map<String, ByteBuffer> prepared = new HashMap<>();
  private final String defines;

  ShaderPack(Path file, String vendor) throws IOException, GeneralSecurityException {
    if (Files.size(file) > 2 * 1024 * 1024) throw new IOException("Unexpected shader pack size");
    byte[] zip = Files.readAllBytes(file);
    if (!MessageDigest.isEqual(
        HexFormat.of().parseHex(SHA512), MessageDigest.getInstance("SHA-512").digest(zip)))
      throw new IOException("Expected the original Complementary Reimagined r5.10.1 ZIP");
    try (var input = new ZipInputStream(new ByteArrayInputStream(zip))) {
      for (ZipEntry e; (e = input.getNextEntry()) != null; ) {
        if (!e.isDirectory() && e.getName().startsWith("shaders/"))
          files.put(e.getName().substring(8), input.readAllBytes());
      }
    }
    defines =
        """
        #define MC_VERSION 260300
        #define IS_IRIS
        #define IRIS_HAS_TRANSLUCENCY_SORTING
        #define IRIS_FEATURE_BLOCK_EMISSION_ATTRIBUTE
        #define MC_RENDER_STAGE_STARS 5
        #define MC_RENDER_STAGE_SUN 3
        #define MC_RENDER_STAGE_MOON 4
        #define MC_RENDER_STAGE_TERRAIN_SOLID 8
        #define MC_RENDER_STAGE_TERRAIN_CUTOUT_MIPPED 9
        #define MC_RENDER_STAGE_TERRAIN_CUTOUT 10
        #define MC_RENDER_STAGE_TERRAIN_TRANSLUCENT 12
        """
            + (File.separatorChar == '\\' ? "#define MC_OS_WINDOWS\n" : "#define MC_OS_LINUX\n")
            + (vendor.contains("NVIDIA")
                ? "#define MC_GL_VENDOR_NVIDIA\n#define MC_GL_RENDERER_GEFORCE\n"
                : vendor.contains("Intel")
                    ? "#define MC_GL_VENDOR_INTEL\n"
                    : vendor.contains("AMD") || vendor.contains("ATI")
                        ? "#define MC_GL_VENDOR_AMD\n"
                        : "");
  }

  private List<String> source(String name) {
    return lines.computeIfAbsent(
        name,
        key ->
            new String(Objects.requireNonNull(files.get(key), key), UTF_8)
                .replace("\ufeff", "")
                .replace("\r", "")
                .replace("\\\n", " ")
                .lines()
                .toList());
  }

  List<String> properties(String name) {
    return new Stage().expand(name).lines().filter(l -> !l.startsWith("#")).toList();
  }

  ByteBuffer prepare(String world) {
    return prepared.computeIfAbsent(
        world,
        key -> {
          var parts = new ArrayList<byte[]>();
          parts.add(files.get("lib/textures/noise.png"));
          parts.add(files.get("lib/textures/cloud-water.png"));
          for (String name : STAGES) {
            for (String ext : List.of("vsh", "fsh")) {
              parts.add(new Stage().expand(key + "/" + name + "." + ext).getBytes(UTF_8));
            }
          }
          // Rust reads two PNGs then the vertex/fragment pairs in render order.
          int bytes = parts.stream().mapToInt(p -> Integer.BYTES + p.length).sum();
          var data = ByteBuffer.allocateDirect(bytes).order(ByteOrder.LITTLE_ENDIAN);
          for (byte[] part : parts) data.putInt(part.length).put(part);
          return data.flip();
        });
  }

  // Select only active branches, including their DRAWBUFFERS comments. The GL compiler
  // handles ordinary object and function macro expansion in the selected source.
  private static final Pattern DIRECTIVE = Pattern.compile("#\\s*(\\w+)\\s*(.*)");
  private static final Pattern NAME = Pattern.compile("(\\w+)(.*)");

  private final class Stage {
    private final Map<String, String> macros = new HashMap<>();
    private final StringBuilder output = new StringBuilder();

    String expand(String name) {
      process(defines.lines().toList());
      process(source(name));
      return output.toString();
    }

    private record Branch(boolean parent, boolean taken) {}

    private void process(List<String> input) {
      var stack = new ArrayDeque<Branch>();
      boolean active = true;
      for (String line : input) {
        var directive = DIRECTIVE.matcher(line.stripLeading());
        if (!directive.matches()) {
          if (active) output.append(line).append('\n');
          continue;
        }
        String op = directive.group(1), value = directive.group(2);
        int comment = value.indexOf("//");
        String arg = (comment < 0 ? value : value.substring(0, comment)).trim();
        switch (op) {
          case "if", "ifdef", "ifndef" -> {
            boolean parent = active;
            active =
                parent
                    && switch (op) {
                      case "ifdef" -> macros.containsKey(arg);
                      case "ifndef" -> !macros.containsKey(arg);
                      default -> new Condition(macros, arg).evaluate();
                    };
            stack.push(new Branch(parent, active));
          }
          case "else", "elif" -> {
            var b = stack.pop();
            active =
                b.parent
                    && !b.taken
                    && (op.equals("else") || new Condition(macros, arg).evaluate());
            stack.push(new Branch(b.parent, b.taken || active));
          }
          case "endif" -> active = stack.pop().parent;
          case "include" -> {
            if (active) process(source(arg.substring(2, arg.length() - 1)));
          }
          case "define", "undef" -> {
            if (!active) continue;
            var macro = NAME.matcher(arg);
            if (!macro.matches()) throw new IllegalArgumentException("Invalid macro " + arg);
            if (op.equals("define")) macros.put(macro.group(1), macro.group(2).trim());
            else macros.remove(macro.group(1));
            output.append(line).append('\n');
          }
          // The renderer supplies its own core profile version and extensions.
          default -> {}
        }
      }
      if (!stack.isEmpty()) throw new IllegalArgumentException("Unclosed shader conditional");
    }
  }

  /** Integer expressions used by the pinned pack's conditional directives. */
  private static final class Condition {
    private static final Pattern TOKEN = Pattern.compile("\\w+|&&|\\|\\||==|!=|<=|>=|\\S");
    private final Map<String, String> macros;
    private final Matcher tokens;
    private String next;

    Condition(Map<String, String> macros, String expression) {
      this.macros = macros;
      tokens = TOKEN.matcher(expression);
      take();
    }

    private String take() {
      String value = next;
      next = tokens.find() ? tokens.group() : null;
      return value;
    }

    private boolean match(String symbol) {
      if (!symbol.equals(next)) return false;
      take();
      return true;
    }

    private void close() {
      if (!match(")")) throw new IllegalArgumentException("Missing ) in shader expression");
    }

    private int atom() {
      if (match("!")) return atom() == 0 ? 1 : 0;
      if (match("-")) return -atom();
      if (match("(")) {
        int n = or();
        close();
        return n;
      }
      if (match("defined")) {
        boolean parens = match("(");
        boolean found = macros.containsKey(take());
        if (parens) close();
        return found ? 1 : 0;
      }
      String value = Objects.requireNonNull(take(), "Incomplete shader condition");
      if (Character.isDigit(value.charAt(0))) return Integer.parseInt(value);
      String def = macros.get(value);
      if (def == null) return 0;
      if (def.isEmpty()) return 1;
      return new Condition(macros, def).parse();
    }

    private int compare() {
      int n = atom();
      if (match("==")) return n == atom() ? 1 : 0;
      if (match("!=")) return n != atom() ? 1 : 0;
      if (match(">=")) return n >= atom() ? 1 : 0;
      if (match("<=")) return n <= atom() ? 1 : 0;
      if (match(">")) return n > atom() ? 1 : 0;
      if (match("<")) return n < atom() ? 1 : 0;
      return n;
    }

    private int and() {
      int n = compare();
      while (match("&&")) n = (compare() != 0 && n != 0) ? 1 : 0;
      return n;
    }

    private int or() {
      int n = and();
      while (match("||")) n = (and() != 0 || n != 0) ? 1 : 0;
      return n;
    }

    private int parse() {
      int result = or();
      if (next != null) throw new IllegalArgumentException("Unexpected token " + next);
      return result;
    }

    boolean evaluate() {
      return parse() != 0;
    }
  }
}
