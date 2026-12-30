// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.blaze3d.vertex.*;
import java.nio.ByteBuffer;
import org.lwjgl.system.MemoryUtil;
import org.spongepowered.asm.mixin.*;
import vescryl.VertexBatch;

@Mixin(BufferBuilder.class)
abstract class WriterHook implements VertexBatch.Writer {
  @Shadow @Final private ByteBufferBuilder buffer;
  @Shadow @Final private boolean blockFormat;
  @Shadow @Final private int vertexSize;
  @Shadow private long vertexPointer;
  @Shadow private int vertices;

  @Shadow
  protected abstract void ensureBuilding();

  @Shadow
  protected abstract void endLastVertex();

  @Unique private VertexBatch vescrylBatch;

  public void vescrylUse(VertexBatch batch) {
    vescrylBatch = batch;
  }

  public VertexBatch vescrylBatch() {
    return vescrylBatch;
  }

  public boolean vescrylBlockFormat() {
    return blockFormat && vertexSize == 28;
  }

  public void vescrylAppend(ByteBuffer src, int offset, int bytes) {
    ensureBuilding();
    endLastVertex();
    if (!vescrylBlockFormat()
        || !src.isDirect()
        || offset < 0
        || bytes <= 0
        || bytes % 112 != 0
        || offset > src.capacity() - bytes
        || vertices > 16777215 - bytes / 28) throw new IllegalArgumentException("bad vertex range");
    long address = buffer.reserve(bytes);
    MemoryUtil.memCopy(MemoryUtil.memAddress(src, offset), address, bytes);
    vertices += bytes / 28;
    vertexPointer = address + bytes - 28;
  }
}
