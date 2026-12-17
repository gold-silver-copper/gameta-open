//! The broad lie of the land and its hills, before water has shaped it:
//! pure functions of the seed and a point, the same wherever asked.

use glam::Vec2;
use seed::num::smoothstep;
use seed::{Fractal, Noise};

/// The sea's level. Lakes and rivers have their own.
pub const SEA: f32 = 0.0;

fn waves(p: Vec2, wave: f32, octaves: u32, seed: u64) -> f32 {
    0.5 + 0.5 * Fractal::new(octaves).fbm(&Noise::value(seed, 0), p.x / wave, p.y / wave)
}

/// The broad land: sea below [`SEA`], lowland, upland. Smooth over
/// kilometres (its grade stays under about 0.06), so water that follows
/// it downhill is led for a long way.
pub fn base(seed: u64, p: Vec2) -> f32 {
    let broad = waves(p, 20_000.0, 3, seed ^ 0x11);
    let middle = waves(p, 5_000.0, 2, seed ^ 0x22);
    420.0 * (broad - 0.40) + 30.0 * (middle - 0.5)
}

/// How rugged the country is here: 0 a plain, 1 hill country.
pub fn rugged(seed: u64, p: Vec2) -> f32 {
    smoothstep(0.40, 0.68, waves(p, 7_000.0, 2, seed ^ 0x33))
}

/// The hills' height over the base: ridges a kilometre apart with
/// rounded hills between, as tall as the country is rugged. Never
/// below 0, so a river in its valley is the lowest thing near it.
pub fn hills(seed: u64, p: Vec2) -> f32 {
    let tall = 5.0 + 62.0 * rugged(seed, p);
    let ridge = 1.0
        - Noise::value(seed ^ 0x44, 0)
            .at(p.x / 1_100.0, p.y / 1_100.0)
            .abs();
    let round = waves(p, 560.0, 3, seed ^ 0x55);
    tall * (0.5 * ridge * ridge + 0.5 * round)
}

/// Small unevenness, about a metre: what makes a field not a table.
pub fn detail(seed: u64, p: Vec2) -> f32 {
    1.6 * (waves(p, 80.0, 2, seed ^ 0x66) - 0.5)
        + 0.15 * Noise::value(seed ^ 0x77, 0).at(p.x / 21.0, p.y / 21.0)
}

/// The land without its rivers and works: enough for a horizon far off.
pub fn rough(seed: u64, p: Vec2) -> f32 {
    let b = base(seed, p);
    b + hills(seed, p) * smoothstep(0.0, 14.0, b)
}
