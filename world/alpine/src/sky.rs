//! Time and weather: a short arctic day with a long golden dusk and
//! auroral nights, and storms that come and go on a seeded schedule.

use glam::{Vec2, Vec3};
use seed::num::smoothstep;
use seed::{Fractal, Noise};

/// Seconds in a game day.
pub const DAY: f32 = 22.0 * 60.0;

#[derive(Clone, Copy, Debug)]
pub struct Sky {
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

/// The sky at `time` seconds (a run starts in the morning).
pub fn sky(seed: u32, time: f32) -> Sky {
    let day = (time / DAY + 0.3).fract();
    // a low arctic sun: it never climbs far, and lingers at the horizon
    let a = day * std::f32::consts::TAU;
    let elev = -a.cos() * 0.42 + 0.06;
    let az = a + 0.6;
    let sun =
        Vec3::new(az.sin() * elev.cos(), elev.sin(), -az.cos() * elev.cos()).normalize_or(Vec3::Y);
    let daylight = smoothstep(-0.12, 0.15, sun.y);
    let golden = 1.0 - smoothstep(0.02, 0.3, sun.y.abs());

    // storms: a slow seeded weather signal
    let weather = |salt: u64, octaves: u32, at: f32, row: f32| {
        Fractal::new(octaves).fbm(&Noise::gradient(u64::from(seed), salt), at, row)
    };
    let w = weather(0x5701, 3, time / 380.0, 0.5);
    let storm = smoothstep(0.08, 0.4, w);
    let wa = weather(0x5702, 2, time / 600.0, 3.0) * 6.0;
    let wind = Vec2::new(wa.cos(), wa.sin()) * (3.0 + 18.0 * storm);

    let day_zenith = Vec3::new(0.16, 0.32, 0.62);
    let day_horizon = Vec3::new(0.62, 0.72, 0.85);
    let dusk_horizon = Vec3::new(0.95, 0.55, 0.32);
    let night_zenith = Vec3::new(0.006, 0.01, 0.03);
    let night_horizon = Vec3::new(0.02, 0.035, 0.07);
    let mut zenith = night_zenith.lerp(day_zenith, daylight);
    let mut horizon = night_horizon.lerp(
        day_horizon.lerp(dusk_horizon, golden * 0.8),
        daylight.max(golden * 0.6),
    );
    let grey = Vec3::new(0.5, 0.53, 0.58) * (0.15 + 0.85 * daylight);
    zenith = zenith.lerp(grey * 0.8, storm * 0.9);
    horizon = horizon.lerp(grey, storm * 0.95);

    let warm = Vec3::new(1.0, 0.55, 0.3);
    let white = Vec3::new(1.0, 0.95, 0.88);
    let sun_color =
        white.lerp(warm, golden) * 3.2 * smoothstep(-0.05, 0.08, sun.y) * (1.0 - 0.85 * storm);
    let fog = 0.000_09 + 0.0012 * storm * storm;
    let aurora = (1.0 - daylight)
        * (1.0 - storm)
        * smoothstep(-0.2, 0.3, weather(0x5703, 2, time / 200.0, 7.0));
    Sky {
        sun,
        sun_color,
        zenith,
        horizon,
        daylight,
        storm,
        wind,
        fog,
        aurora,
    }
}
