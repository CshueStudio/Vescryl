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
    ivec2 labSize=textureSize(depthtex,0), labPrevious=ivec2(-1);
    float labErrSq=1e20;"#,
    )?;
    once(
        &mut fs,
        "sampleDepth = texture(depthtex, refPos.xy).r;",
        r#"
    ivec2 labPixel=clamp(ivec2(refPos.xy*vec2(labSize)),ivec2(0),labSize-1);
    if(any(notEqual(labPixel,labPrevious))){
        sampleDepth=texelFetch(depthtex,labPixel,0).r;
        labPrevious=labPixel;
    }"#,
    )?;
    once(&mut fs, "dist = length(start - rfragpos);", "")?;
    once(
        &mut fs,
        "err = length(viewPosRT - rfragpos);",
        r#"
    vec3 labDelta=viewPosRT-rfragpos;
    labErrSq=dot(labDelta,labDelta);"#,
    )?;
    once(
        &mut fs,
        "err * 0.33333 < length(vector)",
        "labErrSq * (0.33333*0.33333) < dot(vector,vector)",
    )?;
    once(
        &mut fs,
        "refPos.z = sampleDepth;",
        "err=sqrt(labErrSq); refPos.z=sampleDepth;",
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
#[cfg(test)]
mod tests {
    #[test]
    fn rejects_unrecognized_source() {
        assert!(super::specialize("vec4 GetReflection(".into()).is_err());
    }
}
