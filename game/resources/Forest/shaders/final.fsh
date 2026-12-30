#version 330 compatibility
uniform sampler2D colortex0;
#include "/forest.glsl"
void main() {
    gl_FragColor=vec4(forest(ivec2(gl_FragCoord.xy)),1.0);
}
