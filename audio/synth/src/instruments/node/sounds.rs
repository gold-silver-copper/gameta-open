//! What a row may sound like where nobody says: of each what is drawn when it
//! is hired, so that no two songs have it alike. Each family says it of its own
//! rows, beside them.
//!
//! The ranges are musical ones, not the ports': all of a range is in tune, clean
//! and about as loud, so that whatever is drawn from it can stay as it is.

use super::{
    band, blown, cello, chip, clavinet, eight, gabber, guitar, harpsichord, kit, modelled, organ,
    pad, piano, played, riser, struck, sung, synth, tines, tonewheels, wobble,
};

/// Words an instrument turns, each from one number to the other, together: bright
/// and thin at one end, say, dark and full at the other. (Where both are the same
/// it is a point.)
pub type Line = &'static [(&'static str, f32, f32)];

/// One thing drawn of a row.
#[derive(Clone, Copy, Debug)]
pub enum Draw {
    /// A setting by itself, from here to there.
    Word(&'static str, f32, f32),
    /// One of these characters, each by a name and what makes it.
    Of(&'static [(&'static str, Line)]),
}

/// Rows as a page names them (with spaces), and all that is drawn of each. A word
/// stands in one entry of a row.
pub type Sounds = &'static [(&'static str, &'static [Draw])];

const FAMILIES: &[Sounds] = &[
    band::SOUNDS,
    blown::SOUNDS,
    cello::SOUNDS,
    chip::SOUNDS,
    clavinet::SOUNDS,
    eight::SOUNDS,
    gabber::SOUNDS,
    guitar::SOUNDS,
    harpsichord::SOUNDS,
    kit::SOUNDS,
    modelled::SOUNDS,
    organ::SOUNDS,
    pad::SOUNDS,
    piano::SOUNDS,
    played::SOUNDS,
    riser::SOUNDS,
    struck::SOUNDS,
    sung::SOUNDS,
    synth::SOUNDS,
    tines::SOUNDS,
    tonewheels::SOUNDS,
    wobble::SOUNDS,
];

/// Every row anything is drawn of.
pub fn all() -> impl Iterator<Item = &'static (&'static str, &'static [Draw])> {
    FAMILIES.iter().copied().flatten()
}

/// What is drawn of one, by the word a page has for it (`long-808`).
pub fn of(word: &str) -> &'static [Draw] {
    let is = |row: &&(&str, _)| row.0.replace(' ', "-") == word;
    all().find(is).map_or(&[], |row| row.1)
}
