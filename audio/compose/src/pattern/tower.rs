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

/// A form that has holes, laps over itself, ends elsewhere or goes nowhere is
/// refused before anybody plays it.
#[test]
fn a_plan_is_whole() {
    use crate::pattern::time::Span;
    let plan = |key, end, all: &[(Role, i64, i64, f32)]| {
        let section = |&(role, from, to, energy): &(Role, i64, i64, f32)| Section {
            name: "section",
            role,
            span: Span::new(Q::bars(from), Q::bars(to)).unwrap(),
            energy,
        };
        let sections = all.iter().map(section).collect();
        Plan::new(Bpm::whole(120).unwrap(), key, end, sections)
    };
    use Role::{Close, Hard, Lift, Quiet};
    let (three, good) = (
        Q::bars(3),
        [(Lift, 0, 1, 0.5), (Hard, 1, 2, 1.0), (Close, 2, 3, 0.2)],
    );
    let p = plan(0, three, &good).unwrap();
    assert_eq!(p.passes().map(|(k, _)| k).collect::<Vec<_>>(), [0, 0, 0]);
    let with = |k: usize, s| {
        let mut all = good;
        all[k] = s;
        plan(0, three, &all)
    };
    for wrong in [
        with(1, (Hard, 0, 2, 1.0)),
        with(0, (Quiet, 0, 2, 0.5)),
        with(1, (Quiet, 1, 2, 1.0)),
        with(0, (Close, 0, 1, 0.5)),
        with(2, (Lift, 2, 3, 0.2)),
        with(0, (Lift, 0, 1, f32::NAN)),
        plan(-1, three, &good),
        plan(12, three, &good),
        plan(0, Q::bars(4), &good),
        plan(0, Q::ratio::<5, 2>(), &good),
        plan(0, Q::ZERO, &[]),
    ] {
        assert!(wrong.is_err(), "{wrong:?}");
    }
}
