//! The first procedural music generator (paradigm 1: patterns over exact
//! musical time). A genre is a typed Rust function from a song's takes (a
//! seed and a take per lock group) and its typed settings to a written
//! score; the pattern algebra is a library it uses; one lowering makes the
//! score a mixed song of the new engine.
//!
//! - [`time`]: exact time in bars, checked ([`time::Q`], [`time::Span`]).
//! - [`pat`]: the core pattern and its query, and plain functions over it.
//! - [`draw`]: named, typed decisions in lock groups, each group with its
//!   own take.
//! - [`settings`]: per-genre settings as types an editor can be made from.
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
pub mod settings;
pub mod teach;
pub mod thall;
pub mod time;
pub mod tower;
pub mod trap;

#[cfg(test)]
mod tests;

use breakcore::{BcGroup, BcSettings};
use draw::Takes;
use dubstep::{DubGroup, DubSettings};
use thall::{ThallGroup, ThallSettings};
use time::Refused;
use trap::{TrapGroup, TrapSettings};

/// A song as a user keeps it: its genre, its takes and its settings. Held
/// in memory and printed; written again it is the same song (in one build
/// of the generator).
#[derive(Clone, Debug, PartialEq)]
pub enum Saved {
    Thall(Takes<ThallGroup>, ThallSettings),
    Dubstep(Takes<DubGroup>, DubSettings),
    Breakcore(Takes<BcGroup>, BcSettings),
    Trap(Takes<TrapGroup>, TrapSettings),
}

impl Saved {
    /// The song, written and lowered.
    pub fn song(&self) -> Result<synth::song::Song, Refused> {
        match self {
            Saved::Thall(t, s) => lower::lower(&thall::thall(t, s)?),
            Saved::Dubstep(t, s) => lower::lower(&dubstep::dubstep(t, s)?),
            Saved::Breakcore(t, s) => lower::lower(&breakcore::breakcore(t, s)?),
            Saved::Trap(t, s) => lower::lower(&trap::trap(t, s)?),
        }
    }
}
