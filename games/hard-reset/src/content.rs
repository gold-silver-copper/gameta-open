use crate::api::{Avatar, Gear, Mat};
use crate::items::{valid_avatar, valid_gear};
use glam::Vec3;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

mod manager;
mod media;
use crate::audio::{Palette, Score};
pub use media::{Pattern, Texture, Variant};
mod presets;
pub use manager::{Action, Choice, Manager};
use presets::{Character, Equipment, Garment, Material, Movement};
pub use presets::{Layer, Theme};

const STOCK: &str = include_str!("stock.ron");

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub enum Effect {
    Chain,
    Bloom,
    Slow,
    Lift,
    Mend,
    Echo,
}

impl Effect {
    pub fn text(self) -> &'static str {
        match self {
            Self::Chain => "Arcs between nearby bots",
            Self::Bloom => "Expanding pulse on contact",
            Self::Slow => "Slows and interrupts bots",
            Self::Lift => "Ride a pulse off the floor",
            Self::Mend => "Regain sync on contact",
            Self::Echo => "Resets release a second wave",
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Chord {
    pub id: String,
    #[serde(skip)]
    owner: String,
    pub rhythm: u16,
    pub force: f32,
    pub effect: Effect,
    pub tone: f32,
    #[serde(skip)]
    voice_id: Option<u64>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub bots: usize,
    pub goal: u32,
    pub tempo: f32,
    pub sun: f32,
    pub rain: f32,
    pub gravity: f32,
    #[serde(default)]
    pub movement: String,
    #[serde(default)]
    pub character: String,
    #[serde(default)]
    pub equipment: String,
    #[serde(default)]
    pub garment: String,
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default)]
    pub mode: Option<crate::settings::Mode>,
    #[serde(default)]
    pub music: Option<u8>,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Form {
    pub id: String,
    pub size: Vec3,
    pub pitch: f32,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub mat: Mat,
    #[serde(default)]
    pub color: u32,
    pub loose: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Look {
    pub avatar: Avatar,
    pub gear: Gear,
}
impl Look {
    pub fn valid(self) -> bool {
        valid_avatar(&self.avatar) && valid_gear(self.gear)
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Pack {
    id: String,
    requires: Vec<String>,
    chords: Vec<Chord>,
    scenarios: Vec<Scenario>,
    forms: Vec<Form>,
    garments: Vec<Garment>,
    materials: Vec<Material>,
    equipment: Vec<Equipment>,
    movements: Vec<Movement>,
    themes: Vec<Theme>,
    palettes: Vec<Palette>,
    scores: Vec<Score>,
    levels: Vec<Variant>,
    textures: Vec<Texture>,
    characters: Vec<Character>,
    looks: Vec<Look>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Library {
    pub packs: Vec<String>,
    pub chords: Vec<Chord>,
    pub scenarios: Vec<Scenario>,
    pub forms: Vec<Form>,
    pub garments: Vec<Garment>,
    pub materials: Vec<Material>,
    pub equipment: Vec<Equipment>,
    pub movements: Vec<Movement>,
    pub themes: Vec<Theme>,
    pub palettes: Vec<Palette>,
    pub scores: Vec<Score>,
    pub levels: Vec<Variant>,
    pub textures: Vec<Texture>,
    pub characters: Vec<Character>,
    pub looks: Vec<Look>,
}

fn named(s: &str) -> bool {
    !s.is_empty()
        && s.trim() == s
        && s.len() <= 26
        && s.chars().all(|c| c.is_ascii_graphic() || c == ' ')
}

impl Library {
    pub fn stock() -> Result<Self, String> {
        let mut lib = Self::default();
        lib.add(ron::from_str(STOCK).map_err(|e| e.to_string())?)?;
        if lib.chords.len() != 6 || lib.forms.is_empty() || lib.scenarios.is_empty() {
            return Err("Incomplete base catalogue".into());
        }
        Ok(lib)
    }
    fn add(&mut self, pack: Pack) -> Result<(), String> {
        if !named(&pack.id) || self.packs.contains(&pack.id) {
            return Err(format!("Invalid or duplicate pack {}", pack.id));
        }
        if pack.requires.len() > 32 {
            return Err("Limit: 32 dependencies".into());
        }
        for name in &pack.requires {
            if !self.packs.contains(name) {
                return Err(format!("Load {name} first"));
            }
        }
        let total = self.len()
            + pack.chords.len()
            + pack.forms.len()
            + pack.scenarios.len()
            + pack.looks.len()
            + pack.garments.len()
            + pack.materials.len()
            + pack.themes.len()
            + pack.palettes.len()
            + pack.scores.len()
            + pack.levels.len()
            + pack.textures.len()
            + pack.characters.len()
            + pack.movements.len()
            + pack.equipment.len();
        if total > 512 {
            return Err("Catalogue limit: 512 definitions".into());
        }
        let mut seen = std::collections::HashSet::new();
        for c in &pack.chords {
            if !seen.insert(&c.id) {
                return Err(format!("Duplicate chord {} in {}", c.id, pack.id));
            }
            if let Some(old) = self.chords.iter().find(|x| x.id == c.id)
                && !pack.requires.contains(&old.owner)
            {
                return Err(format!(
                    "Chord conflict {}: {} must require {}",
                    c.id, pack.id, old.owner
                ));
            }
        }
        for mut c in pack.chords {
            c.owner.clone_from(&pack.id);
            if !named(&c.id)
                || !(3..=100).contains(&c.rhythm)
                || !(0.05..=2.0).contains(&c.force)
                || !(0.25..=3.0).contains(&c.tone)
            {
                return Err(format!("Invalid chord {}", c.id));
            }
            if let Some(old) = self.chords.iter_mut().find(|x| x.id == c.id) {
                // Overrides change the current owner, not the defining identity.
                c.voice_id = old.voice_id;
                *old = c;
            } else {
                if !self.packs.is_empty() {
                    let key = voice_id(&pack.id, &c.id);
                    if let Some(old) = self.chords.iter().find(|v| v.voice_id == Some(key)) {
                        return Err(format!(
                            "Voice ID collision: {} and {} in {}",
                            c.id, old.id, old.owner
                        ));
                    }
                    c.voice_id = Some(key);
                }
                self.chords.push(c);
            }
        }
        self.add_presets(
            pack.garments,
            pack.materials,
            pack.characters,
            pack.movements,
            pack.equipment,
            pack.themes,
        )?;
        self.add_media(pack.palettes, pack.scores, pack.levels, pack.textures)?;
        for s in pack.scenarios {
            self.validate_links(&s)?;
            if !named(&s.id)
                || self.scenarios.iter().any(|x| x.id == s.id)
                || s.bots > 24
                || !(1..=999).contains(&s.goal)
                || !(0.3..=3.0).contains(&s.tempo)
                || !(0.0..=1.0).contains(&s.rain)
                || !(0.0..=1.0).contains(&s.sun)
                || !(200.0..=1400.0).contains(&s.gravity)
            {
                return Err(format!("Invalid or duplicate scenario {}", s.id));
            }
            self.scenarios.push(s);
        }
        for mut f in pack.forms {
            if !f.material.is_empty() {
                let m = self
                    .materials
                    .iter()
                    .find(|m| m.id == f.material)
                    .ok_or_else(|| format!("{}: missing material {}", f.id, f.material))?;
                f.color = m.color;
                f.mat = m.mat;
            }
            if !named(&f.id)
                || self.forms.iter().any(|x| x.id == f.id)
                || f.color > 0xffffff
                || !f.size.is_finite()
                || f.size.min_element() < 0.03
                || f.size.max_element() > 20.0
                || !(-1.55..=1.55).contains(&f.pitch)
            {
                return Err(format!("Invalid or duplicate form {}", f.id));
            }
            self.forms.push(f);
        }
        for l in pack.looks {
            if !l.valid() {
                return Err("Invalid look".into());
            }
            self.looks.push(l);
        }
        self.packs.push(pack.id);
        Ok(())
    }
    fn len(&self) -> usize {
        self.chords.len()
            + self.forms.len()
            + self.scenarios.len()
            + self.looks.len()
            + self.garments.len()
            + self.materials.len()
            + self.themes.len()
            + self.palettes.len()
            + self.scores.len()
            + self.levels.len()
            + self.textures.len()
            + self.characters.len()
            + self.movements.len()
            + self.equipment.len()
    }
    fn voice_index(&self, g: Gear) -> usize {
        g.voice_id
            .and_then(|key| self.chords.iter().position(|c| c.voice_id == Some(key)))
            .unwrap_or(g.shape as usize)
    }
    pub fn chord(&self, g: Gear) -> Option<&Chord> {
        self.chords.get(self.voice_index(g))
    }
    pub fn voice(&self, g: &mut Gear, by: i32) {
        let pos = self.voice_index(*g);
        let next = (pos as i32 + by).rem_euclid(self.chords.len().max(1) as i32) as usize;
        if let Some(c) = self.chords.get(next) {
            c.select(g, next);
        }
    }
}

impl Chord {
    pub fn is_fallback(&self, g: Gear) -> bool {
        self.voice_id != g.voice_id
    }
    fn select(&self, gear: &mut Gear, index: usize) {
        gear.voice_id = self.voice_id;
        if self.voice_id.is_none() {
            gear.shape = index as u8;
        }
    }
}

// Part of the save format: FNV-1a 64 over pack ID, NUL, chord ID. Printable
// names cannot contain the separator. Never depend on Rust's default hasher.
fn voice_id(pack: &str, chord: &str) -> u64 {
    pack.bytes()
        .chain([0])
        .chain(chord.bytes())
        .fold(0xcbf29ce484222325u64, |h, byte| {
            (h ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

pub fn directory() -> Option<PathBuf> {
    window::data_dir("hard-reset")
}

// Normalize the user-selected data root, but never follow a link within a
// pack or replace a symlink in place of the user's save.
pub(crate) fn child(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let mut out = dir.canonicalize().map_err(|e| e.to_string())?;
    for part in Path::new(name).components() {
        let Component::Normal(part) = part else {
            return Err("Expected relative data path".into());
        };
        out.push(part);
        match out.symlink_metadata() {
            Ok(m) if m.is_symlink() => return Err(format!("Unexpected link: {}", out.display())),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(out)
}
fn path(name: &str) -> Result<PathBuf, String> {
    child(&directory().ok_or("No writable game folder")?, name)
}
pub(crate) fn read_path<T: DeserializeOwned>(p: &Path) -> Result<T, String> {
    read_limited(p, 16_000_000)
}
fn read_limited<T: DeserializeOwned>(p: &Path, limit: u64) -> Result<T, String> {
    let meta = p.symlink_metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Expected a regular RON file".into());
    }
    if meta.len() > limit {
        return Err(format!("File over {limit} bytes"));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    fs::File::open(p)
        .and_then(|file| file.take(limit.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err(format!("File over {limit} bytes"));
    }
    ron::de::from_bytes(&bytes).map_err(|e| e.to_string())
}
pub fn load<T: DeserializeOwned>(name: &str) -> Result<T, String> {
    read_path(&path(name)?)
}
pub fn save(name: &str, value: &impl Serialize) -> Result<(), String> {
    write_path(&path(name)?, value)
}
pub(crate) fn write_path(p: &Path, value: &impl Serialize) -> Result<(), String> {
    let text = ron::ser::to_string(value).map_err(|e| e.to_string())?;
    if text.len() > 16_000_000 {
        return Err("Save exceeds 16 MB".into());
    }
    window::data::write_whole(p, text.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
#[test]
fn chord_overrides_follow_the_current_owner() {
    let mut lib = Library::stock().unwrap();
    let voice = lib.chords[0].clone();
    let pack = |id: &str, owner: &str, n| Pack {
        id: id.into(),
        requires: vec![owner.into()],
        chords: vec![voice.clone(); n],
        ..Pack::default()
    };
    assert!(lib.add(pack("double", "block", 2)).is_err());
    lib.add(pack("first", "block", 1)).unwrap();
    assert!(lib.add(pack("second", "block", 1)).is_err());
    lib.add(pack("second", "first", 1)).unwrap();
}

fn example(root: &Path) -> Result<(), String> {
    let file = child(root, "mods/10-orbit.ron")?;
    if file.try_exists().map_err(|e| e.to_string())? {
        return Err("10-orbit already installed".into());
    }
    window::data::write_whole(&file, include_bytes!("content/orbit.ron")).map_err(|e| e.to_string())
}

#[cfg(test)]
#[test]
fn voice_and_radiance_are_independent_in_both_pack_orders() {
    let design = || {
        ron::from_str::<Pack>(
            r#"(id:"colors", equipment:[
        (id:"Amber", voice:"Cascade", gear:(shape:0,core:1,fins:0,shell:1,
        accent:2,glow:0xff805f,mat:Metal,wear:0.0,decal:0))])"#,
        )
        .unwrap()
    };
    for orbit_first in [true, false] {
        let mut lib = Library::stock().unwrap();
        let orbit = ron::from_str(include_str!("content/orbit.ron")).unwrap();
        let packs = if orbit_first {
            [orbit, design()]
        } else {
            [design(), orbit]
        };
        for pack in packs {
            lib.add(pack).unwrap();
        }
        let mut gear = lib.equipment.iter().find(|e| e.id == "Amber").unwrap().gear;
        assert!(gear.voice_id.is_none());
        assert_eq!(lib.chord(gear).unwrap().id, "Cascade");
        let glow = gear.glow;
        lib.voice(&mut gear, -1);
        assert_eq!(gear.glow, glow);
        assert!(gear.voice_id.is_some());
        gear.glow = 0;
        let saved = ron::ser::to_string(&gear).unwrap();
        gear = ron::from_str(&saved).unwrap();
        assert!(
            Library::stock()
                .unwrap()
                .chord(gear)
                .unwrap()
                .is_fallback(gear)
        );
        let mut replacement = lib.chord(gear).unwrap().clone();
        assert_eq!(replacement.id, "Perihelion");
        replacement.effect = Effect::Echo;
        lib.add(Pack {
            id: "variation".into(),
            requires: vec![replacement.owner.clone()],
            chords: vec![replacement],
            ..Pack::default()
        })
        .unwrap();
        assert_eq!(lib.chord(gear).unwrap().effect, Effect::Echo);
        lib.voice(&mut gear, 1);
        assert!(gear.voice_id.is_none());
        assert_eq!(gear.glow, 0);
    }
}

#[cfg(test)]
#[test]
fn duplicate_voice_keys_cannot_alias_another_chord() {
    let mut lib = Library::stock().unwrap();
    let example: Pack = ron::from_str(include_str!("content/orbit.ron")).unwrap();
    let mut other = example.chords[0].clone();
    other.id = "Other".into();
    other.voice_id = Some(voice_id(&example.id, &example.chords[0].id));
    lib.chords.push(other);
    assert!(lib.add(example).is_err());
}
