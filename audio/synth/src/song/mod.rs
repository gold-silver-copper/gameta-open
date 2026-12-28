//! A song as an immutable value. Musical time is exact ([`Beat`]) and maps to
//! frames once ([`TempoMap`]). Nodes, notes, curves and edges are added through
//! typed handles ([`NodeRef`], [`Port`]), so rustc refuses a hit a node cannot
//! play or a curve in the wrong unit; [`SongBuilder::build`] refuses what rustc
//! cannot see (a handle or port key forged for another kind among it) and
//! resolves every frame and capacity, so nothing after it fails.
//!
//! A node author implements [`Node`] for the running node and declares its
//! recipe once with [`kind!`] (hit, ports, shape, how to make it, which hits
//! are playable). The machine that plays a song (`audio/mixer`) reads it
//! through the doc-hidden `resolved` module.
//!
//! A hit of the wrong type does not compile:
//!
//! ```compile_fail,E0308
//! # use song::*;
//! # #[derive(Debug, PartialEq)] struct Pad; #[derive(Debug, PartialEq)] struct PadHit;
//! # #[derive(Debug, PartialEq)] struct Kick;
//! # struct Quiet;
//! # impl Node for Quiet { fn reset(&mut self) {} fn run(&mut self, _: &mut Run<'_>) -> Activity { Activity::Dormant } }
//! # kind!(Pad { hit: PadHit, ports: { LEVEL: Gain = Audio(0.0, 4.0, 1.0) },
//! #     shape: |_| Shape::default(), make: |_, _| Quiet, playable: |_| true });
//! # let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let pad = s.add_as(NodeId(1), Pad);
//! s.note(pad, Note::new(Beat::ZERO, Beat::whole(1), Kick).id(NoteId(1)));
//! ```
//!
//! Nor does a curve in the wrong unit:
//!
//! ```compile_fail,E0308
//! # use song::*;
//! # #[derive(Debug, PartialEq)] struct Pad; #[derive(Debug, PartialEq)] struct PadHit;
//! # struct Quiet;
//! # impl Node for Quiet { fn reset(&mut self) {} fn run(&mut self, _: &mut Run<'_>) -> Activity { Activity::Dormant } }
//! # kind!(Pad { hit: PadHit, ports: { LEVEL: Gain = Audio(0.0, 4.0, 1.0) },
//! #     shape: |_| Shape::default(), make: |_, _| Quiet, playable: |_| true });
//! # let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let pad = s.add_as(NodeId(1), Pad);
//! s.bind(pad, Pad::LEVEL, Curve::<Hz>::constant(440.0));
//! ```
//!
//! Nor does a modulation edge whose mapping is in another unit than the port:
//!
//! ```compile_fail,E0308
//! # use song::*;
//! # #[derive(Debug, PartialEq)] struct Pad;
//! # struct Quiet;
//! # impl Node for Quiet { fn reset(&mut self) {} fn run(&mut self, _: &mut Run<'_>) -> Activity { Activity::Dormant } }
//! # kind!(Pad { hit: NoNotes, ports: { LEVEL: Gain = Audio(0.0, 4.0, 1.0) }, mods: { ENV: (0.0, 1.0) },
//! #     shape: |_| Shape { audio_out: 1, ..Shape::default() }, make: |_, _| Quiet, playable: |_| true });
//! # let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let (a, z) = (s.add_as(NodeId(1), Pad), s.add_as(NodeId(2), Pad));
//! s.modulate(a, Pad::ENV, z, Pad::LEVEL, Map::<Hz>::onto(100.0, 200.0));
//! ```
//!
//! And a node that takes no notes has no hit to write one with:
//!
//! ```compile_fail,E0308
//! # use song::*;
//! # let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let d = s.add_as(NodeId(1), Delay { frames: 16 });
//! s.note(d, Note::new(Beat::ZERO, Beat::whole(1), ()).id(NoteId(1)));
//! ```
//!
//! The same with the right hit and units builds:
//!
//! ```
//! # use song::*;
//! # #[derive(Debug, PartialEq)] struct Pad; #[derive(Debug, PartialEq)] struct PadHit;
//! # struct Quiet;
//! # impl Node for Quiet { fn reset(&mut self) {} fn run(&mut self, _: &mut Run<'_>) -> Activity { Activity::Dormant } }
//! # kind!(Pad { hit: PadHit, ports: { LEVEL: Gain = Audio(0.0, 4.0, 1.0), BODY: Gain = Audio(0.0, 1.0, 0.0) },
//! #     shape: |_| Shape { audio_in: 1, audio_out: 1, ..Shape::default() }, make: |_, _| Quiet, playable: |_| true });
//! # let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let pad = s.add_as(NodeId(1), Pad);
//! s.note(pad, Note::new(Beat::ZERO, Beat::whole(1), PadHit).id(NoteId(1)));
//! s.bind(pad, Pad::LEVEL, Curve::<Gain>::constant(0.5));
//! let d = s.add_as(NodeId(2), Delay { frames: 16 });
//! s.audio(pad, 0, d, 0);
//! s.modulate(d, Tap::Audio(0), pad, Pad::BODY, Map::<Gain>::onto(0.0, 1.0));
//! assert!(s.build().is_ok());
//! ```

mod build;
mod delay;
mod dry;
mod node;
#[doc(hidden)]
pub mod resolved;
mod source;
mod time;
mod typed;

pub use build::{
    BuildError, DELAY_LIMIT, Lineage, Note, SCOPE_NODES, SCOPE_NOTES, SCOPES, STEADY_VOICES,
    SongBuilder, TABLE_LIMIT,
};
pub use delay::Delay;
pub(crate) use node::gain;
pub use node::{
    Activity, Class, Event, HitRef, ModSpec, Node, Occurrence, Plain, PortSpec, Prepare, Q, Rate,
    Read, Role, Run, Scope, Shape, Value, What,
};
#[doc(hidden)]
pub use node::{Context, Looks};
pub use resolved::{Origin, Song, Turn};
pub use source::{Curve, Edge, Lfo, Map, SOURCE_DEPTH, Source, Wave};
pub use time::{Beat, EngineFrame, HORIZON, SongFrame, Tempo, TempoMap, TimeError};
pub use typed::{
    Cents, Db, Gain, Hz, Kind, ModOut, NoNotes, NodeId, NodeRef, NoteId, Pair, Port, Ratio,
    Seconds, Semitones, Tap, Unit,
};

#[cfg(test)]
mod tests;

pub use crate::kind;
