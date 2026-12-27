//! The instruments: every playable instrument, as nodes of the song
//! engine ([`node`]: typed hits, declared ports, notes by their
//! occurrence, the song's pool), listed by its catalogue
//! ([`mod@node::catalogue`]).
//!
//! Where their sound comes from:
//! - [`mod@rack`]: four-operator FM, wavetables, the acid line, the drum
//!   machine's hits and the string and pad rigs, by patch;
//! - [`storm`]: the storm band's kit, basses, keys, leads and pads;
//! - [`modelled`] and [`synth`]: the struck, plucked and blown bodies
//!   (congas, tabla, gongs, bells...) as patches of a small voice;
//! - [`chip`]: the 8-bit console's channels;
//! - [`played`]: eleven instruments each from its own excitation and
//!   body (the steel pan, the kora, the accordion...);
//! - and the models in `dsp` (bowed strings, brass, winds, the organs,
//!   singers, lutes, bars, the grand piano).
//!
//! Adding an instrument: a row of a node's presets (one row, one preset);
//! a new family: a node ([`node`]: a kind, its hit, its ports, its rows).

pub mod chip;
pub mod model;
pub mod modelled;
pub mod node;
pub mod played;
pub mod rack;
pub mod storm;
pub mod synth;
pub mod words;

pub use model::{KIT_PIECES, Model};
pub use played::Played;

/// The most letters a row's line of what it is has.
pub const SAYS_MAX: usize = 60;

/// What an instrument is for in a band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Drums,
    Bass,
    Chords,
    Lead,
    Pad,
    Colour,
}

/// The family an instrument is of: how it is sounded. It is said where
/// the instrument is made (its model, or its patch), never by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// A kit: it has a kick and a snare.
    Kit,
    /// What is struck or shaken and plays no scale: hand drums, shakers,
    /// blocks, claps.
    Percussion,
    /// A struck skin that plays the scale: timpani.
    Membrane,
    /// A struck bar: marimba, vibraphone, saron, balafon.
    Bar,
    /// A struck gong, bell or bowl: metal that rings on.
    Gong,
    /// Fretted strings, picked or strummed: guitars and bass guitars.
    Guitar,
    /// Strings plucked: oud, kanun, tres, an upright bass.
    Plucked,
    /// Plucked strings that buzz on a wide bridge: sitar, tanpura.
    Jawari,
    /// Played from a keyboard that plucks, strikes or switches the
    /// sound itself: harpsichord, music box, electric piano.
    Keys,
    /// Wind held in a chest and let into ranks of pipes, flue pipes
    /// (an air jet on an edge) and reed pipes together, one pipe a
    /// note: a pipe organ. Neither a flute nor a reed: a registration
    /// is many of both at once, and they hold for as long as a key
    /// does.
    Pipes,
    Bowed,
    /// Blown with the lips.
    Brass,
    /// Blown through a beating reed: clarinet, oboe, a bagpipe's chanter.
    Reed,
    /// Blown across an edge: flute, bansuri, ney, shakuhachi.
    Flute,
    /// Blown past a free reed: harmonica.
    FreeReed,
    /// Sung.
    Voice,
    /// Made by a circuit: it imitates nothing.
    Synth,
}
