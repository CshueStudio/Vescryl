uniform sampler2D colortex0;
uniform float viewWidth;
uniform float viewHeight;
ivec2 coord(ivec2 offset) {
    return clamp(ivec2(gl_FragCoord.xy) + offset, ivec2(0), ivec2(viewWidth, viewHeight) - 1);
}
vec3 rgb(ivec2 offset) {
    return texelFetch(colortex0, coord(offset), 0).rgb;
}
