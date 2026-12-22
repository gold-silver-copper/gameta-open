//! A person: a body, a face, and what they wear and hold. [`Wardrobe`]
//! keeps each made thing in the slot its kind belongs to, so a helm is
//! never on a foot. [`Character::presets`] are folk dressed to show what
//! the materials can do; [`Character::random`] makes anyone from a seed.

use crate::folk::item::{
    CraftError, CraftedGarment, CraftedTool, GarmentKind, Item, ItemKind, Slot, ToolKind,
};
use crate::folk::material::MaterialId;
use crate::folk::palette::Ramp;

/// A body's proportions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Tallness, 0 (short) to 1 (tall).
    pub height: f32,
    /// Girth, 0 (slight) to 1 (stout).
    pub build: f32,
    /// Shoulder width, 0 (narrow) to 1 (broad).
    pub shoulders: f32,
    /// The hips, 0 (narrow and straight) to 1 (full, under a waist drawn
    /// in).
    pub hips: f32,
}

impl Body {
    /// The builds a creator steps through, slight to stout, with a name each.
    pub const BUILDS: [(&'static str, Body); 5] = [
        ("slight", Body::new(0.35, 0.05, 0.15, 0.3)),
        ("lean", Body::new(0.7, 0.25, 0.4, 0.1)),
        ("average", Body::new(0.5, 0.5, 0.5, 0.5)),
        ("broad", Body::new(0.75, 0.7, 1.0, 0.4)),
        ("stout", Body::new(0.2, 1.0, 0.75, 0.9)),
    ];

    /// A body of these proportions, each kept to 0..=1; one that is no
    /// number at all (NaN, infinite) is the middle.
    pub const fn new(height: f32, build: f32, shoulders: f32, hips: f32) -> Body {
        const fn measure(v: f32) -> f32 {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        }
        Body {
            height: measure(height),
            build: measure(build),
            shoulders: measure(shoulders),
            hips: measure(hips),
        }
    }

    /// This body as [`Body::new`] would make it: its fields can be set to
    /// anything, and what draws it reads them through this.
    pub const fn sane(self) -> Body {
        Body::new(self.height, self.build, self.shoulders, self.hips)
    }
}

impl Default for Body {
    fn default() -> Body {
        Body::new(0.5, 0.5, 0.5, 0.5)
    }
}

/// One of an enum's values after `self`, round and round: what a creator's
/// stepper does.
macro_rules! stepped {
    ($name:ident) => {
        impl $name {
            /// The value `by` places on (back, when negative), round and round.
            pub fn step(self, by: i32) -> $name {
                // In i64, where no `by` can overflow the sum.
                let n = $name::ALL.len() as i64;
                let at = $name::ALL.iter().position(|v| *v == self).unwrap_or(0) as i64;
                let to = (at + i64::from(by)).rem_euclid(n.max(1)) as usize;
                $name::ALL.get(to).copied().unwrap_or(self)
            }
        }
    };
}

named! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum SkinTone {
        Pale = "pale",
        Fair = "fair",
        Tan = "tan",
        Brown = "brown",
        Dark = "dark",
    }
}

impl SkinTone {
    /// The ramp and shade it is drawn in.
    pub fn ink(self) -> (Ramp, u8) {
        match self {
            SkinTone::Pale => (Ramp::Lime, 7),
            SkinTone::Fair => (Ramp::Lime, 6),
            SkinTone::Tan => (Ramp::Wood, 7),
            SkinTone::Brown => (Ramp::Wood, 5),
            SkinTone::Dark => (Ramp::Wood, 3),
        }
    }
}
stepped!(SkinTone);

named! {
    /// How a body is carried: where the chest, the shoulders and the head
    /// are over the hips.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Posture {
        /// The spine upright, the head over the hips.
        #[default]
        Upright = "upright",
        /// The chest lifted and forward, the shoulders back, the head high.
        Proud = "proud",
        /// Sagging a little forward, the shoulders dropped and rolled in.
        Slouched = "slouched",
        /// The back bent and the neck and head thrust forward, as the old
        /// and those who read all day carry them.
        Hunched = "hunched",
    }
}
stepped!(Posture);

named! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum HairStyle {
        Bald = "bald",
        /// Cut to a stubble that hugs the skull.
        Cropped = "cropped",
        Short = "short",
        /// Uneven locks over the brow, the ears and the nape.
        Shaggy = "shaggy",
        /// A bob cut level round the jaw and the neck.
        Pageboy = "pageboy",
        Long = "long",
        /// Drawn back sleek and tied at the nape, the tail down the back.
        Ponytail = "ponytail",
        /// Drawn back and up into a knot on the crown.
        Topknot = "topknot",
        /// One braid down the back.
        Braided = "braided",
        /// Two braids, one over the front of each shoulder.
        TwinBraids = "twin braids",
        Tonsure = "tonsure",
        /// Gone from the forehead and the temples, full at the sides and
        /// the back.
        Receding = "receding",
        /// A crest from the forehead to the nape, the sides shaved.
        Mohawk = "mohawk",
    }
}
stepped!(HairStyle);

named! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum HairColor {
        Black = "black",
        Brown = "brown",
        /// A warm dark brown with red in it.
        Chestnut = "chestnut",
        Auburn = "auburn",
        /// Bright copper.
        Ginger = "ginger",
        Blond = "blond",
        Grey = "grey",
        /// Dark hair streaked with grey, strand by strand.
        SaltAndPepper = "salt and pepper",
        White = "white",
    }
}

impl HairColor {
    /// The ramp and shade it is drawn in: of streaked hair, the dark
    /// strands ([`HairColor::streak`] is the others).
    pub fn ink(self) -> (Ramp, u8) {
        match self {
            HairColor::Black => (Ramp::Stone, 1),
            HairColor::Brown => (Ramp::Wood, 2),
            HairColor::Chestnut => (Ramp::Gold, 1),
            HairColor::Auburn => (Ramp::Ruby, 3),
            HairColor::Ginger => (Ramp::Gold, 3),
            HairColor::Blond => (Ramp::Gold, 5),
            HairColor::Grey => (Ramp::Stone, 5),
            HairColor::SaltAndPepper => (Ramp::Stone, 2),
            HairColor::White => (Ramp::Stone, 7),
        }
    }

    /// The ramp and shade of the strands that streak it, where it is
    /// streaked.
    pub fn streak(self) -> Option<(Ramp, u8)> {
        match self {
            HairColor::SaltAndPepper => Some((Ramp::Stone, 6)),
            _ => None,
        }
    }
}
stepped!(HairColor);

named! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum BeardStyle {
        None = "none",
        Stubble = "stubble",
        /// A heavy moustache over the lip, its ends drooping; the chin and
        /// cheeks shaved.
        Mustache = "mustache",
        /// A moustache and a beard on the chin; the cheeks shaved.
        Goatee = "goatee",
        /// Thick whiskers down the cheeks and along the jaw; the chin shaved.
        Muttonchops = "muttonchops",
        Short = "short",
        Full = "full",
        Forked = "forked",
        /// Two plaits from the chin, each bound with a band of metal.
        Braided = "braided",
    }
}
stepped!(BeardStyle);

named! {
    /// The shape of the head's bone: how wide, how high and how deep it is.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Skull {
        #[default]
        Oval = "oval",
        Narrow = "narrow",
        Broad = "broad",
        Round = "round",
        Domed = "domed",
    }
}
stepped!(Skull);

named! {
    /// The lower face: how wide it stays and where the chin is.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Jaw {
        #[default]
        Rounded = "rounded",
        Square = "square",
        Pointed = "pointed",
        Heavy = "heavy",
        Receding = "receding",
    }
}
stepped!(Jaw);

named! {
    /// The nose's bridge and tip.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Nose {
        #[default]
        Straight = "straight",
        Aquiline = "aquiline",
        Broad = "broad",
        Button = "button",
        Long = "long",
        Broken = "broken",
    }
}
stepped!(Nose);

named! {
    /// The brow over the eyes, and how the eyes sit under it.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Brow {
        #[default]
        Level = "level",
        Heavy = "heavy",
        Arched = "arched",
        Narrow = "narrow",
        Weathered = "weathered",
    }
}
stepped!(Brow);

named! {
    /// The cheeks between the eyes and the jaw.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Cheeks {
        #[default]
        Average = "average",
        Full = "full",
        High = "high",
        Hollow = "hollow",
    }
}
stepped!(Cheeks);

named! {
    /// The lips.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Mouth {
        #[default]
        Neutral = "neutral",
        Thin = "thin",
        Full = "full",
        Wide = "wide",
        Grim = "grim",
    }
}
stepped!(Mouth);

named! {
    /// The ears.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Ears {
        #[default]
        Average = "average",
        Small = "small",
        Prominent = "prominent",
        Pointed = "pointed",
    }
}
stepped!(Ears);

named! {
    /// The shape of the eyes: how open they are and how their corners lie.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum EyeShape {
        /// Balanced: a pupil, an iris and a white under a clean lid.
        #[default]
        Almond = "almond",
        /// Open wide, two rows high, under a crisp arch, with a glint.
        Round = "round",
        /// A slit under a heavy lid.
        Narrow = "narrow",
        /// The outer corner a row higher, with a lash past it.
        Upturned = "upturned",
        /// The outer corner a row lower.
        Downturned = "downturned",
        /// Sunk in the shadow of its socket.
        DeepSet = "deep-set",
    }
}
stepped!(EyeShape);

named! {
    /// The colour of the iris.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum EyeColor {
        #[default]
        Dark = "dark",
        Brown = "brown",
        Amber = "amber",
        Green = "green",
        Blue = "blue",
        Grey = "grey",
        Violet = "violet",
        Pale = "pale",
        Crimson = "crimson",
    }
}

impl EyeColor {
    /// The ramp and shade the iris is drawn in.
    pub fn ink(self) -> (Ramp, u8) {
        match self {
            EyeColor::Dark => (Ramp::Stone, 2),
            EyeColor::Brown => (Ramp::Wood, 2),
            EyeColor::Amber => (Ramp::Gold, 3),
            EyeColor::Green => (Ramp::Green, 4),
            EyeColor::Blue => (Ramp::Blue, 5),
            EyeColor::Grey => (Ramp::Stone, 5),
            EyeColor::Violet => (Ramp::Rose, 4),
            EyeColor::Pale => (Ramp::Lime, 6),
            EyeColor::Crimson => (Ramp::Ruby, 4),
        }
    }
}
stepped!(EyeColor);

named! {
    /// How far apart the eyes are set, whatever the skull.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum EyeSpacing {
        Close = "close",
        #[default]
        Average = "average",
        Wide = "wide",
    }
}
stepped!(EyeSpacing);

named! {
    /// How old the face is: what the years have drawn on it.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Age {
        /// Smooth, with full cheeks and bright eyes.
        Young = "young",
        #[default]
        Adult = "adult",
        /// Lined from the nose to the mouth, between the brows and under
        /// the eyes.
        Seasoned = "seasoned",
        /// Lined deep, hollow under the eyes, and going grey at the brows
        /// and temples.
        Old = "old",
    }
}
stepped!(Age);

named! {
    /// What a life has left on the face. A scar, a patch and a blind eye are
    /// on the character's right, the side of the main hand.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Mark {
        #[default]
        None = "none",
        /// A scar down through the brow, the eye's socket and the cheek.
        EyeScar = "eye scar",
        /// A scar across the cheek to the jaw.
        CheekScar = "cheek scar",
        Freckles = "freckles",
        /// Warpaint: bands of blue and green over the cheekbones and nose.
        Woad = "woad",
        /// A leather patch over the eye, on a strap round the skull.
        Eyepatch = "eyepatch",
        /// An eye gone milky, under a faint scar.
        BlindEye = "blind eye",
    }
}
stepped!(Mark);

named! {
    /// What is worn before the eyes.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub enum Eyewear {
        #[default]
        None = "none",
        /// Two round rims of brass wire, a bridge over the nose and an arm
        /// back to each ear.
        Spectacles = "spectacles",
        /// One rim of gold over the left eye, on a cord down to the collar.
        Monocle = "monocle",
    }
}
stepped!(Eyewear);

/// A face: the head's bone and what is on it, each one of a few shapes
/// that are told apart from the front, from a corner and from the side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Face {
    pub skull: Skull,
    pub jaw: Jaw,
    pub nose: Nose,
    pub brow: Brow,
    pub cheeks: Cheeks,
    pub mouth: Mouth,
    pub ears: Ears,
    pub eyes: EyeShape,
    pub eye_color: EyeColor,
    pub eye_spacing: EyeSpacing,
    pub age: Age,
    pub mark: Mark,
    pub eyewear: Eyewear,
}

impl Face {
    /// A face of these seven shapes of bone and flesh, with almond eyes
    /// of the commonest colour and set, grown, unmarked, and with nothing
    /// before the eyes.
    pub const fn new(
        skull: Skull,
        jaw: Jaw,
        nose: Nose,
        brow: Brow,
        cheeks: Cheeks,
        mouth: Mouth,
        ears: Ears,
    ) -> Face {
        Face {
            skull,
            jaw,
            nose,
            brow,
            cheeks,
            mouth,
            ears,
            eyes: EyeShape::Almond,
            eye_color: EyeColor::Dark,
            eye_spacing: EyeSpacing::Average,
            age: Age::Adult,
            mark: Mark::None,
            eyewear: Eyewear::None,
        }
    }

    /// The same face with these eyes: their shape, colour and set.
    pub const fn eyed(self, eyes: EyeShape, eye_color: EyeColor, eye_spacing: EyeSpacing) -> Face {
        Face {
            eyes,
            eye_color,
            eye_spacing,
            ..self
        }
    }

    /// The same face at this age, with this mark on it.
    pub const fn lived(self, age: Age, mark: Mark) -> Face {
        Face { age, mark, ..self }
    }

    /// The same face with this before its eyes.
    pub const fn wearing(self, eyewear: Eyewear) -> Face {
        Face { eyewear, ..self }
    }

    /// Anyone's face: the same face for the same seed. Most are unmarked:
    /// eleven in twenty, the rest shared among the marks. Four in five
    /// have nothing before the eyes.
    pub fn random(seed: u64) -> Face {
        // Its own run of numbers, so a face is not a rule of the wardrobe
        // the same seed dresses.
        let mut rng = seed::Rng::new(seed ^ 0x00fa_ce0f);
        let mut face = Face {
            skull: rng.pick(&Skull::ALL).copied().unwrap_or_default(),
            jaw: rng.pick(&Jaw::ALL).copied().unwrap_or_default(),
            nose: rng.pick(&Nose::ALL).copied().unwrap_or_default(),
            brow: rng.pick(&Brow::ALL).copied().unwrap_or_default(),
            cheeks: rng.pick(&Cheeks::ALL).copied().unwrap_or_default(),
            mouth: rng.pick(&Mouth::ALL).copied().unwrap_or_default(),
            ears: rng.pick(&Ears::ALL).copied().unwrap_or_default(),
            eyes: rng.pick(&EyeShape::ALL).copied().unwrap_or_default(),
            eye_color: rng.pick(&EyeColor::ALL).copied().unwrap_or_default(),
            eye_spacing: rng.pick(&EyeSpacing::ALL).copied().unwrap_or_default(),
            age: rng.pick(&Age::ALL).copied().unwrap_or_default(),
            mark: Mark::None,
            eyewear: Eyewear::None,
        };
        if !rng.chance(0.55) {
            let marks = Mark::ALL.get(1..).unwrap_or_default();
            face.mark = rng.pick(marks).copied().unwrap_or_default();
        }
        if !rng.chance(0.8) {
            let worn = Eyewear::ALL.get(1..).unwrap_or_default();
            face.eyewear = rng.pick(worn).copied().unwrap_or_default();
        }
        face
    }
}

/// What a character wears and holds: at most one thing a slot, each of a
/// kind that belongs there. A thing that takes both hands
/// ([`ToolKind::two_handed`]) is held in the main hand with the off hand
/// empty: no wardrobe holds one beside anything else, or in the off hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wardrobe {
    worn: [Option<CraftedGarment>; 7],
    main_hand: Option<CraftedTool>,
    off_hand: Option<CraftedTool>,
    hood_down: bool,
}

/// Where a worn slot's garment is kept.
fn place(slot: Slot) -> Option<usize> {
    Some(match slot {
        Slot::Tunic => 0,
        Slot::Legs => 1,
        Slot::Boots => 2,
        Slot::Gloves => 3,
        Slot::Armour => 4,
        Slot::Cloak => 5,
        Slot::Head => 6,
        Slot::MainHand | Slot::OffHand => return None,
    })
}

impl Wardrobe {
    /// Puts `garment` on, in its kind's slot; what was worn there comes off.
    pub fn wear(&mut self, garment: CraftedGarment) {
        let at = place(garment.kind().slot());
        if let Some(slot) = at.and_then(|k| self.worn.get_mut(k)) {
            *slot = Some(garment);
        }
    }

    /// Takes `tool` in the main hand. One that takes both hands empties
    /// the off hand.
    pub fn hold(&mut self, tool: CraftedTool) {
        self.main_hand = Some(tool);
        if tool.kind().two_handed() {
            self.off_hand = None;
        }
    }

    /// Takes `tool` in the off hand; false (and nothing changes) when it
    /// takes both hands, or the main hand holds what does.
    pub fn hold_off(&mut self, tool: CraftedTool) -> bool {
        if tool.kind().two_handed() || self.both_hands().is_some() {
            return false;
        }
        self.off_hand = Some(tool);
        true
    }

    /// What the main hand holds, when it takes both hands: the off hand is
    /// kept empty for it.
    pub fn both_hands(&self) -> Option<&CraftedTool> {
        self.main_hand.as_ref().filter(|t| t.kind().two_handed())
    }

    /// Puts `item` in `slot`; false (and nothing changes) when its kind
    /// does not belong there, or the off hand cannot take it
    /// ([`Wardrobe::hold_off`]).
    pub fn put(&mut self, slot: Slot, item: Item) -> bool {
        match (slot, item) {
            (Slot::MainHand, Item::Tool(tool)) => self.hold(tool),
            (Slot::OffHand, Item::Tool(tool)) => return self.hold_off(tool),
            (slot, Item::Garment(garment)) if garment.kind().slot() == slot => self.wear(garment),
            _ => return false,
        }
        true
    }

    /// Empties `slot`.
    pub fn clear(&mut self, slot: Slot) {
        match slot {
            Slot::MainHand => self.main_hand = None,
            Slot::OffHand => self.off_hand = None,
            worn => {
                if let Some(slot) = place(worn).and_then(|k| self.worn.get_mut(k)) {
                    *slot = None;
                }
            }
        }
    }

    /// What is in `slot`.
    pub fn get(&self, slot: Slot) -> Option<Item> {
        match slot {
            Slot::MainHand => self.main_hand.map(Item::Tool),
            Slot::OffHand => self.off_hand.map(Item::Tool),
            worn => self.garment(worn).copied().map(Item::Garment),
        }
    }

    fn garment(&self, slot: Slot) -> Option<&CraftedGarment> {
        self.worn.get(place(slot)?)?.as_ref()
    }

    pub fn tunic(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Tunic)
    }

    pub fn legs(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Legs)
    }

    pub fn boots(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Boots)
    }

    pub fn gloves(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Gloves)
    }

    pub fn armour(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Armour)
    }

    pub fn cloak(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Cloak)
    }

    pub fn head(&self) -> Option<&CraftedGarment> {
        self.garment(Slot::Head)
    }

    pub fn main_hand(&self) -> Option<&CraftedTool> {
        self.main_hand.as_ref()
    }

    pub fn off_hand(&self) -> Option<&CraftedTool> {
        self.off_hand.as_ref()
    }

    /// Whether a hood is worn pushed back off the head, lying on the
    /// shoulders: it says how a [`GarmentKind::Hood`] is worn, and
    /// nothing of any other thing on the head.
    pub fn hood_down(&self) -> bool {
        self.hood_down
    }

    /// Wears a hood pushed back (`down`), or up over the head.
    pub fn set_hood_down(&mut self, down: bool) {
        self.hood_down = down;
    }

    /// Pushes a hood back, or pulls it up.
    pub fn toggle_hood(&mut self) {
        self.hood_down = !self.hood_down;
    }

    /// The hood that is worn, when one is.
    pub fn hood(&self) -> Option<&CraftedGarment> {
        self.head().filter(|g| g.kind() == GarmentKind::Hood)
    }

    /// Everything worn and held, with its slot.
    pub fn items(&self) -> impl Iterator<Item = (Slot, Item)> + '_ {
        Slot::ALL
            .into_iter()
            .filter_map(|slot| Some((slot, self.get(slot)?)))
    }

    /// Kilograms carried.
    pub fn weight(&self) -> f32 {
        self.items()
            .map(|(_, item)| match item {
                Item::Garment(g) => g.weight(),
                Item::Tool(t) => t.weight(),
            })
            .sum()
    }

    pub fn warmth(&self) -> f32 {
        self.worn.iter().flatten().map(CraftedGarment::warmth).sum()
    }

    pub fn armor(&self) -> f32 {
        let worn: f32 = self.worn.iter().flatten().map(CraftedGarment::armor).sum();
        let held = [self.main_hand, self.off_hand];
        worn + held.iter().flatten().map(CraftedTool::armor).sum::<f32>()
    }
}

/// A person as the rasterizer draws them.
#[derive(Clone, Debug, PartialEq)]
pub struct Character {
    pub name: String,
    pub body: Body,
    pub posture: Posture,
    pub skin: SkinTone,
    pub hair: HairStyle,
    pub hair_color: HairColor,
    pub beard: BeardStyle,
    pub face: Face,
    pub wardrobe: Wardrobe,
}

use GarmentKind as G;
use MaterialId as M;
use ToolKind as T;

/// What a preset wears and holds, as it is written down, and whether
/// its hood is worn pushed back.
type Kit = (
    &'static [(GarmentKind, &'static [MaterialId])],
    &'static [(ToolKind, &'static [MaterialId])],
    &'static [(ToolKind, &'static [MaterialId])],
    bool,
);

impl Character {
    /// Someone with nothing on.
    pub fn bare(name: &str) -> Character {
        Character {
            name: name.to_owned(),
            body: Body::default(),
            posture: Posture::Upright,
            skin: SkinTone::Fair,
            hair: HairStyle::Short,
            hair_color: HairColor::Brown,
            beard: BeardStyle::None,
            face: Face::default(),
            wardrobe: Wardrobe::default(),
        }
    }

    /// How thick the neck is, 0 (slim) to 1 (a bull's): the body's girth
    /// and shoulders carry it, a broad skull and a heavy jaw thicken it, a
    /// narrow skull and a chin that falls away thin it.
    pub fn neck(&self) -> f32 {
        let body = self.body.sane();
        let of_skull = match self.face.skull {
            Skull::Broad => 0.1,
            Skull::Round => 0.05,
            Skull::Narrow => -0.1,
            Skull::Oval | Skull::Domed => 0.0,
        };
        let of_jaw = match self.face.jaw {
            Jaw::Heavy => 0.18,
            Jaw::Square => 0.1,
            Jaw::Rounded => 0.0,
            Jaw::Pointed => -0.06,
            Jaw::Receding => -0.1,
        };
        (0.12 + 0.5 * body.build + 0.1 * body.shoulders + of_skull + of_jaw).clamp(0.0, 1.0)
    }

    /// `kit` made and put on. Each thing is crafted like any other: one a
    /// material does not allow is the error.
    fn dressed(mut self, (worn, main, off, hood_down): Kit) -> Result<Character, CraftError> {
        self.wardrobe.set_hood_down(hood_down);
        let some = |ids: &[MaterialId]| ids.iter().copied().map(Some).collect::<Vec<_>>();
        for (kind, parts) in worn {
            self.wardrobe
                .wear(CraftedGarment::craft(*kind, &some(parts))?);
        }
        for (kind, parts) in main {
            self.wardrobe.hold(CraftedTool::craft(*kind, &some(parts))?);
        }
        for (kind, parts) in off {
            self.wardrobe
                .hold_off(CraftedTool::craft(*kind, &some(parts))?);
        }
        Ok(self)
    }

    /// Folk dressed to show the materials: a trapper in bear fur, a knight
    /// under a cloak of iron mail, a scribe with a lantern, a locksmith, a
    /// miner, a farmer, an archer and a queen. What takes both hands (the
    /// pick, the hoe, the bow, the axe) is carried with the other empty.
    /// The scribe and the archer wear their hoods pushed back.
    pub fn presets() -> Vec<Character> {
        let folk: [(Character, Kit); 8] = [
            (
                Character {
                    body: Body::new(0.75, 0.7, 1.0, 0.7),
                    posture: Posture::Proud,
                    skin: SkinTone::Fair,
                    hair: HairStyle::Long,
                    hair_color: HairColor::Auburn,
                    beard: BeardStyle::Full,
                    face: Face::new(
                        Skull::Broad,
                        Jaw::Heavy,
                        Nose::Broken,
                        Brow::Heavy,
                        Cheeks::Full,
                        Mouth::Grim,
                        Ears::Average,
                    )
                    .eyed(EyeShape::Narrow, EyeColor::Amber, EyeSpacing::Average)
                    .lived(Age::Seasoned, Mark::CheekScar),
                    ..Character::bare("Northern Trapper")
                },
                (
                    &[
                        (G::Cloak, &[M::BearFur, M::Bronze]),
                        (G::FurCap, &[M::WolfFur]),
                        (G::Tunic, &[M::Wool, M::FoxFur]),
                        (G::Trousers, &[M::DeerLeather]),
                        (G::Boots, &[M::CowLeather, M::WolfFur]),
                        (G::Gloves, &[M::Sheepskin]),
                    ],
                    &[(T::WoodAxe, &[M::Iron, M::Ash])],
                    &[],
                    false,
                ),
            ),
            (
                Character {
                    body: Body::new(0.8, 0.6, 0.9, 0.3),
                    posture: Posture::Proud,
                    skin: SkinTone::Tan,
                    hair: HairStyle::Cropped,
                    hair_color: HairColor::Black,
                    beard: BeardStyle::Muttonchops,
                    face: Face::new(
                        Skull::Oval,
                        Jaw::Square,
                        Nose::Aquiline,
                        Brow::Narrow,
                        Cheeks::High,
                        Mouth::Grim,
                        Ears::Average,
                    )
                    .eyed(EyeShape::DeepSet, EyeColor::Grey, EyeSpacing::Average)
                    .lived(Age::Adult, Mark::None),
                    ..Character::bare("Ironclad Knight")
                },
                (
                    &[
                        (G::Cuirass, &[M::Steel]),
                        (G::Cloak, &[M::IronMail, M::Silver]),
                        (G::KettleHelm, &[M::Steel]),
                        (G::Tunic, &[M::CrimsonWool]),
                        (G::Trousers, &[M::Wool]),
                        (G::Boots, &[M::HorseLeather]),
                        (G::Gloves, &[M::SteelMail]),
                    ],
                    &[(T::ArmingSword, &[M::Steel, M::CowLeather])],
                    &[(T::KiteShield, &[M::Oak, M::CrimsonWool])],
                    false,
                ),
            ),
            (
                Character {
                    body: Body::new(0.45, 0.2, 0.2, 0.2),
                    posture: Posture::Hunched,
                    skin: SkinTone::Pale,
                    hair: HairStyle::Tonsure,
                    hair_color: HairColor::SaltAndPepper,
                    beard: BeardStyle::None,
                    face: Face::new(
                        Skull::Domed,
                        Jaw::Receding,
                        Nose::Long,
                        Brow::Weathered,
                        Cheeks::Hollow,
                        Mouth::Thin,
                        Ears::Prominent,
                    )
                    .eyed(EyeShape::Downturned, EyeColor::Brown, EyeSpacing::Close)
                    .lived(Age::Old, Mark::None)
                    .wearing(Eyewear::Spectacles),
                    ..Character::bare("Abbey Scribe")
                },
                (
                    &[
                        (G::Robe, &[M::Linen]),
                        (G::Hood, &[M::Wool]),
                        (G::Boots, &[M::DeerLeather]),
                    ],
                    &[(T::Lantern, &[M::Bronze])],
                    &[],
                    true,
                ),
            ),
            (
                Character {
                    body: Body::new(0.4, 0.3, 0.3, 0.3),
                    posture: Posture::Slouched,
                    skin: SkinTone::Brown,
                    hair: HairStyle::Pageboy,
                    hair_color: HairColor::Black,
                    beard: BeardStyle::Goatee,
                    face: Face::new(
                        Skull::Narrow,
                        Jaw::Pointed,
                        Nose::Aquiline,
                        Brow::Arched,
                        Cheeks::Hollow,
                        Mouth::Thin,
                        Ears::Pointed,
                    )
                    .eyed(EyeShape::Upturned, EyeColor::Green, EyeSpacing::Close)
                    .lived(Age::Adult, Mark::EyeScar)
                    .wearing(Eyewear::Monocle),
                    ..Character::bare("Master Locksmith")
                },
                (
                    &[
                        (G::Doublet, &[M::HorseLeather, M::Silver]),
                        (G::Trousers, &[M::CobaltWool]),
                        (G::Boots, &[M::CowLeather]),
                        (G::Gloves, &[M::DeerLeather]),
                        (G::Cloak, &[M::Silk, M::Gold]),
                    ],
                    &[(T::Lockpick, &[M::Silver])],
                    &[(T::Lantern, &[M::Horn])],
                    false,
                ),
            ),
            (
                Character {
                    body: Body::new(0.2, 1.0, 0.75, 0.8),
                    posture: Posture::Upright,
                    skin: SkinTone::Tan,
                    hair: HairStyle::Receding,
                    hair_color: HairColor::Chestnut,
                    beard: BeardStyle::Braided,
                    face: Face::new(
                        Skull::Round,
                        Jaw::Heavy,
                        Nose::Broad,
                        Brow::Heavy,
                        Cheeks::Full,
                        Mouth::Wide,
                        Ears::Prominent,
                    )
                    .eyed(EyeShape::DeepSet, EyeColor::Dark, EyeSpacing::Wide)
                    .lived(Age::Seasoned, Mark::None),
                    ..Character::bare("Mountain Miner")
                },
                (
                    &[
                        (G::Brigandine, &[M::BoarHide]),
                        (G::Tunic, &[M::Hemp]),
                        (G::Trousers, &[M::CowLeather]),
                        (G::Boots, &[M::BoarHide]),
                        (G::Hood, &[M::CowLeather]),
                    ],
                    &[(T::Pickaxe, &[M::Steel, M::Oak])],
                    &[],
                    false,
                ),
            ),
            (
                Character {
                    body: Body::new(0.5, 0.45, 0.5, 0.5),
                    posture: Posture::Upright,
                    skin: SkinTone::Tan,
                    hair: HairStyle::Shaggy,
                    hair_color: HairColor::Ginger,
                    beard: BeardStyle::Mustache,
                    face: Face::new(
                        Skull::Round,
                        Jaw::Rounded,
                        Nose::Button,
                        Brow::Level,
                        Cheeks::Full,
                        Mouth::Wide,
                        Ears::Small,
                    )
                    .eyed(EyeShape::Round, EyeColor::Blue, EyeSpacing::Wide)
                    .lived(Age::Young, Mark::Freckles),
                    ..Character::bare("Village Farmer")
                },
                (
                    &[
                        (G::Tunic, &[M::Hemp]),
                        (G::Trousers, &[M::Linen]),
                        (G::Boots, &[M::CowLeather]),
                        (G::Cloak, &[M::ForestWool]),
                    ],
                    &[(T::Hoe, &[M::Bronze, M::Ash])],
                    &[],
                    false,
                ),
            ),
            (
                Character {
                    body: Body::new(0.7, 0.25, 0.4, 0.1),
                    skin: SkinTone::Dark,
                    hair: HairStyle::Ponytail,
                    hair_color: HairColor::Black,
                    beard: BeardStyle::None,
                    face: Face::new(
                        Skull::Narrow,
                        Jaw::Pointed,
                        Nose::Straight,
                        Brow::Narrow,
                        Cheeks::High,
                        Mouth::Neutral,
                        Ears::Pointed,
                    )
                    .eyed(EyeShape::Almond, EyeColor::Green, EyeSpacing::Average)
                    .lived(Age::Adult, Mark::Woad),
                    ..Character::bare("Forest Archer")
                },
                (
                    &[
                        (G::Doublet, &[M::ForestWool, M::Horn]),
                        (G::Hood, &[M::ForestWool]),
                        (G::Trousers, &[M::DeerLeather]),
                        (G::Boots, &[M::DeerLeather, M::FoxFur]),
                        (G::Cloak, &[M::WolfFur, M::Bone]),
                    ],
                    &[(T::Shortbow, &[M::Yew, M::Hemp])],
                    &[],
                    true,
                ),
            ),
            (
                Character {
                    body: Body::new(0.6, 0.35, 0.3, 1.0),
                    posture: Posture::Proud,
                    skin: SkinTone::Fair,
                    hair: HairStyle::TwinBraids,
                    hair_color: HairColor::White,
                    beard: BeardStyle::None,
                    face: Face::new(
                        Skull::Oval,
                        Jaw::Pointed,
                        Nose::Straight,
                        Brow::Arched,
                        Cheeks::High,
                        Mouth::Full,
                        Ears::Small,
                    )
                    .eyed(EyeShape::Upturned, EyeColor::Violet, EyeSpacing::Average)
                    .lived(Age::Adult, Mark::None),
                    ..Character::bare("Winter Queen")
                },
                (
                    &[
                        (G::Robe, &[M::CobaltWool, M::Sheepskin]),
                        (G::Crown, &[M::Gold]),
                        (G::Cloak, &[M::BronzeMail, M::Gold, M::Sheepskin]),
                        (G::Boots, &[M::DeerLeather]),
                        (G::Gloves, &[M::Silk]),
                    ],
                    &[(T::Mace, &[M::Gold, M::Yew])],
                    &[],
                    false,
                ),
            ),
        ];
        // A kit the materials refuse leaves its wearer out (a test holds
        // every preset to being made).
        let made = folk.into_iter().map(|(who, kit)| who.dressed(kit));
        made.filter_map(Result::ok).collect()
    }

    /// Anyone: the same person for the same seed.
    pub fn random(seed: u64) -> Character {
        let mut rng = seed::Rng::new(seed);
        // The hips, the posture and how a hood is worn have a run of
        // numbers of their own, as the face has.
        let mut carried = seed::Rng::new(seed ^ 0x0ca2_21ed);
        let mut who = Character {
            name: format!("Wanderer {}", seed % 10_000),
            body: Body::new(rng.unit(), rng.unit(), rng.unit(), carried.unit()),
            posture: carried.pick(&Posture::ALL).copied().unwrap_or_default(),
            skin: SkinTone::Pale.step(rng.below(SkinTone::ALL.len()) as i32),
            hair: HairStyle::Bald.step(rng.below(HairStyle::ALL.len()) as i32),
            hair_color: HairColor::Black.step(rng.below(HairColor::ALL.len()) as i32),
            beard: BeardStyle::None.step(rng.below(BeardStyle::ALL.len()) as i32),
            face: Face::random(seed),
            wardrobe: Wardrobe::default(),
        };
        // How likely each slot is to hold something.
        let odds = |slot| match slot {
            Slot::Tunic | Slot::Legs => 0.95,
            Slot::Boots => 0.9,
            Slot::Cloak | Slot::MainHand => 0.75,
            Slot::Head => 0.6,
            Slot::Gloves | Slot::Armour | Slot::OffHand => 0.4,
        };
        for slot in Slot::ALL {
            if !rng.chance(odds(slot)) {
                continue;
            }
            let kinds = ItemKind::for_slot(slot);
            let Some(kind) = rng.pick(&kinds).copied() else {
                continue;
            };
            let materials: Vec<_> = kind
                .part_specs()
                .iter()
                .map(|spec| {
                    let offered: Vec<_> = spec.materials().map(|m| m.id).collect();
                    let wanted = !spec.optional || rng.chance(0.5);
                    wanted.then(|| rng.pick(&offered).copied()).flatten()
                })
                .collect();
            if let Ok(item) = kind.craft(&materials) {
                who.wardrobe.put(slot, item);
            }
        }
        // One hood in four is worn pushed back.
        let down = carried.chance(0.25) && who.wardrobe.hood().is_some();
        who.wardrobe.set_hood_down(down);
        who
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_made_and_dressed_as_written() {
        let presets = Character::presets();
        assert_eq!(presets.len(), 8, "a preset's kit was refused");
        let named = |name: &str| {
            let Some(who) = presets.iter().find(|c| c.name == name) else {
                panic!("no preset called {name}");
            };
            who.wardrobe
        };
        let trapper = named("Northern Trapper");
        assert_eq!(
            trapper.cloak().map(CraftedGarment::display_name).as_deref(),
            Some("bear fur cloak with bronze clasp")
        );
        assert_eq!(trapper.head().map(|g| g.body().id), Some(M::WolfFur));
        assert_eq!(trapper.main_hand().map(CraftedTool::kind), Some(T::WoodAxe));
        let knight = named("Ironclad Knight");
        assert_eq!(knight.armour().map(|g| g.body().id), Some(M::Steel));
        assert_eq!(knight.cloak().map(|g| g.body().id), Some(M::IronMail));
        assert_eq!(
            knight.off_hand().map(CraftedTool::kind),
            Some(T::KiteShield)
        );
        assert_eq!(
            named("Master Locksmith")
                .main_hand()
                .map(CraftedTool::display_name)
                .as_deref(),
            Some("silver lockpick")
        );
        assert_eq!(
            named("Mountain Miner")
                .armour()
                .map(CraftedGarment::display_name)
                .as_deref(),
            Some("boar hide vest")
        );
        for who in &presets {
            assert!(two_hands_hold(&who.wardrobe), "{}", who.name);
            assert!(who.wardrobe.weight() > 0.0);
            assert!(who.wardrobe.items().count() >= 4, "{}", who.name);
        }
    }

    /// The law of two hands: nothing that takes both is in the off hand,
    /// and beside one in the main hand the off hand is empty.
    fn two_hands_hold(w: &Wardrobe) -> bool {
        let both = |tool: &CraftedTool| tool.kind().two_handed();
        !w.off_hand().is_some_and(both)
            && !(w.main_hand().is_some_and(both) && w.off_hand().is_some())
    }

    fn made(kind: ToolKind) -> CraftedTool {
        match ItemKind::Tool(kind).plain() {
            Ok(Item::Tool(tool)) => tool,
            other => panic!("{kind:?} made {other:?}"),
        }
    }

    /// Whatever is done to a wardrobe, in whatever order, the law of two
    /// hands holds after every step; and each step does what it says.
    #[test]
    fn what_takes_both_hands_is_never_held_beside_anything() {
        for kind in ToolKind::ALL {
            let mut w = Wardrobe::default();
            assert_eq!(w.hold_off(made(kind)), !kind.two_handed(), "{kind:?}");
            assert_eq!(w.off_hand().is_some(), !kind.two_handed());
            assert_eq!(
                ItemKind::for_slot(Slot::OffHand).contains(&ItemKind::Tool(kind)),
                !kind.two_handed()
            );
            assert!(ItemKind::for_slot(Slot::MainHand).contains(&ItemKind::Tool(kind)));
            // In the main hand it empties the off hand, or leaves it be.
            let mut w = Wardrobe::default();
            assert!(w.hold_off(made(T::Lantern)));
            w.hold(made(kind));
            assert_eq!(w.off_hand().is_none(), kind.two_handed(), "{kind:?}");
            assert_eq!(w.both_hands().is_some(), kind.two_handed());
            // And while it is there nothing is taken in the other.
            assert_eq!(
                w.put(Slot::OffHand, Item::Tool(made(T::Dagger))),
                !kind.two_handed()
            );
            assert!(two_hands_hold(&w), "{kind:?}");
        }
        // Any run of wearing, holding, putting and clearing.
        for seed in 0..100 {
            let mut rng = seed::Rng::new(seed);
            let mut w = Character::random(seed).wardrobe;
            assert!(two_hands_hold(&w), "seed {seed}");
            for step in 0..60 {
                let kind = rng.pick(&ToolKind::ALL).copied().unwrap_or(T::Dagger);
                let before = w;
                match rng.below(6) {
                    0 => w.hold(made(kind)),
                    1 => {
                        let taken = w.hold_off(made(kind));
                        assert_eq!(taken, w != before || before.off_hand() == Some(&made(kind)));
                    }
                    2 => {
                        w.put(Slot::MainHand, Item::Tool(made(kind)));
                    }
                    3 => {
                        if !w.put(Slot::OffHand, Item::Tool(made(kind))) {
                            assert_eq!(w, before, "a refusal changes nothing");
                        }
                    }
                    4 => w.clear(if rng.chance(0.5) {
                        Slot::MainHand
                    } else {
                        Slot::OffHand
                    }),
                    _ => {
                        if let Ok(Item::Garment(cloak)) = ItemKind::Garment(G::Cloak).plain() {
                            w.wear(cloak);
                        }
                    }
                }
                assert!(two_hands_hold(&w), "seed {seed} step {step}: {w:?}");
            }
        }
    }

    #[test]
    fn a_thing_goes_only_in_its_own_slot() {
        let mut w = Wardrobe::default();
        let Ok(cloak) = ItemKind::Garment(G::Cloak).plain() else {
            panic!("a cloak can be made");
        };
        let Ok(axe) = ItemKind::Tool(T::Hammer).plain() else {
            panic!("a hammer can be made");
        };
        for slot in Slot::ALL {
            assert_eq!(w.put(slot, cloak), slot == Slot::Cloak);
            assert_eq!(w.put(slot, axe), slot.is_hand());
        }
        assert_eq!(w.items().count(), 3);
        assert_eq!(w.get(Slot::Cloak), Some(cloak));
        for slot in Slot::ALL {
            w.clear(slot);
            assert_eq!(w.get(slot), None);
        }
        assert_eq!(w, Wardrobe::default());
    }

    #[test]
    fn a_seed_makes_one_person_and_seeds_make_many() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..200 {
            let who = Character::random(seed);
            assert_eq!(who, Character::random(seed));
            assert!(two_hands_hold(&who.wardrobe), "seed {seed}");
            for (slot, item) in who.wardrobe.items() {
                let mut again = Wardrobe::default();
                assert!(again.put(slot, item), "{slot:?} holds what belongs there");
            }
            let b = who.body;
            assert!(
                [b.height, b.build, b.shoulders, b.hips]
                    .iter()
                    .all(|v| (0.0..=1.0).contains(v))
            );
            seen.insert(format!("{:?}", who.wardrobe));
        }
        assert!(
            seen.len() > 150,
            "only {} wardrobes in 200 seeds",
            seen.len()
        );
    }

    /// Every preset has a face of its own, seeds make many faces with
    /// every shape of every part among them (every shape, colour and set
    /// of eye, every age and every mark), and a face's steppers go round
    /// all of its shapes.
    #[test]
    fn faces_are_many_and_each_preset_has_its_own() {
        let presets = Character::presets();
        for (k, a) in presets.iter().enumerate() {
            for b in presets.iter().skip(k + 1) {
                assert_ne!(a.face, b.face, "{} and {}", a.name, b.name);
            }
        }
        let faces: Vec<Face> = (0..400).map(|seed| Character::random(seed).face).collect();
        for seed in 0..400u64 {
            assert_eq!(Face::random(seed), Character::random(seed).face);
        }
        let seen: std::collections::HashSet<_> = faces.iter().collect();
        assert!(seen.len() > 300, "only {} faces in 400 seeds", seen.len());
        macro_rules! all_seen {
            ($kind:ident, $field:ident) => {
                all_seen!($kind, $field, $kind::ALL[0]);
            };
            ($kind:ident, $field:ident, $usual:expr) => {
                for shape in $kind::ALL {
                    assert!(faces.iter().any(|f| f.$field == shape), "{shape:?}");
                    assert!(!shape.name().is_empty());
                    assert_eq!(shape.step($kind::ALL.len() as i32), shape);
                    assert_ne!(shape.step(1), shape);
                }
                let names: std::collections::HashSet<_> =
                    $kind::ALL.iter().map(|s| s.name()).collect();
                assert_eq!(names.len(), $kind::ALL.len());
                assert_eq!($kind::default(), $usual);
            };
        }
        all_seen!(Skull, skull);
        all_seen!(Jaw, jaw);
        all_seen!(Nose, nose);
        all_seen!(Brow, brow);
        all_seen!(Cheeks, cheeks);
        all_seen!(Mouth, mouth);
        all_seen!(Ears, ears);
        all_seen!(EyeShape, eyes);
        all_seen!(EyeColor, eye_color);
        all_seen!(EyeSpacing, eye_spacing, EyeSpacing::Average);
        all_seen!(Age, age, Age::Adult);
        all_seen!(Mark, mark);
        all_seen!(Eyewear, eyewear);
        // Four faces in five have nothing before the eyes.
        let bare = faces.iter().filter(|f| f.eyewear == Eyewear::None).count();
        assert!((280..=360).contains(&bare), "{bare} of 400 with no eyewear");
        // A face is as often as not unmarked, and each mark is someone's.
        let plain = faces.iter().filter(|f| f.mark == Mark::None).count();
        assert!((160..=280).contains(&plain), "{plain} of 400 unmarked");
        // The face a preset is written with is the one it has.
        let named = |name: &str| presets.iter().find(|c| c.name == name).map(|c| c.face);
        let archer = named("Forest Archer").unwrap_or_default();
        assert_eq!(
            (archer.mark, archer.eye_color, archer.eyes),
            (Mark::Woad, EyeColor::Green, EyeShape::Almond)
        );
        let scribe = named("Abbey Scribe").unwrap_or_default();
        assert_eq!((scribe.age, scribe.eyes), (Age::Old, EyeShape::Downturned));
        // A step of any size lands on one of a part's own values.
        for by in [i32::MAX, i32::MIN] {
            assert!(Mark::ALL.contains(&Mark::Woad.step(by)));
            assert!(EyeColor::ALL.contains(&EyeColor::Pale.step(by)));
            assert_eq!(Age::Old.step(by), Age::Old.step(by % 4));
        }
    }

    /// The neck goes with the body and the head on it: thicker for more
    /// girth, for a heavy jaw and a broad skull, never outside 0..=1; the
    /// stout miner's is a bull's, the slight scribe's is slim.
    #[test]
    fn a_neck_is_as_thick_as_its_body_and_head_make_it() {
        let with = |build: f32, skull, jaw| {
            let mut who = Character::bare("neck");
            who.body = Body::new(0.5, build, 0.5, 0.5);
            (who.face.skull, who.face.jaw) = (skull, jaw);
            who.neck()
        };
        for skull in Skull::ALL {
            for jaw in Jaw::ALL {
                let necks = [0.0, 0.25, 0.5, 0.75, 1.0].map(|build| with(build, skull, jaw));
                assert!(necks.iter().all(|n| (0.0..=1.0).contains(n)), "{necks:?}");
                assert!(necks.windows(2).all(|pair| pair[0] <= pair[1]), "{necks:?}");
            }
            assert!(with(0.5, skull, Jaw::Heavy) > with(0.5, skull, Jaw::Rounded));
            assert!(with(0.5, skull, Jaw::Rounded) > with(0.5, skull, Jaw::Receding));
        }
        assert!(with(0.5, Skull::Broad, Jaw::Rounded) > with(0.5, Skull::Narrow, Jaw::Rounded));
        let presets = Character::presets();
        let named = |name: &str| presets.iter().find(|c| c.name == name).map(Character::neck);
        let (miner, scribe) = (named("Mountain Miner"), named("Abbey Scribe"));
        assert!(miner > Some(0.7) && scribe.is_some() && scribe < Some(0.3));
        let mut odd = Character::bare("odd");
        odd.body.build = f32::NAN;
        assert_eq!(odd.neck(), Character::bare("even").neck());
    }

    #[test]
    fn steppers_go_round() {
        assert_eq!(SkinTone::Dark.step(1), SkinTone::Pale);
        assert_eq!(SkinTone::Pale.step(-1), SkinTone::Dark);
        assert_eq!(HairStyle::Long.step(13), HairStyle::Long);
        assert_eq!(HairStyle::Mohawk.step(1), HairStyle::Bald);
        assert_eq!(BeardStyle::None.step(2), BeardStyle::Mustache);
        assert_eq!(BeardStyle::Braided.step(1), BeardStyle::None);
        assert_eq!(HairColor::White.step(-9), HairColor::White);
        assert_eq!(Posture::Hunched.step(1), Posture::Upright);
        assert_eq!(Eyewear::None.step(-1), Eyewear::Monocle);
        // Any step at all lands on a value, and a whole round more is the same.
        for by in [i32::MAX, i32::MIN, i32::MAX - 1, i32::MIN + 1] {
            let n = SkinTone::ALL.len() as i32;
            let to = SkinTone::Fair.step(by);
            assert!(SkinTone::ALL.contains(&to));
            assert_eq!(to, SkinTone::Fair.step(by % n), "{by}");
        }
    }

    #[test]
    fn a_body_is_always_proportions() {
        let odd = Body::new(f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN);
        assert_eq!(odd, Body::default());
        assert_eq!(
            Body::new(-3.0, 0.25, 7.0, -0.5),
            Body::new(0.0, 0.25, 1.0, 0.0)
        );
        let set = Body {
            height: f32::NAN,
            build: 2.0,
            shoulders: f32::NEG_INFINITY,
            hips: 3.0,
        };
        assert_eq!(set.sane(), Body::new(0.5, 1.0, 0.5, 1.0));
    }
}
