//! The megastructure: the world is solid by default, and hollows are
//! carved out of it.
//!
//! Every region's world fills space (`docs/fractals.md`), so wherever
//! nothing is carved, the player is inside a world: in its halls,
//! labyrinths and galleries. Hollows are cut through that at four scales,
//! each a scale about four times smaller than the one before (`SCALES`):
//! caverns kilometres across, halls, chambers and windows. Smaller hollows
//! open off the walls of larger ones, and two that overlap open into each
//! other, so the air is chambers within chambers, the way a sponge or a
//! cave system is: a fractal at the largest scale, dressed at the smaller
//! ones by each region's own fractal world.
//!
//! A hollow is an ellipsoid, turned any way and stretched along its long
//! axis, so some are round caverns and some galleries or shafts. A world
//! stands whole up to a hollow's wall and is cut there (`regions_at` in
//! `world.wgsl`): a body the wall passes through shows its own solid in
//! the cut. Walls between hollows that nearly meet are left thin: arches
//! and bridges.
//!
//! Each scale has at most one hollow to a cell of its own size, placed
//! within `JITTER` of the cell's middle and reaching no further than
//! `REACH` of a cell from it, so a point asks only the eight cells nearest
//! it at each scale. Here is where the hollows are and how they are
//! shaped, from the same hashes the GPU rolls; their distances are WGSL
//! only (`hollows_of` in `world.wgsl`).

use glam::{DVec3, IVec3, Vec3};

/// One scale of hollows.
#[derive(Clone, Copy, Debug)]
pub struct Hollows {
    /// The cells' side, metres: at most one hollow to a cell.
    pub cell: f32,
    /// The least and most of a hollow's middle axis, metres.
    pub radius: (f32, f32),
    /// The most its long axis is over its middle one.
    pub stretch: f32,
    /// The share of cells holding a hollow.
    pub share: f32,
    /// What the cells' rolls are salted with, beside the world's seed.
    pub salt: u32,
}

/// How far a hollow's middle is from its cell's middle at most, as a
/// share of the cell either way.
pub const JITTER: f32 = 0.35;

/// How far a hollow reaches from its middle at most, as a share of its
/// cell (less `GROWTH_MOST`): no further than its cell's neighbours on the
/// side nearer it, so the eight cells nearest a point hold every hollow
/// that can reach it, grown as much as any region grows it.
pub const REACH: f32 = 1.0 - JITTER;

/// How many scales of hollows there are.
pub const SCALE_COUNT: usize = 4;

/// The open air cut out of the worlds: each scale's hollows, and the
/// sky over the roof (`ROOF`).
pub const AIRS: usize = SCALE_COUNT + 1;

/// The megastructure's roof, metres: over it, open sky. Under it the
/// structure runs on down without end; the halls and shafts that reach it
/// break through, so the sky shows overhead in places, and is somewhere to
/// head for.
pub const ROOF: f64 = 3_000.0;

/// Every scale, from the largest: caverns, halls, chambers, windows.
///
/// The caverns are rare: a view across one is earned. The finer scales are
/// common, so the air nearly always opens somewhere near.
pub const SCALES: [Hollows; SCALE_COUNT] = [
    Hollows {
        cell: 24_000.0,
        radius: (5_000.0, 9_000.0),
        stretch: 1.8,
        share: 0.25,
        salt: 0xCA_0E,
    },
    Hollows {
        cell: 6_400.0,
        radius: (1_300.0, 2_400.0),
        stretch: 2.0,
        share: 0.7,
        salt: 0x4A_11,
    },
    Hollows {
        cell: 1_800.0,
        radius: (360.0, 680.0),
        stretch: 2.4,
        share: 0.75,
        salt: 0xC4_A3,
    },
    Hollows {
        cell: 480.0,
        radius: (80.0, 170.0),
        stretch: 2.6,
        share: 0.7,
        salt: 0x3D_05,
    },
];

/// How much a region grows or shrinks the hollows cut through its world, as
/// its visit rolls it (`openness`): a share of each scale's least radius,
/// and never more than `GROWTH_MOST` metres, so a frontier between an open
/// world and a closed one steps the walls by no more than the band the two
/// share.
pub const OPENNESS: (f32, f32) = (-0.35, 0.45);
pub const GROWTH_MOST: f32 = 110.0;

/// How far a region of openness `open` moves the walls of each scale's
/// hollows, metres: out (more air) for a positive one. The roof stays.
pub fn growth(open: f32) -> [f32; AIRS] {
    let mut grow = [0.0; AIRS];
    for (slot, scale) in grow.iter_mut().zip(SCALES) {
        *slot = open * scale.radius.0.min(GROWTH_MOST / OPENNESS.1);
    }
    grow
}

/// One hollow: its middle from its cell's middle, its three half-axes
/// (long, middle, short), and the directions of its long and middle axes.
#[derive(Clone, Copy, Debug)]
pub struct Hollow {
    pub centre: Vec3,
    pub axes: Vec3,
    pub long: Vec3,
    pub middle: Vec3,
}

/// A stable hash of a cell, salted: its coordinates mixed by sums, not
/// `sdf::hash_bits`' exclusive or, under which a cell and its mirror
/// through the origin can share a hash, and the hollows near the origin
/// would mirror each other.
/// `world.wgsl`'s `cell_bits` is its twin, bit for bit.
pub fn cell_bits(cell: IVec3, salt: u32) -> u32 {
    let mut h = crate::num::bits32(cell.x)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(crate::num::bits32(cell.y).wrapping_mul(0x85EB_CA77))
        .wrapping_add(crate::num::bits32(cell.z).wrapping_mul(0xC2B2_AE3D))
        ^ salt.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// A byte of a hash, as a roll in `(0, 1)`.
fn byte(bits: u32, k: u32) -> f32 {
    (crate::num::count32((bits >> (8 * k)) & 0xFF) + 0.5) / 256.0
}

impl Hollows {
    /// The farthest any of these hollows reaches from its middle, metres.
    pub fn reach(&self) -> f32 {
        (self.radius.1 * self.stretch).min(self.cell * REACH - GROWTH_MOST)
    }

    /// Whether `cell` holds a hollow in the world `seed`, and if so its
    /// middle from the cell's middle: one hash.
    pub fn centre(&self, cell: IVec3, seed: u32) -> Option<Vec3> {
        let bits = cell_bits(cell, seed ^ self.salt);
        if byte(bits, 0) >= self.share {
            return None;
        }
        let at = Vec3::new(byte(bits, 1), byte(bits, 2), byte(bits, 3));
        Some((at - 0.5) * (self.cell * 2.0 * JITTER))
    }

    /// The hollow of `cell`, its middle at `centre` (`Hollows::centre`):
    /// its size, stretch and turn from three hashes more.
    pub fn shaped(&self, cell: IVec3, seed: u32, centre: Vec3) -> Hollow {
        let salt = seed ^ self.salt;
        let [a, b, c] = [1, 2, 3].map(|k| cell_bits(cell, salt ^ k));
        let (least, most) = self.radius;
        // Small ones more often than large.
        let middle = least + (most - least) * byte(a, 0) * byte(a, 0);
        let long = (middle * (1.0 + (self.stretch - 1.0) * byte(a, 1)))
            .min(self.cell * REACH - GROWTH_MOST);
        let short = middle * (0.55 + 0.45 * byte(a, 2));
        let axis = (Vec3::new(byte(a, 3), byte(b, 0), byte(b, 1)) - 0.5).normalize_or(Vec3::Y);
        let across = Vec3::new(byte(b, 2), byte(b, 3), byte(c, 0)) - 0.5;
        Hollow {
            centre,
            axes: Vec3::new(long, middle.min(long), short.min(middle).min(long)),
            long: axis,
            middle: axis.cross(across).normalize_or(Vec3::X),
        }
    }

    /// The hollow of `cell` in the world `seed`, if it holds one.
    pub fn hollow(&self, cell: IVec3, seed: u32) -> Option<Hollow> {
        self.centre(cell, seed)
            .map(|centre| self.shaped(cell, seed, centre))
    }

    /// A lower bound on how far outside these hollows `p` is in the world
    /// `seed`, metres (negative inside one), each grown by `grown`: an
    /// ellipsoid's `(|q / axes| - 1) * least axis` changes no faster than
    /// the distance.
    pub fn outside(&self, p: DVec3, seed: u32, grown: f32) -> f64 {
        let size = f64::from(self.cell);
        let home = (p / size).floor().as_ivec3();
        let mut least = f64::INFINITY;
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let cell = home + IVec3::new(x, y, z);
                    let Some(hollow) = self.hollow(cell, seed) else {
                        continue;
                    };
                    let middle = (cell.as_dvec3() + 0.5) * size + hollow.centre.as_dvec3();
                    let q = (p - middle).as_vec3();
                    let short = hollow.long.cross(hollow.middle);
                    let local = Vec3::new(q.dot(hollow.long), q.dot(hollow.middle), q.dot(short))
                        / hollow.axes;
                    let d = (local.length() - 1.0) * hollow.axes.min_element() - grown;
                    least = least.min(f64::from(d));
                }
            }
        }
        least
    }
}

/// The middles of the hollows of scale `scale` within a few cells of
/// `near` that a player can stand in, in the world, nearest first.
pub fn hollows_near(scale: usize, near: DVec3, seed: u32) -> Vec<DVec3> {
    let Some(hollows) = SCALES.get(scale) else {
        return Vec::new();
    };
    let size = f64::from(hollows.cell);
    let home = (near / size).floor().as_ivec3();
    let mut found: Vec<DVec3> = (-2..=2)
        .flat_map(|x| (-2..=2).flat_map(move |y| (-2..=2).map(move |z| IVec3::new(x, y, z))))
        .filter_map(|offset| {
            let cell = home + offset;
            let centre = hollows.centre(cell, seed)?;
            Some((cell.as_dvec3() + 0.5) * size + centre.as_dvec3())
        })
        .collect();
    found.sort_by(|a, b| a.distance(near).total_cmp(&b.distance(near)));
    found
}
