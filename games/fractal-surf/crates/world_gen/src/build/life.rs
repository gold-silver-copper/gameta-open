//! What a region's creatures are like (`docs/creatures.md`): the body they
//! take and how they behave, rolled per region the way its time of day is.
//!
//! Nothing here moves a creature: the game simulates and draws them on the
//! GPU (`game::rendering::creatures`), reading these numbers from the
//! region's record (`explore::gpu::record_of`). How a creature moves
//! comes from the world's field round it; these only lean it.

use super::{Dials, TimeOfDay};
use crate::content::BiomeKit;
use crate::rng::{pick, unit_hash};

/// A creature's body: one of a small set of cheap distance-field fractals,
/// a few folds each, nothing like the world's own field (far too heavy to
/// trace per body, and a creature of the walls' own shape would vanish
/// into them). A world names the bodies that suit it (`WorldDef::bodies`).
/// They animate by moving their own parameters (`creatures_draw.wgsl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Body {
    /// Spheres nested in spheres by inversion, breathing.
    Spheres,
    /// A body folded in mirrors, its fold angle beating like wings.
    Mirror,
    /// A tetrahedron of tetrahedra, shimmering as its folds twist.
    Tetra,
    /// A small Mandelbox, its fold opening and closing.
    Box,
    /// A Mandelbulb of low power, the power rising and falling.
    Bulb,
    /// Kali's folds: a knot of filaments, its fold rippling.
    Kali,
    /// A drifter: a ray of folded mirrors, broad and flat, its wings
    /// beating slowly as its fold angle swings.
    Ray,
    /// A drifter: a bell of nested shells breathing, its power rising and
    /// falling, trailing folded filaments.
    Bell,
    /// A drifter: a long chain of folded links, twisting along its length
    /// as it turns.
    Chain,
}

impl Body {
    /// Every body.
    pub const ALL: [Self; 9] = [
        Self::Spheres,
        Self::Mirror,
        Self::Tetra,
        Self::Box,
        Self::Bulb,
        Self::Kali,
        Self::Ray,
        Self::Bell,
        Self::Chain,
    ];

    /// The number the creature shaders branch on.
    pub const fn code(self) -> f32 {
        match self {
            Self::Spheres => 0.0,
            Self::Mirror => 1.0,
            Self::Tetra => 2.0,
            Self::Box => 3.0,
            Self::Bulb => 4.0,
            Self::Kali => 5.0,
            Self::Ray => 6.0,
            Self::Bell => 7.0,
            Self::Chain => 8.0,
        }
    }
}

/// The bodies of the canyon kits, which are no world of their own.
const CANYON_BODIES: &[Body] = &[Body::Tetra, Body::Kali];

/// The drifters' bodies: richer than the schools', since there are few of
/// them and they are seen large. Every region rolls one.
pub const DRIFTER_BODIES: &[Body] = &[Body::Ray, Body::Bell, Body::Chain];

/// How a region's creatures behave and look, beyond what its field and
/// palette already give them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Life {
    /// How tightly a school holds together, 0 to 1.
    pub tightness: f32,
    /// How fast they go, a share of their kind's own pace.
    pub speed: f32,
    /// How far they keep from the player, 0 to 1.
    pub skittish: f32,
    /// A school body's length, metres; a mote is a tenth of it.
    pub size: f32,
    pub body: Body,
    /// Its drifters' body (`DRIFTER_BODIES`).
    pub drifter: Body,
    /// How brightly they glow, 0 (a clear noon) to 1 (night).
    pub glow: f32,
    /// Where on the palette their bodies are painted.
    pub hue: f32,
}

impl Life {
    /// The life of a region of `kit` seen with `dials`, from the region's
    /// seed (`dials.seed`).
    pub fn of(kit: BiomeKit, dials: &Dials) -> Self {
        let roll = |salt: u64| unit_hash(dials.seed, 0x11FE_0000 ^ salt);
        let bodies = kit.world().map_or(CANYON_BODIES, |world| world.bodies);
        let body = pick(bodies, roll(1)).unwrap_or(Body::Spheres);
        let drifter = pick(DRIFTER_BODIES, roll(7)).unwrap_or(Body::Ray);
        let glow = match dials.time {
            TimeOfDay::Night => 1.0,
            TimeOfDay::BlueHour => 0.8,
            TimeOfDay::Dusk => 0.55,
            TimeOfDay::Dawn => 0.4,
            TimeOfDay::Golden => 0.3,
            TimeOfDay::Noon => 0.1,
            // As authored: by how dark the world is lit (a lower exposure
            // is a darker scene).
            TimeOfDay::Authored => ((13.0 - kit.lighting().exposure_ev100) / 6.0).clamp(0.15, 1.0),
        };
        Self {
            tightness: roll(2),
            speed: 0.7 + 0.6 * roll(3),
            skittish: roll(4),
            size: (1.5 + 3.0 * roll(5)) * dials.scale,
            body,
            drifter,
            glow,
            hue: 0.3 + 0.5 * roll(6),
        }
    }

    /// The numbers the GPU reads, two vec4s of the region's record
    /// (`world.wgsl`, `Region::life`).
    pub fn words(&self) -> [f32; 8] {
        [
            self.tightness,
            self.speed,
            self.skittish,
            self.size,
            self.body.code(),
            self.glow,
            self.hue,
            self.drifter.code(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ALL_BIOME_KITS;

    /// Every world names a body, and a region rolls one of its world's;
    /// and its drifters' one of theirs, every one of them met somewhere.
    /// Rolled for 64 regions of every kit (dials of seeds 0 to 63).
    #[test]
    fn every_region_takes_one_of_its_worlds_bodies() {
        let mut drifters = std::collections::HashSet::new();
        for (k, kit) in ALL_BIOME_KITS.iter().enumerate() {
            let bodies = kit.world().map_or(CANYON_BODIES, |world| world.bodies);
            assert!(!bodies.is_empty(), "{kit:?} names no body");
            for seed in 0..64u64 {
                let dials = Dials::of(seed * 977 + u64::try_from(k).unwrap());
                let life = Life::of(*kit, &dials);
                assert!(bodies.contains(&life.body));
                assert!(DRIFTER_BODIES.contains(&life.drifter));
                drifters.insert(life.drifter);
                assert!(!DRIFTER_BODIES.contains(&life.body), "a school of drifters");
                assert_eq!(
                    life,
                    Life::of(*kit, &dials),
                    "the same region, the same life"
                );
                assert!((0.0..=1.0).contains(&life.glow));
                assert!(life.size > 0.0);
            }
        }
        assert_eq!(drifters.len(), DRIFTER_BODIES.len(), "{drifters:?}");
    }
}
