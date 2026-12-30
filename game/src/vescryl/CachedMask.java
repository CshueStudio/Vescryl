// SPDX-License-Identifier: MPL-2.0
package vescryl;

import java.nio.ByteBuffer;
import net.minecraft.client.renderer.chunk.*;
import net.minecraft.core.*;
import net.minecraft.world.level.block.*;
import net.minecraft.world.level.block.state.BlockState;

public final class CachedMask {
  private static final ThreadLocal<CachedMask> LOCAL = ThreadLocal.withInitial(CachedMask::new);
  private final byte[] hidden = new byte[512];
  private final ByteBuffer scratch = Delta.buffer();
  private final BlockPos.MutableBlockPos cursor = new BlockPos.MutableBlockPos();
  private SectionCopy copy;
  private int current, epoch;
  private boolean shading;

  static boolean terrain(BlockState state) {
    Block b = state.getBlock();
    return b == Blocks.STONE
        || b == Blocks.DEEPSLATE
        || b == Blocks.DIRT
        || b == Blocks.GRAVEL
        || b == Blocks.ANDESITE
        || b == Blocks.GRANITE
        || b == Blocks.DIORITE
        || b == Blocks.TUFF
        || b == Blocks.SAND
        || b == Blocks.SANDSTONE;
  }

  public static CachedMask get() {
    return LOCAL.get();
  }

  public void prepare(SectionPos pos, RenderSectionRegion region) {
    copy = ((Delta.Region) region).vescrylSection(pos.x(), pos.y(), pos.z());
    Delta.Snapshot snapshot = (Delta.Snapshot) copy;
    Delta cache = snapshot.vescrylSource();
    epoch = High.epoch();
    shading = High.active();
    if (!Bridge.AVAILABLE) return;
    if (cache == null || !cache.read(snapshot.vescrylRevision(), pos, copy, cursor, hidden)) {
      // The snapshot predates a real edit. Never publish stale state to the owner.
      Delta.seed(scratch, pos, copy, cursor);
      Delta.update(scratch, -1);
      scratch.get(4096, hidden, 0, 512);
    }
  }

  public boolean compiling() {
    return shading;
  }

  public BlockState lookup(BlockPos pos) {
    current = (pos.getX() & 15) | ((pos.getY() & 15) << 4) | ((pos.getZ() & 15) << 8);
    var state = copy.getBlockState(pos);
    if (shading) High.material(current, state);
    return state;
  }

  public RenderShape shape(BlockState state) {
    if (Bridge.AVAILABLE && (hidden[current >> 3] & (1 << (current & 7))) != 0 && terrain(state)) {
      return RenderShape.INVISIBLE;
    }
    return state.getRenderShape();
  }

  public void finish(SectionPos pos, SectionCompiler.Results result) {
    try {
      if (shading) High.submit(epoch, pos, result);
    } finally {
      copy = null;
      shading = false;
    }
  }
}
