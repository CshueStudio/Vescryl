#version 330 compatibility
/* RENDERTARGETS: 0 */
#include "/lib/screen.glsl"
void main() {
    vec3 c = rgb(ivec2(0));
    vec3 local = (rgb(ivec2(-1,0)) + rgb(ivec2(1,0)) +
                  rgb(ivec2(0,-1)) + rgb(ivec2(0,1))) * 0.25;
    gl_FragData[0] = vec4(max(c + 0.12 * (c - local), vec3(0.0)), 1.0);
}
