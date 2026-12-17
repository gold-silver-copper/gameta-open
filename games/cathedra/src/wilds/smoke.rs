//! The smoke over a chimney: a column of pale puffs rising from its pot
//! and drifting with the wind, each a few flat faces, each a step
//! smaller or larger than the last: still (nothing in it moves), drawn
//! only, never solid.

use super::WIND;
use super::shapes::{Top, Turn};
use glam::Vec3;
use gothic::stone::{Builder, mat};

/// Smoke's colour: the pale cool grey of the stone ramp.
pub const SMOKE: [u8; 3] = [196, 198, 206];
/// Puffs to a plume.
const PUFFS: usize = 6;

/// Whether the fire under the chimney whose pot is at `top` is lit:
/// about one in two, by where it stands.
pub fn lit(seed: u64, top: Vec3) -> bool {
    seed::cell(seed, 0x5a0ce, top.x.to_bits(), top.z.to_bits()) & 1 == 0
}

/// A plume over the pot at `top`: six puffs rising 6 to 10 m (by `draw`,
/// 0 to 1) and leaning ever further down the wind, thin at the pot,
/// widest two thirds of the way up, thinning out at its head.
pub fn plume(b: &mut Builder, top: Vec3, draw: f32) {
    let rise = 6.0 + 4.0 * draw.clamp(0.0, 1.0);
    let wind = Vec3::new(WIND.x, 0.0, WIND.y);
    b.of(mat::PLASTER).tinted(SMOKE);
    for k in 0..PUFFS {
        let t = k as f32 / (PUFFS - 1) as f32;
        let r = 0.26 + 0.5 * (1.0 - (t - 0.62).abs() / 0.62).max(0.0);
        let at = top + Vec3::Y * (0.35 + rise * t) + wind * (rise * 0.42 * t * t);
        // A puff: a box turned a little more than the last, a point
        // over it and under it.
        Turn::of(4, k as f32 * 0.7 + draw * 6.0)
            .top(Top::Point(r * 1.1))
            .build(b, at, &[(-r * 1.1, 0.02), (-r * 0.45, r), (r * 0.45, r)]);
    }
}

/// The plumes over the pots `tops` (in the world) of the chimneys
/// whose fires are lit, in the world of `seed`.
pub fn plumes(seed: u64, tops: impl IntoIterator<Item = Vec3>) -> Builder {
    let mut b = Builder::default();
    for top in tops {
        if lit(seed, top) {
            let draw = seed::unit(seed::cell(seed, 0x91e, top.x.to_bits(), top.z.to_bits()));
            plume(&mut b, top, draw);
        }
    }
    b
}
