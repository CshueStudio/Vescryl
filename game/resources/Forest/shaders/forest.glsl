// One colour buffer, 13 samples per pixel. All offsets are in native pixels.
vec3 sampleAt(ivec2 p, ivec2 limit) {
    return texelFetch(colortex0, clamp(p,ivec2(0),limit),0).rgb;
}
vec3 forest(ivec2 p) {
    ivec2 dims=textureSize(colortex0,0), last=dims-1;
    vec3 color=sampleAt(p,last);
    vec3 nearSum=vec3(0.0), glow=vec3(0.0);
    const ivec2 axis[4]=ivec2[4](ivec2(1,0),ivec2(-1,0),ivec2(0,1),ivec2(0,-1));
    for (int k=0;k<4;k++) {
        ivec2 a=axis[k], b=ivec2(a.y,-a.x);
        nearSum+=sampleAt(p+a,last);
        vec3 s=sampleAt(p+3*(a+b),last);
        vec3 t=sampleAt(p+7*a,last);
        glow+=max(s*s-0.32,vec3(0.0))+0.55*max(t*t-0.32,vec3(0.0));
    }
    vec3 sharp=clamp(color+0.27*(color-0.25*nearSum),0.0,1.0);
    vec3 linear=sharp*sharp+0.046*glow;
    float luma=dot(linear,vec3(0.2126,0.7152,0.0722));
    vec3 grade=mix(vec3(0.93,1.01,1.08),vec3(1.08,1.02,0.92),smoothstep(0.08,0.85,luma));
    vec2 xy=(vec2(p)+0.5)/vec2(dims)-0.5;
    linear=max(mix(vec3(luma),linear,1.09),vec3(0.0))*grade;
    linear=linear*1.19/(1.0+linear*0.27);
    return sqrt(linear*(1.0-0.42*dot(xy,xy)));
}
