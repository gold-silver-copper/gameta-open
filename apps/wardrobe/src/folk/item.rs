//! Things made of materials: garments, weapons and tools. A kind of thing
//! (a cloak, a woodcutter's axe) is a list of parts, and each part says
//! what its material must be able to do ([`PartSpec`]). [`CraftedGarment`]
//! and [`CraftedTool`] are made only by `craft`, which refuses a material
//! that cannot do what its part asks: one that exists is one that could be
//! made.

use crate::folk::material::{Material, MaterialId, Traits};
use std::fmt;

/// The most parts any kind has.
pub const MAX_PARTS: usize = 3;

/// One part of a kind of thing and what may be used for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartSpec {
    /// "body", "clasp", "haft".
    pub name: &'static str,
    /// The material must have all of these,
    pub all: Traits,
    /// one of these (when any are named),
    pub any: Traits,
    /// and none of these.
    pub none: Traits,
    /// The thing can be made without this part.
    pub optional: bool,
    /// How much of the material goes into it: square metres of what is
    /// worn, litres of what is forged or carved.
    pub amount: f32,
}

impl PartSpec {
    /// A part that must be there, of a material with `all`.
    const fn of(name: &'static str, all: Traits, amount: f32) -> PartSpec {
        PartSpec {
            name,
            all,
            any: Traits::NONE,
            none: Traits::NONE,
            optional: false,
            amount,
        }
    }

    const fn any(mut self, any: Traits) -> PartSpec {
        self.any = any;
        self
    }

    const fn not(mut self, none: Traits) -> PartSpec {
        self.none = none;
        self
    }

    const fn optional(mut self) -> PartSpec {
        self.optional = true;
        self
    }

    /// Whether the part can be made of `material`.
    pub fn accepts(&self, material: &Material) -> bool {
        material.traits.contains(self.all)
            && (self.any.is_empty() || material.traits.intersects(self.any))
            && !material.traits.intersects(self.none)
    }

    /// The materials the part can be made of, in the catalogue's order.
    pub fn materials(&self) -> impl Iterator<Item = &'static Material> + use<> {
        let spec = *self;
        Material::all().iter().filter(move |m| spec.accepts(m))
    }

    /// What it asks of a material, in words.
    pub fn asks(&self) -> String {
        let mut out: Vec<String> = self.all.names().map(str::to_owned).collect();
        if !self.any.is_empty() {
            out.push(self.any.names().collect::<Vec<_>>().join(" or "));
        }
        out.extend(self.none.names().map(|n| format!("not {n}")));
        out.join(", ")
    }
}

/// Why a thing could not be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftError {
    /// A part the thing cannot do without was given no material.
    Missing {
        item: &'static str,
        part: &'static str,
    },
    /// The material cannot do what the part asks.
    Unsuitable {
        item: &'static str,
        part: &'static str,
        material: MaterialId,
    },
    /// More materials than the thing has parts.
    TooMany {
        item: &'static str,
        given: usize,
        parts: usize,
    },
    /// The thing has no part of that number (parts count from 0).
    NoSuchPart {
        item: &'static str,
        part: usize,
        parts: usize,
    },
}

impl fmt::Display for CraftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            CraftError::Missing { item, part } => {
                write!(f, "a {item} needs a {part}")
            }
            CraftError::Unsuitable {
                item,
                part,
                material,
            } => write!(
                f,
                "{} cannot be the {part} of a {item}",
                material.get().name
            ),
            CraftError::TooMany { item, given, parts } => {
                write!(f, "a {item} has {parts} parts, not {given}")
            }
            CraftError::NoSuchPart { item, part, parts } => {
                write!(f, "a {item} has {parts} parts: none is numbered {part}")
            }
        }
    }
}

impl std::error::Error for CraftError {}

/// The materials of a made thing, part by part: the first is always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Parts {
    primary: MaterialId,
    rest: [Option<MaterialId>; MAX_PARTS - 1],
}

impl Parts {
    /// `chosen` checked against `specs`, part by part; parts past the end
    /// of `chosen` are left out.
    fn fit(
        item: &'static str,
        specs: &[PartSpec],
        chosen: &[Option<MaterialId>],
    ) -> Result<Parts, CraftError> {
        if chosen.len() > specs.len() {
            return Err(CraftError::TooMany {
                item,
                given: chosen.len(),
                parts: specs.len(),
            });
        }
        let mut all = [None; MAX_PARTS];
        for ((spec, slot), k) in specs.iter().zip(&mut all).zip(0..) {
            let part = spec.name;
            match chosen.get(k).copied().flatten() {
                Some(id) if spec.accepts(id.get()) => *slot = Some(id),
                Some(material) => {
                    return Err(CraftError::Unsuitable {
                        item,
                        part,
                        material,
                    });
                }
                None if spec.optional => {}
                None => return Err(CraftError::Missing { item, part }),
            }
        }
        let [first, rest @ ..] = all;
        let part = specs.first().map_or("part", |s| s.name);
        let primary = first.ok_or(CraftError::Missing { item, part })?;
        Ok(Parts { primary, rest })
    }

    fn get(&self, part: usize) -> Option<MaterialId> {
        match part.checked_sub(1) {
            None => Some(self.primary),
            Some(k) => self.rest.get(k).copied().flatten(),
        }
    }

    fn list(&self) -> [Option<MaterialId>; MAX_PARTS] {
        [0, 1, 2].map(|k| self.get(k))
    }

    /// Each part that is there with its spec.
    fn with<'a>(
        &self,
        specs: &'a [PartSpec],
    ) -> impl Iterator<Item = (&'a PartSpec, &'static Material)> + use<'a> {
        let list = self.list();
        specs
            .iter()
            .zip(list)
            .filter_map(|(spec, id)| Some((spec, id?.get())))
    }

    fn weight(&self, specs: &[PartSpec]) -> f32 {
        self.with(specs).map(|(s, m)| s.amount * m.weight).sum()
    }

    /// The parts after the first as they read in a name.
    fn extras<'a>(&self, specs: &'a [PartSpec]) -> impl Iterator<Item = String> + use<'a> {
        self.with(specs)
            .skip(1)
            .map(|(spec, m)| format!("{} {}", m.name, spec.name))
    }
}

/// Where a thing is worn or held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Tunic,
    Legs,
    Boots,
    Gloves,
    Armour,
    Cloak,
    Head,
    MainHand,
    OffHand,
}

impl Slot {
    pub const ALL: [Slot; 9] = [
        Slot::Cloak,
        Slot::Tunic,
        Slot::Armour,
        Slot::Head,
        Slot::Legs,
        Slot::Boots,
        Slot::Gloves,
        Slot::MainHand,
        Slot::OffHand,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Slot::Tunic => "Tunic",
            Slot::Legs => "Legs",
            Slot::Boots => "Boots",
            Slot::Gloves => "Gloves",
            Slot::Armour => "Armour",
            Slot::Cloak => "Cloak",
            Slot::Head => "Head",
            Slot::MainHand => "Main Hand",
            Slot::OffHand => "Off Hand",
        }
    }

    /// A hand holds; every other slot wears.
    pub fn is_hand(self) -> bool {
        matches!(self, Slot::MainHand | Slot::OffHand)
    }
}

named! {
    /// A kind of garment.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum GarmentKind {
        Tunic = "tunic",
        Robe = "robe",
        Doublet = "doublet",
        Trousers = "trousers",
        Boots = "boots",
        Gloves = "gloves",
        Cuirass = "cuirass",
        Brigandine = "brigandine",
        Cloak = "cloak",
        Hood = "hood",
        FurCap = "fur cap",
        KettleHelm = "kettle helm",
        GreatHelm = "great helm",
        Crown = "crown",
    }
}

const SOFT: Traits = Traits::PELT.with(Traits::WOVEN);
const TRIM: PartSpec = PartSpec::of("trim", Traits::NONE, 0.2).any(SOFT).optional();
/// A hard thing that is no cloth of rings and no pole.
const fn solid(name: &'static str, amount: f32) -> PartSpec {
    PartSpec::of(name, Traits::RIGID, amount).not(Traits::DRAPES)
}

impl GarmentKind {
    pub fn slot(self) -> Slot {
        match self {
            GarmentKind::Tunic | GarmentKind::Robe | GarmentKind::Doublet => Slot::Tunic,
            GarmentKind::Trousers => Slot::Legs,
            GarmentKind::Boots => Slot::Boots,
            GarmentKind::Gloves => Slot::Gloves,
            GarmentKind::Cuirass | GarmentKind::Brigandine => Slot::Armour,
            GarmentKind::Cloak => Slot::Cloak,
            GarmentKind::Hood
            | GarmentKind::FurCap
            | GarmentKind::KettleHelm
            | GarmentKind::GreatHelm
            | GarmentKind::Crown => Slot::Head,
        }
    }

    /// Its parts, the body first: what each must be able to do.
    pub fn part_specs(self) -> &'static [PartSpec] {
        const TUNIC: [PartSpec; 2] = [PartSpec::of("body", Traits::DRAPES, 1.8), TRIM];
        const ROBE: [PartSpec; 2] = [
            PartSpec::of("body", Traits::DRAPES.with(Traits::WOVEN), 3.2),
            TRIM,
        ];
        const DOUBLET: [PartSpec; 2] = [
            PartSpec::of("body", Traits::DRAPES, 1.5).not(Traits::MAIL.with(Traits::PELT)),
            solid("buttons", 0.02).optional(),
        ];
        const TROUSERS: [PartSpec; 1] =
            [PartSpec::of("body", Traits::DRAPES, 1.3).not(Traits::MAIL)];
        const BOOTS: [PartSpec; 2] = [
            PartSpec::of("body", Traits::FLEXIBLE, 0.5).not(Traits::WOVEN.with(Traits::MAIL)),
            PartSpec::of("trim", Traits::PELT, 0.1).optional(),
        ];
        const GLOVES: [PartSpec; 1] = [PartSpec::of("body", Traits::FLEXIBLE, 0.15)];
        const CUIRASS: [PartSpec; 1] =
            [PartSpec::of("body", Traits::RIGID, 1.2).not(Traits::SHAFT)];
        const BRIGANDINE: [PartSpec; 2] = [
            PartSpec::of("body", Traits::DRAPES, 1.0).not(Traits::WOVEN),
            PartSpec::of("plates", Traits::RIGID.with(Traits::HOLDS_EDGE), 0.5).optional(),
        ];
        const CLOAK: [PartSpec; 3] = [
            PartSpec::of("body", Traits::DRAPES, 2.5),
            solid("clasp", 0.01).optional(),
            TRIM,
        ];
        const HOOD: [PartSpec; 1] = [PartSpec::of("body", Traits::DRAPES, 0.5)];
        const FUR_CAP: [PartSpec; 1] = [PartSpec::of("body", Traits::PELT, 0.25)];
        const KETTLE: [PartSpec; 1] = [solid("body", 0.16).not(Traits::DRAPES.with(Traits::SHAFT))];
        const GREAT: [PartSpec; 1] = [solid("body", 0.3).not(Traits::DRAPES.with(Traits::SHAFT))];
        const CROWN: [PartSpec; 1] = [PartSpec::of(
            "body",
            Traits::RIGID.with(Traits::PRECIOUS),
            0.04,
        )];
        match self {
            GarmentKind::Tunic => &TUNIC,
            GarmentKind::Robe => &ROBE,
            GarmentKind::Doublet => &DOUBLET,
            GarmentKind::Trousers => &TROUSERS,
            GarmentKind::Boots => &BOOTS,
            GarmentKind::Gloves => &GLOVES,
            GarmentKind::Cuirass => &CUIRASS,
            GarmentKind::Brigandine => &BRIGANDINE,
            GarmentKind::Cloak => &CLOAK,
            GarmentKind::Hood => &HOOD,
            GarmentKind::FurCap => &FUR_CAP,
            GarmentKind::KettleHelm => &KETTLE,
            GarmentKind::GreatHelm => &GREAT,
            GarmentKind::Crown => &CROWN,
        }
    }

    /// How much of the body it covers, for warmth and armour.
    fn cover(self) -> f32 {
        match self {
            GarmentKind::Robe | GarmentKind::Cloak => 1.0,
            GarmentKind::Tunic | GarmentKind::Cuirass | GarmentKind::Brigandine => 0.7,
            GarmentKind::Doublet | GarmentKind::Trousers => 0.6,
            GarmentKind::GreatHelm => 0.35,
            GarmentKind::Hood | GarmentKind::FurCap | GarmentKind::KettleHelm => 0.25,
            GarmentKind::Boots | GarmentKind::Gloves => 0.15,
            GarmentKind::Crown => 0.02,
        }
    }
}

/// A garment that was made: its kind and the material of each part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CraftedGarment {
    kind: GarmentKind,
    parts: Parts,
}

impl CraftedGarment {
    /// A `kind` made of `materials`, one for each of its parts in order
    /// (`None`, or a shorter list, leaves a part out). Refused when a part
    /// it cannot do without has none, or a material cannot do what its
    /// part asks.
    pub fn craft(
        kind: GarmentKind,
        materials: &[Option<MaterialId>],
    ) -> Result<CraftedGarment, CraftError> {
        let parts = Parts::fit(kind.name(), kind.part_specs(), materials)?;
        Ok(CraftedGarment { kind, parts })
    }

    pub fn kind(&self) -> GarmentKind {
        self.kind
    }

    /// What its body is made of.
    pub fn body(&self) -> &'static Material {
        self.parts.primary.get()
    }

    /// The material of part `part` ([`GarmentKind::part_specs`]'s order).
    pub fn part(&self, part: usize) -> Option<&'static Material> {
        self.parts.get(part).map(MaterialId::get)
    }

    /// The material of the part called `name`, when it has one.
    pub fn part_named(&self, name: &str) -> Option<&'static Material> {
        let at = self.kind.part_specs().iter().position(|s| s.name == name)?;
        self.part(at)
    }

    /// Every part's material, in the parts' order.
    pub fn materials(&self) -> [Option<MaterialId>; MAX_PARTS] {
        self.parts.list()
    }

    /// What it is called: "bear fur cloak with bronze clasp".
    pub fn display_name(&self) -> String {
        let body = self.body();
        let noun = match self.kind {
            GarmentKind::Brigandine if self.part(1).is_none() => {
                if body.has(Traits::MAIL) {
                    "hauberk"
                } else {
                    "vest"
                }
            }
            GarmentKind::Hood if body.has(Traits::MAIL) => "coif",
            GarmentKind::FurCap => "cap",
            kind => kind.name(),
        };
        let extras: Vec<_> = self.parts.extras(self.kind.part_specs()).collect();
        let mut name = format!("{} {noun}", body.name);
        if !extras.is_empty() {
            name.push_str(" with ");
            name.push_str(&extras.join(" and "));
        }
        name
    }

    /// Kilograms.
    pub fn weight(&self) -> f32 {
        self.parts.weight(self.kind.part_specs())
    }

    /// How warm it keeps its wearer: the body's warmth over what it
    /// covers, and a little for a trim.
    pub fn warmth(&self) -> f32 {
        let trim = self.part_named("trim").map_or(0.0, |m| m.warmth * 0.1);
        self.body().warmth * self.kind.cover() + trim
    }

    /// How well it stops a blow: the hardness of what it is made of over
    /// what it covers.
    pub fn armor(&self) -> f32 {
        let plates = self.part_named("plates").map_or(0.0, |m| m.hardness * 0.6);
        (self.body().hardness + plates) * self.kind.cover()
    }
}

/// What using a held thing does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionKind {
    Chop,
    Slash,
    Thrust,
    Bash,
    Till,
    PickLock,
    Block,
    HoldLight,
    DrawBow,
}

impl ActionKind {
    pub fn name(self) -> &'static str {
        match self {
            ActionKind::Chop => "chop",
            ActionKind::Slash => "slash",
            ActionKind::Thrust => "thrust",
            ActionKind::Bash => "bash",
            ActionKind::Till => "till",
            ActionKind::PickLock => "pick a lock",
            ActionKind::Block => "block",
            ActionKind::HoldLight => "hold a light",
            ActionKind::DrawBow => "draw a bow",
        }
    }

    /// The action is a blow or a shot: it can hurt.
    pub fn strikes(self) -> bool {
        matches!(
            self,
            ActionKind::Chop
                | ActionKind::Slash
                | ActionKind::Thrust
                | ActionKind::Bash
                | ActionKind::DrawBow
        )
    }
}

/// The light a held thing gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightSpec {
    /// Its colour as linear light.
    pub colour: [f32; 3],
    /// How far it reaches, metres.
    pub reach: f32,
    /// How much of its strength comes and goes, 0 (steady) to 1.
    pub flicker: f32,
}

named! {
    /// A kind of thing held in a hand: a weapon or a tool.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum ToolKind {
        Dagger = "dagger",
        ArmingSword = "arming sword",
        Greatsword = "greatsword",
        Mace = "mace",
        Battleaxe = "battleaxe",
        Spear = "spear",
        Shortbow = "shortbow",
        RoundShield = "round shield",
        KiteShield = "kite shield",
        WoodAxe = "woodcutter's axe",
        Pickaxe = "pickaxe",
        Hoe = "hoe",
        Scythe = "scythe",
        Shovel = "shovel",
        Hammer = "hammer",
        Lockpick = "lockpick",
        Lantern = "lantern",
        Torch = "torch",
    }
}

const EDGE: Traits = Traits::RIGID.with(Traits::HOLDS_EDGE);
const HAFT: PartSpec = PartSpec::of("haft", Traits::SHAFT, 0.6);
const GRIP: PartSpec = PartSpec::of("grip", Traits::FLEXIBLE, 0.02)
    .not(Traits::MAIL)
    .optional();

impl ToolKind {
    /// A weapon; the rest are tools.
    pub fn is_weapon(self) -> bool {
        matches!(
            self,
            ToolKind::Dagger
                | ToolKind::ArmingSword
                | ToolKind::Greatsword
                | ToolKind::Mace
                | ToolKind::Battleaxe
                | ToolKind::Spear
                | ToolKind::Shortbow
                | ToolKind::RoundShield
                | ToolKind::KiteShield
        )
    }

    /// Its parts, the working part first: what each must be able to do.
    pub fn part_specs(self) -> &'static [PartSpec] {
        const DAGGER: [PartSpec; 2] = [PartSpec::of("blade", EDGE, 0.05), GRIP];
        const SWORD: [PartSpec; 2] = [PartSpec::of("blade", EDGE, 0.14), GRIP];
        const GREAT: [PartSpec; 2] = [PartSpec::of("blade", EDGE, 0.28), GRIP];
        const MACE: [PartSpec; 2] = [solid("head", 0.14), HAFT];
        const BATTLEAXE: [PartSpec; 2] = [PartSpec::of("head", EDGE, 0.16), HAFT];
        const SPEAR: [PartSpec; 2] = [PartSpec::of("head", EDGE, 0.04), HAFT];
        const BOW: [PartSpec; 2] = [
            PartSpec::of("stave", Traits::SHAFT, 0.5),
            PartSpec::of("string", Traits::WOVEN, 0.01).optional(),
        ];
        const ROUND: [PartSpec; 2] = [
            solid("board", 2.2),
            PartSpec::of("boss", EDGE, 0.06).optional(),
        ];
        const KITE: [PartSpec; 2] = [
            solid("board", 3.0),
            PartSpec::of("facing", Traits::DRAPES, 0.5)
                .not(Traits::MAIL.with(Traits::PELT))
                .optional(),
        ];
        const AXE: [PartSpec; 2] = [PartSpec::of("head", EDGE, 0.12), HAFT];
        const PICK: [PartSpec; 2] = [PartSpec::of("head", EDGE, 0.2), HAFT];
        const HOE: [PartSpec; 2] = [PartSpec::of("blade", EDGE, 0.06), HAFT];
        const SCYTHE: [PartSpec; 2] = [PartSpec::of("blade", EDGE, 0.08), HAFT];
        const SHOVEL: [PartSpec; 2] = [solid("blade", 0.1), HAFT];
        const HAMMER: [PartSpec; 2] = [
            solid("head", 0.12).not(Traits::DRAPES.with(Traits::SHAFT)),
            HAFT,
        ];
        const LOCKPICK: [PartSpec; 1] = [PartSpec::of("pick", EDGE, 0.002)];
        const LANTERN: [PartSpec; 1] =
            [solid("frame", 0.08).not(Traits::DRAPES.with(Traits::SHAFT))];
        const TORCH: [PartSpec; 2] = [
            PartSpec::of("haft", Traits::SHAFT, 0.3),
            PartSpec::of("wrap", Traits::FLAMMABLE.with(Traits::WOVEN), 0.05),
        ];
        match self {
            ToolKind::Dagger => &DAGGER,
            ToolKind::ArmingSword => &SWORD,
            ToolKind::Greatsword => &GREAT,
            ToolKind::Mace => &MACE,
            ToolKind::Battleaxe => &BATTLEAXE,
            ToolKind::Spear => &SPEAR,
            ToolKind::Shortbow => &BOW,
            ToolKind::RoundShield => &ROUND,
            ToolKind::KiteShield => &KITE,
            ToolKind::WoodAxe => &AXE,
            ToolKind::Pickaxe => &PICK,
            ToolKind::Hoe => &HOE,
            ToolKind::Scythe => &SCYTHE,
            ToolKind::Shovel => &SHOVEL,
            ToolKind::Hammer => &HAMMER,
            ToolKind::Lockpick => &LOCKPICK,
            ToolKind::Lantern => &LANTERN,
            ToolKind::Torch => &TORCH,
        }
    }

    /// It takes both hands: while the main hand holds it the off hand
    /// holds nothing, and the off hand never holds it.
    pub fn two_handed(self) -> bool {
        matches!(
            self,
            ToolKind::Shortbow
                | ToolKind::Greatsword
                | ToolKind::Battleaxe
                | ToolKind::Spear
                | ToolKind::WoodAxe
                | ToolKind::Pickaxe
                | ToolKind::Hoe
                | ToolKind::Scythe
                | ToolKind::Shovel
        )
    }

    /// What using it does.
    pub fn action(self) -> ActionKind {
        match self {
            ToolKind::Dagger | ToolKind::Spear => ActionKind::Thrust,
            ToolKind::ArmingSword | ToolKind::Greatsword | ToolKind::Scythe => ActionKind::Slash,
            ToolKind::Mace | ToolKind::Pickaxe | ToolKind::Hammer => ActionKind::Bash,
            ToolKind::Battleaxe | ToolKind::WoodAxe => ActionKind::Chop,
            ToolKind::Shortbow => ActionKind::DrawBow,
            ToolKind::RoundShield | ToolKind::KiteShield => ActionKind::Block,
            ToolKind::Hoe | ToolKind::Shovel => ActionKind::Till,
            ToolKind::Lockpick => ActionKind::PickLock,
            ToolKind::Lantern | ToolKind::Torch => ActionKind::HoldLight,
        }
    }

    /// The light it gives, if it is one.
    pub fn emits_light(self) -> Option<LightSpec> {
        match self {
            ToolKind::Lantern => Some(LightSpec {
                colour: [1.9, 1.35, 0.7],
                reach: 7.0,
                flicker: 0.1,
            }),
            ToolKind::Torch => Some(LightSpec {
                colour: [2.4, 1.2, 0.4],
                reach: 9.0,
                flicker: 0.45,
            }),
            _ => None,
        }
    }

    /// How hard a blow with it lands for its head's hardness.
    fn force(self) -> f32 {
        match self {
            ToolKind::Greatsword | ToolKind::Battleaxe => 1.6,
            ToolKind::ArmingSword | ToolKind::Mace | ToolKind::Spear => 1.2,
            ToolKind::WoodAxe | ToolKind::Pickaxe | ToolKind::Scythe | ToolKind::Shortbow => 1.0,
            ToolKind::Dagger | ToolKind::Hammer => 0.7,
            ToolKind::Hoe | ToolKind::Shovel | ToolKind::Torch => 0.4,
            ToolKind::RoundShield | ToolKind::KiteShield => 0.3,
            ToolKind::Lockpick | ToolKind::Lantern => 0.05,
        }
    }
}

/// A weapon or tool that was made: its kind and the material of each part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CraftedTool {
    kind: ToolKind,
    parts: Parts,
}

impl CraftedTool {
    /// A `kind` made of `materials`, one for each of its parts in order;
    /// refused as [`CraftedGarment::craft`] refuses.
    pub fn craft(
        kind: ToolKind,
        materials: &[Option<MaterialId>],
    ) -> Result<CraftedTool, CraftError> {
        let parts = Parts::fit(kind.name(), kind.part_specs(), materials)?;
        Ok(CraftedTool { kind, parts })
    }

    pub fn kind(&self) -> ToolKind {
        self.kind
    }

    /// What its working part (blade, head, stave, board) is made of.
    pub fn head(&self) -> &'static Material {
        self.parts.primary.get()
    }

    /// The material of part `part` ([`ToolKind::part_specs`]'s order).
    pub fn part(&self, part: usize) -> Option<&'static Material> {
        self.parts.get(part).map(MaterialId::get)
    }

    /// Every part's material, in the parts' order.
    pub fn materials(&self) -> [Option<MaterialId>; MAX_PARTS] {
        self.parts.list()
    }

    /// What it is called: "iron woodcutter's axe (ash haft)".
    pub fn display_name(&self) -> String {
        let extras: Vec<_> = self.parts.extras(self.kind.part_specs()).collect();
        let mut name = format!("{} {}", self.head().name, self.kind.name());
        if !extras.is_empty() {
            name.push_str(&format!(" ({})", extras.join(", ")));
        }
        name
    }

    /// Kilograms.
    pub fn weight(&self) -> f32 {
        self.parts.weight(self.kind.part_specs())
    }

    /// What a blow with it does: its head's hardness (more for an edge)
    /// by the kind's force, and its weight behind it.
    pub fn damage(&self) -> f32 {
        let head = self.head();
        let edge = if head.has(Traits::HOLDS_EDGE) {
            1.25
        } else {
            1.0
        };
        head.hardness * edge * self.kind.force() + self.weight() * 0.5
    }

    /// What it stops when held up: a shield's board, little else.
    pub fn armor(&self) -> f32 {
        match self.kind.action() {
            ActionKind::Block => self.head().hardness * 1.2,
            _ => 0.0,
        }
    }
}

/// A kind of thing of either sort, for a list that shows both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Garment(GarmentKind),
    Tool(ToolKind),
}

impl ItemKind {
    /// The kinds that go in `slot`: the garments worn there, or, in a
    /// hand, the weapons and tools it can hold (the off hand, only those
    /// one hand is enough for).
    pub fn for_slot(slot: Slot) -> Vec<ItemKind> {
        if slot.is_hand() {
            let fits = |kind: &ToolKind| slot == Slot::MainHand || !kind.two_handed();
            let held = ToolKind::ALL.into_iter().filter(fits);
            return held.map(ItemKind::Tool).collect();
        }
        let worn = GarmentKind::ALL.into_iter().filter(|k| k.slot() == slot);
        worn.map(ItemKind::Garment).collect()
    }

    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Garment(kind) => kind.name(),
            ItemKind::Tool(kind) => kind.name(),
        }
    }

    pub fn part_specs(self) -> &'static [PartSpec] {
        match self {
            ItemKind::Garment(kind) => kind.part_specs(),
            ItemKind::Tool(kind) => kind.part_specs(),
        }
    }

    pub fn craft(self, materials: &[Option<MaterialId>]) -> Result<Item, CraftError> {
        Ok(match self {
            ItemKind::Garment(kind) => Item::Garment(CraftedGarment::craft(kind, materials)?),
            ItemKind::Tool(kind) => Item::Tool(CraftedTool::craft(kind, materials)?),
        })
    }

    /// The kind made plainly: each part it cannot do without of the first
    /// material that will do, the rest left out.
    pub fn plain(self) -> Result<Item, CraftError> {
        let first = |spec: &PartSpec| match spec.optional {
            true => None,
            false => spec.materials().next().map(|m| m.id),
        };
        let materials: Vec<_> = self.part_specs().iter().map(first).collect();
        self.craft(&materials)
    }
}

/// A made thing of either sort.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Garment(CraftedGarment),
    Tool(CraftedTool),
}

impl Item {
    pub fn kind(&self) -> ItemKind {
        match self {
            Item::Garment(g) => ItemKind::Garment(g.kind()),
            Item::Tool(t) => ItemKind::Tool(t.kind()),
        }
    }

    pub fn materials(&self) -> [Option<MaterialId>; MAX_PARTS] {
        match self {
            Item::Garment(g) => g.materials(),
            Item::Tool(t) => t.materials(),
        }
    }

    /// The same thing with part `part` made of `material` (or left out):
    /// refused as crafting it so would be, and when it has no such part.
    pub fn with_part(&self, part: usize, material: Option<MaterialId>) -> Result<Item, CraftError> {
        let kind = self.kind();
        let parts = kind.part_specs().len();
        let mut materials = self.materials();
        let slot = materials.get_mut(..parts).and_then(|m| m.get_mut(part));
        let Some(slot) = slot else {
            return Err(CraftError::NoSuchPart {
                item: kind.name(),
                part,
                parts,
            });
        };
        *slot = material;
        kind.craft(materials.get(..parts).unwrap_or(&materials))
    }

    pub fn display_name(&self) -> String {
        match self {
            Item::Garment(g) => g.display_name(),
            Item::Tool(t) => t.display_name(),
        }
    }

    /// Its numbers on one line: weight, then what its sort has.
    pub fn stats(&self) -> String {
        match self {
            Item::Garment(g) => format!(
                "{:.1} kg  warmth {:.1}  armour {:.1}",
                g.weight(),
                g.warmth(),
                g.armor()
            ),
            // A shield is told by what it stops, the rest by their blow.
            Item::Tool(t) => {
                let action = t.kind().action().name();
                match t.armor() > 0.0 {
                    true => format!("{:.1} kg  armour {:.1}  {action}", t.weight(), t.armor()),
                    false => format!("{:.1} kg  damage {:.1}  {action}", t.weight(), t.damage()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MaterialId as M;

    fn kinds() -> impl Iterator<Item = ItemKind> {
        let garments = GarmentKind::ALL.into_iter().map(ItemKind::Garment);
        garments.chain(ToolKind::ALL.into_iter().map(ItemKind::Tool))
    }

    #[test]
    fn a_cloak_is_cut_from_anything_that_drapes_and_from_nothing_else() {
        for body in [
            M::Linen,
            M::Wool,
            M::CowLeather,
            M::HorseLeather,
            M::WolfFur,
            M::BearFur,
            M::IronMail,
            M::SteelMail,
            M::BronzeMail,
        ] {
            let cloak = CraftedGarment::craft(GarmentKind::Cloak, &[Some(body)]);
            assert_eq!(cloak.map(|c| c.body().id), Ok(body));
        }
        for body in M::ALL {
            let made = CraftedGarment::craft(GarmentKind::Cloak, &[Some(body)]).is_ok();
            assert_eq!(made, body.get().has(Traits::DRAPES), "{body:?}");
        }
        for board in [M::Steel, M::Oak, M::Flint, M::Bone] {
            assert_eq!(
                CraftedGarment::craft(GarmentKind::Cloak, &[Some(board)]),
                Err(CraftError::Unsuitable {
                    item: "cloak",
                    part: "body",
                    material: board
                })
            );
        }
    }

    /// A part is changed where the thing has it, and nowhere else: a
    /// number past the last part is refused, never taken as done.
    #[test]
    fn a_part_that_is_not_there_cannot_be_changed() {
        for kind in kinds() {
            let Ok(plain) = kind.plain() else {
                panic!("a plain {} can be made", kind.name());
            };
            let parts = kind.part_specs().len();
            for (part, of) in plain.materials().into_iter().enumerate().take(parts) {
                assert_eq!(plain.with_part(part, of), Ok(plain), "{}", kind.name());
            }
            for part in [parts, MAX_PARTS, usize::MAX] {
                let refused = CraftError::NoSuchPart {
                    item: kind.name(),
                    part,
                    parts,
                };
                assert_eq!(plain.with_part(part, Some(M::Bronze)), Err(refused));
                assert_eq!(plain.with_part(part, None), Err(refused));
            }
        }
    }

    #[test]
    fn a_part_takes_only_what_its_traits_allow() {
        use GarmentKind::Cloak;
        let cloak = |parts: &[Option<M>]| CraftedGarment::craft(Cloak, parts);
        // A clasp is hard and no cloth of rings; a trim is fur or cloth.
        assert!(cloak(&[Some(M::BearFur), Some(M::Bronze), Some(M::FoxFur)]).is_ok());
        assert!(cloak(&[Some(M::Linen), None, Some(M::Silk)]).is_ok());
        assert!(cloak(&[Some(M::Linen), Some(M::IronMail)]).is_err());
        assert!(cloak(&[Some(M::Linen), Some(M::Wool)]).is_err());
        assert!(cloak(&[Some(M::Linen), None, Some(M::CowLeather)]).is_err());
        assert_eq!(
            cloak(&[None, Some(M::Bronze)]),
            Err(CraftError::Missing {
                item: "cloak",
                part: "body"
            })
        );
        assert!(matches!(
            cloak(&[Some(M::Linen), None, None, None]),
            Err(CraftError::TooMany { .. })
        ));
        // Tools: an edge for a blade, a long grain for a haft.
        let axe = |parts: &[Option<M>]| CraftedTool::craft(ToolKind::WoodAxe, parts);
        assert!(axe(&[Some(M::Iron), Some(M::Ash)]).is_ok());
        assert!(axe(&[Some(M::Flint), Some(M::Oak)]).is_ok());
        assert!(
            axe(&[Some(M::Bone), Some(M::Ash)]).is_err(),
            "bone holds no edge"
        );
        assert!(
            axe(&[Some(M::Iron), Some(M::Iron)]).is_err(),
            "iron is no haft"
        );
        assert!(axe(&[Some(M::Iron)]).is_err(), "an axe needs its haft");
        assert!(CraftedTool::craft(ToolKind::Lockpick, &[Some(M::Linen)]).is_err());
        assert!(CraftedGarment::craft(GarmentKind::Crown, &[Some(M::Iron)]).is_err());
        assert!(CraftedGarment::craft(GarmentKind::Crown, &[Some(M::Gold)]).is_ok());
        assert!(CraftedGarment::craft(GarmentKind::FurCap, &[Some(M::Wool)]).is_err());
    }

    /// Every material a part's list offers crafts, and every other is
    /// refused: the list and the craft are one rule.
    #[test]
    fn what_a_part_offers_is_exactly_what_crafts() {
        for kind in kinds() {
            let Ok(plain) = kind.plain() else {
                panic!("{} cannot be made plainly", kind.name());
            };
            assert_eq!(plain.kind(), kind);
            let specs = kind.part_specs();
            assert!(!specs.is_empty() && specs.len() <= MAX_PARTS);
            assert!(specs.first().is_some_and(|s| !s.optional));
            for (k, spec) in specs.iter().enumerate() {
                let offered: Vec<_> = spec.materials().map(|m| m.id).collect();
                assert!(!offered.is_empty(), "{}: no {}", kind.name(), spec.name);
                assert!(!spec.asks().is_empty() || spec.all.is_empty());
                for id in M::ALL {
                    let made = plain.with_part(k, Some(id));
                    assert_eq!(
                        made.is_ok(),
                        offered.contains(&id),
                        "{} {id:?}",
                        kind.name()
                    );
                    if let Ok(item) = made {
                        assert_eq!(item.materials().get(k).copied().flatten(), Some(id));
                    }
                }
                assert_eq!(plain.with_part(k, None).is_ok(), spec.optional);
            }
        }
    }

    #[test]
    fn names_say_what_a_thing_is_made_of() {
        let garment = |kind, parts: &[Option<M>]| {
            CraftedGarment::craft(kind, parts).map(|g| g.display_name())
        };
        let tool =
            |kind, parts: &[Option<M>]| CraftedTool::craft(kind, parts).map(|t| t.display_name());
        assert_eq!(
            garment(GarmentKind::Cloak, &[Some(M::BearFur), Some(M::Bronze)]),
            Ok("bear fur cloak with bronze clasp".into())
        );
        assert_eq!(
            garment(GarmentKind::Cloak, &[Some(M::SteelMail)]),
            Ok("steel mail cloak".into())
        );
        assert_eq!(
            garment(
                GarmentKind::Cloak,
                &[Some(M::Wool), Some(M::Silver), Some(M::FoxFur)]
            ),
            Ok("wool cloak with silver clasp and fox fur trim".into())
        );
        assert_eq!(
            garment(GarmentKind::Brigandine, &[Some(M::BoarHide)]),
            Ok("boar hide vest".into())
        );
        assert_eq!(
            tool(ToolKind::WoodAxe, &[Some(M::Iron), Some(M::Ash)]),
            Ok("iron woodcutter's axe (ash haft)".into())
        );
        assert_eq!(
            tool(ToolKind::Lockpick, &[Some(M::Silver)]),
            Ok("silver lockpick".into())
        );
    }

    #[test]
    fn numbers_follow_the_materials() {
        let cloak = |body| {
            let Ok(c) = CraftedGarment::craft(GarmentKind::Cloak, &[Some(body)]) else {
                panic!("{body:?} drapes");
            };
            c
        };
        let (linen, bear, mail) = (cloak(M::Linen), cloak(M::BearFur), cloak(M::IronMail));
        assert!(bear.warmth() > linen.warmth() && bear.warmth() > mail.warmth());
        assert!(mail.armor() > bear.armor() && bear.armor() > linen.armor());
        assert!(mail.weight() > bear.weight() && bear.weight() > linen.weight());
        let sword = |blade| {
            let Ok(s) = CraftedTool::craft(ToolKind::ArmingSword, &[Some(blade)]) else {
                panic!("{blade:?} holds an edge");
            };
            s
        };
        assert!(sword(M::Steel).damage() > sword(M::Copper).damage());
        for kind in kinds() {
            let Ok(item) = kind.plain() else {
                panic!("{} cannot be made plainly", kind.name());
            };
            let (weight, name) = match item {
                Item::Garment(g) => (g.weight(), g.display_name()),
                Item::Tool(t) => {
                    assert!(t.damage() > 0.0 && t.damage().is_finite());
                    assert_eq!(
                        t.kind().emits_light().is_some(),
                        t.kind().action() == ActionKind::HoldLight
                    );
                    (t.weight(), t.display_name())
                }
            };
            assert!(weight > 0.0 && weight < 60.0, "{name} weighs {weight}");
            assert!(!item.stats().is_empty());
        }
    }

    #[test]
    fn every_slot_has_kinds_and_every_garment_a_slot() {
        for slot in Slot::ALL {
            let kinds = ItemKind::for_slot(slot);
            assert!(!kinds.is_empty(), "{}", slot.name());
            for kind in kinds {
                match kind {
                    ItemKind::Garment(g) => assert_eq!(g.slot(), slot),
                    ItemKind::Tool(_) => assert!(slot.is_hand()),
                }
            }
        }
    }
}
