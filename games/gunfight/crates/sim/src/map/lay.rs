//! A material's tones laid in a thing built of it (`Lay`): each
//! voxel's tone from where it is in the thing's own frame (along its long
//! side, how deep in from its faces), written into the voxel once, when the
//! thing is built (`map::build`). The drawing reads the voxel's tone as
//! it is; a hole shows the tones inside.

use glam::{IVec3, Vec2, Vec3};
use serde::Deserialize;

/// How a material's tones are laid in the voxels of a thing built of it
/// (in the thing's own frame, along its long side, from its faces in):
/// each tone named by its place in the row's `tones`. Sizes in metres.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub enum Lay {
    /// Its first tone throughout.
    #[default]
    Plain,
    /// Bricks in a stretcher bond: each brick's size (along, across, up),
    /// the mortar between; a brick's tone picked among `bricks`.
    Bond {
        #[serde(deserialize_with = "vec3")]
        brick_m: Vec3,
        mortar_m: f32,
        bricks: Vec<u8>,
        mortar: u8,
    },
    /// Aggregate: the body's tone, stones a share of the voxels a darker
    /// or a lighter one, the lift lines of its pour every `lift_m` darker.
    Aggregate {
        base: u8,
        dark: u8,
        light: u8,
        stones: f32,
        lift_m: f32,
    },
    /// Boards `width_m` wide with a gap between, their tones along their
    /// grain.
    Planks {
        boards: Vec<u8>,
        gap: u8,
        width_m: f32,
        gap_m: f32,
        grain_m: f32,
    },
    /// Bags in courses, each `bag_m`, a seam between their ends.
    Lumps {
        #[serde(deserialize_with = "vec3")]
        bag_m: Vec3,
        bags: Vec<u8>,
        seam: u8,
    },
    /// Corrugated sheet: ridges every `pitch_m`, rust a share of it.
    Corrugated {
        base: u8,
        ridge: u8,
        rust: u8,
        pitch_m: f32,
        rusted: f32,
    },
    /// Plate: one tone, a bolt every `bolt_m`.
    Plate { base: u8, bolt: u8, bolt_m: f32 },
    /// Board: its faces' paper, its core.
    Board { paper: u8, core: u8 },
    /// A mottle of its tones.
    Mottle { tones: Vec<u8> },
    /// One tone flecked with another, a share of the voxels.
    Fleck { base: u8, fleck: u8, share: f32 },
}

impl Lay {
    /// Whether its sizes are above nought and its shares within 0 to 1.
    pub fn measured(&self) -> bool {
        let share = |x: f32| (0.0..=1.0).contains(&x);
        match self {
            Self::Plain | Self::Board { .. } => true,
            Self::Bond {
                brick_m, mortar_m, ..
            } => brick_m.min_element() > 0.0 && *mortar_m >= 0.0,
            Self::Aggregate { stones, lift_m, .. } => share(*stones) && *lift_m > 0.0,
            Self::Planks {
                width_m,
                gap_m,
                grain_m,
                ..
            } => *width_m > 0.0 && *gap_m >= 0.0 && *grain_m > 0.0,
            Self::Lumps { bag_m, .. } => bag_m.min_element() > 0.0,
            Self::Corrugated {
                pitch_m, rusted, ..
            } => *pitch_m > 0.0 && share(*rusted),
            Self::Plate { bolt_m, .. } => *bolt_m > 0.0,
            Self::Mottle { tones } => !tones.is_empty(),
            Self::Fleck { share: s, .. } => share(*s),
        }
    }

    /// Every tone it names.
    pub fn tones(&self) -> Vec<u8> {
        match self {
            Self::Plain => vec![0],
            Self::Bond { bricks, mortar, .. } => [&bricks[..], &[*mortar]].concat(),
            Self::Aggregate {
                base, dark, light, ..
            } => vec![*base, *dark, *light],
            Self::Planks { boards, gap, .. } => [&boards[..], &[*gap]].concat(),
            Self::Lumps { bags, seam, .. } => [&bags[..], &[*seam]].concat(),
            Self::Corrugated {
                base, ridge, rust, ..
            } => vec![*base, *ridge, *rust],
            Self::Plate { base, bolt, .. } => vec![*base, *bolt],
            Self::Board { paper, core } => vec![*paper, *core],
            Self::Mottle { tones } => tones.clone(),
            Self::Fleck { base, fleck, .. } => vec![*base, *fleck],
        }
    }
}

/// Where a voxel is in the thing being built: its middle (m, the thing's
/// frame, from its footprint's middle on the ground), its place (voxels),
/// the thing's long side (a unit across the ground), how many whole voxels
/// in it is from its nearest side, and the voxel's side (m).
pub struct At {
    pub p: Vec3,
    pub v: IVec3,
    pub along: Vec2,
    pub depth: i32,
    pub voxel_m: f32,
}

/// The tone `lay` gives the voxel `at`: its place in its row's tones.
pub fn tone(lay: &Lay, at: &At) -> u8 {
    let p = at.p;
    let u = p.truncate().dot(at.along);
    let w = p.truncate().dot(at.along.perp());
    let px = at.voxel_m;
    // The tone of `list` a share `x` (0 to 1) picks.
    let pick = |list: &[u8], x: f32| {
        let i = ((x * list.len() as f32) as usize).min(list.len().saturating_sub(1));
        list.get(i).copied().unwrap_or(0)
    };
    let even = |course: f32| (course as i32).rem_euclid(2) == 0;
    match lay {
        Lay::Plain => 0,
        Lay::Bond {
            brick_m,
            mortar_m,
            bricks,
            mortar,
        } => {
            let course_h = brick_m.z + mortar_m;
            let course = (p.z / course_h).floor();
            let in_course = p.z - course * course_h;
            let pitch = brick_m.x + mortar_m;
            let shifted = if even(course) { 0.0 } else { pitch * 0.5 };
            let brick = ((u + shifted) / pitch).floor();
            let in_brick = u + shifted - brick * pitch;
            let across = brick_m.y + mortar_m;
            let row = (w / across).floor();
            let in_row = w - row * across;
            let joint = in_course > brick_m.z
                || in_brick > brick_m.x
                || (at.depth > 0 && in_row > brick_m.y && in_row - brick_m.y < px);
            if joint {
                *mortar
            } else {
                pick(bricks, hash3(brick as i32, course as i32, row as i32))
            }
        }
        Lay::Aggregate {
            base,
            dark,
            light,
            stones,
            lift_m,
        } => {
            let h = hash3(at.v.x, at.v.y, at.v.z);
            let lift = (p.z / lift_m).fract() < px / lift_m;
            if lift || h < stones * 0.5 {
                *dark
            } else if h < *stones {
                *light
            } else {
                *base
            }
        }
        Lay::Planks {
            boards,
            gap,
            width_m,
            gap_m,
            grain_m,
        } => {
            let board = (w / (width_m + gap_m)).floor();
            let in_board = w - board * (width_m + gap_m);
            if in_board > *width_m {
                return *gap;
            }
            let grain = noise(Vec2::new(u / grain_m, board * 3.1), 7);
            pick(boards, grain)
        }
        Lay::Lumps { bag_m, bags, seam } => {
            let course = (p.z / bag_m.z).floor();
            let shifted = if even(course) { 0.0 } else { bag_m.x * 0.5 };
            let bag = ((u + shifted) / bag_m.x).floor();
            let in_bag = u + shifted - bag * bag_m.x;
            if in_bag.min(bag_m.x - in_bag) < px {
                *seam
            } else {
                pick(bags, hash3(bag as i32, course as i32, 3))
            }
        }
        Lay::Corrugated {
            base,
            ridge,
            rust,
            pitch_m,
            rusted,
        } => {
            if noise(Vec2::new(u, p.z) * 4.0, 11) < *rusted {
                *rust
            } else if (u / pitch_m).fract() < 0.5 {
                *ridge
            } else {
                *base
            }
        }
        Lay::Plate { base, bolt, bolt_m } => {
            let (a, b) = ((u / bolt_m).fract(), (p.z / bolt_m).fract());
            if a < px / bolt_m && b < px / bolt_m {
                *bolt
            } else {
                *base
            }
        }
        Lay::Board { paper, core } => {
            if at.depth == 0 {
                *paper
            } else {
                *core
            }
        }
        Lay::Mottle { tones } => pick(tones, noise(p.truncate() * 20.0, 5)),
        Lay::Fleck { base, fleck, share } => {
            if hash3(at.v.x, at.v.y, at.v.z) < *share {
                *fleck
            } else {
                *base
            }
        }
    }
}

/// A hash of three integers in [0, 1): the same sums as `hash_3d` in
/// `assets/shaders/bricks/arith.wesl`.
pub fn hash3(i: i32, j: i32, k: i32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x8da6_b343)
        ^ (j as u32).wrapping_mul(0xd816_3841)
        ^ (k as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth value noise at `p` (in cells), 0 to 1: the field named `salt`.
pub fn noise(p: Vec2, salt: u64) -> f32 {
    0.5 + 0.5 * seed::Noise::value(0, salt).at(p.x, p.y)
}

/// A size written `(x, y, z)`.
fn vec3<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
    <(f32, f32, f32)>::deserialize(d).map(|(x, y, z)| Vec3::new(x, y, z))
}

/// An sRGB colour written `#rrggbb` (the game's one reader of them: the
/// drawing's palette reads its colours with it too).
pub fn hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    let byte = |i: usize| u8::from_str_radix(digits.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smooth noise a material's tones are laid by is a share, from 0
    /// to 1, wherever it is asked, however far from the map's middle: a
    /// point past the last cell an `i32` counts must not overflow the
    /// cell arithmetic (stack plan F2: the cell after `i32::MAX` panicked
    /// in a dev build).
    #[test]
    fn the_noise_is_a_share_however_far_out() {
        for far in [3.0e9, -3.0e9, f32::MAX, f32::MIN] {
            for p in [Vec2::new(far, 0.5), Vec2::new(0.5, far), Vec2::splat(far)] {
                let n = noise(p, 5);
                assert!((0.0..=1.0).contains(&n), "noise at {p}: {n}");
            }
        }
    }
}
