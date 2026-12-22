//! The first procedural music generator (paradigm 1: patterns over exact
//! musical time). A genre writes a score from a song number. The pattern
//! algebra is a library it uses; one lowering makes the score a mixed song.
//!
//! - [`time`]: exact time in bars, checked ([`time::Q`], [`time::Span`]).
//! - [`pat`]: the core pattern and its query, and plain functions over it.
//! - [`draw`]: named, typed decisions in stable seed namespaces.
//! - [`form`]: sections that own time (placing on their bars or across
//!   their length) and the handoff rule at their ends.
//! - [`lane`]: the lane of edit moves a deck publishes, and the answers
//!   the band makes to it.
//! - [`score`]: the chart and the written parts, with typed mix
//!   declarations and typed part handles.
//! - [`lower`]: the one lowering, which decides nothing musical.
//! - [`thall`], [`dubstep`], [`breakcore`], [`trap`]: the genres.
//! - [`measure`]: the measures the laws and the contact sheet read.
//! - [`body`]: a drummer's body (two arms, two feet) planning and playing a kit.

pub mod band;
pub mod body;
pub mod breakcore;
pub mod draw;
pub mod dubstep;
pub mod form;
pub mod lane;
pub mod line;
pub mod lower;
pub mod measure;
pub mod pat;
pub mod score;
pub mod thall;
pub mod time;
pub mod tower;
pub mod trap;

#[cfg(test)]
mod tests;

/// A genre's public song-number series, shared by the radio and offline renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Breakcore,
    Thall,
    Dubstep,
    Trap,
    DungeonSynth,
    BlackMetal,
    Baroque,
}

impl Genre {
    pub const ALL: &'static [Self] = &[
        Self::Breakcore,
        Self::Thall,
        Self::Dubstep,
        Self::Trap,
        Self::DungeonSynth,
        Self::BlackMetal,
        Self::Baroque,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Breakcore => "breakcore",
            Self::Thall => "thall",
            Self::Dubstep => "dubstep",
            Self::Trap => "trap",
            Self::DungeonSynth => "dungeon synth",
            Self::BlackMetal => "black metal",
            Self::Baroque => "baroque",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase().replace('-', " ");
        match name.as_str() {
            "metal" => Some(Self::Thall),
            "dungeonsynth" => Some(Self::DungeonSynth),
            "blackmetal" => Some(Self::BlackMetal),
            _ => Self::ALL.iter().copied().find(|g| g.name() == name),
        }
    }

    /// A cheap, genre-local identity for the style or world of `number`.
    /// This is the writer's actual draw, not a preview of the score.
    pub fn variation(self, number: u64) -> Option<usize> {
        match self {
            Self::Breakcore => breakcore::world_at(number).ok().map(|world| world as usize),
            Self::Thall => Some(thall::style(number) as usize),
            Self::Dubstep => Some(dubstep::style(number) as usize),
            Self::Trap => Some(trap::style_index(number)),
            _ => tower_style(self, number).map(|(_, style)| style),
        }
    }
}

fn tower_style(genre: Genre, number: u64) -> Option<(&'static tower::styles::GenreStyles, usize)> {
    let entry = tower::styles::REGISTRY
        .iter()
        .find(|entry| entry.genre == genre.name())?;
    let style = draw::Draw(number).stream("style") % (entry.styles.len() as u64).max(1);
    Some((entry, style as usize))
}

/// Write the same score for the same genre and number in every caller.
pub fn write(genre: Genre, number: u64) -> Result<score::Score, time::Refused> {
    match genre {
        Genre::Breakcore => breakcore::breakcore(number, None),
        Genre::Thall => thall::thall(number),
        Genre::Dubstep => dubstep::dubstep(number),
        Genre::Trap => trap::trap(number),
        Genre::DungeonSynth | Genre::BlackMetal | Genre::Baroque => {
            let (entry, index) = tower_style(genre, number)
                .ok_or_else(|| time::Refused(format!("no catalog entry for {}", genre.name())))?;
            let lens = entry.styles.get(index);
            let spec = lens.map_or(*entry.base, |style| entry.base.apply(style));
            let arr = tower::compose::compose(&spec, number, None)?;
            let band = spec.band.build_for(&arr.plan, number);
            let (mut score, _) = band.perform(&arr)?;
            if let Some(lens) = lens {
                score.drew("style", lens.name.to_owned());
            }
            score.drew("band", band.name.to_owned());
            Ok(score)
        }
    }
}
