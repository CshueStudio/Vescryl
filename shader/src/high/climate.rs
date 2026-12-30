// SPDX-License-Identifier: MPL-2.0
// Scene extension for live Overworld skies. The light view uses the same
// transformed solar phase and axial tilt as the pinned Complementary programs.
use super::Res;
use glam::Vec3;
#[derive(Clone, Copy)]
pub struct Climate {
    pub active: bool,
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
}
impl Climate {
    pub fn read(bytes: &[u8]) -> Res<Self> {
        if bytes.len() < 256 {
            return Err("truncated scene header".into());
        }
        let int = |k: usize| i32::from_ne_bytes(bytes[k..k + 4].try_into().unwrap());
        let val = |k| f32::from_bits(int(k) as u32);
        let live = int(160) == 12;
        if !live && int(160) != 11 {
            return Ok(Self {
                active: false,
                phase: 0.25,
                rain: 0.,
                factor: 0.,
                wet: 0.,
                ticks: 6000,
                sky: Vec3::new(0.48, 0.67, 1.),
                fog: Vec3::new(0.76, 0.85, 1.),
                brightness: 0.5,
                light: [0, 240],
                moon: 0,
                medium: 0,
                exposure: 1.,
                open_sky: 1.,
                weather: Vec3::Y,
                pale: 0.,
                sulfur: 0.,
                vision: 0.,
                cloud_height: 192.,
                day: 0,
            });
        }
        let sky = Vec3::new(val(184), val(188), val(192));
        let mut c = Self {
            active: true,
            phase: val(164),
            rain: val(168),
            factor: val(172),
            wet: val(176),
            ticks: int(180),
            sky,
            fog: sky.lerp(Vec3::splat(sky.max_element()), 0.45),
            brightness: 0.5,
            light: [0, 240],
            moon: 0,
            medium: 0,
            exposure: 1.,
            open_sky: 1.,
            weather: Vec3::Y,
            pale: 0.,
            sulfur: 0.,
            vision: 0.,
            cloud_height: 192.,
            day: 0,
        };
        if live {
            c.fog = Vec3::new(val(196), val(200), val(204));
            c.brightness = val(208);
            let packed = int(212);
            c.light = [packed & 255, (packed >> 8) & 255];
            c.moon = (packed >> 16) & 255;
            c.medium = (packed >> 24) & 255;
            c.exposure = val(216);
            c.open_sky = val(220);
            c.weather = Vec3::new(val(224), val(228), val(232));
            c.pale = val(236);
            c.sulfur = val(240);
            c.vision = val(244);
            c.cloud_height = val(248);
            c.day = int(252);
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
        if !self.active {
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_inputs_decode_and_validate() {
        let mut b = [0u8; 256];
        b[160..164].copy_from_slice(&12i32.to_ne_bytes());
        b[196..200].copy_from_slice(&0.09f32.to_ne_bytes());
        b[208..212].copy_from_slice(&1.0f32.to_ne_bytes());
        b[212..216].copy_from_slice(&0x0107f020i32.to_ne_bytes());
        b[232..236].copy_from_slice(&0.8f32.to_ne_bytes());
        let c = Climate::read(&b).unwrap();
        assert_eq!(
            (
                c.brightness,
                c.fog.x,
                c.light,
                c.moon,
                c.medium,
                c.weather.z
            ),
            (1., 0.09, [32, 240], 7, 1, 0.8)
        );
        assert!(Climate::read(&b[..200]).is_err());
        b[212..216].copy_from_slice(&0x0108f020i32.to_ne_bytes());
        assert!(Climate::read(&b).is_err());
        b[212..216].fill(0);
        b[208..212].copy_from_slice(&f32::NAN.to_ne_bytes());
        assert!(Climate::read(&b).is_err());
        b[160..164].copy_from_slice(&11i32.to_ne_bytes());
        let legacy = Climate::read(&b).unwrap();
        assert_eq!((legacy.brightness, legacy.light), (0.5, [0, 240]));
    }
    #[test]
    fn live_sky_tracks_tilt_and_moon() {
        let mut c = Climate::read(&[0; 256]).unwrap();
        c.active = true;
        let axis = Vec3::new(0., 0.8, 0.6);
        assert!((c.direction(axis) - axis).length() < 0.0001);
        c.phase = 0.75;
        assert!((c.direction(axis) - axis).length() < 0.0001);
        for step in 0..1000 {
            c.phase = step as f32 / 1000.;
            assert!((c.direction(axis).length() - 1.).abs() < 1e-5);
        }
    }
}
