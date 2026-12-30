// SPDX-License-Identifier: MPL-2.0
// Applied after preprocessing and legacy GLSL translation. The depth sampler
// is nearest + clamp-to-edge, so revisiting one pixel gives the same depth.
// Keep the pack's step vector, noise, sample budget, refinement and Fresnel.
use super::Res;
pub fn specialize(mut fs: String) -> Res<String> {
    let start = fs.find("vec4 GetReflection(").ok_or("missing water SSR")?;
    let before = fs[..start].to_owned();
    fs.drain(..start);
    let once = |s: &mut String, needle: &str, replacement: &str| -> Res<()> {
        if s.matches(needle).count() != 1 {
            return Err(format!("water SSR mismatch: {needle}"));
        }
        *s = s.replacen(needle, replacement, 1);
        Ok(())
    };
    once(
        &mut fs,
        "float sampleDepth = 1.0;",
        r#"
    float sampleDepth=1.0;
    ivec2 vescrylSize=textureSize(depthtex,0), vescrylPrevious=ivec2(-1);
    float vescrylErrSq=1e20;"#,
    )?;
    once(
        &mut fs,
        "sampleDepth = texture(depthtex, refPos.xy).r;",
        r#"
    ivec2 vescrylPixel=clamp(ivec2(refPos.xy*vec2(vescrylSize)),ivec2(0),vescrylSize-1);
    if(any(notEqual(vescrylPixel,vescrylPrevious))){
        sampleDepth=texelFetch(depthtex,vescrylPixel,0).r;
        vescrylPrevious=vescrylPixel;
    }"#,
    )?;
    once(&mut fs, "dist = length(start - rfragpos);", "")?;
    once(
        &mut fs,
        "err = length(viewPosRT - rfragpos);",
        r#"
    vec3 vescrylDelta=viewPosRT-rfragpos;
    vescrylErrSq=dot(vescrylDelta,vescrylDelta);"#,
    )?;
    once(
        &mut fs,
        "err * 0.33333 < length(vector)",
        "vescrylErrSq * (0.33333*0.33333) < dot(vector,vector)",
    )?;
    once(
        &mut fs,
        "refPos.z = sampleDepth;",
        "err=sqrt(vescrylErrSq); refPos.z=sampleDepth;",
    )?;
    // If the ray exited, border is zero. Avoid the second inverse projection.
    once(
        &mut fs,
        "vec3 viewRefPos = ScreenToView(refPos);",
        "vec3 viewRefPos=rfragpos;",
    )?;
    once(
        &mut fs,
        "dot(normalize(viewRefPos - start), geoNormal)",
        "dot(viewRefPos-start,geoNormal)",
    )?;
    once(
        &mut fs,
        "refDist = dist;",
        "refDist=length(start-rfragpos);",
    )?;
    Ok(before + &fs)
}
