//! The hand-offs between form, composition, players and the typed score.
//! A composer stops at [`Arrangement`]. Players receive an entire part;
//! only the resulting score knows recipes, curves and signal routing.
use crate::pattern::line::Line;
use crate::pattern::score::{Bpm, Chart, Desk, Role, Section};
use crate::pattern::time::{Q, Refused, Span, refuse};
use synth::instruments::Kind;

pub use crate::pattern::band::{Band, Player, Reason, Report, Seating};
pub mod catalog;
pub mod compose;
pub mod genre;
mod players;
pub use players::{GuitarPlayer, KitPlayer, ListedPlayer, PadPlayer, WobblePlayer};
mod presets;
pub use presets::plain_desk;
#[cfg(test)]
pub(super) use presets::{eight_oh_eight, electric, electronic};
#[cfg(test)]
pub(super) use tests::listen::compact_arrangement;
pub mod cello;
#[cfg(test)]
mod tests;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoleMask(u8);

impl RoleMask {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(63);
    pub const fn with(self, role: Kind) -> Self {
        Self(self.0 | (1 << role as u8))
    }
    pub const fn contains(self, role: Kind) -> bool {
        self.0 & (1 << role as u8) != 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedSection {
    pub name: &'static str,
    pub role: Role,
    pub span: Span,
    pub energy: f32,
    pub active: RoleMask,
}

impl PlannedSection {
    /// An empty gap is a rest. Leave the drummer in for one snare throw.
    fn throw(&self) -> bool {
        self.role == Role::Gap && self.active.contains(Kind::Drums)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarChord {
    pub root_degree: i32,
    /// Absolute pitch classes; zero means harmony was not specified.
    pub pitch_classes: u16,
    /// Semitone shift from `Plan::key` for sectional modulation (0 = home key).
    pub key_shift: i8,
    /// Optional local scale override for modal interchange (`None` = `Plan::scale`).
    pub mode: Option<Scale>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotifNote {
    pub at: Q,
    pub len: Q,
    pub degree: i32,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Plan {
    pub bpm: Bpm,
    pub key: i32,
    pub scale: Scale,
    pub end: Q,
    pub sections: Vec<PlannedSection>,
    pub chords: Vec<BarChord>,
    pub motif: Vec<MotifNote>,
}

impl Plan {
    pub fn new(
        bpm: Bpm,
        key: i32,
        scale: Scale,
        end: Q,
        sections: Vec<PlannedSection>,
        chords: Vec<BarChord>,
        motif: Vec<MotifNote>,
    ) -> Result<Self, Refused> {
        let plan = Self {
            bpm,
            key,
            scale,
            end,
            sections,
            chords,
            motif,
        };
        plan.validate()?;
        Ok(plan)
    }

    pub fn validate(&self) -> Result<(), Refused> {
        if !(0..12).contains(&self.key) {
            return refuse(format!("not a pitch class: {}", self.key));
        }
        if self.end.den() != 1 || usize::try_from(self.end.floor()).ok() != Some(self.chords.len())
        {
            return refuse(format!(
                "{} chords for {:?} bars",
                self.chords.len(),
                self.end
            ));
        }
        if self.chords.iter().any(|c| c.pitch_classes > 0xfff) {
            return refuse("chord outside 12 pitch classes");
        }
        let Some(last_hard) = self.sections.iter().rposition(|s| s.role == Role::Hard) else {
            return refuse("no hard section");
        };
        let mut at = Q::ZERO;
        for (index, s) in self.sections.iter().enumerate() {
            if s.span.from() != at
                || !(0.0..=1.0).contains(&s.energy)
                || (s.role == Role::Close && index < last_hard)
                || (s.role == Role::Lift && index + 1 == self.sections.len())
            {
                return refuse(format!("invalid section {index} after {at:?}: {s:?}"));
            }
            at = s.span.to();
        }
        if at != self.end {
            return refuse(format!("form ends at {at:?}, not {:?}", self.end));
        }
        for m in &self.motif {
            if m.at < Q::ZERO || m.len <= Q::ZERO || m.at.plus(m.len)? > Q::bars(4) {
                return refuse(format!("invalid motif note: {m:?}"));
            }
        }
        Ok(())
    }

    pub fn chart(&self, desk: Desk) -> Chart {
        Chart {
            bpm: self.bpm,
            key: self.key,
            end: self.end,
            desk,
            sections: self
                .sections
                .iter()
                .map(|s| Section {
                    name: s.name,
                    role: s.role,
                    span: s.span,
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: &'static str,
    pub role: Kind,
    pub music: Line,
}

impl Track {
    pub fn new(name: &'static str, music: Line) -> Self {
        Self {
            name,
            role: music.role(),
            music,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    pub plan: Plan,
    pub tracks: Vec<Track>,
}
