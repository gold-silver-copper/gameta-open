//! The instruments as nodes of the song engine. Each is a [`crate::song::Kind`] a
//! song adds by its preset, plays with its own hit type, and drives through
//! declared ports, a node's or a note's own.
//!
//! What every one of them keeps:
//! - **A note is its occurrence.** An `On` makes the note the engine named;
//!   its `Off` and every per-note value reach that note and no other. A
//!   command for a note that is no longer this instrument's (stolen, handed
//!   to the note after it by legato, already let go) changes nothing.
//! - **Its own rules of ownership,** stated on each: which notes it holds at
//!   once, which it hands on, which it chokes.
//! - **A pool from the song:** as many voices (strings, players) as the
//!   compiled song says it ever holds at once over their release, so the
//!   written notes never steal; a smaller one steals by the instrument's
//!   stated rule, and each steal is counted.
//! - **Honest dormancy:** it says it is dormant only when a sample changes
//!   nothing and is silence, so skipping it is not heard.
//! - **Reset in place,** allocating nothing.
//!
//! A port that is an offset (a brightness moved from the preset's) has its
//! default at no offset, so one default holds for every preset.
//!
//! The front end is typed: a node takes its own hit and nothing else, and a
//! port takes a source in its own unit. A drum word is resolved to a
//! [`Drum`] before the song sees it ([`Stroke::named`]). This plays:
//!
//! ```
//! use instruments::node::{Guitar, Kit, Pick, Stroke, guitar, kit};
//! use crate::song::{Beat, Curve, Db, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let k = s.add_as(NodeId(1), Kit::new(kit::STAGE));
//! let g = s.add_as(NodeId(2), Guitar::with(guitar::THALL.patch));
//! let kick = Stroke::named("k").unwrap();
//! s.note(k, Note::new(Beat::ZERO, Beat::whole(1), kick).id(NoteId(1)));
//! s.note(g, Note::new(Beat::ZERO, Beat::whole(1), Pick::at(40.0)).id(NoteId(2)));
//! s.bind(g, Guitar::BRIGHT, Curve::constant(0.2));
//! s.bind(k, Kit::KICK_LEVEL, Curve::<Db>::constant(-3.0));
//! assert!(s.build().is_ok());
//! ```
//!
//! A hit the node cannot play does not compile (a guitar's pick given to a
//! kit):
//!
//! ```compile_fail,E0271
//! use instruments::node::{Kit, Pick, kit};
//! use crate::song::{Beat, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let k = s.add_as(NodeId(1), Kit::new(kit::STAGE));
//! s.note(k, Note::new(Beat::ZERO, Beat::whole(1), Pick::at(40.0)).id(NoteId(1)));
//! ```
//!
//! Nor does a source in the wrong unit (hertz on a gain in decibels):
//!
//! ```compile_fail,E0277
//! use instruments::node::{Kit, kit};
//! use crate::song::{Beat, Curve, Hz, NodeId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let k = s.add_as(NodeId(1), Kit::new(kit::STAGE));
//! s.bind(k, Kit::KICK_LEVEL, Curve::<Hz>::constant(100.0));
//! ```
//!
//! Every family's hit is its own type: this plays, each node given its own
//! hit and each port a source in its unit:
//!
//! ```
//! use instruments::Played;
//! use instruments::node::{ChipDrums, Grand, Hands, Keyed, ModelKit, Modelled, Sounded,
//!     Tonewheels, Tone, Word, modelled::PITCHED};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let h = s.add_as(NodeId(1), Hands::new(Played::SteelPan));
//! s.note(h, Note::new(Beat::ZERO, Beat::whole(1), Tone::at(60.0)).id(NoteId(1)));
//! let t = s.add_as(NodeId(2), Tonewheels::new());
//! s.bind(t, Tonewheels::SPIN, Curve::constant(1.0));
//! let g = s.add_as(NodeId(3), Grand::new());
//! let key = Keyed { pitch: 60.0, touch: dsp::piano::Touch::Pedalled };
//! s.note(g, Note::new(Beat::ZERO, Beat::whole(1), key).id(NoteId(2)));
//! let m = s.add_as(NodeId(4), Modelled::new(PITCHED[0]));
//! s.note(m, Note::new(Beat::ZERO, Beat::whole(1), Sounded { pitch: 40.0, stroke: 0 }).id(NoteId(3)));
//! let kit = ModelKit::named("drum kit").unwrap();
//! let k = s.add_as(NodeId(5), kit);
//! s.note(k, Note::new(Beat::ZERO, Beat::whole(1), kit.piece("kick").unwrap()).id(NoteId(4)));
//! s.bind(k, ModelKit::SNARE_TUNE, Curve::constant(2.0));
//! let c = s.add_as(NodeId(6), ChipDrums::new());
//! s.note(c, Note::new(Beat::ZERO, Beat::whole(1), Word::named("s").unwrap()).id(NoteId(5)));
//! s.bind(c, ChipDrums::KICK_LEVEL, Curve::<Db>::constant(-6.0));
//! assert!(s.build().is_ok());
//! ```
//!
//! A drum word given to a played instrument does not compile:
//!
//! ```compile_fail,E0271
//! use instruments::node::{Hands, Word};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let h = s.add_as(NodeId(1), Hands::new(instruments::Played::SteelPan));
//! s.note(h, Note::new(Beat::ZERO, Beat::whole(1), Word::named("k").unwrap()).id(NoteId(1)));
//! ```
//!
//! Nor a plain tone given to the grand (its keys take a touch):
//!
//! ```compile_fail,E0271
//! use instruments::node::{Grand, Tone};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let g = s.add_as(NodeId(1), Grand::new());
//! s.note(g, Note::new(Beat::ZERO, Beat::whole(1), Tone::at(60.0)).id(NoteId(1)));
//! ```
//!
//! Nor a kit's piece given to a pitched modelled instrument:
//!
//! ```compile_fail,E0271
//! use instruments::node::{Modelled, Piece, modelled::PITCHED};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let m = s.add_as(NodeId(1), Modelled::new(PITCHED[0]));
//! s.note(m, Note::new(Beat::ZERO, Beat::whole(1), Piece { piece: 0, tune: 0.0 }).id(NoteId(1)));
//! ```
//!
//! Nor a pitched note given to a modelled kit:
//!
//! ```compile_fail,E0271
//! use instruments::node::{ModelKit, Sounded};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let k = s.add_as(NodeId(1), ModelKit::named("drum kit").unwrap());
//! s.note(k, Note::new(Beat::ZERO, Beat::whole(1), Sounded { pitch: 60.0, stroke: 0 }).id(NoteId(1)));
//! ```
//!
//! Nor a console channel's bleep given to the chip kit:
//!
//! ```compile_fail,E0271
//! use instruments::node::{ChipDrums, Bleep};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let c = s.add_as(NodeId(1), ChipDrums::new());
//! s.note(c, Note::new(Beat::ZERO, Beat::whole(1), Bleep { pitch: 60.0, stroke: instruments::node::chip::Stroke::Pulse50 }).id(NoteId(1)));
//! ```
//!
//! Nor decibels on the leslie's switch (a ratio):
//!
//! ```compile_fail,E0277
//! use instruments::node::{Tonewheels};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let t = s.add_as(NodeId(1), Tonewheels::new());
//! s.bind(t, Tonewheels::SPIN, Curve::<Db>::constant(-3.0));
//! ```
//!
//! Nor hertz on a kit's tuning (semitones):
//!
//! ```compile_fail,E0277
//! use instruments::node::{ModelKit};
//! use crate::song::{Beat, Curve, Db, Hz, NodeId, Note, NoteId, SongBuilder, SongFrame, Tempo, TempoMap};
//! let map = TempoMap::anchored(48_000, (Beat::ZERO, SongFrame(0)),
//!     &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
//! let mut s = SongBuilder::new(map);
//! let k = s.add_as(NodeId(1), ModelKit::named("drum kit").unwrap());
//! s.bind(k, ModelKit::KICK_TUNE, Curve::<Hz>::constant(60.0));
//! ```

pub mod band;
pub mod blown;
pub mod catalogue;
pub mod cello;
pub mod chip;
pub mod clavinet;
pub mod eight;
pub mod gabber;
pub mod guitar;
pub mod harpsichord;
pub mod kit;
pub mod kitbody;
pub mod levels;
pub mod machine;
pub mod modelled;
pub mod organ;
pub mod pad;
pub mod piano;
pub mod played;
mod players;
pub mod riser;
pub mod shade;
pub mod sounds;
pub mod struck;
pub mod sung;
pub mod synth;
pub mod tines;
pub mod tonewheels;
pub mod trims;
pub mod voices;
mod whole;
pub mod wobble;

pub use band::{Band, BandPreset, Supersaws};
pub use blown::{Blow, Brass, BrassPreset, WoodPreset, Woodwind};
pub use catalogue::{Entry, catalogue};
pub use cello::{CellistNode, CellistPart, Cello, CelloNode, CelloPreset, Drawn};
pub use chip::{Bleep, Chip, ChipDrums, ChipPreset};
pub use clavinet::Clavinet;
pub use eight::{EightPreset, Eights};
pub use gabber::{Boom, Gabber, GabberPreset};
pub use guitar::{Guitar, GuitarPreset, Pick};
pub use harpsichord::Harpsichord;
pub use kit::{Drum, Kit, KitPreset, Stroke};
pub use kitbody::KitAir;
pub use machine::{Machine, MachinePreset, Word};
pub use modelled::{ModelKit, Modelled, Piece, Sounded};
pub use organ::{Key, OrganPreset, PipePads, PipePedal, Pipes};
pub use pad::{Pad, PadPreset, Swell};
pub use piano::{Grand, Keyed};
pub use played::Hands;
pub use riser::{Riser, RiserPreset, Sweep, Way};
pub use struck::{Bars, LutePreset, Lutes, Plucked, Struck, StruckPreset};
pub use sung::{ChoirPreset, Choirs, Sung};
pub use synth::{AcidSynth, FmSynth, SynthPreset, WaveSynth};
pub use tines::{Tines, TinesPreset};
pub use tonewheels::Tonewheels;
pub use trims::PieceTrims;
pub use voices::{Tilt, Tone};
pub use wobble::{Wobble, WobblePreset, Wub};

use crate::song::{Event, Q, Run};

/// `pitch` by whole octaves into a compass, by the fewest: as it is where it is
/// in it, and none where no octave of it is (nor of what is no number).
pub fn octave_in(pitch: f32, (lo, hi): (f32, f32)) -> Option<f32> {
    let octaves = match pitch {
        p if p < lo => ((lo - p) / 12.0).ceil(),
        p if p > hi => -((p - hi) / 12.0).ceil(),
        _ => 0.0,
    };
    let there = pitch + 12.0 * octaves;
    (lo..=hi).contains(&there).then_some(there)
}

/// What the catalogue and the laws know of a row, whatever its shape: the
/// kinds of hit it plays at a pitch (by name), the pitches it plays, whether
/// it plays one note at a time, which hits are legato, the string a hit
/// sounds on (where it has strings), and its shape.
pub trait Listed:
    crate::song::Kind<Hit: Copy> + Clone + std::fmt::Debug + PartialEq + Send + Sync
{
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Self::Hit)>;
    fn range(&self) -> (f32, f32);
    /// Whether a note is there for as long as it is held, or dies away by itself.
    /// (Without a default: a new row has to say. A law measures it.)
    fn lasts(&self) -> bool;
    /// Whether a note let go rings on over the next ones. (A law measures it.)
    fn rings(&self) -> bool {
        false
    }
    fn mono(&self) -> bool {
        false
    }
    /// Hard limit on independent lines. None means a voice per note
    /// from the song's pool, which grows to fit the written overlaps.
    fn polyphony(&self) -> Option<usize> {
        self.mono().then_some(1)
    }
    fn legato(&self, _hit: &Self::Hit) -> bool {
        false
    }
    fn string(&self, _hit: &Self::Hit) -> Option<i32> {
        None
    }
    /// Whether it has what a port's `word` turns, where its kind's rows
    /// differ: a bowl holds water and a gong does not.
    fn turns(&self, _word: &str) -> bool {
        true
    }
    fn shape_name(&self) -> &'static str;
}

impl<F: voices::Family + Send + Sync> Listed for F {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, F::Hit)> {
        voices::Family::hits(self, pitch)
    }

    fn range(&self) -> (f32, f32) {
        voices::Family::range(self)
    }

    fn lasts(&self) -> bool {
        voices::Family::lasts(self)
    }

    fn rings(&self) -> bool {
        voices::Family::rings(self)
    }

    fn mono(&self) -> bool {
        voices::Family::mono(self)
    }

    fn legato(&self, hit: &F::Hit) -> bool {
        voices::Family::legato(self, hit)
    }

    fn string(&self, hit: &F::Hit) -> Option<i32> {
        voices::Family::string(self, hit)
    }

    fn turns(&self, word: &str) -> bool {
        voices::Family::turns(self, word)
    }

    fn shape_name(&self) -> &'static str {
        if voices::Family::mono(self) {
            "voices, mono"
        } else {
            "voices, a voice a note"
        }
    }
}

/// A level in decibels as a gain.
pub(crate) fn gain(db: f32) -> f32 {
    if db.is_finite() {
        10f32.powf(db / 20.0)
    } else {
        1.0
    }
}

/// What a node does with one slice, in order: the frames up to an event,
/// then the event.
pub(crate) enum Step<'a> {
    Frames(usize, usize),
    Event(&'a Event),
}

/// Walks a slice: `each` is given the frames before each event, then the
/// event, then the frames after the last.
pub(crate) fn steps<'a>(cx: &Run<'a>, mut each: impl FnMut(Step<'a>)) {
    let n = cx.frames();
    let mut a = 0;
    for e in cx.events() {
        let at = (e.at as usize).min(n);
        if at > a {
            each(Step::Frames(a, at));
            a = at;
        }
        each(Step::Event(e));
    }
    if n > a {
        each(Step::Frames(a, n));
    }
}

/// A node's own buffers, `N` of them, that a slice is rendered into before it
/// is handed to the engine.
pub(crate) struct Outs<const N: usize>([[f32; Q]; N]);

impl<const N: usize> Outs<N> {
    pub(crate) fn new() -> Outs<N> {
        Outs([[0.0; Q]; N])
    }

    /// Frame `i` of output `o` set to `v`.
    pub(crate) fn put(&mut self, o: usize, i: usize, v: f32) {
        if let Some(x) = self.0.get_mut(o).and_then(|b| b.get_mut(i)) {
            *x = v;
        }
    }

    /// The slice's frames handed to the engine's outputs.
    pub(crate) fn send(&self, cx: &mut Run<'_>) {
        let n = cx.frames();
        for (o, buf) in self.0.iter().enumerate() {
            let out = cx.output(o);
            for (y, x) in out.iter_mut().zip(buf.iter().take(n)) {
                *y = *x;
            }
        }
    }
}

#[cfg(test)]
mod tests;
