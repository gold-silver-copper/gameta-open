//! What the wardrobe is at any moment: the character being made, the way
//! they are looked at (round a turntable, or through their own eyes in the
//! yard), the light, and what has been done to the yard's props. Input
//! reaches it as [`Action`]s and a [`Walk`]; it knows no window and no GPU,
//! and gives each frame out as a [`Shot`] for the renderer.

mod sprites;

use crate::render::{self, Lamp, Lights, Place, Scene, SpriteDraw, Style, Vertex};
use crate::room::{self, Room, Target};
use crate::folk::{
    ActionKind, Character, CraftedTool, Face, GarmentKind, ItemKind, MaterialId, Pose, Ramp, Slot,
    SpriteSurface, ViewDir, palette,
};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_4, TAU};
use std::{cell::Cell, collections::VecDeque, sync::Arc};
use view::Eye;

/// How long using a thing takes, seconds, and how far through the blow
/// lands (the hands' own picture strikes at the same phase). A bow takes
/// longer: it is drawn, held, let go, and another arrow nocked.
const USE_TIME: f32 = 0.7;
const BLOW_AT: f32 = 0.5;
const BOW_TIME: f32 = 1.5;
const LOOSE_AT: f32 = 0.6;
/// A character sprite's texels to the metre: its 144 rows stand 2 m.
const TEXELS_PER_METRE: f32 = 72.0;
/// The rows of a character sprite under its soles.
const UNDER_SOLES: f32 = 4.0;
/// How near and far the turntable's eye goes and where it starts, how
/// high over the plinth it looks (at the sprite's middle, so that all of
/// the sprite is in the picture when it fills it), and how wide it sees.
const ZOOM: (f32, f32) = (2.0, 4.4);
const ZOOM_AT_FIRST: f32 = 3.2;
/// How far the wheel takes the eye for one whole size of texel.
const ZOOM_STEP: f32 = 0.6;
const WAIST: f32 = (crate::folk::SPRITE_SIZE[1] as f32 / 2.0 - UNDER_SOLES) / TEXELS_PER_METRE;
const TURNTABLE_FOV: f32 = 0.85;

/// The nearest thing that is drawn, metres from the eye.
pub const NEAR: f32 = 0.05;
/// The nearest the turntable's eye comes to what it looks at (as
/// [`Studio::zoom`] counts it): well past [`NEAR`], so that the figure is
/// never cut by it, however few rows the picture has.
const NEAREST: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Turntable,
    FirstPerson,
}

/// Which third of the turntable's panel is shown: the character's body
/// (its measures and bearing, skin, hair, beard and age), their face (its
/// bone, its eyes, what marks it and what is worn before the eyes), or
/// what they wear and hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Body,
    Face,
    Wardrobe,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Body, Tab::Face, Tab::Wardrobe];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Body => "Body",
            Tab::Face => "Face",
            Tab::Wardrobe => "Wardrobe",
        }
    }
}

/// A light to see the character in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub name: &'static str,
    sun_dir: Vec3,
    sun: Vec3,
    ambient: Vec3,
    sky: (Ramp, u8),
    /// A torch burns: round the figure on the turntable, in the brazier
    /// in the yard.
    torch: bool,
}

pub const MOODS: [Mood; 3] = [
    Mood {
        name: "Noon Sun",
        sun_dir: Vec3::new(-0.45, 0.8, 0.5),
        sun: Vec3::new(0.78, 0.75, 0.68),
        ambient: Vec3::new(0.4, 0.4, 0.48),
        sky: (Ramp::Blue, 6),
        torch: false,
    },
    Mood {
        name: "Golden Dusk",
        sun_dir: Vec3::new(-0.8, 0.28, 0.35),
        sun: Vec3::new(1.15, 0.62, 0.27),
        ambient: Vec3::new(0.2, 0.17, 0.3),
        sky: (Ramp::Rose, 5),
        torch: false,
    },
    Mood {
        name: "Torchlight Crypt",
        sun_dir: Vec3::new(0.3, 0.8, -0.4),
        sun: Vec3::new(0.05, 0.07, 0.16),
        ambient: Vec3::new(0.035, 0.035, 0.07),
        sky: (Ramp::Stone, 0),
        torch: true,
    },
];

/// What a widget or a key asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    ToggleMode,
    Preset(i32),
    Randomize,
    Height(i32),
    Build(i32),
    Shoulders(i32),
    Hips(i32),
    Posture(i32),
    Skin(i32),
    Hair(i32),
    HairColor(i32),
    Beard(i32),
    Age(i32),
    Skull(i32),
    Jaw(i32),
    Nose(i32),
    Brow(i32),
    /// The eyes' shape, their colour, and how far apart they are set.
    Eyes(i32),
    EyeColor(i32),
    EyeSet(i32),
    Cheeks(i32),
    Mouth(i32),
    Ears(i32),
    Mark(i32),
    Eyewear(i32),
    /// Pull the hood that is worn up over the head, or push it back.
    Hood,
    /// Another face on the same body, in the same things.
    RandomFace,
    /// Show this third of the panel.
    Tab(Tab),
    /// Look closely at the head, or at the whole figure again.
    CloseUp,
    Sheet,
    Style,
    Inspect(ViewDir),
    /// Show this slot's kinds and materials.
    Slot(Slot),
    /// The next (or last) kind of thing for the slot shown, or nothing.
    Kind(i32),
    /// Show this part's materials.
    Part(usize),
    /// Make the part shown of this (or leave it out).
    Material(Option<MaterialId>),
    Mood(i32),
    /// Use what the main hand holds.
    Use,
    /// Walk on the spot, or stop.
    Walk,
    /// Turn the turntable by eighths.
    Turn(i32),
    /// Put the yard back as it was.
    Mend,
}

/// What a first-person walker is asked to do in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walk {
    /// Forward and to the right, each -1..=1.
    pub stride: Vec2,
    /// Yaw right and pitch up, radians.
    pub turn: Vec2,
    /// The turntable's yaw, elevation and zoom changes (radians, radians, metres).
    pub orbit: f32,
    pub elevation: f32,
    pub zoom: f32,
}

pub struct Studio {
    pub who: Character,
    presets: Vec<Character>,
    /// The preset `who` began as.
    pub preset: usize,
    pub mode: Mode,
    pub mood: usize,
    /// The turntable's eye: round from the character's front toward their
    /// right, up from the horizon (radians), and how far off.
    pub orbit: f32,
    pub elevation: f32,
    pub zoom: f32,
    /// The turntable's eye is close on the head.
    pub close: bool,
    pub sheet: bool,
    pub style: Style,
    cached: Cell<VecDeque<sprites::Cached>>,
    /// The third of the panel shown.
    pub tab: Tab,
    pub walking: bool,
    /// How far through using what is held, while it is being used.
    pub using: Option<f32>,
    /// This use's blow has landed.
    struck: bool,
    pub time: f32,
    /// The slot and part the panel shows.
    pub slot: Slot,
    pub part: usize,
    /// The walker: feet, and the way they look.
    pub feet: Vec3,
    pub look: Eye,
    stride: f32,
    pub room: Room,
    /// What last happened, in words.
    pub message: String,
    seed: u64,
}

/// How many of a small picture's pixels one texel of the turntable's
/// figure is, each way, when the picture has `rows` rows and the eye is
/// asked to be `zoom` off: always a whole number, so the sprite is never
/// squeezed or stretched and every texel of it is the same square. As the
/// wardrobe opens it is the most at which the whole sprite is in the
/// picture; the wheel steps it up (nearer) and down from there.
pub fn texel_pixels(zoom: f32, rows: u32) -> u32 {
    let fits = (rows / crate::folk::SPRITE_SIZE[1]).max(1);
    let zoom = if zoom.is_finite() {
        zoom
    } else {
        ZOOM_AT_FIRST
    };
    // However far off or near is asked, the steps are counted only as
    // far as they are kept, so the sum is never past what a number holds.
    let nearer = ((ZOOM_AT_FIRST - zoom) / ZOOM_STEP).round() as i64;
    let fits = i64::from(fits);
    (fits + nearer.clamp(-fits, 2)).clamp(1, fits + 2) as u32
}

/// How far off the turntable's eye is (as [`Studio::zoom`] counts it)
/// for [`texel_pixels`] to be so.
pub fn crisp(zoom: f32, rows: u32) -> f32 {
    off_for(texel_pixels(zoom, rows) as f32, rows)
}

/// How far off the turntable's eye is for a texel of the figure to be
/// `pixels` of a small picture of `rows` rows, and never nearer than
/// [`NEAREST`]: a picture of a very few rows has its texels smaller.
fn off_for(pixels: f32, rows: u32) -> f32 {
    // At a metre off, the picture's pixels to a texel.
    let at_a_metre = rows as f32 / (2.0 * (TURNTABLE_FOV / 2.0).tan() * TEXELS_PER_METRE);
    (at_a_metre / pixels.max(f32::MIN_POSITIVE)).max(NEAREST)
}

/// What of the small picture of a window of `size` pixels is seen
/// beside a panel over the window's left `panel` pixels: its first
/// column, and how many columns and rows there are. When no whole render
/// column is clear of the panel, falls back to the partially visible
/// column that holds the remaining screen pixels.
pub fn beside(size: [u32; 2], panel: f32) -> (u32, [u32; 2]) {
    let (k, [small_wide, _]) = render::small(size);
    let [wide, high] = size.map(|side| (side / k).max(1));
    // A panel that is no number covers nothing.
    let panel = if panel.is_finite() {
        panel.max(0.0)
    } else {
        0.0
    };
    let left = ((panel / k as f32).ceil() as u32).min(wide);
    let open = wide - left;
    if open > 0 {
        (left, [open, high])
    } else {
        let at = ((panel / k as f32).floor() as u32).min(small_wide - 1);
        (at, [1, high])
    }
}

/// How many of a small picture's pixels one texel of the figure is in a
/// close-up, when `open` columns and rows of the picture are seen beside
/// the panel: the most at which all that a head can reach to either side
/// of its middle, over it and under it ([`crate::folk::raster::Model::head_reach`]) is among
/// them both across and down, and whole, as ever. Only where not even a pixel
/// to the texel has room is it a part of one, so that the head is in the
/// picture still.
pub fn close_pixels(open: [u32; 2], model: crate::folk::raster::Model) -> f32 {
    let [wide, high] = open.map(|side| side.max(1) as f32);
    let [across, down] = model.head_reach().map(|reach| 2.0 * reach as f32);
    match (wide / across).min(high / down) {
        fits if fits >= 1.0 => fits.floor(),
        fits => fits,
    }
}

/// A quarter step of a 0..=1 measure.
fn quarter(value: f32, by: i32) -> f32 {
    // Clamp before stepping, so an extreme or NaN field cannot saturate `i64`.
    let base = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    };
    ((base * 4.0).round() as i64 + i64::from(by)).clamp(0, 4) as f32 / 4.0
}

impl Studio {
    pub fn new(seed: u64) -> Studio {
        let presets = Character::presets();
        let who = presets
            .first()
            .cloned()
            .unwrap_or_else(|| Character::bare("Nobody"));
        Studio {
            who,
            presets,
            preset: 0,
            mode: Mode::Turntable,
            mood: 0,
            orbit: FRAC_PI_4,
            elevation: 0.0,
            sheet: false,
            style: Style::Anime,
            cached: Cell::default(),
            zoom: ZOOM_AT_FIRST,
            close: false,
            tab: Tab::Wardrobe,
            walking: false,
            using: None,
            struck: false,
            time: 0.0,
            slot: Slot::Cloak,
            part: 0,
            feet: Vec3::new(0.0, 0.0, 3.6),
            look: Eye::default(),
            stride: 0.0,
            room: Room::default(),
            message: "Tab: walk the yard as this character.".into(),
            seed,
        }
    }

    /// The presets' names, in order.
    pub fn preset_names(&self) -> Vec<&str> {
        self.presets.iter().map(|c| c.name.as_str()).collect()
    }

    /// Dresses as the preset whose name holds `name`, whatever its case.
    pub fn choose(&mut self, name: &str) -> Result<(), String> {
        let wanted = name.to_lowercase();
        let found = self
            .presets
            .iter()
            .position(|c| c.name.to_lowercase().contains(&wanted));
        let at = found.ok_or_else(|| {
            format!(
                "no preset called {name:?}: there are {}",
                self.preset_names().join(", ")
            )
        })?;
        self.preset = at;
        if let Some(who) = self.presets.get(at) {
            self.who = who.clone();
        }
        self.part = 0;
        Ok(())
    }

    pub fn mood(&self) -> &Mood {
        MOODS.get(self.mood % MOODS.len()).unwrap_or(&MOODS[0])
    }

    /// The kinds of thing the slot shown takes.
    pub fn kinds(&self) -> Vec<ItemKind> {
        ItemKind::for_slot(self.slot)
    }

    pub fn apply(&mut self, action: Action) {
        let body = &mut self.who.body;
        match action {
            Action::ToggleMode => {
                self.mode = match self.mode {
                    Mode::Turntable => Mode::FirstPerson,
                    Mode::FirstPerson => Mode::Turntable,
                };
                self.using = None;
                self.message = match self.mode {
                    Mode::Turntable => "Back at the turntable.".into(),
                    Mode::FirstPerson => {
                        "WASD walk, mouse looks, click or Space uses what you hold.".into()
                    }
                };
            }
            Action::Preset(by) => {
                // In i64, where no `by` can overflow the sum.
                let n = self.presets.len().max(1) as i64;
                self.preset = (self.preset as i64 + i64::from(by)).rem_euclid(n) as usize;
                if let Some(who) = self.presets.get(self.preset) {
                    self.who = who.clone();
                }
                // Someone else's things: the part shown may not be theirs.
                self.part = 0;
            }
            Action::Randomize => {
                self.who = Character::random(self.next_seed());
                self.part = 0;
            }
            Action::Height(by) => body.height = quarter(body.height, by),
            Action::Build(by) => body.build = quarter(body.build, by),
            Action::Shoulders(by) => body.shoulders = quarter(body.shoulders, by),
            Action::Hips(by) => body.hips = quarter(body.hips, by),
            Action::Posture(by) => self.who.posture = self.who.posture.step(by),
            Action::Skin(by) => self.who.skin = self.who.skin.step(by),
            Action::Hair(by) => self.who.hair = self.who.hair.step(by),
            Action::HairColor(by) => self.who.hair_color = self.who.hair_color.step(by),
            Action::Beard(by) => self.who.beard = self.who.beard.step(by),
            Action::Age(by) => self.who.face.age = self.who.face.age.step(by),
            Action::Skull(by) => self.who.face.skull = self.who.face.skull.step(by),
            Action::Jaw(by) => self.who.face.jaw = self.who.face.jaw.step(by),
            Action::Nose(by) => self.who.face.nose = self.who.face.nose.step(by),
            Action::Brow(by) => self.who.face.brow = self.who.face.brow.step(by),
            Action::Eyes(by) => self.who.face.eyes = self.who.face.eyes.step(by),
            Action::EyeColor(by) => self.who.face.eye_color = self.who.face.eye_color.step(by),
            Action::EyeSet(by) => self.who.face.eye_spacing = self.who.face.eye_spacing.step(by),
            Action::Cheeks(by) => self.who.face.cheeks = self.who.face.cheeks.step(by),
            Action::Mouth(by) => self.who.face.mouth = self.who.face.mouth.step(by),
            Action::Ears(by) => self.who.face.ears = self.who.face.ears.step(by),
            Action::Mark(by) => self.who.face.mark = self.who.face.mark.step(by),
            Action::Eyewear(by) => self.who.face.eyewear = self.who.face.eyewear.step(by),
            Action::Hood => {
                self.message = match self.hood() {
                    Some(_) => {
                        self.who.wardrobe.toggle_hood();
                        match self.who.wardrobe.hood_down() {
                            true => "The hood is pushed back.".into(),
                            false => "The hood is pulled up.".into(),
                        }
                    }
                    None => "No hood is worn: nothing to pull up.".into(),
                };
            }
            Action::RandomFace => {
                let age = self.who.face.age;
                self.who.face = Face {
                    age,
                    ..Face::random(self.next_seed())
                };
            }
            Action::Tab(tab) => self.tab = tab,
            Action::Style => self.style = self.style.next(),
            Action::Sheet => self.sheet = !self.sheet,
            Action::Inspect(dir) => {
                self.orbit = f32::from(dir.degrees()).to_radians();
                self.elevation = dir.elevation().radians();
                self.close = false;
                self.sheet = false;
            }
            Action::CloseUp => {
                self.close = self.sheet || !self.close;
                self.sheet = false;
            }
            Action::Slot(slot) => (self.slot, self.part) = (slot, 0),
            Action::Kind(by) => self.change_kind(by),
            Action::Part(part) => {
                let held = self.who.wardrobe.get(self.slot);
                if held.is_some_and(|item| part < item.kind().part_specs().len()) {
                    self.part = part;
                }
            }
            Action::Material(material) => {
                let Some(item) = self.who.wardrobe.get(self.slot) else {
                    return;
                };
                match item.with_part(self.part, material) {
                    Ok(made) => self.take(made),
                    Err(e) => self.message = format!("That cannot be made: {e}."),
                }
            }
            Action::Mood(by) => {
                let n = MOODS.len() as i64;
                self.mood = (self.mood as i64 + i64::from(by)).rem_euclid(n) as usize;
            }
            Action::Use => {
                if self.using.is_none() {
                    self.using = Some(0.0);
                    self.struck = false;
                }
            }
            Action::Walk => self.walking = !self.walking,
            Action::Turn(by) => {
                // Normalize to [0, τ) first, so an extreme or NaN `orbit`
                // cannot saturate `i64` before adding `by`.
                let angle = if self.orbit.is_finite() {
                    self.orbit.rem_euclid(TAU)
                } else {
                    0.0
                };
                let eighth = (angle / FRAC_PI_4).round() as i64 + i64::from(by);
                self.orbit = eighth.rem_euclid(8) as f32 * FRAC_PI_4;
            }
            Action::Mend => {
                self.room = Room::default();
                self.message = "The yard is as it was.".into();
            }
        }
    }

    /// The next seed to make someone, or a face, of.
    fn next_seed(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.seed >> 16
    }

    /// The slot shown gets the kind `by` places on from the one it holds:
    /// nothing, then each kind the slot takes, round and round. The new
    /// thing keeps the old one's main material where that will do.
    fn change_kind(&mut self, by: i32) {
        let kinds = self.kinds();
        let held = self.who.wardrobe.get(self.slot);
        let at = held.and_then(|item| kinds.iter().position(|k| *k == item.kind()));
        // In i64, where no `by` can overflow the sum.
        let now = at.map_or(0, |k| k as i64 + 1);
        let next = (now + i64::from(by)).rem_euclid(kinds.len() as i64 + 1);
        self.part = 0;
        if let (Slot::OffHand, Some(tool)) = (self.slot, self.both_hands()) {
            self.message = format!("Both hands hold the {}.", tool.kind().name());
            return;
        }
        let Some(kind) = (next as usize).checked_sub(1).and_then(|k| kinds.get(k)) else {
            self.who.wardrobe.clear(self.slot);
            self.message = format!("{}: nothing.", self.slot.name());
            return;
        };
        let kept = held.and_then(|item| item.materials().first().copied().flatten());
        match kind.plain() {
            Ok(plain) => self.take(plain.with_part(0, kept).unwrap_or(plain)),
            Err(e) => self.message = format!("That cannot be made: {e}."),
        }
    }

    /// Whether the hood that is worn is down, pushed back on the
    /// shoulders: None when no hood is worn.
    pub fn hood(&self) -> Option<bool> {
        let worn = self.who.wardrobe.head().map(|g| g.kind());
        (worn == Some(GarmentKind::Hood)).then(|| self.who.wardrobe.hood_down())
    }

    /// What keeps the off hand empty: the thing in the main hand, when
    /// it takes both.
    pub fn both_hands(&self) -> Option<&CraftedTool> {
        self.who.wardrobe.both_hands()
    }

    /// Puts `made` in the slot shown, and says so: also when it took the
    /// off hand's thing away (it takes both hands), or was not taken (the
    /// off hand is kept empty).
    fn take(&mut self, made: crate::folk::Item) {
        let had_off = self.who.wardrobe.off_hand().is_some();
        if !self.who.wardrobe.put(self.slot, made) {
            self.message = match self.both_hands() {
                Some(tool) => format!("Both hands hold the {}.", tool.kind().name()),
                None => format!("{} does not go there.", made.display_name()),
            };
            return;
        }
        let emptied = had_off && self.who.wardrobe.off_hand().is_none();
        self.message = match emptied {
            true => format!("Crafted: {}. It takes both hands.", made.display_name()),
            false => format!("Crafted: {}.", made.display_name()),
        };
    }

    /// The light the character carries, and whether the main hand has it.
    fn carried(&self) -> Option<(&CraftedTool, bool)> {
        let w = &self.who.wardrobe;
        let lit = |tool: &&CraftedTool| tool.kind().emits_light().is_some();
        let main = w.main_hand().filter(lit).map(|t| (t, true));
        main.or_else(|| w.off_hand().filter(lit).map(|t| (t, false)))
    }

    /// What the walker has in reach.
    pub fn aim(&self) -> Option<Target> {
        let eye = self.eye();
        self.room.target(eye.pos, eye.forward())
    }

    /// A frame of time: the walker walks, what is being used is used.
    pub fn tick(&mut self, dt: f32, walk: Walk) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.1)
        } else {
            0.0
        };
        self.time += dt;
        match self.mode {
            Mode::Turntable => {
                self.orbit = (self.orbit + walk.orbit).rem_euclid(TAU);
                self.elevation = (self.elevation + walk.elevation)
                    .clamp(-std::f32::consts::FRAC_PI_3, std::f32::consts::FRAC_PI_3);
                self.zoom = (self.zoom + walk.zoom).clamp(ZOOM.0, ZOOM.1);
            }
            Mode::FirstPerson => {
                self.look.turn(walk.turn);
                let stride = walk.stride.clamp_length_max(1.0);
                let level = Vec3::new(self.look.yaw.sin(), 0.0, -self.look.yaw.cos());
                let step = (level * stride.x + self.look.right() * stride.y) * 3.2 * dt;
                let to = self.room.walk(self.feet, self.feet + step);
                self.stride += (to - self.feet).length();
                self.feet = to;
            }
        }
        let near = self.mode == Mode::FirstPerson
            && self.carried().is_some()
            && Room::lights_alcove(self.feet);
        self.room.tick(dt, near);
        let Some(phase) = self.using else { return };
        let (time, blow_at) = match self.shooting() {
            true => (BOW_TIME, LOOSE_AT),
            false => (USE_TIME, BLOW_AT),
        };
        let phase = phase + dt / time;
        if phase >= blow_at && !self.struck {
            self.struck = true;
            let tool = self.who.wardrobe.main_hand().copied();
            self.message = match self.mode {
                Mode::FirstPerson => self.room.strike(self.aim(), tool.as_ref()),
                Mode::Turntable => match tool {
                    Some(tool) => {
                        format!("{}: {}.", tool.display_name(), tool.kind().action().name())
                    }
                    None => "Empty hands.".into(),
                },
            };
        }
        self.using = (phase < 1.0).then_some(phase);
    }

    /// The side of the character the turntable's eye is on.
    pub fn dir(&self) -> ViewDir {
        let offset = self.orbit_offset();
        ViewDir::from_offset([-offset.x, offset.y, offset.z])
    }

    /// The main hand holds a bow.
    fn shooting(&self) -> bool {
        let main = self.who.wardrobe.main_hand();
        main.is_some_and(|t| t.kind().action() == ActionKind::DrawBow)
    }

    /// What the figure on the turntable is doing.
    pub fn pose(&self) -> Pose {
        match self.using {
            // A bow is nocked, drawn and held, let go, and nocked again.
            Some(phase) if self.shooting() => Pose::Use(match phase {
                p if p < 0.15 => 0,
                p if p < LOOSE_AT => 1,
                p if p < 0.85 => 2,
                _ => 0,
            }),
            Some(phase) => Pose::Use((phase * 3.0) as u8),
            // Taken round before it is counted: a cast stops at 255.
            None if self.walking => Pose::Walk((self.time * 6.0).rem_euclid(4.0) as u8),
            None => Pose::Idle,
        }
    }

    fn orbit_offset(&self) -> Vec3 {
        let (s, c) = self.orbit.sin_cos();
        let (rise, radius) = self.elevation.sin_cos();
        Vec3::new(-s * radius, rise, c * radius)
    }

    fn turntable_eye(&self, middle: Vec3, zoom: f32) -> Eye {
        let offset = self.orbit_offset();
        Eye::looking(middle + offset * zoom, -offset)
    }

    /// Where the frame is seen from.
    pub fn eye(&self) -> Eye {
        match self.mode {
            Mode::Turntable => self.turntable_eye(room::PLINTH + Vec3::Y * WAIST, self.zoom),
            Mode::FirstPerson => {
                let bob = (self.stride * 4.2).sin() * 0.035;
                Eye {
                    pos: self.feet + Vec3::Y * (room::EYE + bob),
                    ..self.look
                }
            }
        }
    }

    /// A flame's strength now: one of three, changing eight times a second.
    fn flicker(&self, by: f32) -> f32 {
        let beat = (self.time * 8.0) as u32;
        let level = (beat.wrapping_mul(2_654_435_761) >> 13) % 3;
        1.0 - by * level as f32 * 0.5
    }

    fn lights(&self, eye: &Eye) -> Lights {
        let mood = self.mood();
        let mut lamps = [Lamp::default(); 2];
        if mood.torch {
            let turn = self.time * 0.7;
            let at = match self.mode {
                Mode::Turntable => {
                    room::PLINTH + Vec3::new(turn.cos() * 2.2, 1.9, turn.sin() * 2.2)
                }
                Mode::FirstPerson => room::BRAZIER + Vec3::Y * 1.5,
            };
            lamps[0] = Lamp {
                at,
                reach: 8.5,
                colour: Vec3::new(2.3, 1.15, 0.42) * self.flicker(0.3),
            };
        }
        if let Some((tool, main)) = self.carried() {
            let side = if main { 1.0 } else { -1.0 };
            let at = match self.mode {
                // The character faces +z: their main hand is toward -x.
                Mode::Turntable => room::PLINTH + Vec3::new(-0.45 * side, 1.1, 0.3),
                Mode::FirstPerson => {
                    eye.pos + eye.forward() * 0.4 + eye.right() * 0.25 * side - Vec3::Y * 0.2
                }
            };
            if let Some(spec) = tool.kind().emits_light() {
                // Held up, it lights more.
                let raised = if main && self.using.is_some() {
                    1.3
                } else {
                    1.0
                };
                lamps[1] = Lamp {
                    at,
                    reach: spec.reach,
                    colour: Vec3::from(spec.colour) * self.flicker(spec.flicker) * raised,
                };
            }
        }
        Lights {
            sun_dir: mood.sun_dir,
            sun: mood.sun,
            ambient: mood.ambient,
            lamps,
            sky: if self.style == Style::Manga {
                palette::rgb(Ramp::Stone, 7)
            } else {
                palette::rgb(mood.sky.0, mood.sky.1)
            },
        }
    }

    /// This frame for a window of `size` pixels whose left `panel` pixels
    /// are covered: the view is centred in what is left, on a pixel's
    /// edge of the small picture.
    pub fn shot(&self, size: [u32; 2], panel: f32) -> Shot {
        let (_, [small_wide, small_high]) = render::small(size);
        let (left, open) = beside(size, panel);
        let [open_wide, open_high] = open;
        let close = close_pixels(open, self.model());
        // The texel of the figure's sprite a close-up has in the middle
        // of the picture: whole, so the texels' edges are the pixels'.
        let dir = self.dir();
        let [head_x, head_y] = self.model().head_middle(&self.who, dir).map(f32::round);
        let head_high = (dir.size()[1] as f32 - head_y) / TEXELS_PER_METRE;
        let sheet = self.mode == Mode::Turntable && self.sheet;
        let waist = room::PLINTH + Vec3::Y * WAIST;
        // The orbit target stays at the same world height regardless of
        // which view the projected head lands in.
        let head = if self.close {
            let [_, y] = self.model().head_middle(&self.who, ViewDir::FRONT);
            room::PLINTH + Vec3::Y * ((ViewDir::FRONT.anchor()[1] - y.round()) / TEXELS_PER_METRE)
        } else {
            waist
        };
        let eye = match (self.mode, self.close) {
            (Mode::Turntable, false) => self.turntable_eye(waist, crisp(self.zoom, small_high)),
            (Mode::Turntable, true) => self.turntable_eye(head, off_for(close, small_high)),
            (Mode::FirstPerson, _) => self.eye(),
        };
        // Where in the small picture what the turntable's eye looks at
        // is put, in clip space: the middle column of what is seen beside
        // the panel, and for a close-up the middle row of what is seen. A
        // whole pixel's edge both ways, so that texels of whole pixels
        // lie on the pixels' own edges; only a close-up of texels smaller
        // than a pixel, which lie on none, is in the very middle.
        let middle = |side: u32| match self.close && close < 1.0 {
            true => side as f32 / 2.0,
            false => (side / 2) as f32,
        };
        let across = (left as f32 + middle(open_wide)) * 2.0 / small_wide as f32 - 1.0;
        let lights = self.lights(&eye);
        let wisp =
            (self.mood().torch && self.mode == Mode::Turntable).then_some(lights.lamps[0].at);
        // From underneath, remove the opaque plinth and yard together.
        let mesh = if sheet || (self.mode == Mode::Turntable && self.elevation < 0.0) {
            Vec::new()
        } else {
            self.room.mesh(self.mood().torch, wisp)
        };
        let (fov, shift, blob, sprite, place, sky) = match self.mode {
            Mode::Turntable if sheet => {
                let (sprite, rect) = self.sheet_layout(size, panel);
                let place = sprites::placement(size, rect);
                (TURNTABLE_FOV, Vec3::ZERO, [0.0; 4], sprite, place, 1.0)
            }
            Mode::Turntable => {
                let sprite = self.picture(Some(dir));
                let wide = sprite.width as f32 / TEXELS_PER_METRE;
                let high = sprite.height as f32 / TEXELS_PER_METRE;
                // The sprite faces the eye squarely, as far off as what
                // the eye looks at, so that every texel of it is one
                // square of pixels ([`crisp`]); and it is slid in that
                // plane until its soles are seen on the plinth.
                let (right, up, forward) = (eye.right(), eye.up(), eye.forward());
                let origin = if self.close {
                    // Close on the head: its middle is what is looked at.
                    head - right * (head_x / TEXELS_PER_METRE) - up * head_high
                } else {
                    let to_plinth = room::PLINTH - eye.pos;
                    let off = (waist - eye.pos).dot(forward);
                    let soles = if self.elevation < 0.0 {
                        // In the cutaway the floor can be behind the eye.
                        waist - up * (WAIST * dir.elevation().radians().cos())
                    } else {
                        eye.pos + to_plinth * (off / to_plinth.dot(forward).max(NEAR))
                    };
                    soles
                        - up * ((sprite.height as f32 - dir.anchor()[1]) / TEXELS_PER_METRE)
                        - right * wide / 2.0
                };
                let place = Place::World {
                    origin,
                    across: right * wide,
                    upward: up * high,
                    basis: sprites::basis(dir),
                };
                let blob = [room::PLINTH.x, room::PLINTH.y, room::PLINTH.z, 0.42];
                let down = if self.close {
                    1.0 - middle(open_high) * 2.0 / small_high as f32
                } else {
                    // Centre the projected figure while keeping its foot
                    // on a pixel edge and directly over the plinth.
                    let off = (origin - eye.pos).dot(forward).max(NEAR);
                    let metre = small_high as f32 / (2.0 * off * (TURNTABLE_FOV / 2.0).tan());
                    let foot = small_high as f32 / 2.0 + (origin - eye.pos).dot(up) * metre;
                    let room = small_high as f32 - high * metre;
                    let wanted = (room.round() / 2.0).floor();
                    (wanted - foot) * 2.0 / small_high as f32
                };
                let shift = Vec3::new(across, down, 0.0);
                (TURNTABLE_FOV, shift, blob, sprite, place, 1.0)
            }
            Mode::FirstPerson => {
                let (phase, active) = match self.using {
                    Some(phase) => (phase, true),
                    None => ((self.time * 0.45 + self.stride * 0.6).fract(), false),
                };
                let sprite = Arc::new(crate::folk::render_first_person(&self.who, phase, active));
                let place = Place::Screen {
                    rect: hands_rect([sprite.width, sprite.height], [small_wide, small_high]),
                    right: eye.right(),
                    up: eye.up(),
                    out: -eye.forward(),
                    lit_at: eye.pos + eye.forward() * 0.35 - Vec3::Y * 0.25,
                };
                let sky = Room::sky_at(self.feet);
                (1.15, Vec3::ZERO, [0.0; 4], sprite, place, sky)
            }
        };
        // As wide for its height as the small picture is: its pixels are
        // square, and the window's own shape is not quite its shape.
        let aspect = small_wide as f32 / small_high as f32;
        let projection = gpu::depth::projection(fov, aspect, NEAR);
        let centred = Mat4::from_translation(shift);
        Shot {
            style: self.style,
            sheet,
            view_proj: centred * projection * eye.view(),
            eye: eye.pos,
            lights,
            blob,
            mesh,
            sprite,
            place,
            sky,
        }
    }

    /// The state on one line of words without spaces, for a script.
    pub fn status(&self) -> String {
        let under = |text: &str| text.replace(' ', "_");
        let mode = match self.mode {
            Mode::Turntable => "turntable",
            Mode::FirstPerson => "fps",
        };
        let hold = self
            .who
            .wardrobe
            .main_hand()
            .map_or("nothing".into(), |t| under(t.kind().name()));
        let aim = self.aim().map_or("nothing".into(), |t| under(t.name()));
        let pose = match self.pose() {
            Pose::Idle => "idle".to_owned(),
            Pose::Walk(_) => "walk".to_owned(),
            Pose::Use(_) => "use".to_owned(),
        };
        let view = if self.sheet && self.mode == Mode::Turntable {
            "sheet"
        } else if self.close {
            "close"
        } else {
            "whole"
        };
        let hood = match self.hood() {
            Some(true) => "down",
            Some(false) => "up",
            None => "none",
        };
        format!(
            "mode={mode} tab={} view={view} who={} dir={} side={} angle={:.0} elevation={:.0} projection={} pose={pose} style={} mood={} slot={} hood={hood} hold={hold} aim={aim} at={:.1},{:.1} {} say={}",
            self.tab.name().to_lowercase(),
            under(&self.who.name),
            self.dir().index(),
            under(self.dir().name()),
            self.orbit.to_degrees(),
            self.elevation.to_degrees(),
            self.dir().elevation() as i8,
            self.style.name(),
            under(self.mood().name),
            under(self.slot.name()),
            self.feet.x,
            self.feet.z,
            self.room.status(),
            under(&self.message),
        )
    }

    /// Stands the walker before `target`, looking at it.
    pub fn face(&mut self, target: Target) {
        let (feet, look) = target.stand();
        self.feet = feet;
        self.look = Eye::looking(feet + Vec3::Y * room::EYE, look);
    }
}

/// Where the first-person hands are laid over a small picture of `view`
/// pixels, in clip space (`[left, bottom, right, top]`): as large as a
/// sprite of `texels` can be with all of it in the view and its shape
/// its own, in the middle, standing on the view's bottom edge. A view as
/// wide for its height as the sprite, or wider, has it over its whole
/// height: whatever is raised in the sprite has the whole height of the
/// view to be raised in, and the sprite's top edge is the view's own. A
/// view narrower than that has it over its whole width, and no column of
/// the sprite is past either side.
pub fn hands_rect(texels: [u32; 2], view: [u32; 2]) -> [f32; 4] {
    let [sw, sh] = view.map(|v| v.max(1) as f32);
    let [tw, th] = texels.map(|v| v.max(1) as f32);
    let (wide, high) = if sw * th >= sh * tw {
        ((sh * tw / th).round(), sh)
    } else {
        (sw, (sw * th / tw).round())
    };
    let left = ((sw - wide) / 2.0).floor();
    let clip = |px: f32, of: f32| px / of * 2.0 - 1.0;
    [clip(left, sw), -1.0, clip(left + wide, sw), clip(high, sh)]
}

/// One frame, ready for the renderer.
pub struct Shot {
    view_proj: Mat4,
    eye: Vec3,
    lights: Lights,
    blob: [f32; 4],
    mesh: Vec<Vertex>,
    sheet: bool,
    style: Style,
    sprite: Arc<SpriteSurface>,
    place: Place,
    sky: f32,
}

impl Shot {
    pub fn scene(&self) -> Scene<'_> {
        Scene {
            style: self.style,
            sheet: self.sheet,
            view_proj: self.view_proj,
            eye: self.eye,
            lights: self.lights,
            blob: self.blob,
            mesh: &self.mesh,
            sprite: Some(SpriteDraw {
                surface: &self.sprite,
                place: self.place,
                sky: self.sky,
            }),
        }
    }
}

/// A stepper of a tab: its name, what it shows, and what its two ends
/// ask for.
pub type Step = (&'static str, &'static str, fn(i32) -> Action);

/// The body's steppers, in the tab's order: its measures and bearing,
/// skin, hair, beard and age.
pub fn appearance(who: &Character) -> [Step; 10] {
    // Read as a proportion, whatever the field was set to.
    let body = who.body.sane();
    let fifths = |v: f32| {
        ["1", "2", "3", "4", "5"]
            .get((v * 4.0).round() as usize)
            .copied()
            .unwrap_or("5")
    };
    [
        ("Height", fifths(body.height), Action::Height),
        ("Build", fifths(body.build), Action::Build),
        ("Shoulders", fifths(body.shoulders), Action::Shoulders),
        ("Hips", fifths(body.hips), Action::Hips),
        ("Posture", who.posture.name(), Action::Posture),
        ("Skin", who.skin.name(), Action::Skin),
        ("Hair", who.hair.name(), Action::Hair),
        ("Hair colour", who.hair_color.name(), Action::HairColor),
        ("Beard", who.beard.name(), Action::Beard),
        ("Age", who.face.age.name(), Action::Age),
    ]
}

/// A face's steppers, in the tab's order.
pub fn features(face: &Face) -> [Step; 12] {
    [
        ("Skull", face.skull.name(), Action::Skull),
        ("Jaw", face.jaw.name(), Action::Jaw),
        ("Nose", face.nose.name(), Action::Nose),
        ("Brow", face.brow.name(), Action::Brow),
        ("Eyes", face.eyes.name(), Action::Eyes),
        ("Eye colour", face.eye_color.name(), Action::EyeColor),
        ("Eye set", face.eye_spacing.name(), Action::EyeSet),
        ("Cheeks", face.cheeks.name(), Action::Cheeks),
        ("Mouth", face.mouth.name(), Action::Mouth),
        ("Ears", face.ears.name(), Action::Ears),
        ("Mark", face.mark.name(), Action::Mark),
        ("Eyewear", face.eyewear.name(), Action::Eyewear),
    ]
}
