//! What an item is, as the item files define it: the fields the game reads
//! so far, by kind. A field not read yet is left out (serde skips it).
use serde::Deserialize;

use super::ballistics::{Jacket, Projectile, ShapeFamily};

/// One kind of item, as the data defines it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemDef {
    /// Its text id (`weapon.condor_lmg`), unique across the item files.
    pub id: String,
    pub name: String,
    /// What a narrow place (the slots, the readout) calls it, where the
    /// rule in `ItemDef::short` would not say it well.
    #[serde(default)]
    pub short: Option<String>,
    pub mass_kg: f32,
    /// Its size laid flat (m): long, wide.
    pub size_m: (f32, f32),
    /// The cells it takes in a grid, long by wide.
    pub footprint: (u8, u8),
    /// How many make a heap of it (loose rounds), if they heap.
    #[serde(default)]
    pub stack: Option<u32>,
    pub look: ItemLook,
    pub kind: ItemKind,
    /// How it is worn, if it is.
    #[serde(default)]
    pub worn: Option<WornDef>,
    /// How good it is, 0 (junk, old) to 4 (a soldier's best): a kit's draw
    /// takes nothing above its tier.
    #[serde(default = "one")]
    pub tier: f32,
    /// What it is good for, as a kit's draw asks (`civ`, `mil`, `old`,
    /// `police`, `work`, `camo`...).
    #[serde(default)]
    pub tags: Vec<String>,
    /// The model it is drawn as (`assets/models/<name>.ron`), where not
    /// its class's or category's.
    #[serde(default)]
    pub model: Option<String>,
}

/// What an item is made of, mainly: its material, and the share of its
/// box the material fills (none: all of it).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemLook {
    pub material: String,
    #[serde(default)]
    pub fill: Option<f32>,
    /// Its colour (linear 0..=1 sRGB channels), where the data gives one.
    #[serde(default, deserialize_with = "present")]
    pub color: Option<(f32, f32, f32)>,
    /// The colour of its parts marked `accent`.
    #[serde(default, deserialize_with = "present")]
    pub accent: Option<(f32, f32, f32)>,
    /// Its shape seen from above (a gun's, a part's and a magazine's are
    /// given with their kind instead: `ItemDef::profile`).
    #[serde(default)]
    pub profile: Vec<ProfilePart>,
    /// A garment's cloth as it shows on the body, where it is one.
    #[serde(default)]
    pub cloth: Option<Cloth>,
}

/// A garment's cloth: its pattern and its three tones (sRGB, 0..=1). A
/// weave finer than a voxel (denim, knit) shows as its first tone; a
/// camouflage's blotches and a check's squares stay (`body::model`'s
/// skin tones say where each falls).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Cloth {
    pub pattern: ClothPattern,
    pub tones: [(f32, f32, f32); 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ClothPattern {
    Plain,
    Knit,
    Denim,
    Leather,
    Nylon,
    Camouflage,
    Check,
}

/// A rectangle of an item's shape seen from above: its middle from the
/// item's (m, along and across its length), its size (m), and whether it
/// is of another material than the item's or in its accent colour.
/// A gun's or a part's rectangles are drawn from the side, across being
/// up from the bore; what a part is tells the hands where to go
/// (`weapon::Assembly`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProfilePart {
    #[serde(default)]
    pub part: PartKind,
    pub at_m: (f32, f32),
    pub size_m: (f32, f32),
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub accent: bool,
    /// Drawn round (an ellipse in its box: a drum).
    #[serde(default)]
    pub round: bool,
    /// How much narrower one end is than the other, a share of its size
    /// across: positive its front (+x) end, negative its rear (a stock's
    /// wrist narrower than its butt).
    #[serde(default)]
    pub taper: f32,
}

/// What a rectangle of a gun is: what the hands care for (the stock the
/// shoulder bears on, the grip, the magazine's well, the handle, slide or
/// pump that racks it, the sights the eye looks along), and what its
/// matter is made as (`items::model`: how thick it is across, where a
/// mounted part goes on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum PartKind {
    Stock,
    Grip,
    Magazine,
    Handle,
    Slide,
    Pump,
    Sight,
    Body,
    Handguard,
    Barrel,
    Muzzle,
    Rail,
    Port,
    TriggerGuard,
    Cylinder,
    Belt,
    Cover,
    Lens,
    Control,
    #[default]
    #[serde(other)]
    Other,
}

impl ItemDef {
    /// Its shape seen from above, wherever the data gives it (empty: none).
    pub fn profile(&self) -> &[ProfilePart] {
        match &self.kind {
            ItemKind::Weapon(w) if !w.profile.is_empty() => &w.profile,
            ItemKind::Magazine(m) if !m.profile.is_empty() => &m.profile,
            ItemKind::Attachment(a) if !a.profile.is_empty() => &a.profile,
            _ => &self.look.profile,
        }
    }

    /// Its name in at most `SHORT_CHARS` letters: the data's `short`, else
    /// its name up to a comma (a colour or a pattern), its whole words as
    /// far as they fit (a gun's maker's name and calibre), cut only where
    /// even the first word does not.
    pub fn short(&self) -> String {
        if let Some(short) = &self.short {
            return short.chars().take(SHORT_CHARS).collect();
        }
        let name = self.name.split(',').next().unwrap_or(&self.name).trim();
        let mut out = String::new();
        for word in name.split_whitespace() {
            let wider = out.chars().count() + usize::from(!out.is_empty()) + word.chars().count();
            if wider > SHORT_CHARS {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
        if out.is_empty() {
            name.chars().take(SHORT_CHARS).collect()
        } else {
            out
        }
    }
}

/// The most letters of an item's short name.
pub const SHORT_CHARS: usize = 14;

/// A field written plainly that may be left out.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<(f32, f32, f32)>, D::Error> {
    <(f32, f32, f32)>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum ItemKind {
    Weapon(WeaponDef),
    Magazine(MagazineDef),
    Ammo(AmmoDef),
    Attachment(AttachmentDef),
    Armor(ArmorDef),
    Container(ContainerDef),
    Medical(MedicalDef),
    Grenade(GrenadeDef),
    Clothing,
    HearingProtection,
    Provision(Provision),
    /// A paper map: each sheet carries its own marks (`crate::atlas`).
    Map,
    Furniture(Furniture),
    /// Portable finds without a use action.
    Salvage,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Furniture {
    pub rest: Rest,
    pub height_m: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Rest {
    Seat,
    Bed,
}

/// A non-stackable package. Mass on the item definition is full mass.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Provision {
    pub kind: Serving,
    pub portions: std::num::NonZeroU8,
    pub empty_kg: f32,
    /// Calendar hours of ordinary activity supplied by one portion.
    pub hours: std::num::NonZeroU8,
    /// Physical time to consume one portion, in simulation steps.
    pub use_ticks: std::num::NonZeroU16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Serving {
    Water,
    Food,
}

impl ItemDef {
    pub fn provision(&self) -> Option<Provision> {
        match &self.kind {
            ItemKind::Provision(p) => Some(*p),
            _ => None,
        }
    }

    pub fn furniture(&self) -> Option<Furniture> {
        match &self.kind {
            ItemKind::Furniture(f) => Some(*f),
            _ => None,
        }
    }

    pub fn is_map(&self) -> bool {
        matches!(self.kind, ItemKind::Map)
    }
}

/// A socket of a gun or a part: its name, the tag a part mounted there
/// carries, whether it must be filled, and the part it comes with.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SocketDef {
    pub id: String,
    pub interface: String,
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
}

/// A gun's class: what it is drawn as (the model named after it, unless
/// its item names another), how a bot fights with it, the sound it makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum GunClass {
    Pistol,
    Revolver,
    Smg,
    Carbine,
    Rifle,
    Battle,
    Dmr,
    Bolt,
    Shotgun,
    Lmg,
}

impl GunClass {
    /// Its model's name.
    pub fn model(self) -> &'static str {
        match self {
            GunClass::Pistol => "pistol",
            GunClass::Revolver => "revolver",
            GunClass::Smg => "smg",
            GunClass::Carbine => "carbine",
            GunClass::Rifle => "rifle",
            GunClass::Battle => "battle",
            GunClass::Dmr => "dmr",
            GunClass::Bolt => "bolt",
            GunClass::Shotgun => "shotgun",
            GunClass::Lmg => "lmg",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WeaponDef {
    /// Its class: what it is drawn as (the model named after it).
    pub class: GunClass,
    pub action: Action,
    /// The modes its selector has, the first where it starts.
    pub fire_modes: Vec<FireMode>,
    /// Rounds a burst fires.
    pub burst_count: u32,
    pub cartridge: String,
    pub magazine_family: Option<String>,
    /// Rounds its own magazine holds, loaded by hand (none: it takes a
    /// detachable one).
    pub internal_capacity: u32,
    /// How far its handle, bolt, slide or pump travels racked by hand (m),
    /// and one round loaded into it (s).
    pub stroke_m: f32,
    pub load_round_time_s: f32,
    pub sockets: Vec<SocketDef>,
    /// The least time between shots (s).
    pub fire_interval_s: f32,
    /// Its precision: the 90 % circle of its shots (MOA).
    pub precision_moa: f32,
    /// Its own barrel's length (m), before a barrel part's.
    pub barrel_length_m: f32,
    pub length_m: f32,
    /// How thick it is across (m): its parts' thickness is a share of it.
    pub width_m: f32,
    pub tip_length_m: f32,
    /// Where the support hand holds it: how far ahead of its middle, and
    /// below its bore (m).
    pub support_x_m: f32,
    pub support_below_m: f32,
    /// How far out to the side of the body's middle (m).
    pub hold_side_m: f32,
    #[serde(default)]
    pub suppressed: bool,
    #[serde(default)]
    pub profile: Vec<ProfilePart>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MagazineDef {
    pub kind: MagazineKind,
    pub family: String,
    pub cartridge: String,
    pub capacity: u32,
    /// One round pressed into it (s).
    pub load_round_time_s: f32,
    #[serde(default)]
    pub profile: Vec<ProfilePart>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AmmoDef {
    pub cartridge: String,
    /// The projectile's mass (kg) and calibre (m).
    pub mass_kg: f32,
    pub calibre_m: f32,
    pub propellant_j: f32,
    pub charge_kg: f32,
    pub gas_share: f32,
    pub shape: ShapeFamily,
    pub jacket: Jacket,
    pub pellets: u32,
    /// Which of its rounds burn a trace, counted in the order a feed is
    /// loaded (every fifth: 5); none, none of them.
    pub tracer_every: Option<u32>,
    /// What kind of round it is (`people.ron`'s `loads`).
    #[serde(default)]
    pub load: Load,
}

/// What kind of round a cartridge is loaded with: what it does beyond its
/// cartridge's (`people.ron`'s `loads`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Deserialize)]
pub enum Load {
    #[default]
    Ball,
    /// Armour-piercing: one threat harder to stop, a little less damage.
    Ap,
    /// Hollow point: more damage, one threat easier to stop.
    Hollow,
    /// Subsonic: quieter, a little less damage.
    Subsonic,
    /// One heavy slug from a shot shell.
    Slug,
    /// Pellets from a shot shell.
    Buck,
}

impl AmmoDef {
    pub fn projectile(&self) -> Projectile {
        Projectile {
            mass_kg: self.mass_kg,
            calibre_m: self.calibre_m,
            shape: self.shape,
            jacket: self.jacket,
        }
    }
}

fn one() -> f32 {
    1.0
}

/// What a part changes of the gun it is on.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Effects {
    #[serde(default)]
    pub barrel_length_m: f32,
    #[serde(default = "one")]
    pub recoil_factor: f32,
    #[serde(default)]
    pub report_db: f32,
    #[serde(default)]
    pub length_m: f32,
    #[serde(default)]
    pub tip_length_m: f32,
    #[serde(default)]
    pub suppressed: bool,
}

/// Optical sight parameters from `attachments.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SightDef {
    pub magnification: f32,
    pub field_rad: f32,
}

/// What a magazine is: a box (or drum) in a well, or a belt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum MagazineKind {
    Box,
    Drum,
    Belt,
}

/// What a part is, as far as where it goes on the gun (`items::model`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AttachmentCategory {
    Muzzle,
    Optic,
    Mount,
    Barrel,
    Stock,
    Handguard,
    Grip,
    Utility,
    Part,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AttachmentDef {
    pub category: AttachmentCategory,
    /// The socket tag it mounts on.
    pub mount: String,
    #[serde(default)]
    pub profile: Vec<ProfilePart>,
    pub effects: Effects,
    /// Parts it needs on the gun first, and parts it can't share it with.
    pub requires: Vec<String>,
    pub excludes: Vec<String>,
    /// The one cartridge it fits, if only one (a barrel, a muzzle device).
    pub cartridge: Option<String>,
    /// The sockets it gives the gun in turn (a rail on a handguard).
    #[serde(default)]
    pub provides: Vec<SocketDef>,
    /// Optical sight magnification and field of view, if this is an optic.
    #[serde(default)]
    pub sight: Option<SightDef>,
}

impl ItemDef {
    pub fn weapon(&self) -> Option<&WeaponDef> {
        if let ItemKind::Weapon(w) = &self.kind {
            Some(w)
        } else {
            None
        }
    }

    pub fn magazine(&self) -> Option<&MagazineDef> {
        if let ItemKind::Magazine(m) = &self.kind {
            Some(m)
        } else {
            None
        }
    }

    pub fn ammo(&self) -> Option<&AmmoDef> {
        if let ItemKind::Ammo(a) = &self.kind {
            Some(a)
        } else {
            None
        }
    }

    pub fn attachment(&self) -> Option<&AttachmentDef> {
        if let ItemKind::Attachment(a) = &self.kind {
            Some(a)
        } else {
            None
        }
    }
}

/// How a gun's action works: what cycles it after a shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Action {
    /// A self-loader, its bolt closed on a round from a detachable magazine.
    ClosedBoltDetachable,
    /// A self-loader firing from an open bolt off a belt.
    OpenBoltBelt,
    /// A pump: worked by hand after each shot, fed from its tube.
    PumpTube,
    /// A bolt worked by hand after each shot, fed from its own magazine.
    BoltInternal,
    /// A double-action cylinder: each pull turns the next round under the
    /// hammer.
    Revolver,
    /// A self-loader fed from its own tube.
    SemiTube,
    /// Broken open and loaded by hand: each pull fires the next barrel.
    Break,
}

impl Action {
    /// Whether the hand works it after every shot (else the shot does).
    pub fn by_hand(self) -> bool {
        matches!(self, Self::PumpTube | Self::BoltInternal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum FireMode {
    Semi,
    Burst,
    Auto,
}

/// What a body region is, as worn things say what they cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Region {
    Head,
    Torso,
    LeftArm,
    RightArm,
    LeftHand,
    RightHand,
    LeftLeg,
    RightLeg,
    LeftFoot,
    RightFoot,
}

/// How deep on the body a worn thing sits, the skin first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Layer {
    Skin,
    Normal,
    Strapped,
    Outer,
    Belt,
    /// Round one limb over everything (an armband): the first of the
    /// regions it lists that has none (`items::Wear::Band`).
    Band,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WornDef {
    pub layer: Layer,
    /// A rigid thing shares its regions with no other rigid thing.
    #[serde(default)]
    pub rigid: bool,
    pub covers: Vec<Region>,
    /// Its own matter on the torso, if it has some that is not armour's (a
    /// rig's pouches, a pack): laid over the armour (`crate::armour`).
    #[serde(default)]
    pub panel: Option<Panel>,
}

/// Where on the torso a worn thing's own matter lies and how big it is:
/// the side it is on, across and up (m), centred on the chest, and how
/// deep (m). It is its item's material (`look.material`), as much of it as
/// weighs the item's mass; its pouches (its compartments) side by side
/// across it, seamed in its accent.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Panel {
    pub facing: Facing,
    pub size_m: (f32, f32),
    pub depth_m: f32,
}

impl WornDef {
    /// Whether it can't be worn with `other`: both rigid, or on the same
    /// layer, over a region they share.
    pub fn clashes(&self, other: &WornDef) -> bool {
        let shared = self.covers.iter().any(|r| other.covers.contains(r));
        shared && ((self.rigid && other.rigid) || self.layer == other.layer)
    }
}

/// Which side of the torso a panel or a plate faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Facing {
    Front,
    Back,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum ArmorKind {
    Carrier,
    Helmet,
    Insert,
    Soft,
    /// A ballistic mask or face shield: the front of the head.
    Mask,
}

/// A plate slot of a carrier.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct InsertSlot {
    pub id: String,
    pub facing: Facing,
}

/// A rigid armour's shape: a plate so wide, or a shell so far off the head.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Rigid {
    Plate {
        width_m: f32,
        curve_radius_m: Option<f32>,
    },
    Shell {
        standoff_m: f32,
    },
}

/// Armour: its class (`people.ron`'s `armour`: what it stops and for how
/// many hits; none: it stops nothing, a carrier), what it is made of, how
/// thick, the sides it covers (soft armour and masks), the plates it
/// carries (a carrier), its rigid shape.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ArmorDef {
    pub kind: ArmorKind,
    #[serde(default)]
    pub class: Option<String>,
    pub material: String,
    pub thickness_m: f32,
    pub faces: Vec<Facing>,
    pub insert_slots: Vec<InsertSlot>,
    pub rigid: Option<Rigid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ContainerKind {
    Rig,
    Backpack,
    Pockets,
    Case,
    Loot,
}

/// A compartment of a container: its grid, and the kinds it takes (none
/// listed: any).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Compartment {
    pub name: String,
    pub w: u8,
    pub h: u8,
    pub accepts: Vec<Category>,
}

impl Compartment {
    pub fn takes(&self, category: Category) -> bool {
        self.accepts.is_empty() || self.accepts.contains(&category)
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ContainerDef {
    pub kind: ContainerKind,
    pub compartments: Vec<Compartment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Treatment {
    /// Gauze packed into wounds, a voxel's worth at a time.
    Dressing,
    Hemostatic,
    Medkit,
    /// Tied round a limb: nothing below it bleeds.
    Tourniquet,
}

/// Gauze used up a share at a time while the use is held.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct PoolDef {
    pub percent_per_s: f32,
    pub gauze_ml: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MedicalDef {
    pub treatment: Treatment,
    /// The hands to the wound and back (s); a tourniquet, the whole of it.
    pub use_time_s: f32,
    #[serde(default)]
    pub pool: Option<PoolDef>,
}

/// What kind of thing an item is, as a compartment takes it and a
/// loadout draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Category {
    Weapon,
    Magazine,
    Ammunition,
    Attachment,
    Carrier,
    Helmet,
    Mask,
    Insert,
    Soft,
    Rig,
    Backpack,
    Container,
    Medical,
    Grenade,
    Clothing,
    Utility,
    Furniture,
}

impl ItemDef {
    pub fn category(&self) -> Category {
        match &self.kind {
            ItemKind::Weapon(_) => Category::Weapon,
            ItemKind::Magazine(_) => Category::Magazine,
            ItemKind::Ammo(_) => Category::Ammunition,
            ItemKind::Attachment(_) => Category::Attachment,
            ItemKind::Armor(a) => match a.kind {
                ArmorKind::Carrier => Category::Carrier,
                ArmorKind::Helmet => Category::Helmet,
                ArmorKind::Mask => Category::Mask,
                ArmorKind::Insert => Category::Insert,
                ArmorKind::Soft => Category::Soft,
            },
            ItemKind::Container(c) => match c.kind {
                ContainerKind::Rig => Category::Rig,
                ContainerKind::Backpack => Category::Backpack,
                ContainerKind::Pockets => Category::Clothing,
                ContainerKind::Case | ContainerKind::Loot => Category::Container,
            },
            ItemKind::Medical(_) => Category::Medical,
            ItemKind::Grenade(_) => Category::Grenade,
            ItemKind::Clothing => Category::Clothing,
            ItemKind::Furniture(_) => Category::Furniture,
            ItemKind::HearingProtection
            | ItemKind::Provision(_)
            | ItemKind::Map
            | ItemKind::Salvage => Category::Utility,
        }
    }

    pub fn armor(&self) -> Option<&ArmorDef> {
        if let ItemKind::Armor(a) = &self.kind {
            Some(a)
        } else {
            None
        }
    }

    pub fn container(&self) -> Option<&ContainerDef> {
        if let ItemKind::Container(c) = &self.kind {
            Some(c)
        } else {
            None
        }
    }

    pub fn medical(&self) -> Option<&MedicalDef> {
        if let ItemKind::Medical(m) = &self.kind {
            Some(m)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum GrenadeKind {
    Frag,
    Smoke,
}

/// What goes off: its charge (kg of TNT's blast) and its fill (kg), the
/// fill's Gurney velocity (m/s), its casing's Mott constant (kg^½ m^-7/6),
/// the casing's material, mass (kg) and size across (m).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BlastDef {
    pub charge_kg: f32,
    pub fill_kg: f32,
    pub gurney_mps: f32,
    pub mott_b: f32,
    pub casing_material: String,
    pub casing_kg: f32,
    pub casing_m: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct SmokeDef {
    pub kg: f32,
    pub burn_s: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GrenadeDef {
    pub kind: GrenadeKind,
    /// From the throw to its going off (s).
    pub fuse_s: f32,
    pub blast: BlastDef,
    #[serde(default)]
    pub smoke: Option<SmokeDef>,
}

impl ItemDef {
    pub fn grenade(&self) -> Option<&GrenadeDef> {
        if let ItemKind::Grenade(g) = &self.kind {
            Some(g)
        } else {
            None
        }
    }
}
