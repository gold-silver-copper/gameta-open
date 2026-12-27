//! A written song and its players: what a page or a composer asks for, whom it
//! is given to, and how what they play becomes the engine's song.
//!
//! - [`time`]: exact time in bars, checked ([`time::Q`], [`time::Span`]).
//! - [`form`]: notes in time, and numbers over it.
//! - [`line`]: what a part asks for, before anyone plays it.
//! - [`tower`]: the sections and the tempo every part is played against, who
//!   can be hired, and how each plays.
//! - [`band`]: who sits where; [`body`]: a drummer's arms and feet.
//! - [`score`]: the written parts, with typed mix declarations.
//! - [`lower`]: the one lowering, which decides nothing musical.
//! - [`measure`]: the measures the laws read.

pub mod band;
pub mod body;
pub mod form;
pub mod line;
pub mod lower;
pub mod measure;
pub mod score;
pub mod time;
pub mod tower;
