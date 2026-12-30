// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.world.attribute.EnvironmentAttributes;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.Biomes;

/** Read the real camera and active biome, including mod-provided values. */
final class LiveScene {
  private static long last;
  private static float exposure, openSky, dry, rain, snow, pale, sulfur, precipitation, wet;

  private static final java.util.List<net.minecraft.resources.ResourceKey<Biome>> NETHER_BIOMES =
      java.util.List.of(
          Biomes.NETHER_WASTES,
          Biomes.CRIMSON_FOREST,
          Biomes.WARPED_FOREST,
          Biomes.SOUL_SAND_VALLEY,
          Biomes.BASALT_DELTAS);
  private static final float[] nether = new float[NETHER_BIOMES.size()];
  private static float flash;

  static float approach(float old, float target, float elapsed, float halfLife) {
    if (elapsed < 0) return target;
    return old + (target - old) * (float) (-Math.expm1(-Math.log(2) * elapsed / halfLife));
  }

  private static float region(float old, boolean inside, float dt) {
    return approach(old, inside ? 1 : 0, dt, inside ? 2 : 1);
  }

  static void reset() {
    last = 0;
  }

  static void write(ByteBuffer dst, Minecraft mc) {
    var world = mc.level;
    var gr = mc.gameRenderer;
    var camera = gr.mainCamera();
    var state = gr.gameRenderState().levelRenderState;
    var pos = camera.blockPosition();
    float partial = mc.getDeltaTracker().getGameTimeDeltaPartialTick(false);
    var probe = camera.attributeProbe();
    var sky = probe.getValue(EnvironmentAttributes.SKY_COLOR, partial);
    var fog = state.cameraRenderState.fogData.color;
    var moon = state.skyRenderState.moonPhase;
    int medium =
        switch (camera.getFluidInCamera()) {
          case WATER -> 1;
          case LAVA -> 2;
          case POWDER_SNOW -> 3;
          default -> 0;
        };
    int block = world.getBrightness(LightLayer.BLOCK, pos);
    int light = world.getBrightness(LightLayer.SKY, pos);
    var feet = mc.player == null ? pos : mc.player.blockPosition();
    var biome = world.getBiome(feet);
    var weather = biome.value().getPrecipitationAt(feet, world.getSeaLevel());
    long now = System.nanoTime();
    float dt = last == 0 ? -1 : (now - last) * 1e-9f;
    last = now;
    // The pinned packs express smoothing half-lives in tenths of a second.
    boolean overworld = world.dimension() == Level.OVERWORLD;
    float strength = overworld ? world.getRainLevel(partial) : 0f;
    precipitation = approach(precipitation, strength, dt, 0.3f);
    wet = approach(wet, strength, dt, 30f);
    exposure = approach(exposure, light / 15f, dt, 0.5f);
    openSky = approach(openSky, light == 15 ? 1 : 0, dt, 0.2f);
    dry = region(dry, weather == Biome.Precipitation.NONE, dt);
    rain = region(rain, weather == Biome.Precipitation.RAIN, dt);
    snow = region(snow, weather == Biome.Precipitation.SNOW, dt);
    pale = approach(pale, biome.is(Biomes.PALE_GARDEN) ? 1 : 0, dt, 1.5f);
    sulfur = approach(sulfur, biome.is(Biomes.SULFUR_CAVES) ? 1 : 0, dt, 1.5f);
    float vision =
        mc.getCameraEntity() instanceof LivingEntity e && e.hasEffect(MobEffects.NIGHT_VISION)
            ? GameRenderer.nightVisionScale(e, partial)
            : 0f;
    float angle = probe.getValue(EnvironmentAttributes.SUN_ANGLE, partial);
    dst.putInt(156, mc.player != null && mc.player.isFallFlying() ? 1 : 0);
    dst.putInt(160, mc.options.getEffectiveRenderDistance())
        .putFloat(164, ((angle + 450f) % 360f) / 360f)
        .putFloat(168, strength);
    dst.putInt(180, (int) (world.getOverworldClockTime() % 24000L));
    dst.putFloat(172, precipitation).putFloat(176, wet);
    dst.putFloat(184, sky.x()).putFloat(188, sky.y()).putFloat(192, sky.z());
    dst.putFloat(196, fog.x()).putFloat(200, fog.y()).putFloat(204, fog.z());
    dst.putFloat(208, mc.options.gamma().get().floatValue());
    dst.putInt(
        212,
        (block * 16)
            | (light * 16 << 8)
            | ((moon == null ? 0 : moon.index()) << 16)
            | (medium << 24));
    dst.putFloat(216, exposure).putFloat(220, openSky);
    dst.putFloat(224, dry).putFloat(228, rain).putFloat(232, snow);
    dst.putFloat(236, pale).putFloat(240, sulfur).putFloat(244, vision);
    dst.putFloat(248, probe.getValue(EnvironmentAttributes.CLOUD_HEIGHT, partial));
    dst.putInt(252, (int) Math.floorDiv(world.getOverworldClockTime(), 24000L));
    for (int i = 0; i < nether.length; i++) {
      boolean inside = world.dimension() == Level.NETHER && biome.is(NETHER_BIOMES.get(i));
      nether[i] = region(nether[i], inside, dt);
      dst.putFloat(256 + 4 * i, nether[i]);
    }
    var skyState = state.skyRenderState;
    float intensity =
        world.dimension() == Level.END ? Math.clamp(skyState.endFlashIntensity * 2f, 0f, 1f) : 0f;
    flash = approach(flash, intensity, dt, intensity > flash ? 0.1f : 1f);
    dst.putFloat(276, intensity > flash ? (float) Math.sqrt(intensity) : flash);
    dst.putFloat(280, skyState.endFlashXAngle).putFloat(284, skyState.endFlashYAngle);
    dst.putInt(288, overworld ? 1 : 0);
    dst.putInt(292, mc.player != null && mc.player.isInvisible() ? 1 : 0);
  }
}
