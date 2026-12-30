// SPDX-License-Identifier: MPL-2.0
use super::*;
use super::{programs::Program, targets::Textures};
use glam::{Mat4, Vec3};
#[derive(Clone, Copy)]
pub struct Camera {
    pub flying: bool,
    pub range: f32,
    pub size: (i32, i32),
    pub eye: Vec3,
    pub climate: climate::Climate,
    pub view: Mat4,
    pub proj: Mat4,
    pub light: Mat4,
    pub ortho: Mat4,
    pub atlas: gl::Texture,
    pub dims: [i32; 2],
    pub seconds: f32,
    pub frame: i32,
    pub smooth: f32,
}
pub fn size(data: &[u8]) -> Res<(i32, i32)> {
    let width = i32::from_ne_bytes(data[140..144].try_into().unwrap());
    let height = i32::from_ne_bytes(data[144..148].try_into().unwrap());
    if !(16..=8192).contains(&width) || !(16..=8192).contains(&height) {
        return Err("Unsupported framebuffer size".into());
    }
    Ok((width, height))
}
impl Camera {
    pub fn decode(
        data: &[u8],
        atlas: gl::Texture,
        seconds: f32,
        frame: i32,
        smooth: f32,
        sun: Vec3,
    ) -> Res<Self> {
        let int = |idx: usize| i32::from_ne_bytes(data[idx * 4..idx * 4 + 4].try_into().unwrap());
        let float = |idx: usize| f32::from_bits(int(idx) as u32);
        let size = size(data)?;
        let eye = Vec3::new(float(32), float(33), float(34));
        let view = Mat4::from_cols_array(&std::array::from_fn(float));
        // The game uses reversed depth, legacy shaderpacks use standard GL depth.
        let fovy = 2. * (1. / float(21).abs()).atan();
        let proj = glam::camera::rh::proj::opengl::perspective(
            fovy,
            size.0 as f32 / size.1 as f32,
            0.05,
            640.,
        );
        let climate = climate::Climate::read(data)?;
        let sun = climate.direction(sun);
        let light = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -sun, Vec3::NEG_Z)
            * Mat4::from_translation(eye - (eye * 16.).round() / 16.);
        let ortho =
            glam::camera::rh::proj::opengl::orthographic(-192., 192., -192., 192., -256., 256.);
        if !view.is_finite() || !proj.is_finite() || !eye.is_finite() {
            return Err(format!("invalid camera {view:?} {proj:?} {eye:?} {fovy}"));
        }
        Ok(Self {
            flying: int(39) != 0,
            range: (int(40).clamp(2, 64) + 3) as f32 * 16.,
            size,
            climate,
            eye,
            view,
            proj,
            light,
            ortho,
            atlas,
            dims: [int(37), int(38)],
            seconds,
            frame,
            smooth,
        })
    }
}
impl Program {
    pub unsafe fn use_for(&self, g: &Context, t: &Textures, c: &Camera, prev: &Camera) -> Res<()> {
        g.use_program(Some(self.id));
        let mut nth = 0;
        for (name, ty, loc) in &self.uniforms {
            let at = Some(loc);
            let n = name.as_str();
            // Some drivers retain unused pack uniforms. Preserve the defaults for
            // auxiliary material maps and unused effects.
            if matches!(
                n,
                "heavyFog"
                    | "normals"
                    | "specular"
                    | "starter"
                    | "lightningBoltPosition"
                    | "playerMood"
                    | "velocity"
            ) {
                continue;
            }
            match *ty {
                gl::SAMPLER_2D | gl::SAMPLER_2D_SHADOW => {
                    let (texture, sampler) = match n {
                        "noisetex" => (t.noise, t.repeat),
                        "gaux4" => (t.cloud, t.repeat),
                        "tex" => (c.atlas, t.atlas),
                        "colortex3" if self.name == "deferred1" => (t.cloud, t.repeat),
                        "gaux2" => (t.front[5], t.linear),
                        "depthtex0" => (t.depth[0], t.nearest),
                        "depthtex1" => (t.depth[1], t.nearest),
                        "shadowcolor0" => (t.shadow_rgb[0], t.linear),
                        "shadowcolor1" => (t.shadow_rgb[1], t.linear),
                        "shadowtex0" | "shadowtex1" => (
                            t.shadow[usize::from(n == "shadowtex1")],
                            if *ty == gl::SAMPLER_2D_SHADOW {
                                t.compare
                            } else {
                                t.nearest
                            },
                        ),
                        _ => {
                            let k: usize = n
                                .strip_prefix("colortex")
                                .and_then(|s| s.parse().ok())
                                .ok_or_else(|| format!("unexpected sampler {n}"))?;
                            let mip =
                                matches!((self.name, k), ("composite", 5) | ("composite4", 0));
                            (t.front[k], if mip { t.mip } else { t.linear })
                        }
                    };
                    if nth >= 16 {
                        return Err("texture unit overflow".into());
                    }
                    g.active_texture(gl::TEXTURE0 + nth);
                    g.bind_texture(gl::TEXTURE_2D, Some(texture));
                    g.bind_sampler(nth, Some(sampler));
                    if sampler == t.mip {
                        g.generate_mipmap(gl::TEXTURE_2D);
                    }
                    g.uniform_1_i32(at, nth as i32);
                    nth += 1;
                }
                gl::FLOAT_MAT4 => {
                    let m = match n {
                        "gbufferProjection" => c.proj,
                        "gbufferProjectionInverse" => c.proj.inverse(),
                        "gbufferModelView" => c.view,
                        "gbufferModelViewInverse" => c.view.inverse(),
                        "gbufferPreviousProjection" => prev.proj,
                        "gbufferPreviousModelView" => prev.view,
                        "shadowProjection" => c.ortho,
                        "shadowProjectionInverse" => c.ortho.inverse(),
                        "shadowModelView" => c.light,
                        "shadowModelViewInverse" => c.light.inverse(),
                        _ => return Err(format!("matrix {n}")),
                    };
                    g.uniform_matrix_4_f32_slice(at, false, &m.to_cols_array());
                }
                gl::FLOAT_VEC4 if n == "entityColor" => g.uniform_4_f32(at, 0., 0., 0., 0.),
                gl::INT_VEC3 if matches!(n, "cameraPositionInt" | "previousCameraPositionInt") => {
                    let pos = if n == "cameraPositionInt" {
                        c.eye
                    } else {
                        prev.eye
                    };
                    let v = pos.floor().as_ivec3();
                    g.uniform_3_i32(at, v.x, v.y, v.z);
                }
                gl::FLOAT_VEC3 => {
                    let v = match n {
                        "cameraPositionFract" => c.eye - c.eye.floor(),
                        "previousCameraPositionFract" => prev.eye - prev.eye.floor(),
                        "playerLookVector" => c.view.inverse().transform_vector3(Vec3::NEG_Z),
                        "cameraPosition" | "eyePosition" | "vescrylEye" => c.eye,
                        "previousCameraPosition" => prev.eye,
                        "endFlashPosition" => c.view.transform_vector3(c.climate.flash_world),
                        "skyColor" => c.climate.sky,
                        "fogColor" => c.climate.fog,
                        "relativeEyePosition" => Vec3::new(0., 1.62, 0.),
                        _ => return Err(format!("vec3 {n}")),
                    };
                    g.uniform_3_f32(at, v.x, v.y, v.z);
                }
                gl::INT_VEC2 => {
                    let [x, y] = match n {
                        "atlasSize" => c.dims,
                        "eyeBrightness" => c.climate.light,
                        _ => return Err(format!("ivec2 {n}")),
                    };
                    g.uniform_2_i32(at, x, y);
                }
                gl::INT | gl::BOOL => {
                    let v = match n {
                        "is_invisible" => c.climate.invisible as i32,
                        "isElytraFlying" => c.flying as i32,
                        "framemod2" => c.frame % 2,
                        "framemod4" => c.frame % 4,
                        "framemod600" => c.frame % 600,
                        "worldTime" => c.climate.ticks,
                        "frameCounter" => c.frame,
                        "renderStage" => 1,
                        "entityId"
                        | "blockEntityId"
                        | "currentRenderedItemId"
                        | "heldItemId"
                        | "heldItemId2" => -1,
                        "isEyeInWater" => c.climate.medium,
                        "moonPhase" => c.climate.moon,
                        "worldDay" => c.climate.day,
                        "heldBlockLightValue" | "heldBlockLightValue2" => 0,
                        _ => return Err(format!("int {n}")),
                    };
                    g.uniform_1_i32(at, v);
                }
                gl::FLOAT => {
                    let v = match n {
                        "inNetherWastes" => c.climate.nether[0],
                        "inCrimsonForest" => c.climate.nether[1],
                        "inWarpedForest" => c.climate.nether[2],
                        "inSoulValley" => c.climate.nether[3],
                        "inBasaltDeltas" => c.climate.nether[4],
                        "endFlashIntensityM" => c.climate.flash,
                        "eyeAltitude" => c.eye.y,
                        "isEyeInCave" => 1. - c.climate.open_sky,
                        "near" => 0.05,
                        "far" => 160.,
                        "frameTimeCounter" => c.seconds,
                        "frameTimeSmooth" => c.smooth,
                        "framemod8" => (c.frame % 8) as f32,
                        "cloudHeight" => c.climate.cloud_height,
                        "viewWidth" => c.size.0 as f32,
                        "viewHeight" => c.size.1 as f32,
                        "aspectRatio" => c.size.0 as f32 / c.size.1 as f32,
                        "eyeBrightnessM" => c.climate.exposure,
                        "eyeBrightnessM2" => c.climate.open_sky,
                        "inRainy" => c.climate.weather.y,
                        "sunAngle" => c.climate.phase,
                        "rainFactor" => c.climate.factor,
                        "rainStrength" => c.climate.rain,
                        "wetness" => c.climate.wet,
                        "screenBrightness" => c.climate.brightness,
                        "inDry" => c.climate.weather.x,
                        "inSnowy" => c.climate.weather.z,
                        "inPaleGarden" => c.climate.pale,
                        "inSulfurCaves" => c.climate.sulfur,
                        "nightVision" => c.climate.vision,
                        "darknessLightFactor"
                        | "maxBlindnessDarkness"
                        | "blindness"
                        | "darknessFactor" => 0.,
                        _ => return Err(format!("float {n}")),
                    };
                    g.uniform_1_f32(at, v);
                }
                _ => return Err(format!("unknown {n} type {ty}")),
            }
        }
        Ok(())
    }
}
