// SPDX-License-Identifier: MPL-2.0
// Camera environment across all vanilla dimensions. The light view uses the same
// transformed solar phase and axial tilt as the pinned Complementary programs.
use super::Res;
use glam::Vec3;
#[derive(Clone, Copy)]
pub struct Climate {
    pub phase: f32,
    pub rain: f32,
    pub factor: f32,
    pub wet: f32,
    pub ticks: i32,
    pub sky: Vec3,
    pub fog: Vec3,
    pub brightness: f32,
    pub light: [i32; 2],
    pub moon: i32,
    pub medium: i32,
    pub exposure: f32,
    pub open_sky: f32,
    pub weather: Vec3,
    pub pale: f32,
    pub sulfur: f32,
    pub vision: f32,
    pub cloud_height: f32,
    pub day: i32,
    pub nether: [f32; 5],
    pub flash: f32,
    pub flash_world: Vec3,
    pub overworld: bool,
    pub invisible: bool,
}
impl Climate {
    pub fn read(bytes: &[u8]) -> Res<Self> {
        if bytes.len() < super::SCENE_HEADER {
            return Err("truncated scene header".into());
        }
        let int = |k: usize| i32::from_ne_bytes(bytes[k..k + 4].try_into().unwrap());
        let val = |k| f32::from_bits(int(k) as u32);
        let sky = Vec3::new(val(184), val(188), val(192));
        let packed = int(212);
        let c = Self {
            phase: val(164),
            rain: val(168),
            factor: val(172),
            wet: val(176),
            ticks: int(180),
            sky,
            fog: Vec3::new(val(196), val(200), val(204)),
            brightness: val(208),
            light: [packed & 255, (packed >> 8) & 255],
            moon: (packed >> 16) & 255,
            medium: (packed >> 24) & 255,
            exposure: val(216),
            open_sky: val(220),
            weather: Vec3::new(val(224), val(228), val(232)),
            pale: val(236),
            sulfur: val(240),
            vision: val(244),
            cloud_height: val(248),
            day: int(252),
            nether: std::array::from_fn(|i| val(256 + 4 * i)),
            flash: val(276),
            // The client orients the flash quad by rotating the +Y celestial axis.
            flash_world: glam::Quat::from_rotation_y((180. - val(284)).to_radians())
                * glam::Quat::from_rotation_x((-90. - val(280)).to_radians())
                * (100. * Vec3::Y),
            overworld: int(288) != 0,
            invisible: int(292) != 0,
        };
        if !c.flash_world.is_finite()
            || !c
                .nether
                .iter()
                .chain([&c.flash])
                .all(|v| (0.0..=1.0).contains(v))
        {
            return Err("invalid dimension environment".into());
        }
        if !c.cloud_height.is_finite() {
            return Err("non-finite cloud height".into());
        }
        if !c.brightness.is_finite()
            || !c.fog.is_finite()
            || c.moon > 7
            || c.medium > 3
            || c.light.iter().any(|v| *v > 240 || v % 16 != 0)
            || ![
                c.exposure,
                c.open_sky,
                c.weather.x,
                c.weather.y,
                c.weather.z,
                c.pale,
                c.sulfur,
                c.vision,
            ]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
        {
            return Err("invalid camera environment".into());
        }
        if ![c.phase, c.rain, c.factor, c.wet]
            .iter()
            .all(|f| (0.0..=1.).contains(f))
            || !c.sky.is_finite()
            || !(0..24000).contains(&c.ticks)
        {
            return Err("invalid live sky inputs".into());
        }
        Ok(c)
    }
    pub fn direction(self, tilt: Vec3) -> Vec3 {
        if !self.overworld {
            return tilt;
        }
        let p = (self.phase - 1. / 30.).rem_euclid(1.);
        let day = p < 13. / 30.;
        let local = if day {
            p * 30. / 13.
        } else {
            (p - 13. / 30.) * 30. / 17.
        };
        let eased =
            local + if day { 0.3 } else { -0.1 } * (local * local * (3. - 2. * local) - local);
        let phase = (eased + if day { 0. } else { 1. }) * 0.5;
        let x = (phase - 0.25).rem_euclid(1.);
        let theta =
            (2. * x + 0.5 - 0.5 * (x * std::f32::consts::PI).cos()) * (std::f32::consts::TAU / 3.);
        let (s, c) = theta.sin_cos();
        let light = tilt * c - Vec3::X * s;
        if (0.5325..=0.9675).contains(&phase) {
            -light
        } else {
            light
        }
    }
}
