//! The light and weather of a shot (fjell's sky): a sun or moon, the sky's
//! colours, storm, wind, haze and aurora; and the hours a shot can be set
//! at, each a sky to start from.

use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// Toward the light (the sun, or the moon at night).
    pub sun: Vec3,
    pub sun_color: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// 0 night .. 1 full day.
    pub daylight: f32,
    pub storm: f32,
    pub wind: Vec2,
    pub fog: f32,
    pub aurora: f32,
}

/// The hour of a shot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hour {
    /// The sun just up, low and gold, the sky pale over it.
    Dawn,
    /// An overcast winter day.
    Grey,
    /// The sun going down, ember and rose.
    Dusk,
    /// A moonlit night.
    Night,
}

/// The way toward a light `azimuth` radians round from +z (toward +x), `height` up.
fn toward(azimuth: f32, height: f32) -> Vec3 {
    let (s, c) = azimuth.sin_cos();
    Vec3::new(s * height.cos(), height.sin(), c * height.cos()).normalize_or(Vec3::Y)
}

impl Sky {
    /// The sky at `hour`, its light from `azimuth` (radians round from +z toward +x).
    pub fn at(hour: Hour, azimuth: f32) -> Sky {
        match hour {
            Hour::Dawn => Sky {
                sun: toward(azimuth, 0.06),
                sun_color: Vec3::new(1.5, 0.82, 0.42),
                zenith: Vec3::new(0.05, 0.085, 0.2),
                horizon: Vec3::new(0.48, 0.3, 0.2),
                daylight: 0.45,
                storm: 0.0,
                wind: Vec2::new(2.0, 1.0),
                fog: 0.00011,
                aurora: 0.0,
            },
            Hour::Grey => Sky {
                sun: toward(azimuth, 0.5),
                sun_color: Vec3::new(0.07, 0.07, 0.075),
                zenith: Vec3::new(0.14, 0.155, 0.19),
                horizon: Vec3::new(0.17, 0.18, 0.21),
                daylight: 0.4,
                storm: 0.8,
                wind: Vec2::new(9.0, 6.0),
                fog: 0.004,
                aurora: 0.0,
            },
            Hour::Dusk => Sky {
                sun: toward(azimuth, 0.06),
                sun_color: Vec3::new(1.15, 0.4, 0.12),
                zenith: Vec3::new(0.035, 0.03, 0.095),
                horizon: Vec3::new(0.46, 0.17, 0.06),
                daylight: 0.22,
                storm: 0.0,
                wind: Vec2::new(-4.0, 2.0),
                fog: 0.00016,
                aurora: 0.0,
            },
            Hour::Night => Sky {
                sun: toward(azimuth, 0.42),
                sun_color: Vec3::new(0.13, 0.15, 0.22),
                zenith: Vec3::new(0.006, 0.009, 0.02),
                horizon: Vec3::new(0.025, 0.028, 0.045),
                daylight: 0.0,
                storm: 0.0,
                wind: Vec2::new(3.0, -1.0),
                fog: 0.00025,
                aurora: 0.0,
            },
        }
    }
}
