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

/// How far a mountain belt lifts the broad land under it.
const UPLIFT: f32 = 120.0;
/// A belt begins where the broadest waves and its own add up to this.
const BELT: f32 = 0.90;
/// The tallest a summit stands over the broad land.
pub const SUMMIT: f32 = 460.0;
/// Metres across a mountain, crest to crest, and across one of its spurs.
const PEAK: f32 = 2_000.0;
const SPUR: f32 = 750.0;
/// The grade a mountain's flank leaves its crest at (a short mountain
/// is as steep as a tall one, and narrower), and how far from its crest
/// a spur's flank runs out.
const FLANK: f32 = 0.55;
const SPUR_FLANK: f32 = 240.0;

/// How far `p` is out of the settled heart of the world, its middle:
/// 0 within 5 km of it, 1 from 8 km out. No mountain stands in the heart.
fn outland(p: Vec2) -> f32 {
    smoothstep(5_000.0, 8_000.0, p.length())
}

/// The broad land: sea below [`SEA`], lowland, upland, and the upland
/// lifted into a high country where a mountain belt runs (a belt some
/// 11 km across, where the land is already high: about a fifth of the
/// land, none of it near the sea or in the heart of the world). Smooth
/// over kilometres (its grade stays under about 0.06, under 0.09 where
/// a belt lifts it: less than a road's), so water that follows it
/// downhill is led for a long way.
pub fn base(seed: u64, p: Vec2) -> f32 {
    let broad = waves(p, 20_000.0, 3, seed ^ 0x11);
    let middle = waves(p, 5_000.0, 2, seed ^ 0x22);
    let low = 420.0 * (broad - 0.40) + 30.0 * (middle - 0.5);
    let out = outland(p);
    if out <= 0.0 {
        return low;
    }
    // One smooth step of two broad waves added: as gentle as they are.
    let belt = smoothstep(
        BELT,
        BELT + 0.45,
        broad + waves(p, 11_000.0, 2, seed ^ 0x88),
    );
    low + UPLIFT * belt * out
}

/// How much of a mountain country the broad land at height `b` is: 0
/// below the belts' feet, 1 on their high ground. A matter of the
/// height alone, as where springs rise is (`hydro`): the high country
/// has its peaks and no rivers among them.
pub fn alpine(b: f32) -> f32 {
    smoothstep(165.0, 205.0, b)
}

/// 1 on a crest of `noise` (where it crosses 0), falling away from it
/// at 1 in `flank` metres and ever more gently after: a sharp ridge
/// with a long foot, whatever the noise's own slope there (a little
/// rounded where the noise lies nearly level, so no flank is a wall).
fn crest(noise: &Noise, octaves: u32, p: Vec2, wave: f32, flank: f32) -> f32 {
    let (n, dx, dz) = Fractal::new(octaves).fbm_sloped(noise, p.x / wave, p.y / wave);
    let run = flank / wave * (dx * dx + dz * dz).sqrt();
    1.0 - n.abs() / (n * n + run * run + 0.35 * 0.35).sqrt()
}

/// The mountains' height over the broad land, whose height here is
/// `b`: ridged ranges with summits up to [`SUMMIT`] and cols between
/// them, spurs down their flanks, the flanks at a grade of 0.3 to 0.6
/// (under 1 % of them over 0.7). Never below 0, and 0 off the high
/// country.
pub fn mountains(seed: u64, p: Vec2, b: f32) -> f32 {
    let high = alpine(b);
    if high <= 0.0 {
        return 0.0;
    }
    // Summits and the passes between them along a crest.
    let tall =
        SUMMIT * high * outland(p) * smoothstep(0.25, 0.80, waves(p, 4_000.0, 2, seed ^ 0xAA));
    if tall <= 0.0 {
        return 0.0;
    }
    let ridge = crest(
        &Noise::gradient(seed ^ 0x99, 0),
        1,
        p,
        PEAK,
        (tall / FLANK).max(250.0),
    );
    let spur = crest(&Noise::gradient(seed ^ 0xBB, 0), 2, p, SPUR, SPUR_FLANK);
    tall * (ridge + 0.10 * spur * 4.0 * ridge * (1.0 - ridge))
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
    b + (hills(seed, p) + mountains(seed, p, b)) * smoothstep(0.0, 14.0, b)
}
