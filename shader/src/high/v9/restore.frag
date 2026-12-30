#version 450 core
layout(binding=0) uniform sampler2D cachedDepth;
layout(binding=1) uniform sampler2D cachedColor;
layout(binding=2) uniform sampler2D cachedShaft;
layout(location=0) uniform float anchorY;
layout(location=0) out vec4 color;
layout(location=1) out vec4 shaft;
void main(){
    ivec2 xy=ivec2(gl_FragCoord.xy);
    float d=texelFetch(cachedDepth,xy,0).r;
    gl_FragDepth=d;
    color=texelFetch(cachedColor,xy,0);
    shaft=texelFetch(cachedShaft,xy,0);
    // Fixed noon Reimagined projection spans +/-256 with 0.2 depth scaling.
    // The light-shaft mask depends on height relative to the current eye.
    if(d<1.) shaft.a=0.25+max(0.,((0.5-d)*2560.+anchorY)*0.05);
}
