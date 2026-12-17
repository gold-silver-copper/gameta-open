use super::{Library, Scenario, named};
use crate::api::{Avatar, Gear, Mat};
use crate::items::{BASES, FABRICS, FINISH, valid_avatar, valid_gear};
use crate::settings::{Motion, Rules};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub enum Layer {
    Shirt,
    Jacket,
    Trousers,
    Boots,
    Gloves,
    Trim,
}

impl Layer {
    pub const ALL: [Self; 6] = [
        Self::Shirt,
        Self::Jacket,
        Self::Trousers,
        Self::Boots,
        Self::Gloves,
        Self::Trim,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Shirt => "Shirt design",
            Self::Jacket => "Outerwear",
            Self::Trousers => "Trouser design",
            Self::Boots => "Foot design",
            Self::Gloves => "Glove design",
            Self::Trim => "Trim design",
        }
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Garment {
    pub id: String,
    pub layer: Layer,
    pub color: u32,
    #[serde(default)]
    pub style: u8,
}

impl Garment {
    pub fn apply(&self, a: &mut Avatar) {
        match self.layer {
            Layer::Shirt => {
                if let Some(&cut) = BASES.get(usize::from(self.style)) {
                    a.outfit.base = cut;
                }
                a.shirt = self.color;
            }
            Layer::Jacket => {
                a.jacket = self.style;
                a.coat = self.color;
            }
            Layer::Trousers => {
                a.outfit.shorts = self.style == 1;
                a.pants = self.color;
            }
            Layer::Boots => {
                a.outfit.shoes = self.style == 1;
                a.boots = self.color;
            }
            Layer::Gloves => a.gloves = self.color,
            Layer::Trim => a.trim = self.color,
        }
    }
    pub fn worn(&self, a: Avatar) -> bool {
        let mut b = a;
        self.apply(&mut b);
        a == b
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub id: String,
    pub mat: Mat,
    pub color: u32,
}

impl Material {
    pub fn fits(&self, clothing: bool) -> bool {
        let allowed = if clothing { FABRICS } else { FINISH };
        allowed.contains(&self.mat)
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub id: String,
    pub avatar: Avatar,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Equipment {
    pub id: String,
    pub gear: Gear,
    #[serde(default)]
    voice: String,
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Movement {
    pub id: String,
    gravity: f32,
    air: f32,
    friction: f32,
    jump: f32,
}

impl Movement {
    pub fn apply(&self, r: &mut Rules) {
        r.motion = Motion::Custom;
        r.gravity = self.gravity;
        r.air = self.air;
        r.friction = self.friction;
        r.jump = self.jump;
    }
    pub fn active(&self, r: &Rules) -> bool {
        r.motion == Motion::Custom
            && self.gravity == r.gravity
            && self.air == r.air
            && self.jump == r.jump
            && self.friction == r.friction
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub panel: u32,
    pub accent: u32,
    pub highlight: u32,
    pub text: u32,
}

impl Theme {
    fn valid(&self) -> bool {
        // Selection and primary text must both read against the panel.
        let brightness = |c: u32| ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255);
        brightness(self.panel) <= 700
            && [self.text, self.accent, self.highlight]
                .into_iter()
                .all(|c| c <= 0xffffff && brightness(c) >= brightness(self.panel) + 950)
            && self.panel <= 0xffffff
    }
}

impl Library {
    pub(super) fn add_presets(
        &mut self,
        garments: Vec<Garment>,
        materials: Vec<Material>,
        characters: Vec<Character>,
        movements: Vec<Movement>,
        equipment: Vec<Equipment>,
        themes: Vec<Theme>,
    ) -> Result<(), String> {
        // These designs are stored by value in existing saves. Refuse ambiguous
        // aliases so cycling from a restored value always has one successor.
        macro_rules! insert {
            ($list:ident, $item:ident, $other:ident, $same:expr, $valid:expr) => {{
                if !named(&$item.id) || !($valid) {
                    return Err(format!("Invalid {}: {}", stringify!($list), $item.id));
                }
                if let Some(old) = self
                    .$list
                    .iter()
                    .find(|$other| $other.id == $item.id || $same)
                {
                    return Err(format!(
                        "{}: {} conflicts with {}",
                        stringify!($list),
                        $item.id,
                        old.id
                    ));
                }
                self.$list.push($item);
            }};
        }
        for g in garments {
            insert!(
                garments,
                g,
                old,
                old.layer == g.layer && old.style == g.style && old.color == g.color,
                g.color <= 0xffffff
                    && match g.layer {
                        Layer::Jacket => (1..=4).contains(&g.style),
                        Layer::Shirt => usize::from(g.style) < BASES.len(),
                        Layer::Trousers | Layer::Boots => g.style <= 1,
                        Layer::Gloves | Layer::Trim => g.style == 0,
                    }
            );
        }
        for m in materials {
            insert!(
                materials,
                m,
                old,
                old.mat == m.mat && old.color == m.color,
                m.color <= 0xffffff
            );
        }
        for c in characters {
            insert!(
                characters,
                c,
                old,
                old.avatar == c.avatar,
                valid_avatar(&c.avatar)
            );
        }
        for m in movements {
            let mut rules = Rules::default();
            m.apply(&mut rules);
            insert!(
                movements,
                m,
                old,
                old.active(&rules),
                rules.valid()
                    && !matches!(
                        m.id.as_str(),
                        "Classic" | "Grounded" | "Unrestricted" | "Custom"
                    )
            );
        }
        for mut e in equipment {
            if !e.voice.is_empty() {
                let (index, chord) = self
                    .chords
                    .iter()
                    .enumerate()
                    .find(|(_, c)| c.id == e.voice)
                    .ok_or_else(|| format!("{}: missing voice {}", e.id, e.voice))?;
                chord.select(&mut e.gear, index);
            }
            insert!(
                equipment,
                e,
                old,
                old.gear == e.gear,
                valid_gear(e.gear) && e.gear.shell.max(e.gear.accent).max(e.gear.glow) <= 0xffffff
            );
        }
        // Check every design after all voices and equipment in this candidate
        // have resolved. Saved player gear may fall back; pack designs may not.
        for e in &self.equipment {
            if self
                .chord(e.gear)
                .is_none_or(|c| c.is_fallback(e.gear) || (!e.voice.is_empty() && e.voice != c.id))
            {
                return Err(format!("{}: unresolved voice; check requires", e.id));
            }
        }
        for t in themes {
            if !named(&t.id) || t.id == "Default" || self.themes.iter().any(|old| old.id == t.id) {
                return Err(format!("Invalid or duplicate theme {}", t.id));
            }
            if !t.valid() {
                return Err(format!("{}: use bright RGB inks on a dark panel", t.id));
            }
            self.themes.push(t);
        }
        Ok(())
    }

    pub(super) fn validate_links(&self, s: &Scenario) -> Result<(), String> {
        macro_rules! link {
            ($id:ident, $list:ident) => {
                if !s.$id.is_empty() && !self.$list.iter().any(|p| p.id == s.$id) {
                    return Err(format!("{}: unknown {} {}", s.id, stringify!($id), s.$id));
                }
            };
        }
        link!(movement, movements);
        link!(character, characters);
        link!(equipment, equipment);
        link!(garment, garments);
        if s.speed.is_some_and(|v| !(0.25..=2.0).contains(&v)) || s.music.is_some_and(|m| m > 2) {
            return Err(format!("{}: invalid world rate or music", s.id));
        }
        Ok(())
    }
}
