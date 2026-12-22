//! The first procedural music generator (paradigm 1: patterns over exact
//! musical time). A genre writes a score from a song number; the pattern algebra is a library it uses; one lowering makes the
//! score a mixed song of the new engine.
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
