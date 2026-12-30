#version 330 compatibility
#include "/lib/screen.glsl"
uniform float aspectRatio;
uniform float frameTimeCounter;
void main() {
    vec2 uv = gl_FragCoord.xy / vec2(viewWidth, viewHeight) - 0.5;
    uv.x *= aspectRatio;
    float vignette = 1.0 - 0.14 * smoothstep(0.02, 1.0, dot(uv,uv));
    float tint = 0.025 + 0.006 * sin(frameTimeCounter * 0.4);
    vec3 color = rgb(ivec2(0)) * vec3(1.0 + tint, 1.0, 1.0 - tint);
    gl_FragColor = vec4(color * vignette, 1.0);
}
