// SPDX-License-Identifier: MPL-2.0
//! Parse the supported subset before making any OpenGL changes. Never extract
//! archives to disk. No implicit skipping of terrain, shadow or compute stages.
use regex::{Captures, Regex};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{Read, Seek},
    path::Path,
};
use zip::ZipArchive;

pub struct Pass {
    pub name: String,
    pub vertex: String,
    pub fragment: String,
}
fn rx(s: &str) -> Regex {
    Regex::new(s).expect("literal regex")
}

fn expand(
    path: &str,
    entries: &HashMap<String, String>,
    include: &Regex,
    stack: &mut Vec<String>,
    budget: &mut usize,
) -> Result<String, String> {
    if !path.starts_with("shaders/")
        || path.split('/').any(|p| matches!(p, "" | ".." | "."))
        || path.contains('\\')
        || stack.len() >= 24
        || stack.iter().any(|p| p == path)
    {
        return Err(format!("invalid or recursive include {path}"));
    }
    let text = entries.get(path).ok_or_else(|| format!("missing {path}"))?;
    *budget = budget
        .checked_sub(text.len())
        .ok_or("expanded pack exceeds 4 MiB")?;
    stack.push(path.to_owned());
    let mut out = String::new();
    for line in text.lines() {
        if let Some(cap) = include.captures(line) {
            let file = &cap[1];
            let root = if file.starts_with('/') {
                "shaders"
            } else {
                path.rsplit_once('/').unwrap().0
            };
            out += &expand(
                &format!("{root}/{}", file.trim_start_matches('/')),
                entries,
                include,
                stack,
                budget,
            )?;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    stack.pop();
    Ok(out)
}

fn convert(text: &str, vertex: bool) -> Result<String, String> {
    for target in rx(r"(?:RENDERTARGETS|DRAWBUFFERS)\s*:\s*([0-9, ]+)").captures_iter(text) {
        if target[1].trim() != "0" {
            return Err("only a single colour output is supported".into());
        }
    }
    if rx(r"gl_FragData\s*\[\s*[1-9]").is_match(text) {
        return Err("multiple colour outputs require Iris".into());
    }
    let source = rx(r"(?m)^\s*#version[^\n]*").replace(text, "");
    let legacy = rx(concat!(
        r"\b(?:varying|texture2D|gl_FragColor|gl_MultiTexCoord0)\b",
        r"|\bftransform\s*\(\s*\)|\bgl_FragData\s*\[\s*0\s*\]"
    ));
    let source = legacy.replace_all(&source, |m: &Captures| match &m[0] {
        "varying" if vertex => "out",
        "varying" => "in",
        "texture2D" => "texture",
        "gl_MultiTexCoord0" => "labUV()",
        s if s.starts_with("ftransform") => "labPos()",
        _ => "labOut",
    });
    let header = if vertex {
        "vec4 labUV(){return vec4(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0,0.,1.);}\nvec4 labPos(){return vec4(labUV().xy*2.-1.,0.,1.);}"
    } else if source.contains("labOut") {
        "layout(location=0) out vec4 labOut;"
    } else {
        ""
    };
    Ok(format!("#version 330 core\n{header}\n{source}"))
}

fn parse(files: &HashMap<String, String>) -> Result<Vec<Pass>, String> {
    let supported = rx(r"^shaders/(composite(?:[1-9][0-9]?)?|final)\.(vsh|fsh)$");
    let include = rx(r#"^\s*#include\s+"([^"]+)"\s*(?://.*)?$"#);
    let mut names = BTreeMap::new();
    for path in files.keys() {
        if path.ends_with(".glsl") {
            continue;
        }
        let c = supported
            .captures(path)
            .ok_or_else(|| format!("requires full Iris backend: {path}"))?;
        let n = match &c[1] {
            "final" => 100,
            "composite" => 0,
            s => s[9..].parse::<usize>().map_err(|_| "invalid stage")?,
        };
        names.insert(n, c[1].to_owned());
    }
    if names.is_empty() || names.len() > 16 {
        return Err("expected 1 to 16 post-processing stages".into());
    }
    let mut passes = Vec::new();
    let mut remaining = 4 * 1024 * 1024;
    for name in names.into_values() {
        let mut source = |ext: &str| {
            expand(
                &format!("shaders/{name}.{ext}"),
                files,
                &include,
                &mut Vec::new(),
                &mut remaining,
            )
        };
        let vertex = convert(&source("vsh")?, true)?;
        let fragment = convert(&source("fsh")?, false)?;
        passes.push(Pass {
            name,
            vertex,
            fragment,
        });
    }
    Ok(passes)
}

fn archive<R: Read + Seek>(reader: R) -> Result<Vec<Pass>, String> {
    let mut zip = ZipArchive::new(reader).map_err(|e| e.to_string())?;
    if zip.len() > 4096 {
        return Err("archive has too many entries".into());
    }
    let mut files = HashMap::new();
    let mut remaining = 4 * 1024 * 1024_u64;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(|e| e.to_string())?;
        let key = file.name().to_owned();
        if !key.starts_with("shaders/") || file.is_dir() {
            continue;
        }
        if key.ends_with("shaders.properties") {
            let mut props = String::new();
            file.take(262145)
                .read_to_string(&mut props)
                .map_err(|e| e.to_string())?;
            if props.len() > 262144
                || props.lines().map(str::trim).any(|s| {
                    [
                        "program.",
                        "texture.",
                        "uniform.",
                        "flip.",
                        "scale.",
                        "size.buffer.",
                    ]
                    .iter()
                    .any(|p| s.starts_with(p))
                })
            {
                return Err("custom shader properties require Iris".into());
            }
            continue;
        }
        let ext = key.rsplit('.').next().unwrap_or("");
        if !matches!(ext, "vsh" | "fsh" | "glsl" | "gsh" | "csh" | "tcs" | "tes") {
            continue;
        }
        let mut text = String::new();
        file.take(remaining + 1)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        remaining = remaining
            .checked_sub(text.len() as u64)
            .ok_or("source exceeds 4 MiB")?;
        if files
            .insert(
                key,
                text.trim_start_matches('\u{feff}').replace("\r\n", "\n"),
            )
            .is_some()
        {
            return Err("duplicate shader entry".into());
        }
    }
    parse(&files)
}
pub fn load(path: &Path) -> Result<Vec<Pass>, String> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > 64 * 1024 * 1024 {
        return Err("zip exceeds 64 MiB".into());
    }
    archive(f)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn stages(names: &[&str]) -> HashMap<String, String> {
        let mut m = HashMap::new();
        for name in names {
            m.insert(
                format!("shaders/{name}.vsh"),
                "void main(){gl_Position=ftransform();}".into(),
            );
            m.insert(
                format!("shaders/{name}.fsh"),
                "void main(){gl_FragData[0]=vec4(1.);}".into(),
            );
        }
        m
    }
    #[test]
    fn order_and_transform() {
        let p = parse(&stages(&[
            "final",
            "composite10",
            "composite2",
            "composite",
        ]))
        .unwrap();
        assert_eq!(
            p.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["composite", "composite2", "composite10", "final"]
        );
        assert!(p[0].fragment.contains("labOut=") && p[0].vertex.contains("labPos()"));
    }
    #[test]
    fn unsupported_and_incomplete() {
        assert!(parse(&stages(&["gbuffers_terrain", "final"])).is_err());
        let mut m = stages(&["composite"]);
        m.insert(
            "shaders/composite.fsh".into(),
            "/* RENDERTARGETS: 0,1 */".into(),
        );
        assert!(parse(&m).is_err());
        m.remove("shaders/composite.fsh");
        assert!(parse(&m).is_err());
    }
    #[test]
    fn includes() {
        let mut m = stages(&["final"]);
        m.insert("shaders/final.fsh".into(), "#include \"/fx/a.glsl\"".into());
        m.insert("shaders/fx/a.glsl".into(), "#include \"b.glsl\"".into());
        m.insert("shaders/fx/b.glsl".into(), "vec3 f;".into());
        assert!(parse(&m).unwrap()[0].fragment.contains("vec3 f;"));
        for bad in ["a.glsl", "../a.glsl", "/missing.glsl"] {
            m.insert("shaders/fx/b.glsl".into(), format!("#include \"{bad}\""));
            assert!(parse(&m).is_err());
        }
    }

    #[test]
    fn archive_limits_and_properties() {
        use std::io::{Cursor, Write};
        use zip::{write::SimpleFileOptions, ZipWriter};
        fn make(props: &str) -> Cursor<Vec<u8>> {
            let mut output = ZipWriter::new(Cursor::new(Vec::new()));
            let mut files = stages(&["composite"]);
            files.insert("shaders/shaders.properties".to_owned(), props.to_owned());
            for (path, src) in files {
                output
                    .start_file(path, SimpleFileOptions::default())
                    .unwrap();
                output.write_all(src.as_bytes()).unwrap();
            }
            output.finish().unwrap()
        }
        assert_eq!(archive(make("screen=OPTIONS")).unwrap().len(), 1);
        assert!(archive(make("flip.composite.colortex0=false")).is_err());
        assert!(archive(make(&"x".repeat(262145))).is_err());
        assert!(archive(Cursor::new(b"invalid zip")).is_err());
        let names: Vec<_> = (1..=17).map(|n| format!("composite{n}")).collect();
        assert!(parse(&stages(
            &names.iter().map(String::as_str).collect::<Vec<_>>()
        ))
        .is_err());
    }
    #[test]
    #[ignore = "requires the local Complementary Reimagined r5.10.1 fixture"]
    fn complementary_requires_iris() {
        let path = Path::new("../build/mc/ComplementaryReimagined_r5.10.1.zip");
        assert!(path.is_file());
        let err = load(path)
            .err()
            .expect("full shader pack was silently accepted");
        println!("Complementary: {err}");
        assert!(err.contains("require") && err.contains("Iris"));
    }
}
