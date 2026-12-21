//! What things are made of. A material is a row of numbers and a set of
//! [`Traits`]; nothing else in the crate asks what a material *is*, only
//! what it can do: an item's part names the traits it needs, and any
//! material that has them will do. So a cloak (its body must drape) is
//! linen, horse leather, bear fur or iron mail alike, and each comes out
//! with its own weight, warmth, shine and silhouette.

use crate::folk::palette::Ramp;
use std::ops::BitOr;

/// What a material can do, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Traits(pub u32);

impl Traits {
    pub const NONE: Traits = Traits(0);
    /// Hangs in folds: a cloak, a robe, a hood can be cut from it.
    pub const DRAPES: Traits = Traits(1);
    /// Bends without breaking: gloves, boots, a grip's wrap.
    pub const FLEXIBLE: Traits = Traits(1 << 1);
    /// A skin with its hair on.
    pub const PELT: Traits = Traits(1 << 2);
    /// Spun and woven thread.
    pub const WOVEN: Traits = Traits(1 << 3);
    /// Riveted metal rings.
    pub const MAIL: Traits = Traits(1 << 4);
    /// Keeps its shape: plates, heads, frames, clasps.
    pub const RIGID: Traits = Traits(1 << 5);
    /// Takes and keeps an edge: blades, axe bits, picks.
    pub const HOLDS_EDGE: Traits = Traits(1 << 6);
    /// Long straight grain: hafts, shafts, bow staves.
    pub const SHAFT: Traits = Traits(1 << 7);
    /// Worth a crown.
    pub const PRECIOUS: Traits = Traits(1 << 8);
    /// Burns: a torch's wrap.
    pub const FLAMMABLE: Traits = Traits(1 << 9);

    /// Every trait and its name, for a readout.
    pub const NAMED: [(Traits, &'static str); 10] = [
        (Traits::DRAPES, "drapes"),
        (Traits::FLEXIBLE, "flexible"),
        (Traits::PELT, "pelt"),
        (Traits::WOVEN, "woven"),
        (Traits::MAIL, "mail"),
        (Traits::RIGID, "rigid"),
        (Traits::HOLDS_EDGE, "holds an edge"),
        (Traits::SHAFT, "shaft"),
        (Traits::PRECIOUS, "precious"),
        (Traits::FLAMMABLE, "flammable"),
    ];

    /// Both sets together.
    pub const fn with(self, other: Traits) -> Traits {
        Traits(self.0 | other.0)
    }

    /// Every trait of `other` is here.
    pub const fn contains(self, other: Traits) -> bool {
        self.0 & other.0 == other.0
    }

    /// Some trait of `other` is here.
    pub const fn intersects(self, other: Traits) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The names of the traits here, in [`Traits::NAMED`]'s order.
    pub fn names(self) -> impl Iterator<Item = &'static str> {
        Traits::NAMED
            .into_iter()
            .filter(move |(t, _)| self.contains(*t))
            .map(|(_, name)| name)
    }
}

impl BitOr for Traits {
    type Output = Traits;
    fn bitor(self, other: Traits) -> Traits {
        self.with(other)
    }
}

/// Where a material comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The beast it was taken from.
    Animal(&'static str),
    /// The plant it was spun from.
    Plant(&'static str),
    Metal,
    Wood,
    Stone,
    Bone,
}

/// How a material's surface is drawn, texel by texel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Smooth,
    /// Thread over thread.
    Weave,
    /// Leather's pores and scars.
    Grain,
    /// Hair in tufts, pale at the tips; its edges are shaggy.
    FurTuft,
    /// Rings, each catching the light.
    RingMail,
    /// Hammer marks.
    Hammered,
    WoodGrain,
    /// Knapped or cut faces.
    Chiseled,
}

/// A material's name in code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MaterialId {
    Linen,
    Wool,
    CrimsonWool,
    CobaltWool,
    ForestWool,
    Silk,
    Hemp,
    CowLeather,
    HorseLeather,
    DeerLeather,
    BoarHide,
    WolfFur,
    BearFur,
    FoxFur,
    Sheepskin,
    IronMail,
    SteelMail,
    BronzeMail,
    Iron,
    Steel,
    Bronze,
    Copper,
    Silver,
    Gold,
    Oak,
    Ash,
    Yew,
    Birch,
    Flint,
    Bone,
    Horn,
}

/// A material: what it is called, what it can do and how it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub id: MaterialId,
    /// As it reads in an item's name: "bear fur", "iron mail".
    pub name: &'static str,
    pub origin: Origin,
    pub traits: Traits,
    /// How freely it hangs, 0 (a board) to 1 (silk).
    pub drape: f32,
    /// How thick a sheet of it is, 0 (silk) to 1 (a bear's winter coat).
    pub thickness: f32,
    /// Kilograms: of a square metre worn, or of a litre forged or carved.
    pub weight: f32,
    /// How well it keeps a body warm, 0 to 10.
    pub warmth: f32,
    /// How much it glints, 0 (wool) to 1 (polished silver).
    pub luster: f32,
    /// How well it stops a blow, and deals one, 0 to 10.
    pub hardness: f32,
    pub pattern: Pattern,
    /// The palette ramp it is drawn in ([`Ramp::index`]).
    pub ramp: u8,
    /// The shade of that ramp it sits at in plain light, 0 to 7.
    pub shade: u8,
    /// The ramp of its pattern's highlights (a pelt's pale tips, verdigris).
    pub accent: u8,
}

const CLOTH: Traits = Traits::DRAPES
    .with(Traits::FLEXIBLE)
    .with(Traits::WOVEN)
    .with(Traits::FLAMMABLE);
const LEATHER: Traits = Traits::DRAPES.with(Traits::FLEXIBLE);
const FUR: Traits = LEATHER.with(Traits::PELT).with(Traits::FLAMMABLE);
const MAIL: Traits = LEATHER.with(Traits::MAIL).with(Traits::RIGID);
const METAL: Traits = Traits::RIGID.with(Traits::HOLDS_EDGE);
const NOBLE: Traits = METAL.with(Traits::PRECIOUS);
const TIMBER: Traits = Traits::RIGID.with(Traits::SHAFT).with(Traits::FLAMMABLE);

/// One row of the catalogue: the looks first, then the numbers
/// `[drape, thickness, weight, warmth, luster, hardness]`.
const fn row(
    id: MaterialId,
    name: &'static str,
    origin: Origin,
    traits: Traits,
    (pattern, ramp, shade, accent): (Pattern, Ramp, u8, Ramp),
    [drape, thickness, weight, warmth, luster, hardness]: [f32; 6],
) -> Material {
    Material {
        id,
        name,
        origin,
        traits,
        drape,
        thickness,
        weight,
        warmth,
        luster,
        hardness,
        pattern,
        ramp: ramp.index(),
        shade,
        accent: accent.index(),
    }
}

use MaterialId as Id;
use Origin::{Animal, Plant};
use Pattern::{Chiseled, FurTuft, Grain, Hammered, RingMail, Smooth, Weave, WoodGrain};
use Ramp::{Blue, Gold, Green, Lime, Rose, Ruby, Stone, Wood};

/// Every material, in [`MaterialId`]'s order.
#[rustfmt::skip]
static CATALOGUE: [Material; MaterialId::ALL.len()] = [
    row(Id::Linen, "linen", Plant("flax"), CLOTH, (Weave, Lime, 6, Lime), [0.85, 0.15, 0.25, 2.0, 0.05, 0.3]),
    row(Id::Wool, "wool", Animal("sheep"), CLOTH, (Weave, Lime, 4, Stone), [0.75, 0.35, 0.45, 6.0, 0.0, 0.4]),
    row(Id::CrimsonWool, "crimson wool", Animal("sheep"), CLOTH, (Weave, Ruby, 4, Ruby), [0.75, 0.35, 0.45, 6.0, 0.0, 0.4]),
    row(Id::CobaltWool, "cobalt wool", Animal("sheep"), CLOTH, (Weave, Blue, 4, Blue), [0.75, 0.35, 0.45, 6.0, 0.0, 0.4]),
    row(Id::ForestWool, "forest wool", Animal("sheep"), CLOTH, (Weave, Green, 3, Green), [0.75, 0.35, 0.45, 6.0, 0.0, 0.4]),
    row(Id::Silk, "silk", Animal("silkworm"), CLOTH, (Smooth, Rose, 5, Rose), [1.0, 0.05, 0.12, 1.5, 0.45, 0.3]),
    row(Id::Hemp, "hemp", Plant("hemp"), CLOTH, (Weave, Wood, 5, Lime), [0.65, 0.3, 0.38, 2.5, 0.0, 0.5]),
    row(Id::CowLeather, "cow leather", Animal("cow"), LEATHER, (Grain, Wood, 3, Wood), [0.5, 0.45, 1.1, 3.0, 0.2, 2.0]),
    row(Id::HorseLeather, "horse leather", Animal("horse"), LEATHER, (Grain, Wood, 2, Wood), [0.45, 0.5, 1.25, 3.0, 0.3, 2.2]),
    row(Id::DeerLeather, "deer leather", Animal("deer"), LEATHER, (Smooth, Wood, 5, Lime), [0.7, 0.3, 0.8, 3.5, 0.1, 1.5]),
    row(Id::BoarHide, "boar hide", Animal("boar"), LEATHER, (Grain, Wood, 1, Stone), [0.35, 0.6, 1.5, 3.5, 0.1, 2.6]),
    row(Id::WolfFur, "wolf fur", Animal("wolf"), FUR, (FurTuft, Stone, 4, Stone), [0.5, 0.8, 1.8, 8.5, 0.05, 1.3]),
    row(Id::BearFur, "bear fur", Animal("bear"), FUR, (FurTuft, Wood, 1, Wood), [0.35, 1.0, 2.4, 10.0, 0.05, 1.6]),
    row(Id::FoxFur, "fox fur", Animal("fox"), FUR, (FurTuft, Gold, 3, Lime), [0.6, 0.65, 1.4, 7.5, 0.1, 1.0]),
    row(Id::Sheepskin, "sheepskin", Animal("sheep"), FUR, (FurTuft, Lime, 6, Lime), [0.45, 0.85, 1.7, 9.0, 0.0, 1.1]),
    row(Id::IronMail, "iron mail", Origin::Metal, MAIL, (RingMail, Stone, 3, Stone), [0.55, 0.4, 7.5, 0.5, 0.7, 5.5]),
    row(Id::SteelMail, "steel mail", Origin::Metal, MAIL, (RingMail, Stone, 5, Stone), [0.6, 0.35, 7.0, 0.5, 0.9, 6.5]),
    row(Id::BronzeMail, "bronze mail", Origin::Metal, MAIL, (RingMail, Gold, 2, Gold), [0.5, 0.45, 8.2, 0.5, 0.75, 5.0]),
    row(Id::Iron, "iron", Origin::Metal, METAL, (Hammered, Stone, 3, Stone), [0.0, 0.3, 7.9, 0.0, 0.6, 7.0]),
    row(Id::Steel, "steel", Origin::Metal, METAL, (Smooth, Stone, 6, Stone), [0.0, 0.25, 7.8, 0.0, 0.95, 9.0]),
    row(Id::Bronze, "bronze", Origin::Metal, METAL, (Hammered, Gold, 3, Gold), [0.0, 0.3, 8.7, 0.0, 0.7, 6.5]),
    row(Id::Copper, "copper", Origin::Metal, METAL, (Hammered, Ruby, 5, Green), [0.0, 0.3, 8.9, 0.0, 0.65, 4.5]),
    row(Id::Silver, "silver", Origin::Metal, NOBLE, (Smooth, Stone, 7, Blue), [0.0, 0.2, 10.5, 0.0, 1.0, 4.0]),
    row(Id::Gold, "gold", Origin::Metal, NOBLE, (Smooth, Gold, 5, Gold), [0.0, 0.2, 19.3, 0.0, 1.0, 2.5]),
    row(Id::Oak, "oak", Origin::Wood, TIMBER, (WoodGrain, Wood, 3, Wood), [0.0, 0.5, 0.75, 0.5, 0.05, 3.0]),
    row(Id::Ash, "ash", Origin::Wood, TIMBER, (WoodGrain, Wood, 6, Lime), [0.0, 0.5, 0.67, 0.5, 0.05, 2.8]),
    row(Id::Yew, "yew", Origin::Wood, TIMBER, (WoodGrain, Wood, 4, Ruby), [0.0, 0.5, 0.67, 0.5, 0.1, 2.6]),
    row(Id::Birch, "birch", Origin::Wood, TIMBER, (WoodGrain, Lime, 6, Stone), [0.0, 0.5, 0.65, 0.5, 0.05, 2.4]),
    row(Id::Flint, "flint", Origin::Stone, METAL, (Chiseled, Stone, 2, Stone), [0.0, 0.5, 2.6, 0.0, 0.4, 6.0]),
    row(Id::Bone, "bone", Origin::Bone, Traits::RIGID, (Smooth, Lime, 7, Lime), [0.0, 0.4, 1.9, 0.0, 0.2, 3.0]),
    row(Id::Horn, "horn", Origin::Bone, Traits::RIGID, (Smooth, Lime, 3, Wood), [0.0, 0.4, 1.3, 0.0, 0.35, 2.5]),
];

impl MaterialId {
    pub const ALL: [MaterialId; 31] = [
        Id::Linen,
        Id::Wool,
        Id::CrimsonWool,
        Id::CobaltWool,
        Id::ForestWool,
        Id::Silk,
        Id::Hemp,
        Id::CowLeather,
        Id::HorseLeather,
        Id::DeerLeather,
        Id::BoarHide,
        Id::WolfFur,
        Id::BearFur,
        Id::FoxFur,
        Id::Sheepskin,
        Id::IronMail,
        Id::SteelMail,
        Id::BronzeMail,
        Id::Iron,
        Id::Steel,
        Id::Bronze,
        Id::Copper,
        Id::Silver,
        Id::Gold,
        Id::Oak,
        Id::Ash,
        Id::Yew,
        Id::Birch,
        Id::Flint,
        Id::Bone,
        Id::Horn,
    ];

    /// The material of this name.
    pub fn get(self) -> &'static Material {
        // The catalogue is in the ids' order (a test holds it to that).
        CATALOGUE.get(self as usize).unwrap_or(&FALLBACK)
    }
}

/// Never read: the catalogue has a row for every id.
static FALLBACK: Material = row(
    Id::Linen,
    "linen",
    Plant("flax"),
    CLOTH,
    (Weave, Lime, 6, Lime),
    [0.85, 0.15, 0.25, 2.0, 0.05, 0.3],
);

impl Material {
    /// Every material there is.
    pub fn all() -> &'static [Material] {
        &CATALOGUE
    }

    pub fn has(&self, traits: Traits) -> bool {
        self.traits.contains(traits)
    }

    /// Where it comes from, in words: "bear", "flax", "metal".
    pub fn source(&self) -> &'static str {
        match self.origin {
            Animal(beast) => beast,
            Plant(plant) => plant,
            Origin::Metal => "metal",
            Origin::Wood => "wood",
            Origin::Stone => "stone",
            Origin::Bone => "bone",
        }
    }
}

/// The materials that have every trait in `required`, in the catalogue's
/// order.
pub fn materials_matching(required: Traits) -> impl Iterator<Item = &'static Material> {
    CATALOGUE.iter().filter(move |m| m.has(required))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_has_a_row_for_every_id_in_order() {
        assert!(MaterialId::ALL.len() >= 26);
        for (k, id) in MaterialId::ALL.into_iter().enumerate() {
            assert_eq!(id as usize, k);
            assert_eq!(id.get().id, id, "{id:?} reads another material's row");
        }
        let names: std::collections::BTreeSet<_> = Material::all().iter().map(|m| m.name).collect();
        assert_eq!(names.len(), MaterialId::ALL.len(), "no name is used twice");
    }

    #[test]
    fn every_number_is_in_its_range() {
        for m in Material::all() {
            assert!((0.0..=1.0).contains(&m.drape), "{}", m.name);
            assert!((0.0..=1.0).contains(&m.thickness), "{}", m.name);
            assert!((0.0..=1.0).contains(&m.luster), "{}", m.name);
            assert!((0.0..=10.0).contains(&m.warmth), "{}", m.name);
            assert!((0.0..=10.0).contains(&m.hardness), "{}", m.name);
            assert!(m.weight > 0.0 && m.weight.is_finite(), "{}", m.name);
            assert!(m.ramp < 8 && m.accent < 8 && m.shade < 8, "{}", m.name);
        }
    }

    #[test]
    fn traits_follow_what_a_material_is() {
        for m in Material::all() {
            // What drapes bends, and nothing with a long grain drapes.
            assert!(
                !m.has(Traits::DRAPES) || m.has(Traits::FLEXIBLE),
                "{}",
                m.name
            );
            assert!(
                !(m.has(Traits::DRAPES) && m.has(Traits::SHAFT)),
                "{}",
                m.name
            );
            // A board does not hang, and what hangs is not a board.
            assert_eq!(m.has(Traits::DRAPES), m.drape > 0.0, "{}", m.name);
            assert_eq!(
                m.has(Traits::PELT),
                m.pattern == Pattern::FurTuft,
                "{}",
                m.name
            );
            assert_eq!(
                m.has(Traits::MAIL),
                m.pattern == Pattern::RingMail,
                "{}",
                m.name
            );
            assert_eq!(
                m.has(Traits::PRECIOUS),
                matches!(m.id, Id::Silver | Id::Gold)
            );
        }
        // Mail is the one metal that drapes.
        let draping_metal: Vec<_> = materials_matching(Traits::DRAPES | Traits::RIGID)
            .map(|m| m.id)
            .collect();
        assert_eq!(draping_metal, [Id::IronMail, Id::SteelMail, Id::BronzeMail]);
    }

    #[test]
    fn matching_gives_exactly_the_materials_with_the_traits() {
        for (t, _) in Traits::NAMED {
            let got: Vec<_> = materials_matching(t).map(|m| m.id).collect();
            assert!(!got.is_empty(), "something has every trait");
            for m in Material::all() {
                assert_eq!(got.contains(&m.id), m.traits.intersects(t));
            }
        }
        assert_eq!(
            materials_matching(Traits::NONE).count(),
            Material::all().len()
        );
        assert_eq!((Traits::DRAPES | Traits::PELT).names().count(), 2);
    }
}
