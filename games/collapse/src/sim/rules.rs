//! Every number of the game that is a judgement and not a fact, in one place, so that evidence can
//! be gathered on a changed rule without changing code.

use serde::{Deserialize, Serialize};

macro_rules! rules {
    ($($(#[$doc:meta])* $name:ident: $value:expr),+ $(,)?) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Rules { $($(#[$doc])* pub $name: f32),+ }

        impl Default for Rules {
            fn default() -> Rules {
                Rules { $($name: $value),+ }
            }
        }

        impl Rules {
            /// Sets one rule by its name; false when there is none.
            pub fn set(&mut self, name: &str, value: f32) -> bool {
                match name {
                    $(stringify!($name) => self.$name = value,)+
                    _ => return false,
                }
                true
            }
        }
    };
}

rules! {
    /// Years a campaign lasts: 1250 to 1150 BC.
    years: 100.0,
    /// Presses of the seal a year, and how many a court can save up.
    seals: 1.0,
    seals_kept: 3.0,
    /// Years a tablet runs.
    term: 20.0,
    /// 0 makes every palace able to live alone (for the ablation).
    interdependence: 1.0,
    /// 0 forbids firing (for the ablation).
    firing: 1.0,
    /// 1 adds the two planted faults to the legal orders (for the probe's own test).
    planted: 0.0,

    /// All harvests.
    fields: 1.2,
    copper_need: 0.3,
    tin_need: 0.15,
    finery_need: 0.12,
    /// How much of a harvest is lost with no bronze at all.
    tools: 0.34,
    /// How fast the tools in hand follow the metal coming in.
    bronze_wear: 0.22,
    /// Share of the stored grain lost in a year.
    spoil: 0.12,
    /// Years of food a granary can hold.
    granary: 1.6,
    /// What relying on fired promises adds to all work, and costs when they fail.
    rely_gain: 0.22,
    rely_loss: 0.45,
    rely_pace: 0.12,

    births: 0.012,
    /// Most people a realm carries, as a share of those it began with.
    crowd: 1.25,
    /// Most people who find a living in the ruins of a palace, as a share of those it began with.
    village: 0.4,
    /// Years a fired promise must be kept to be history.
    history: 14.0,
    /// Of the people with no food in a year, how many die and how many leave.
    die: 0.22,
    leave: 0.65,
    ration: 0.2,
    /// Anger in every province for a year of half rations, for a year with no bread at all, and for
    /// one without finery.
    ration_anger: 0.025,
    hunger_anger: 0.38,
    poor_anger: 0.02,

    /// The century dries by this much, and ordinary years differ by this much.
    drying: 0.12,
    weather: 0.13,
    spell_depth: 0.6,
    spells: 9.0,
    quake: 0.02,
    plague: 0.008,
    plague_spread: 0.3,
    plague_death: 0.07,
    /// Years before a palace can catch it again.
    plague_immune: 18.0,

    /// Share of people who fight, and how much more a people with nowhere to go does.
    fighters: 0.2,
    desperate: 4.0,
    wall: 0.42,
    /// How much stronger than the defence an attacker must be to burn a palace.
    burn: 1.2,
    brother_arms: 0.25,
    /// The part of a palace's strength that it can send over the hills or the sea.
    army: 0.8,

    /// Lost on the way for each palace passed, and for each of them in ruins.
    way: 0.03,
    ruin_way: 0.2,
    skim: 0.3,
    skim_found: 0.09,

    breach_partner: 0.45,
    breach_others: 0.14,
    trust_kept: 0.03,

    /// How much each part of what is found counts.
    find_stone: 1.6,
    find_deed: 3.6,
    find_fired: 2.4,
    find_wet: 0.9,
    find_letter: 1.5,
    find_half: 13.0,
}

impl Rules {
    pub fn last_year(&self) -> u16 {
        self.years.max(1.0) as u16
    }
}
