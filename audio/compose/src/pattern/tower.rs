//! The hand-offs between form, composition, players and the typed score.
//! A composer stops at [`Arrangement`]. Players receive an entire part;
//! only the resulting score knows recipes, curves and signal routing.
use crate::pattern::draw::Group;
use crate::pattern::line::Line;
use crate::pattern::score::{Bpm, Chart, Desk, Part, Role, Score, Section};
use crate::pattern::time::{Q, Refused, Span, refuse};
use synth::instruments::Kind;

pub use crate::pattern::band::{Band, Player, Reason, Report, Seating};
pub mod catalog;
pub mod compose;
pub mod genre;
mod players;
pub use players::{GuitarPlayer, KitPlayer, ListedPlayer, PadPlayer, WobblePlayer};
mod presets;
pub use presets::{eight_oh_eight, electric, electronic, plain_desk};
pub mod listen;
pub mod matrix;
pub mod cello;
pub mod diversity;
pub mod lens;
pub mod styles;
pub mod tape;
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

    fn from_mask(key: i32, mask: u16) -> Self {
        use Scale::*;
        [
            Aeolian,
            Phrygian,
            Dorian,
            HarmonicMinor,
            Major,
            Pentatonic,
            Locrian,
            PhrygianDominant,
            Lydian,
        ]
        .into_iter()
        .find(|s| s.pitch_classes(key) == mask)
        .unwrap_or(Chromatic)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TowerLock {
    All,
}
impl Group for TowerLock {
    const ALL: &'static [Self] = &[Self::All];
    fn name(self) -> &'static str {
        "all"
    }
}

impl<G: Group> Score<G> {
    /// Tape is already audio. Lift the written players, keeping the exact
    /// chord masks when published. A chart has no timed theme or target
    /// energy: leave the motif empty and estimate energy from section role.
    pub fn lift(&self) -> Result<Arrangement, Refused> {
        let c = &self.chart;
        let mut tracks = Vec::new();
        for (name, _, part) in self.parts() {
            if !matches!(part, Part::Tape { .. }) {
                tracks.push(Track::new(name, part.line(c.bpm.get())?));
            }
        }
        let key = c.key.rem_euclid(12);
        let harmony = self.harmony();
        let scale = harmony.map_or(Scale::Chromatic, |h| Scale::from_mask(key, h.scale));
        let steps = scale.steps();
        let chords = (0..c.end.floor())
            .map(|bar| {
                let pitch_classes = harmony
                    .and_then(|h| h.bars.get(bar as usize))
                    .copied()
                    .unwrap_or(0);
                // A mask records no inversion. Recover a diatonic triad by
                // stacking thirds; keep the mask even where no triad fits.
                let root_degree = (0..steps.len())
                    .find(|&d| {
                        let triad = steps
                            .iter()
                            .cycle()
                            .skip(d)
                            .step_by(2)
                            .take(3)
                            .fold(0u16, |bits, p| bits | 1 << ((key + p) % 12));
                        triad == pitch_classes
                    })
                    .unwrap_or(0) as i32;
                BarChord {
                    root_degree,
                    pitch_classes,
                    key_shift: 0,
                    mode: None,
                }
            })
            .collect();
        let mut sections = Vec::new();
        for s in &c.sections {
            let energy = match s.role {
                Role::Gap => 0.0,
                Role::Open | Role::Close => 0.3,
                Role::Quiet => 0.45,
                Role::Lift => 0.75,
                Role::Hard => 1.0,
            };
            let mut active = RoleMask::NONE;
            for t in &tracks {
                if t.music.overlaps(s.span)? {
                    active = active.with(t.role);
                }
            }
            sections.push(PlannedSection {
                name: s.name,
                role: s.role,
                span: s.span,
                energy,
                active,
            });
        }
        let plan = Plan::new(c.bpm, key, scale, c.end, sections, chords, Vec::new())?;
        Ok(Arrangement { plan, tracks })
    }
}
