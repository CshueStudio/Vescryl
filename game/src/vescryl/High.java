// SPDX-License-Identifier: MPL-2.0
package vescryl;

import com.mojang.renderpearl.backend.opengl.GlTexture;
import java.io.*;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.data.AtlasIds;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/** Scene parameters and active materials travel in shared buffers. No per-draw JNI calls. */
public final class High {
  private static volatile int generation;
  private static volatile boolean active;
  private static boolean initialized, available, loaded;
  private static java.lang.ref.WeakReference<Object> world =
      new java.lang.ref.WeakReference<>(null);
  private static ShaderPack pack;
  private static final Set<String> failed = new HashSet<>();
  private static String current;
  // Native scene header includes dimension-specific values at offsets 256..295.
  private static final int HEADER = 304;
  private static short[] ids;
  private static final ByteBuffer scene = direct(HEADER + 8 * 16384);
  private static final ThreadLocal<ByteBuffer> materials =
      ThreadLocal.withInitial(() -> direct(8192));

  public static boolean active() {
    return active;
  }

  static int epoch() {
    return generation;
  }

  private static boolean initialize(Minecraft mc)
      throws IOException, java.security.GeneralSecurityException {
    var file = mc.gameDirectory.toPath().resolve(ShaderPack.FILE);
    if (!Files.isRegularFile(file) || !org.lwjgl.opengl.GL.getCapabilities().OpenGL45) return false;
    pack =
        new ShaderPack(
            file,
            Objects.toString(
                org.lwjgl.opengl.GL11.glGetString(org.lwjgl.opengl.GL11.GL_VENDOR), ""));
    if (!Bridge.load("vescryl_shader")) return false;
    loaded = true;
    ids = resolveMaterials();
    ModelBridge.load(pack.properties("entity.properties"));
    return true;
  }

  private static String profile(Level level) {
    if (level == null) return null;
    var dimension = level.dimension();
    if (dimension == Level.OVERWORLD) return "world0";
    if (dimension == Level.NETHER) return "world-1";
    if (dimension == Level.END) return "world1";
    return null;
  }

  private static void rebuild(Minecraft mc) {
    var level = mc.level;
    mc.schedule(
        () -> {
          if (mc.level != null && mc.level == level)
            mc.levelRenderer.invalidateCompiledGeometry(
                mc.level, mc.options, mc.gameRenderer.mainCamera(), mc.getBlockColors());
        });
  }

  private static void disable(Throwable reason) {
    if (current == null) available = false;
    else failed.add(current);
    Bridge.LOG.log(
        System.Logger.Level.WARNING,
        "Shaders disabled for " + Objects.toString(current, "this session"),
        reason);
    if (active) {
      reset();
      rebuild(Minecraft.getInstance());
    }
  }

  private static void reset() {
    active = false;
    current = null;
    ModelBridge.end();
    generation++;
    LiveScene.reset();
    if (loaded) release(generation);
  }

  public static void begin(GameRenderer renderer) {
    var mc = Minecraft.getInstance();
    var target = renderer.mainRenderTarget();
    String profile = profile(mc.level);
    boolean supported =
        profile != null
            && !failed.contains(profile)
            && target.getColorTexture() instanceof GlTexture
            && target.getDepthTexture() instanceof GlTexture
            && target.width >= 16
            && target.height >= 16
            && target.width <= 8192
            && target.height <= 8192;
    if (!initialized && supported) {
      initialized = true;
      try {
        available = initialize(mc);
      } catch (Exception | LinkageError e) {
        disable(e);
      }
    }
    if (!available) return;
    boolean enabled =
        supported
            && renderer
                .gameRenderState()
                .levelRenderState
                .cameraRenderState
                .projectionMatrix
                .isFinite();
    if (enabled != active || world.get() != mc.level) {
      reset();
      world = new java.lang.ref.WeakReference<>(mc.level);
      if (enabled) {
        current = profile;
        try {
          if (start(pack.prepare(profile), target.width, target.height) != 0)
            throw new IllegalStateException("Failed to initialize " + profile);
          active = true;
          Bridge.LOG.log(
              System.Logger.Level.INFO, "Complementary Reimagined High active in {0}", profile);
        } catch (RuntimeException | LinkageError e) {
          disable(e);
        }
      }
      rebuild(mc);
    }
    ModelBridge.world = active;
  }

  public static void leave() {
    if (active) {
      reset();
      world.clear();
    }
  }

  static void modelError() {
    int epoch = generation;
    Minecraft.getInstance()
        .schedule(
            () -> {
              if (active && epoch == generation)
                disable(new IllegalStateException("Unsupported model geometry"));
            });
  }

  public static void close() {
    if (loaded) {
      reset();
      ModelBridge.close();
    }
  }

  public static int blockId(BlockState s) {
    int i = Block.getId(s);
    return i >= 0 && i < ids.length ? Short.toUnsignedInt(ids[i]) : 0;
  }

  private static ByteBuffer direct(int bytes) {
    return ByteBuffer.allocateDirect(bytes).order(ByteOrder.nativeOrder());
  }

  private static native int mesh(
      int epoch,
      long key,
      int x,
      int y,
      int z,
      ByteBuffer ids,
      ByteBuffer a,
      ByteBuffer b,
      ByteBuffer c);

  private static native int start(ByteBuffer pack, int width, int height);

  private static native int render(ByteBuffer scene, int count, int color, int depth, int atlas);

  private static native void release(int epoch);

  private static <T extends Comparable<T>> String propertyValue(
      BlockState s, net.minecraft.world.level.block.state.properties.Property<T> p) {
    return p.getName(s.getValue(p));
  }

  private static short[] resolveMaterials() {
    var rules = new MaterialRules(pack.properties("block.properties"));
    short[] table = new short[Block.BLOCK_STATE_REGISTRY.size()];
    var properties = new HashMap<String, String>();
    for (var state : Block.BLOCK_STATE_REGISTRY) {
      properties.clear();
      for (var p : state.getProperties()) properties.put(p.getName(), propertyValue(state, p));
      var key = BuiltInRegistries.BLOCK.getKey(state.getBlock());
      int material = rules.resolve(key.toString(), properties);
      if (material == 0) continue;
      table[Block.getId(state)] = (short) material;
    }
    return table;
  }

  public static void material(int index, BlockState state) {
    materials.get().putShort(index * 2, (short) blockId(state));
  }

  private static ByteBuffer buf(SectionCompiler.Results result, ChunkSectionLayer layer) {
    var m = result.renderedLayers.get(layer);
    if (m == null) return null;
    var v = m.vertexBuffer();
    return v.remaining() == v.capacity() ? v : v.slice();
  }

  static void submit(int epoch, SectionPos p, SectionCompiler.Results r) {
    if (!active || epoch != generation) return;
    if (mesh(
            epoch,
            p.asLong(),
            p.x(),
            p.y(),
            p.z(),
            materials.get(),
            buf(r, ChunkSectionLayer.SOLID),
            buf(r, ChunkSectionLayer.CUTOUT),
            buf(r, ChunkSectionLayer.TRANSLUCENT))
        < 0)
      Minecraft.getInstance()
          .schedule(
              () -> {
                if (active && epoch == generation)
                  disable(new IllegalStateException("Invalid mesh data"));
              });
  }

  public static void draw(GameRenderer gr) {
    if (!active) return;
    ModelBridge.end();
    try {
      drawWorld(gr);
    } catch (RuntimeException | LinkageError e) {
      disable(e);
    }
  }

  private static void drawWorld(GameRenderer gr) {
    var mc = Minecraft.getInstance();
    var main = gr.mainRenderTarget();
    var cs = gr.gameRenderState().levelRenderState.cameraRenderState;
    var atlas = mc.getAtlasManager().getAtlasOrThrow(AtlasIds.BLOCKS).getTexture();
    if (!cs.viewRotationMatrix.isFinite()
        || !cs.projectionMatrix.isFinite()
        || Math.abs(cs.projectionMatrix.m11()) < 0.001f) {
      throw new IllegalStateException("Invalid camera");
    }
    cs.viewRotationMatrix.get(0, scene);
    cs.projectionMatrix.get(64, scene);
    scene
        .putFloat(128, (float) cs.pos.x)
        .putFloat(132, (float) cs.pos.y)
        .putFloat(136, (float) cs.pos.z);
    scene
        .putInt(140, main.width)
        .putInt(144, main.height)
        .putInt(148, atlas.getWidth(0))
        .putInt(152, atlas.getHeight(0));
    LiveScene.write(scene, mc);
    var list = mc.levelRenderer.visibleSections();
    if (list.size() > 16384) throw new IllegalStateException("Too many visible sections");
    int n = 0;
    for (int i = 0; i < list.size(); i++) {
      var section = list.get(i);
      if (section.sectionMesh.get() instanceof CompiledSectionMesh)
        scene.putLong(HEADER + 8 * n++, section.getSectionNode());
    }
    int result =
        render(
            scene,
            n,
            ((GlTexture) main.getColorTexture()).glId(),
            ((GlTexture) main.getDepthTexture()).glId(),
            ((GlTexture) atlas).glId());
    if (result < 0) throw new IllegalStateException("high render failed");
  }
}
