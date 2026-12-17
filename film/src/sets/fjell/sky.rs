//! The light and weather of a shot: a low moon or sun, the sky's colours,
//! storm, wind, haze and aurora.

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
