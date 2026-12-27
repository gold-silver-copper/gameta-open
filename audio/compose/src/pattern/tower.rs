//! What every part is played against: tempo, key and sections, checked once.
use crate::pattern::line::Line;
use crate::pattern::score::{Bpm, Chart, Desk, Role, Section};
use crate::pattern::time::{Q, Refused, refuse};

pub use crate::pattern::band::{Band, Player, Reason, Report};
pub mod cello;
pub mod genre;
mod players;
pub use players::{GuitarPlayer, ListedPlayer, PadPlayer, WobblePlayer};
mod presets;
pub use presets::plain_desk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Aeolian,
    Phrygian,
    Dorian,
    HarmonicMinor,
    Major,
    Pentatonic,
    Chromatic,
    Locrian,
    PhrygianDominant,
    Lydian,
}

impl Scale {
    /// Semitones above the tonic, starting with degree zero.
    pub const fn steps(self) -> &'static [i32] {
        match self {
            Self::Aeolian => &[0, 2, 3, 5, 7, 8, 10],
            Self::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Pentatonic => &[0, 2, 4, 7, 9],
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Self::PhrygianDominant => &[0, 1, 4, 5, 7, 8, 10],
            Self::Lydian => &[0, 2, 4, 6, 7, 9, 11],
        }
    }

    pub fn pitch_classes(self, key: i32) -> u16 {
        self.steps().iter().fold(0, |bits, step| {
            bits | 1 << ((key.rem_euclid(12) + step) % 12)
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Plan {
    pub bpm: Bpm,
    pub key: i32,
    pub end: Q,
    pub sections: Vec<Section>,
}

impl Plan {
    /// Sections one after another from bar 0 to `end`, a whole bar.
    pub fn new(bpm: Bpm, key: i32, end: Q, sections: Vec<Section>) -> Result<Self, Refused> {
        if !(0..12).contains(&key) {
            return refuse(format!("not a pitch class: {key}"));
        }
        if end.den() != 1 {
            return refuse(format!("a song of {end:?} bars"));
        }
        let Some(last_hard) = sections.iter().rposition(|s| s.role == Role::Hard) else {
            return refuse("no hard section");
        };
        let mut at = Q::ZERO;
        for (index, s) in sections.iter().enumerate() {
            if s.span.from() != at
                || !(0.0..=1.0).contains(&s.energy)
                || (s.role == Role::Close && index < last_hard)
                || (s.role == Role::Lift && index + 1 == sections.len())
            {
                return refuse(format!("invalid section {index} after {at:?}: {s:?}"));
            }
            at = s.span.to();
        }
        if at != end {
            return refuse(format!("form ends at {at:?}, not {end:?}"));
        }
        Ok(Self {
            bpm,
            key,
            end,
            sections,
        })
    }

    pub fn chart(&self, desk: Desk) -> Chart {
        Chart {
            bpm: self.bpm,
            key: self.key,
            end: self.end,
            desk,
            sections: self.sections.clone(),
        }
    }

    /// Every section, and how many of its role came before it: an extra
    /// opening does not change which hard section is the return.
    pub fn passes(&self) -> impl Iterator<Item = (usize, &Section)> {
        let mut counts = std::collections::HashMap::new();
        self.sections.iter().map(move |s| {
            let count = counts.entry(s.role).or_insert(0);
            *count += 1;
            (*count - 1, s)
        })
    }
}

/// A part under its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: &'static str,
    pub music: Line,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    pub plan: Plan,
    pub tracks: Vec<Track>,
}
