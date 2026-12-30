// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import vescryl.Delta;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.client.renderer.chunk.SectionCopy;
import org.spongepowered.asm.mixin.*;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(SectionCopy.class)
abstract class CopyHook implements Delta.Snapshot {
    @Unique private Delta vescrylSource;
    @Unique private long vescrylVersion;

    @Inject(method="<init>",at=@At("RETURN"))
    private void vescrylStamp(LevelChunk chunk,int index,CallbackInfo ci) {
        var sections=chunk.getSections();
        if (index>=0 && index<sections.length && !chunk.getLevel().isDebug()) {
            vescrylSource=((Delta.Owner)sections[index]).vescrylDelta();
            vescrylVersion=vescrylSource.revision();
        }
    }
    public Delta vescrylSource() { return vescrylSource; }
    public long vescrylRevision() { return vescrylVersion; }
}
