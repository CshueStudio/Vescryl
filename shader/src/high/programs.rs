// SPDX-License-Identifier: MPL-2.0
use super::*;
use regex::Regex;
const NAMES: [&str; 15] = [
    "shadow",
    "gbuffers_skybasic",
    "gbuffers_terrain",
    "deferred1",
    "gbuffers_water",
    "composite",
    "composite1",
    "composite4",
    "composite5",
    "composite6",
    "composite7",
    "final",
    "gbuffers_entities",
    "gbuffers_entities_translucent",
    "gbuffers_block",
];
pub struct Program {
    pub name: &'static str,
    pub id: gl::Program,
    pub uniforms: Vec<(String, u32, gl::UniformLocation)>,
    pub targets: Vec<usize>,
}
const MESH: &str = r#"
layout(location=0) in vec3 vescrylPosition;
layout(location=1) in vec4 vescrylColor;
layout(location=2) in vec2 vescrylUv;
layout(location=3) in vec2 vescrylLight;
layout(location=4) in vec3 vescrylNormal;
layout(location=5) in vec4 at_tangent;
layout(location=6) in vec2 vescrylMid;
layout(location=7) in float vescrylMat;
#define mc_Entity vec4(vescrylMat,vescrylMat==32000.0 ? 1.0:0.0,0.0,0.0)
#define mc_midTexCoord vec4(vescrylMid,0.0,1.0)
#define gl_Color vescrylColor
#define gl_Normal vescrylNormal
#define gl_Vertex vec4(vescrylPosition-vescrylEye,1.0)
#define gl_MultiTexCoord0 vec4(vescrylUv,0.0,1.0)
#define gl_MultiTexCoord1 vec4((vescrylLight+8.)/256.,0.0,1.0)
uniform vec3 vescrylEye;
"#;
const SCREEN: &str = r#"
vec4 vescrylUv(){return vec4(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0,0.,1.);}
vec4 vescrylPos(){return vec4(vescrylUv().xy*2.0-1.0,0.999999,1.0);}
#define gl_MultiTexCoord0 vescrylUv()
#define gl_MultiTexCoord1 vec4(0.0)
#define gl_Color vec4(1.0)
"#;
fn source(raw: &str, idx: usize, vertex: bool) -> String {
    let attrs=Regex::new(r"(?m)^\s*attribute\s+(?:vec[34]|float)\s+(?:mc_Entity|mc_midTexCoord|at_tangent|at_midBlock);").unwrap();
    let mut s = attrs.replace_all(raw, "").to_string();
    let mut h = String::from("#version 450 core\n");
    if vertex {
        h += if matches!(idx, 0 | 2 | 4 | 12..=14) {
            MESH
        } else {
            SCREEN
        };
        s = s
            .replace(
                "gl_NormalMatrix",
                if idx == 0 {
                    "mat3(shadowModelView)"
                } else {
                    "mat3(gbufferModelView)"
                },
            )
            .replace("gl_ProjectionMatrix", "gbufferProjection")
            .replace("gl_ModelViewMatrix", "gbufferModelView")
            .replace("gl_TextureMatrix[0]", "mat4(1.0)")
            .replace("gl_TextureMatrix[1]", "mat4(1.0)")
            .replace(
                "ftransform()",
                if idx == 0 {
                    "(shadowProjection*shadowModelView*gl_Vertex)"
                } else if idx >= 12 {
                    "(gbufferProjection*gbufferModelView*gl_Vertex)"
                } else {
                    "vescrylPos()"
                },
            );
    } else {
        h+="layout(location=0) out vec4 vescrylOut[8];\nvec4 vescrylShadow(sampler2DShadow t,vec3 p){return vec4(texture(t,p));}\n";
        s = s
            .replace("gl_FragData", "vescrylOut")
            .replace("gl_Fog.start", "(far*0.75)")
            .replace("gl_Fog.scale", "(4.0/far)");
    }
    s = s
        .replace("texture2DLod(", "textureLod(")
        .replace("texture2D(", "texture(")
        .replace("shadow2D(", "vescrylShadow(");
    // Legacy alpha-test state is part of the render pipeline on core GL.
    if !vertex && matches!(idx, 0 | 2 | 4 | 12..=14) {
        let cutoff = if matches!(idx, 4 | 13) {
            "0.0001"
        } else {
            "0.1"
        };
        s = s.replace("void main()", "void vescrylFragment()");
        s += &format!("\nvoid main(){{vescrylFragment();if(vescrylOut[0].a<={cutoff})discard;}}\n");
    }
    h + &s
}
pub unsafe fn link(g: &Context, vs: &str, fs: &str) -> Res<gl::Program> {
    let id = g.create_program()?;
    for (kind, text) in [(gl::VERTEX_SHADER, vs), (gl::FRAGMENT_SHADER, fs)] {
        let shader = g.create_shader(kind)?;
        g.shader_source(shader, text);
        g.compile_shader(shader);
        if !g.get_shader_compile_status(shader) {
            let log = g.get_shader_info_log(shader);
            g.delete_shader(shader);
            g.delete_program(id);
            return Err(format!("shader {kind} {log}"));
        }
        g.attach_shader(id, shader);
        g.delete_shader(shader);
    }
    g.link_program(id);
    if !g.get_program_link_status(id) {
        let msg = g.get_program_info_log(id);
        g.delete_program(id);
        return Err(msg);
    }
    Ok(id)
}
/// Length-prefixed PNGs and UTF-8 source from the verified local archive.
/// The Java buffer only needs to remain live during initialization.
pub struct Sources<'a>(pub &'a [u8]);
impl<'a> Sources<'a> {
    pub fn take(&mut self) -> Res<&'a [u8]> {
        let (len, tail) = self
            .0
            .split_first_chunk::<4>()
            .ok_or("Missing pack entry")?;
        let (bytes, rest) = tail
            .split_at_checked(u32::from_le_bytes(*len) as usize)
            .ok_or("Truncated pack entry")?;
        self.0 = rest;
        Ok(bytes)
    }
    fn text(&mut self) -> Res<&'a str> {
        std::str::from_utf8(self.take()?).map_err(|e| e.to_string())
    }
}

pub unsafe fn load(g: &Context, sources: &mut Sources) -> Res<Vec<Program>> {
    let mut stages = Vec::with_capacity(NAMES.len());
    if let Err(error) = compile(g, sources, &mut stages) {
        for stage in stages {
            g.delete_program(stage.id);
        }
        return Err(error);
    }
    Ok(stages)
}
unsafe fn compile(g: &Context, sources: &mut Sources, stages: &mut Vec<Program>) -> Res<()> {
    let draw = Regex::new(r"(?:DRAWBUFFERS:\s*(\d+)|RENDERTARGETS:\s*([\d, ]+))").unwrap();
    for (idx, name) in NAMES.into_iter().enumerate() {
        let vs = source(sources.text()?, idx, true);
        let fs = source(sources.text()?, idx, false);
        let ssr = idx == 4;
        let fs = if ssr {
            gpu::reflection::specialize(fs)?
        } else {
            fs
        };
        let out = draw.captures_iter(&fs).last().ok_or("missing targets")?;
        let targets: Vec<usize> = if let Some(ids) = out.get(1) {
            ids.as_str().bytes().map(|b| (b - b'0') as usize).collect()
        } else {
            out[2]
                .split(',')
                .map(|s| s.trim().parse().map_err(|_| "attachment"))
                .collect::<Result<_, _>>()?
        };
        let id = link(g, &vs, &fs).map_err(|msg| format!("{name} {msg}"))?;
        let mut uniforms = Vec::new();
        for i in 0..g.get_active_uniforms(id) {
            let u = g.get_active_uniform(id, i).unwrap();
            if let Some(l) = g.get_uniform_location(id, &u.name) {
                uniforms.push((u.name, u.utype, l));
            }
        }
        stages.push(Program {
            name,
            id,
            uniforms,
            targets,
        });
    }
    if !sources.0.is_empty() {
        return Err("Unexpected trailing shader data".into());
    }
    Ok(())
}
