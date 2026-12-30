// SPDX-License-Identifier: MPL-2.0
package vescryl.mixin;

import com.mojang.renderpearl.backend.opengl.GlBackend;
import org.lwjgl.sdl.SDLError;
import org.lwjgl.sdl.SDLVideo;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** The HDR Mod requests a 10-bit visual even with enableHDR=false. Only the
 * explicitly SDR lab profile can retry an unavailable X11 format. */
@Mixin(GlBackend.class)
abstract class SdrWindowHook {
    @Inject(method="createWindow",at=@At("RETURN"),cancellable=true)
    private void vescrylSdr(String title,int width,int height,long flags,CallbackInfoReturnable<Long> result) {
        if (result.getReturnValue()!=0L || !"x11".equals(SDLVideo.SDL_GetCurrentVideoDriver())) return;
        String error=SDLError.SDL_GetError();
        if (error==null || !error.contains("matching GLX visual")) return;
        SDLError.SDL_ClearError();
        if (!SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_RED_SIZE,8)
            || !SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_FLOATBUFFERS,0)
            || !SDLVideo.SDL_GL_SetAttribute(SDLVideo.SDL_GL_FRAMEBUFFER_SRGB_CAPABLE,1)) return;
        long window=SDLVideo.SDL_CreateWindow(title,width,height,flags | SDLVideo.SDL_WINDOW_OPENGL);
        if (window!=0L) {
            System.out.println("LAB window_retry=SDR_GLX");
            result.setReturnValue(window);
        }
    }
}
