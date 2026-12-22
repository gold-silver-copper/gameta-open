//! Songs written as text, in s-expressions whose operators are fexprs: an
//! operator is handed the music it is given unplayed, and the place it was
//! called from, and decides how it is performed. `songs/words.vau` is the
//! word book; the other files there only use it.
//!
//! ```text
//! (op build (n 'm) here
//!   (for k n (eval m (under here (heat (/ k n))))))
//!
//! (build 4 (break (loop amen)))   ; four performances, each hotter
//! ```
//!
//! Two songs are equal where their scores are. Their texts are never
//! compared: an operator may look at how its operand was written.

pub mod eval;
pub mod music;
pub mod play;
mod prims;
pub mod read;

use crate::pattern::score::Score;
use eval::{Eval, Here, Names, World};
use play::Song;
use std::rc::Rc;

/// The word book every song starts with.
pub const WORDS: &str = include_str!("../songs/words.vau");

/// The song a text writes. `books` finds what it asks to `use`.
pub fn song(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
) -> Result<Song, read::Fault> {
    let mut ev = Eval::new(Box::new(books));
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.text("words.vau", WORDS, &words)?;
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    ev.text(file, text, &here)?;
    Ok(ev.song)
}

/// The song a text writes as the engine plays it, and what its players
/// could not do.
pub fn score(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
) -> Result<(Score, Vec<String>), String> {
    let song = song(file, text, books).map_err(|f| f.to_string())?;
    play::score(&song).map_err(|e| e.0)
}

#[cfg(test)]
mod tests;
