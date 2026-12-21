//! Loose rocks lying on the ground, placed from hashes of their cell and the
//! ground there, so the renderer and the physics find the same ones from any
//! query. Two populations: boulders on a 7 m grid, where granite weathers
//! into piles of rounded corestones and harder rock sheds blocks onto its
//! scree; and stones on a 2 m grid, on scree, granite grit and wash beds.
//!
//! A rock is one of `SHAPES` shapes, a convex hull of points round a
//! squashed, dented sphere, scaled by a size from a fixed ladder so the
//! physics can share one hull between all rocks of a shape and size.

use crate::borrego_world::{WORLD_SIZE, World};
use glam::{Vec2, Vec3};
use seed::num::smoothstep;
use seed::{Noise, Rng};

/// How many shapes there are: the first half rounded (granite, river
/// cobbles), the second angular (scree and blocks).
pub const SHAPES: u8 = 8;
/// Points round each shape's hull.
const POINTS: usize = 26;
/// Rock sizes are this ladder's rungs: `SMALLEST * 2^(rung / 4)`.
const SMALLEST: f32 = 0.12;
const RUNGS: u8 = 24;

/// Which grid a rock comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bed {
    /// Boulders, half a metre and up, on a 7 m grid.
    Boulders,
    /// Stones up to half a metre, on a 2 m grid.
    Stones,
}

impl Bed {
    fn cell(self) -> f32 {
        match self {
            Bed::Boulders => 7.0,
            Bed::Stones => 2.0,
        }
    }
}

/// One rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Its grid and cell: a name that stays the same from any query.
    pub id: (Bed, i32, i32),
    /// Where its shape's origin, the middle of its widest part, lies: on the
    /// ground, sunk into it a little.
    pub at: Vec3,
    /// Its shape, below `SHAPES`.
    pub shape: u8,
    /// Its rung on the size ladder; `size()` is the shape's scale in metres.
    pub rung: u8,
    /// Turned this far round the vertical, radians.
    pub turn: f32,
    /// The colour of its rock, weathered, linear RGB.
    pub colour: Vec3,
}

impl Rock {
    /// The scale of its shape, metres: about its radius.
    pub fn size(&self) -> f32 {
        size(self.rung)
    }
}

/// The scale of rung `rung`, metres.
pub fn size(rung: u8) -> f32 {
    SMALLEST * 2f32.powf(f32::from(rung.min(RUNGS)) / 4.0)
}

/// The points of shape `shape` at unit size: a sphere squashed and stretched
/// to the shape's proportions, its points pushed in and out by smooth noise;
/// rounded shapes gently, angular ones hard, with flat-cut faces.
pub fn shape_points(shape: u8) -> Vec<Vec3> {
    // The same shapes in every world: the physics shares their hulls.
    let r = |k: u32| seed::unit(seed::cell(0, SHAPE_SALT, shape, k));
    let dents = Noise::value(0, SHAPE_SALT + 1 + u64::from(shape));
    let angular = shape >= SHAPES / 2;
    // Proportions: corestones nearly round, blocks and slabs flatter.
    let squash = if angular {
        Vec3::new(1.0 + 0.4 * r(1), 0.45 + 0.35 * r(2), 0.8 + 0.3 * r(3))
    } else {
        Vec3::new(1.0 + 0.25 * r(1), 0.65 + 0.25 * r(2), 0.85 + 0.2 * r(3))
    };
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..POINTS)
        .map(|i| {
            // Fibonacci points spread evenly over the sphere, jittered.
            let y = 1.0 - (i as f32 + 0.5) / POINTS as f32 * 2.0;
            let ring = (1.0 - y * y).max(0.0).sqrt();
            let a = golden * i as f32 + r(10 + i as u32) * 0.6;
            let dir = Vec3::new(ring * a.cos(), y, ring * a.sin());
            let n = dents.at(
                dir.x * 1.3 + dir.y * 0.7 + f32::from(shape),
                dir.z * 1.3 - dir.y * 0.5,
            );
            let dent = if angular { 0.35 } else { 0.15 };
            let mut p = dir * (1.0 + dent * n) * squash;
            if angular {
                // Cut by a few joint planes: the flat faces of broken rock.
                for k in 0..3u32 {
                    let plane = Vec3::new(r(40 + k) - 0.5, r(50 + k) - 0.5, r(60 + k) - 0.5)
                        .normalize_or(Vec3::X);
                    let reach = 0.55 + 0.25 * r(70 + k);
                    let over = p.dot(plane) - reach;
                    if over > 0.0 {
                        p -= plane * over;
                    }
                }
            }
            p
        })
        .collect()
}

/// What the shapes' draws are hashed with (and `SHAPE_SALT + 1 + shape` for
/// each shape's dents).
const SHAPE_SALT: u64 = 0x5_4a9e;
/// What each bed's cells are hashed with, beside the world's seed.
const BOULDERS: u64 = 201;
const STONES: u64 = 203;
/// What the corestone piles' noise is made with.
const PILES: u64 = 211;

impl World {
    /// Every rock of `bed` within `reach` metres (across the ground) of `p`.
    pub fn rocks_near(&self, p: Vec2, reach: f32, bed: Bed) -> impl Iterator<Item = Rock> + '_ {
        let cell = bed.cell();
        let (low, high) = if p.is_finite() && reach.is_finite() {
            let half = WORLD_SIZE * 0.5 / cell;
            (
                ((p - reach) / cell).floor().max(Vec2::splat(-half)),
                ((p + reach) / cell).floor().min(Vec2::splat(half)),
            )
        } else {
            (Vec2::ONE, Vec2::ZERO)
        };
        let (x0, z0, x1, z1) = (low.x as i32, low.y as i32, high.x as i32, high.y as i32);
        (z0..=z1)
            .flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
            .filter_map(move |(x, z)| self.rock(bed, x, z))
            .filter(move |rock| Vec2::new(rock.at.x, rock.at.z).distance(p) <= reach)
    }

    /// The rock in one cell of `bed`, if one lies there.
    fn rock(&self, bed: Bed, x: i32, z: i32) -> Option<Rock> {
        let salt = match bed {
            Bed::Boulders => BOULDERS,
            Bed::Stones => STONES,
        };
        // The cell's own draws, each its own, in this order.
        let mut dice = Rng::new(seed::cell(u64::from(self.seed), salt, x, z));
        let cell = bed.cell();
        let base = (Vec2::new(x as f32, z as f32) + Vec2::new(dice.unit(), dice.unit())) * cell;
        if self.town().is_some_and(|t| t.clears(base)) {
            return None;
        }
        let pick = dice.unit();
        let g = self.ground(base.x, base.y);
        let s = g.shares;
        let rock = s.rock * (1.0 - s.snow);
        // Corestones gather in piles: a slow noise says where.
        let pile = smoothstep(
            0.45,
            0.75,
            Noise::value(0, PILES).at(base.x / 60.0, base.y / 60.0) * 0.5 + 0.5,
        );
        let granite = rock * s.crystal;
        let broken = rock * s.scree * (1.0 - s.crystal);
        let (odds, rounded, rung) = match bed {
            Bed::Boulders => {
                let odds = granite * (0.15 + 0.85 * pile) + broken * 0.25;
                let rounded = granite > broken;
                // Many middling boulders and a few giants.
                let r = dice.unit();
                let top = if rounded { 19.0 } else { 15.0 };
                (odds, rounded, 9.0 + (top - 9.0) * r * r)
            }
            Bed::Stones => {
                let gravel = s.wash * (1.0 - s.drift) * 0.25;
                let grit = granite * 0.35 + broken * 0.6;
                let odds = grit + gravel;
                let r = dice.unit();
                (odds, gravel > broken, 1.0 + 7.0 * r * r)
            }
        };
        if pick >= odds.min(0.9) {
            return None;
        }
        if self.water(base.x, base.y).is_some() {
            return None;
        }
        let half = SHAPES / 2;
        let which = dice.below(usize::from(half)) as u8;
        let shape = if rounded { which } else { half + which };
        let rung = rung as u8;
        // Sunk into the ground by a share of what stands above its middle,
        // more on a slope so the downhill side does not hang in the air.
        let slope = 1.0 - self.normal(base.x, base.y).y;
        let top = shape_points(shape).iter().fold(0.0f32, |t, p| t.max(p.y));
        let sink = top * size(rung) * (0.25 + 1.5 * slope).min(0.7);
        let tone = 0.85 + 0.3 * dice.unit();
        Some(Rock {
            id: (bed, x, z),
            at: Vec3::new(base.x, self.height(base.x, base.y) - sink, base.y),
            shape,
            rung,
            turn: dice.unit() * std::f32::consts::TAU,
            colour: rock_colour(&g) * tone,
        })
    }
}

/// The colour a rock of the ground `g` weathers to: the bare rock's colour
/// where rock shows, else the wash's mixed gravel.
fn rock_colour(g: &crate::borrego_world::Ground) -> Vec3 {
    let s = &g.shares;
    let own = g.surface.colour;
    let gravel = Vec3::new(0.30, 0.27, 0.23);
    gravel.lerp(own, s.rock.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borrego_world::surface::tests::rough_world;

    /// The same rocks are found from any query that reaches them, each once;
    /// every shape is a solid with its points round the origin; sizes follow
    /// the ladder.
    #[test]
    fn rocks_are_found_the_same_from_anywhere_and_are_solid() {
        let world = rough_world();
        let mut seen = 0;
        for bed in [Bed::Boulders, Bed::Stones] {
            for centre in [Vec2::new(-14_000.0, 9_000.0), Vec2::new(3_000.0, 2_000.0)] {
                let all: Vec<_> = world.rocks_near(centre, 120.0, bed).collect();
                seen += all.len();
                for rock in all.iter().take(30) {
                    let at = Vec2::new(rock.at.x, rock.at.z);
                    let again = world
                        .rocks_near(at + Vec2::new(1.0, -0.5), 3.0, bed)
                        .filter(|r| r == rock)
                        .count();
                    assert_eq!(again, 1, "{rock:?}");
                    assert!(rock.shape < SHAPES && rock.size() > 0.1);
                    let ground = world.height(rock.at.x, rock.at.z);
                    let top = shape_points(rock.shape)
                        .iter()
                        .fold(f32::MIN, |t, p| t.max(rock.at.y + p.y * rock.size()));
                    assert!(top > ground, "{rock:?} is buried");
                }
            }
        }
        assert!(seen > 0, "no rocks anywhere checked");
        for shape in 0..SHAPES {
            let points = shape_points(shape);
            assert_eq!(points.len(), POINTS);
            let lo = points.iter().fold(Vec3::MAX, |a, p| a.min(*p));
            let hi = points.iter().fold(Vec3::MIN, |a, p| a.max(*p));
            assert!(
                lo.max_element() < -0.2 && hi.min_element() > 0.2,
                "shape {shape}: {lo} {hi}"
            );
        }
        assert!((size(0) - SMALLEST).abs() < 1e-6 && size(4) > 1.99 * SMALLEST);
    }
}
