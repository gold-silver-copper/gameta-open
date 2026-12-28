//! Rain on the real terrain: drops that fall at random over the close-up
//! and run downhill on its Terrarium heights with a little momentum, until
//! they pool or leave the map. Nothing tells them where the streams are;
//! they find the valleys HydroRIVERS maps because the ground leads them
//! there. Computed once at load; a drop's points carry the second it
//! reaches them (in [`Seg::dn`]), so any moment can be drawn at once.

use crate::shared::terrain::Region;
use crate::watershed::data::{Seg, unmerc};

/// Drops, their steps, and how long a step takes (s).
pub const DROPS: u32 = 2600;
const STEPS: u32 = 420;
const STEP_S: f32 = 0.028;
/// Drops start over this many seconds.
pub const SPREAD_S: f32 = 13.0;
/// A point of a drop's track every this many steps.
const EVERY: u32 = 3;

fn rand(i: u32, k: u32) -> f32 {
    (engine::hud::hash(i, k) & 0xffff) as f32 / 65535.0
}

/// The height at pixel (x, y), bilinear.
fn h(r: &Region, x: f32, y: f32) -> f32 {
    let [w, hh] = [r.size[0] as usize, r.size[1] as usize];
    engine::data::bilinear(&r.heights, w, hh, x, y)
}

/// Every drop's track, as segments.
pub fn rain(r: &Region) -> Vec<Seg> {
    let n = r.size[0] as f32;
    let to_ll = |x: f32, y: f32| {
        let (lat, lon) = unmerc(
            r.merc[0] + f64::from(x / n) * r.merc[2],
            r.merc[1] + f64::from(y / n) * r.merc[2],
        );
        [lon as f32, lat as f32]
    };
    let mut out = Vec::new();
    for i in 0..DROPS {
        let (mut x, mut y) = (8.0 + rand(i, 1) * (n - 16.0), 8.0 + rand(i, 2) * (n - 16.0));
        let start = rand(i, 3) * SPREAD_S;
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        let mut last = (x, y, start);
        for step in 1..=STEPS {
            let gx = h(r, x + 1.0, y) - h(r, x - 1.0, y);
            let gy = h(r, x, y + 1.0) - h(r, x, y - 1.0);
            let g = (gx * gx + gy * gy).sqrt();
            if g < 0.02 {
                break;
            }
            vx = vx * 0.75 - gx / g * 0.25;
            vy = vy * 0.75 - gy / g * 0.25;
            let v = (vx * vx + vy * vy).sqrt().max(1e-4);
            x += vx / v;
            y += vy / v;
            if x < 2.0 || y < 2.0 || x > n - 3.0 || y > n - 3.0 {
                break;
            }
            if step % EVERY == 0 {
                let t = start + step as f32 * STEP_S;
                out.push(Seg {
                    a: to_ll(last.0, last.1),
                    b: to_ll(x, y),
                    dn: [last.2, t],
                    up: [0.0, 0.0],
                    q: 40.0,
                    meta: 0,
                });
                last = (x, y, t);
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// On a tilted plane every drop runs straight down the slope.
    #[test]
    fn drops_run_downhill() {
        let n = 64usize;
        let heights: Vec<f32> = (0..n * n).map(|i| (i % n) as f32 * 10.0).collect();
        let r = Region {
            heights,
            size: [n as u32, n as u32],
            drape: None,
            extent_m: [1000.0, 1000.0],
            centre: (0.0, 0.0),
            merc: [0.5, 0.5, 0.001],
        };
        let segs = rain(&r);
        assert!(!segs.is_empty());
        for s in &segs {
            assert!(s.b[0] < s.a[0] + 1e-6, "west, downhill: {s:?}");
            assert!(s.dn[1] > s.dn[0]);
        }
    }
}
