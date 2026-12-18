//! Editable recipe, not a snapshot of a running world. Changing a preset
//! replaces its ingredients, but not the seed being typed.

use super::{Act, Screen, Title};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drill { Practice, Defender, Treatment, Tracking }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Injury { Healthy, Arm, Leg, Torso, Critical }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ammo { Full, Loaded, Empty }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky { Clear, Rain, Fog }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light { Noon, Dusk, Night }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub seed: u32,
    pub drill: Drill,
    pub building: &'static str,
    pub sky: Sky,
    pub light: Light,
    pub kit: &'static str,
    pub ammo: Ammo,
    pub injury: Injury,
    pub enemies: u8,
    pub enemy: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field { Preset, Building, Weather, Time, Kit, Rounds, Wound, Count, Foe }

impl Field {
    pub(super) fn rows(main: bool) -> &'static [Self] {
        use Field::*;
        if main { &[Preset, Building, Weather, Time] } else { &[Kit, Rounds, Wound, Count, Foe] }
    }
}

impl Title {
    pub fn edit_sandbox(&mut self, setup: Setup) {
        self.setup = setup;
        self.sandbox_seed = setup.seed.to_string();
        self.screen = Screen::Sandbox;
        self.focus = Act::Launch;
    }
}

fn cycle<T: Copy + Eq>(value: &mut T, options: &[T], up: bool) {
    let n = options.len();
    if let Some(i) = options.iter().position(|v| v == value)
        && let Some(&next) = options.get((i + if up { 1 } else { n - 1 }) % n)
    {
        *value = next;
    }
}

impl Setup {
    pub fn preset(drill: Drill, seed: u32) -> Self {
        let base = Self {
            seed, drill, building: "home", sky: Sky::Clear, light: Light::Noon,
            kit: "operator", ammo: Ammo::Full, injury: Injury::Healthy,
            enemies: 1, enemy: "guard",
        };
        match drill {
            Drill::Practice => base,
            Drill::Defender => Self { kit: "defender", injury: Injury::Arm, sky: Sky::Rain, ..base },
            Drill::Treatment => Self { building: "cqb", injury: Injury::Leg, enemy: "heavy", ..base },
            Drill::Tracking => Self { building: "office", light: Light::Night, enemy: "militia", ..base },
        }
    }

    pub(super) fn turn(&mut self, field: Field, up: bool) {
        use Field::*;
        match field {
            Preset => {
                use Drill::*;
                cycle(&mut self.drill, &[Practice, Defender, Treatment, Tracking], up);
                *self = Self::preset(self.drill, self.seed);
            }
            Building => cycle(&mut self.building, &["home", "office", "cqb", "warehouse"], up),
            Weather => cycle(&mut self.sky, &[Sky::Clear, Sky::Rain, Sky::Fog], up),
            Time => cycle(&mut self.light, &[Light::Noon, Light::Dusk, Light::Night], up),
            Kit => cycle(&mut self.kit, &["operator", "defender", "survivor"], up),
            Rounds => cycle(&mut self.ammo, &[Ammo::Full, Ammo::Loaded, Ammo::Empty], up),
            Wound => {
                use Injury::*;
                cycle(&mut self.injury, &[Healthy, Arm, Leg, Torso, Critical], up);
            }
            Count => cycle(&mut self.enemies, &[0, 1, 2, 3, 4], up),
            Foe => cycle(&mut self.enemy, &["guard", "rifleman", "heavy", "militia", "breacher"], up),
        }
    }

    pub(super) fn row(self, field: Field) -> (&'static str, String) {
        use Field::*;
        match field {
            Preset => {
                let changed = self != Self::preset(self.drill, self.seed);
                ("preset", format!("{:?}{}", self.drill, if changed { " + edits" } else { "" }))
            }
            Building => ("building", self.building.into()),
            Weather => ("weather", format!("{:?}", self.sky)),
            Time => ("light", format!("{:?}", self.light)),
            Kit => ("loadout", if self.kit == "defender" { "defender / pistol" } else { self.kit }.into()),
            Rounds => ("ammo", format!("{:?}", self.ammo)),
            Wound => ("injury", format!("{:?}", self.injury)),
            Count => ("enemies", self.enemies.to_string()),
            Foe => ("enemy kit", self.enemy.into()),
        }
    }

    pub(super) fn hint(self, field: Field) -> &'static str {
        use Field::*;
        match field {
            Preset => match self.drill {
                Drill::Practice => "Cycle presets to reset your edits. The seed stays.",
                Drill::Defender => "Wounded pistol defender behind a closed door.",
                Drill::Treatment => "Dress your wound under suppressive fire.",
                Drill::Tracking => "Trail a bleeding foe through a dark interior.",
            },
            Building => "Start inside, near a door.",
            Weather => "Fixed for the whole fight.",
            Time => "Night starts with the lamps out.",
            Kit => "Gear is drawn from this kit by the seed.",
            Rounds => "Full includes spares. Loaded: only what's in the guns. Empty: none.",
            Wound => match self.injury {
                Injury::Critical => "Blood loss. Crawl to cover and stop the bleeding.",
                Injury::Torso => "Chest wound. Breathing is impaired.",
                _ => "Start healthy or with a bleeding wound.",
            },
            Count => "Zero for practice with no one shooting back.",
            Foe => "Opponents use this kit and its tactics.",
        }
    }
}
