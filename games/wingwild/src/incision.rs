//! Inverse drainage. Work in coordinates along a range front and uphill
//! from its receiving valley, both in units of one catchment. Rather than
//! tracing parcels down a height map, build the distance to the streams
//! *from* the confluences. This works across LODs and needs no tile halos.
use glam::FloatExt;

pub(crate) struct Catchment {
    /// Distance from the trunk, 0..1/2. The divide is a crease, not a seam.
    pub side: f32,
    /// Relative depth eroded by running water, 0..1.
    pub cut: f32,
}

fn distance(t: f32) -> f32 {
    (t - t.round()).abs()
}

impl Catchment {
    /// `strike` already includes deflection by faults and resistant rock.
    /// Fold twice more about oblique feeders. Each fork heads uphill away
    /// from its parent and loses cutting power at the next watershed.
    pub fn new(strike: f32, up: f32) -> Self {
        let side = distance(strike);
        let branch = distance(2.83 * (up - 0.87 * side) + 0.375 * strike);
        let twig = distance(7.7 * (side - 0.19 * branch) + 0.64 * up);
        // Overlapping V profiles, not a sum: no pits twice as deep as the
        // thalweg where the branches meet. A narrow slot below an older,
        // broader valley records the last lowering of the base level.
        let gorge = (1. - 13. * side).max(0.);
        let main = 0.72 * (1. - 2. * side) + 0.28 * gorge;
        let spur = (1. - 1.94 * side) * (0.98 - 1.07 * branch);
        let rill = (1. - 2. * side) * (1. - 0.65 * branch) * (0.94 - 0.56 * twig);
        Self {
            side,
            cut: main.max(spur).max(rill),
        }
    }

    /// The former ice stream was wider than today's runoff. Round its
    /// head into the crest; leave sharp rock where two bowls nearly touch.
    pub fn scoop(&self, up: f32, head: f32) -> f32 {
        let depth = (up - head).max(0.);
        let radius = self.side * self.side + 0.64 * depth * depth;
        1. - radius.smoothstep(0.012, 0.199)
    }
}

/// Differential recession of inclined sedimentary beds. The displacement
/// goes to zero on BOTH sides of a contact, even below the datum. Blend
/// towards the original slope on scree and in weak country rock.
pub(crate) fn beds(height: f32, dip: f32, thickness: f32) -> f32 {
    let section = (height - dip) / thickness;
    let f = section - section.floor();
    thickness * (f.smoothstep(0.37, 0.91) - f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeders_drain_to_deeper_trunks_without_seams_on_the_divides() {
        for i in -24..=24 {
            let up = i as f32 * 0.13;
            let at = |x| Catchment::new(x, up).cut;
            assert_eq!(at(-1.), 1.);
            for j in -100..=100 {
                let x = j as f32 * 0.005;
                assert!((0. ..=1.).contains(&at(x)));
                assert!((at(x + 0.0001) - at(x)).abs() < 0.002);
            }
            // Walk a tributary back down its left and right branches
            // keeping the feeder phase exactly at the incision axis.
            for bank in [-1., 1.] {
                let mut prev = 1.;
                for j in 1..=49 {
                    let d = j as f32 * 0.01;
                    let s = i as f32 + bank * d;
                    let h = 0.87 * d - 0.375 * s / 2.83;
                    let depth = Catchment::new(s, h).cut;
                    assert!(depth < prev);
                    prev = depth;
                }
            }
        }
    }
}
