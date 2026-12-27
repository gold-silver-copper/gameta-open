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

mod beats;
pub mod books;
mod breathe;
mod chairs;
mod chance;
pub mod eval;
pub mod facts;
mod foot;
pub mod ground;
pub mod hands;
mod metre;
pub mod music;
pub mod play;
mod prims;
pub mod read;
pub mod recoil;
mod seam;
mod sounds;
mod strip;
pub mod tape;
pub mod tether;
mod tunes;
pub mod turned;
mod unfold;
mod voices;
mod walk;
mod ways;

/// The shelf the genres' pages find their books on.
pub use books::shelf;

use crate::pattern::score::Score;
use eval::{Eval, Here, Names, World};
use music::Told;
use play::Song;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The word book every song starts with.
pub const WORDS: &str = include_str!("../songs/words.vau");

/// What is claimed of every song here (see [`facts::judge`]).
pub const CLAIMS: &str = include_str!("../songs/claims.vau");

/// The song a text writes. `books` finds what it asks to `use`.
pub fn song(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
) -> Result<Song, read::Fault> {
    told(file, text, books, false).map(|t| t.0)
}

/// The song a text writes before anyone's hands or breath are in it, and
/// at one pace to its end: for whoever reads it.
fn as_written(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
) -> Result<Song, read::Fault> {
    told(file, text, books, true).map(|t| t.0)
}

/// The song, and what every expression of the text did.
fn told(
    file: &str,
    text: &str,
    books: impl Fn(&str) -> Option<String> + 'static,
    as_written: bool,
) -> Result<(Song, Vec<Told>), read::Fault> {
    let mut ev = Eval::new(Box::new(books));
    ev.as_written = as_written;
    ev.page = file.into();
    let words = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(WORDS, &words)?;
    let here = Here {
        names: Names::under(&words.names),
        ..words
    };
    ev.text(file, text, &here)?;
    // (An evaluator lets go of its names when it is dropped.)
    let mut song = std::mem::take(&mut ev.song);
    let mut told = std::mem::take(&mut song.music.told);
    told.extend(song.music.lights());
    // (When each was first in force, where the song has it: a bar cut short
    // is shorter.)
    let mut first = BTreeMap::new();
    for t in &told {
        if let Some(k) = t.made {
            let at = first.entry(k).or_insert(t.at);
            *at = t.at.min(*at);
        }
    }
    for (k, at) in first {
        if let Some(v) = song.versions.get_mut(k) {
            v.from = at.to_f64();
        }
    }
    Ok((song, told))
}

/// The versions in time order, and which of those each was before.
fn in_time(versions: Vec<Version>) -> (Vec<Version>, Vec<u32>) {
    let mut all: Vec<(usize, Version)> = versions.into_iter().enumerate().collect();
    all.sort_by(|a, b| a.1.from.total_cmp(&b.1.from));
    let mut now = vec![0; all.len()];
    for (k, (was, _)) in all.iter().enumerate() {
        if let Some(n) = now.get_mut(*was) {
            *n = k as u32;
        }
    }
    let mut all: Vec<Version> = all.into_iter().map(|v| v.1).collect();
    for v in &mut all {
        v.within = v.within.and_then(|w| now.get(w as usize).copied());
    }
    (all, now)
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

/// The genres there is a book for, as a listener reads them.
pub const GENRES: [&str; 9] = [
    "breakcore",
    "trap",
    "dubstep",
    "thall",
    "black metal",
    "dungeon synth",
    "baroque",
    "living",
    "witch house",
];

/// What a song has made of one of its phrases: the phrase from there on.
#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub phrase: String,
    /// Bars from the song's start: when it is first in force.
    pub from: f64,
    /// Where what the phrase first was opens on the page (from 1; the
    /// phrase's own opening if it is of several things, and 0 if it is not
    /// on the page).
    pub line: u32,
    pub col: u32,
    /// All of it, laid out as a page is.
    pub text: String,
    /// The line that rewrote it, and where that stands (from 1): on the
    /// page, or in the text of the version it is `within`.
    pub said: String,
    pub by: (u32, u32),
    pub within: Option<u32>,
}

/// An expression of a page that sounds: from its opening character (line
/// and column, from 1), in bars from the song's start.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    pub line: u32,
    pub col: u32,
    pub from: f64,
    pub to: f64,
    /// The player it is given to, if one is.
    pub who: Option<String>,
    /// Which of the piece's versions it stands in, line and column being
    /// places in its text; none if it stands on the page.
    pub version: Option<u32>,
}

/// An expression stepping into another while the song plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Bars: when what it wrote begins to sound, and until when.
    pub from: f64,
    pub to: f64,
    pub who: Option<String>,
    /// The expression on the page that is stepping.
    pub line: u32,
    pub col: u32,
    pub said: String,
    pub wrote: String,
    /// As a [`Lit`]'s: where the expression stands.
    pub version: Option<u32>,
}

/// What is heard of a player at one moment, whoever or whatever makes it:
/// a drum, live or on a tape however it is cut, or a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Kick,
    Snare,
    Drum,
    /// Its pitch (MIDI).
    Note(f32),
}

/// A stroke or a note, `at` a bar of the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub at: f64,
    pub who: String,
    pub what: Sound,
}

/// From one bar to another, and who is silent there (none: everyone).
type Silence = (f64, f64, Option<Rc<[Rc<str>]>>);

/// Every stroke and note of a song in time, but those while everyone, or
/// that player, is silent.
fn sounds(song: &Song) -> Result<Vec<Beat>, crate::pattern::time::Refused> {
    use music::{Music, What};
    let mut silent: Vec<Silence> = Vec::new();
    for e in &song.music.events {
        let who = match &e.what {
            What::Hush => None,
            What::Out(who) => Some(who.clone()),
            _ => continue,
        };
        let at = e.at.to_f64();
        silent.push((at, at + e.len.to_f64(), who));
    }
    let mut out = Vec::new();
    for p in &song.players {
        let own = |e: &&music::Event| e.part.as_ref() == Some(&p.name);
        let events: Vec<music::Event> = song.music.events.iter().filter(own).cloned().collect();
        let stomps = matches!(p.instrument, play::Instrument::Gabber(_));
        let heard = |at: f64| {
            let hush = |(a, b, who): &Silence| {
                *a <= at && at < *b && who.as_ref().is_none_or(|w| w.contains(&p.name))
            };
            !silent.iter().any(hush)
        };
        let mut say = |at: f64, what: Sound| {
            if heard(at) {
                let who = p.name.to_string();
                out.push(Beat { at, who, what });
            }
        };
        for e in &events {
            if let What::Note { pitch, .. } = e.what {
                let what = if stomps {
                    Sound::Kick
                } else {
                    Sound::Note(pitch)
                };
                say(e.at.to_f64(), what);
            }
        }
        let own = Music {
            len: song.music.len,
            events,
            told: Vec::new(),
        };
        for (at, drum, _) in tape::strokes(&own)? {
            use synth::instruments::node::Drum;
            let what = match drum {
                Drum::Kick => Sound::Kick,
                Drum::Snare | Drum::Clap => Sound::Snare,
                _ => Sound::Drum,
            };
            say(at, what);
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(out)
}

/// A song of the radio: what the engine plays, its page, and what happens
/// on the page while it plays.
#[derive(Clone, Debug)]
pub struct Piece {
    pub genre: &'static str,
    pub number: u64,
    pub name: String,
    pub score: Score,
    /// The song's own text, laid out.
    pub page: String,
    /// In the order they start, an outer expression before its inner ones.
    pub lit: Vec<Lit>,
    pub steps: Vec<Step>,
    /// What the song made of its own phrases, in time.
    pub versions: Vec<Version>,
    /// What is struck and sung, in time.
    pub beats: Vec<Beat>,
    /// The chords the band stands on, in time.
    pub chords: Vec<ground::Chord>,
}

/// The page of a genre's song by its number.
pub fn page(genre: &str, number: u64) -> Result<String, String> {
    let known = GENRES.iter().find(|g| **g == genre);
    books::write(known.ok_or_else(|| format!("no genre `{genre}`"))?, number)
}

/// What kind of its genre a song is, where its page says (`(style witch)`).
pub fn style(genre: &str, number: u64) -> Option<String> {
    let page = page(genre, number).ok()?;
    let trees = read::read("page", &page).ok()?;
    let song = trees.iter().find(|t| t.head() == Some("song"))?;
    let said = song.list()?.iter().find(|l| l.head() == Some("style"))?;
    said.list()?.get(1)?.word().map(str::to_owned)
}

/// Song `number` of a genre: the same song every time.
pub fn piece(genre: &str, number: u64) -> Result<Piece, String> {
    let known = GENRES.iter().find(|g| **g == genre);
    let genre = *known.ok_or_else(|| format!("no genre `{genre}`"))?;
    piece_of(genre, number, books::write(genre, number)?)
}

/// The self-writing song `number`.
pub fn living(number: u64) -> Result<Piece, String> {
    piece("living", number)
}

/// The page of a genre's song in a style (or a world) by its name, whether
/// the genre draws that style or not. (`living` draws its kinds in its own
/// book: a song of it is asked for only by the kind it is.)
pub fn page_as(genre: &str, style: &str, number: u64) -> Result<String, String> {
    let known = GENRES.iter().find(|g| **g == genre);
    let genre = *known.ok_or_else(|| format!("no genre `{genre}`"))?;
    books::write_as(genre, style, number).or_else(|why| match self::style(genre, number) {
        Some(is) if is == style => books::write(genre, number),
        _ => Err(why),
    })
}

/// Song `number` of a genre in a style by its name.
pub fn styled(genre: &str, style: &str, number: u64) -> Result<Piece, String> {
    let known = GENRES.iter().find(|g| **g == genre);
    let genre = *known.ok_or_else(|| format!("no genre `{genre}`"))?;
    piece_of(genre, number, page_as(genre, style, number)?)
}

/// What a page is, played.
fn piece_of(genre: &'static str, number: u64, page: String) -> Result<Piece, String> {
    let (mut song, told) =
        told("page", &page, books::shelf, false).map_err(|f| format!("{genre} {number}: {f}"))?;
    let (versions, now) = in_time(std::mem::take(&mut song.versions));
    let (score, _) = play::score(&song).map_err(|e| format!("{genre} {number}: {}", e.0))?;
    let chords = (song.music.events.iter())
        .filter_map(|e| match e.what {
            music::What::Stands(chord) => Some(ground::Chord { at: e.at, ..chord }),
            _ => None,
        })
        .collect();
    let beats = sounds(&song).map_err(|e| format!("{genre} {number}: {}", e.0))?;
    let mut lit = Vec::new();
    let mut steps = Vec::new();
    for t in told {
        let from = t.at.to_f64();
        let to = from + t.len.to_f64();
        let who = t.who.map(|w| w.to_string());
        let (line, col) = (t.site.line, t.site.col);
        let version = eval::version_of(&t.site).and_then(|v| now.get(v).copied());
        match t.wrote {
            None => lit.push(Lit {
                line,
                col,
                from,
                to,
                who,
                version,
            }),
            Some((said, wrote)) => steps.push(Step {
                from,
                to,
                who,
                line,
                col,
                said: said.to_string(),
                wrote: wrote.to_string(),
                version,
            }),
        }
    }
    lit.sort_by(|a, b| a.from.total_cmp(&b.from));
    steps.sort_by(|a, b| a.from.total_cmp(&b.from));
    Ok(Piece {
        genre,
        number,
        name: song.name.replace('-', " "),
        score,
        page,
        lit,
        steps,
        versions,
        beats,
        chords,
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "vau/tests/slides.rs"]
mod slides;
#[cfg(test)]
#[path = "vau/tests/witch_house.rs"]
mod witch_house;

/// Scratch: all there is of a page's song, in one number.
pub fn fingerprint(page: &str) -> Result<u64, String> {
    let s = song("page", page, shelf).map_err(|e| e.to_string())?;
    let (score, said) = play::score(&s).map_err(|e| e.0)?;
    let all = format!(
        "{:?} {:?} {:?} {:?} {said:?}",
        s.music.events,
        s.versions,
        score.parts(),
        score.chart.desk
    );
    Ok(all.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    }))
}
