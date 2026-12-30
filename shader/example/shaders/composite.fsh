#version 330 compatibility
/* RENDERTARGETS: 0 */
#include "/lib/screen.glsl"
uniform sampler2D depthtex0;
float depthAt(ivec2 offset) {
    return texelFetch(depthtex0, coord(offset), 0).r;
}
void main() {
    float z = depthAt(ivec2(0));
    vec2 dz = vec2(depthAt(ivec2(1,0)), depthAt(ivec2(0,1))) - z;
    float outline = smoothstep(0.00003, 0.001, length(dz));
    gl_FragData[0] = vec4(rgb(ivec2(0)) * (1.0 - 0.16 * outline), 1.0);
}
