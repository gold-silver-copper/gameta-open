//! The ears log, and what it does: K keeps a song (the next few deals lean
//! toward what it is like), X marks one bad (its seed is skipped when the
//! next song is drawn, from then on, and the next deals lean away from it).
//! One line a mark:
//!
//! ```text
//! WHEN keep|bad seed N bar N section S muted P,.. song --genre G --seed N
//!     --takes .. --set ..
//! ```
//!
//! The song's value at the end is the program's own flags: it is read back
//! as they are ([`words`], then `main`'s parsing).

use crate::genre::GenreId;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

/// A mark in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Keep,
    Bad,
}

impl Mark {
    pub fn word(self) -> &'static str {
        match self {
            Mark::Keep => "keep",
            Mark::Bad => "bad",
        }
    }
}

/// One line of the log, read back: its mark and the song's value.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub mark: Mark,
    pub song: String,
}

pub struct Ears {
    pub path: PathBuf,
    /// Seeds marked bad, by genre.
    bad: Mutex<Vec<(GenreId, u64)>>,
}

impl Ears {
    /// The log at `path`, its bad seeds read (none if it is not there).
    pub fn at(path: PathBuf) -> Ears {
        let bad = read(&path)
            .iter()
            .filter(|l| l.mark == Mark::Bad)
            .filter_map(|l| genre_seed(&l.song))
            .collect();
        Ears {
            path,
            bad: Mutex::new(bad),
        }
    }

    /// `line` (whole, ending in a newline) appended; a bad one's seed is
    /// skipped from now on.
    pub fn mark(&self, mark: Mark, line: &str, song: &str) -> std::io::Result<()> {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(line.as_bytes()))?;
        if mark == Mark::Bad
            && let Some(gs) = genre_seed(song)
            && let Ok(mut bad) = self.bad.lock()
            && !bad.contains(&gs)
        {
            bad.push(gs);
        }
        Ok(())
    }

    /// The seed after `seed` for `genre` that is not marked bad (after a
    /// thousand bad ones in a row, the next whatever it is).
    pub fn next_seed(&self, genre: GenreId, seed: u64) -> u64 {
        let bad = self.bad.lock().map(|b| b.clone()).unwrap_or_default();
        let mut s = seed.wrapping_add(1);
        for _ in 0..1000 {
            if !bad.contains(&(genre, s)) {
                break;
            }
            s = s.wrapping_add(1);
        }
        s
    }
}

/// The log's lines that read as marks (any other line is passed over).
fn read(path: &std::path::Path) -> Vec<Line> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().filter_map(line).collect()
}

/// A line of the log, read: `WHEN keep|bad ... song VALUE`.
fn line(text: &str) -> Option<Line> {
    let mut w = text.split(' ');
    let _when = w.next()?;
    let mark = match w.next()? {
        "keep" => Mark::Keep,
        "bad" => Mark::Bad,
        _ => return None,
    };
    let (_, song) = text.split_once(" song ")?;
    Some(Line {
        mark,
        song: song.trim().to_owned(),
    })
}

/// A song value's genre and seed.
fn genre_seed(song: &str) -> Option<(GenreId, u64)> {
    let w = words(song);
    let after = |flag: &str| w.iter().position(|x| x == flag).and_then(|k| w.get(k + 1));
    let genre = after("--genre").map_or(Some(GenreId::Breakcore), |g| GenreId::named(g))?;
    let seed = after("--seed")?.parse().ok()?;
    Some((genre, seed))
}

/// A line split as a shell would split it: at spaces, outside single quotes
/// (how a song's value quotes a name with a space).
pub fn words(line: &str) -> Vec<String> {
    let (mut all, mut word, mut quoted) = (Vec::new(), String::new(), false);
    for c in line.chars() {
        match c {
            '\'' => quoted = !quoted,
            ' ' if !quoted => {
                if !word.is_empty() {
                    all.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        all.push(word);
    }
    all
}
