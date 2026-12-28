//! What there is to know of a row that can't be asked of the instrument itself: whom it
//! belongs to, how loud it is made, what a song or a tape does to it; and what it may
//! sound like where nobody says, drawn when it is hired, so that no two songs have it
//! alike. All of it stands in a book beside the instruments, `kinds.vau`, and is read
//! here, once.
//!
//! The ranges of what is drawn are musical ones, not the ports': all of a range is in
//! tune, clean and about as loud, so that whatever is drawn can stay as it is.

use crate::instruments::Kind as Role;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Once, OnceLock};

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

/// A row, by the word a page has for it (`long-808`), and all that is drawn of it. A
/// word stands in one entry of a row.
pub type Kinds = (&'static str, &'static [Draw]);

/// A row, and what a band has to know of it. (The words of the book, at its head.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// The word a page has for it.
    pub word: &'static str,
    /// Whose sound it is: the name of a row of the catalogue, `-` for each blank.
    pub is: &'static str,
    /// Whom it belongs to, if a page can hire it; and the chair it sits in there, if it is
    /// not its role in the catalogue.
    pub kin: Option<&'static str>,
    pub chair: Option<Role>,
    /// Its level on a strip (dB), and how much more in a song.
    pub level: f32,
    pub in_song: f32,
    /// How much louder it is made than it was when the first tapes were (dB): a take turns
    /// it down by so much.
    pub raised: f32,
    /// How much a deck lifts it off its tape (dB).
    pub lifted: f32,
    /// How much of what a stroke asks for is missing from what is heard, for one 4 dB softer
    /// and for one 9 dB softer: 0 none, 1 all of it, under 0 it does more than was asked; and
    /// whether a song makes up for it (by the first, so far, for all strokes).
    pub lacks: [f64; 2],
    pub made_up: bool,
    /// Seconds it plays at moderate force on one breath, if it breathes.
    pub lungs: Option<f64>,
    /// Whether it speaks at once, or swells.
    pub quick: bool,
    /// Whether it is given more notes than one at a time.
    pub many: bool,
    /// Its strokes under a hand, if it is played by one: its tone, its slap, its mute and
    /// its tap, each by its own name, and how much harder it is struck (dB) for the
    /// four to stand by each other. (One it hasn't is the nearest it has.)
    pub hand: Option<[(&'static str, f32); 4]>,
}

impl Row {
    /// Its own level in a song (dB).
    pub fn own_level(&self) -> f32 {
        self.level + self.in_song
    }
}

/// The book, read: who there is, in the order they are drawn by, and what of each is drawn.
#[derive(Debug, Default)]
pub struct Book {
    pub rows: Vec<Row>,
    pub kinds: Vec<Kinds>,
}

pub(super) const BOOK: &str = include_str!("kinds.vau");

/// The book, or why it can't be read. (It is part of the program: it can be read always or
/// never, and a law reads it. So who writes or plays a song asks this once, and behind that
/// everybody relies on the rows. Whoever can't refuse finds no rows, and it is said once.)
pub fn book() -> Result<&'static Book, &'static str> {
    static READ: OnceLock<Result<Book, String>> = OnceLock::new();
    let read = READ.get_or_init(|| read(BOOK).inspect_err(|e| eprintln!("kinds.vau: {e}")));
    read.as_ref().map_err(String::as_str)
}

/// Every row there is, in the order of the book.
pub fn rows() -> &'static [Row] {
    book().map_or(&[], |b| &b.rows)
}

/// The row of the catalogue called `name` ("grand piano").
pub fn named(name: &str) -> Option<&'static Row> {
    let is = word_of(name);
    // (Others may be of its sound as well: it is the one that says how loud.)
    let own = rows().iter().find(|r| r.word == is && r.is == is);
    own.or_else(|| rows().iter().find(|r| r.is == is))
}

/// The row called `name`, for who plays it and can't refuse: without one it is silent, and
/// that is said once.
pub fn relied_on(name: &str) -> Option<&'static Row> {
    static SAID: Once = Once::new();
    let row = named(name);
    if row.is_none() && book().is_ok() {
        SAID.call_once(|| eprintln!("kinds.vau has no row for \"{name}\": it is silent"));
    }
    row
}

/// A row's name as a word. (Never back: some names have a `-` of their own.)
pub fn word_of(name: &str) -> String {
    name.replace(' ', "-")
}

/// Every row anything is drawn of.
pub fn all() -> impl Iterator<Item = &'static Kinds> {
    book().map_or(&[][..], |b| &b.kinds).iter()
}

/// What is drawn of one.
pub fn of(word: &str) -> &'static [Draw] {
    all().find(|row| row.0 == word).map_or(&[], |row| row.1)
}

/// What is written: a word, a number among them, or a list.
#[derive(Debug)]
enum Tree {
    Word(&'static str),
    List(Vec<Tree>),
}

use Tree::{List, Word};

impl Tree {
    fn list(&self) -> &[Tree] {
        match self {
            List(all) => all,
            Word(_) => &[],
        }
    }

    fn word(&self) -> Result<&'static str, String> {
        match self {
            Word(w) => Ok(*w),
            List(_) => Err(format!("{self:?} should be a word")),
        }
    }
}

fn trees(text: &'static str) -> Result<Vec<Tree>, String> {
    // (The lists that are open, the innermost last; under them all of it.)
    let mut open: Vec<Vec<Tree>> = Vec::new();
    let mut all = Vec::new();
    for (k, line) in text.lines().enumerate() {
        let said = line.split(';').next().unwrap_or_default();
        let parts = said.split_whitespace();
        for part in parts.flat_map(|w| w.split_inclusive(['(', ')'])) {
            let bare = part.trim_end_matches(['(', ')']);
            if !bare.is_empty() {
                open.last_mut().unwrap_or(&mut all).push(Word(bare));
            }
            if part.ends_with('(') {
                open.push(Vec::new());
            } else if part.ends_with(')') {
                let done = open.pop();
                let done = done.ok_or_else(|| format!("line {}: a ) too many", k + 1))?;
                open.last_mut().unwrap_or(&mut all).push(List(done));
            }
        }
    }
    match open.is_empty() {
        true => Ok(all),
        false => Err("a ( that is never closed".into()),
    }
}

/// A book, as its head says it is written.
pub(super) fn read(text: &'static str) -> Result<Book, String> {
    let mut book = Book::default();
    let (mut before, mut loud) = (BTreeSet::new(), BTreeMap::new());
    let one = |row: &Row| {
        let (word, is) = (row.word, row.is);
        format!("{word}: one row says how loud `{is}` is, not none or two")
    };
    for tree in trees(text)? {
        match tree.list() {
            [Word("row"), Word(word), said @ ..] => {
                let (row, level) = row_said(word, said).map_err(|e| format!("{word}: {e}"))?;
                if !before.insert(*word) {
                    return Err(format!("{word} has two lines"));
                }
                if level.is_some() && loud.insert(row.is, row).is_some() {
                    return Err(one(&row));
                }
                book.rows.push(row);
            }
            [Word("kinds"), who, draws @ ..] => {
                let who = match who {
                    Word(row) => vec![*row],
                    List(rows) => words(rows)?,
                };
                let draws: Result<Vec<Draw>, String> = draws.iter().map(draw).collect();
                let draws = draws.map_err(|e| format!("{who:?}: {e}"))?;
                // (Read once, and there for good.)
                let draws: &'static [Draw] = draws.leak();
                book.kinds.extend(who.into_iter().map(|row| (row, draws)));
            }
            _ => return Err(format!("{tree:?} is not (row word ...) or (kinds row ...)")),
        }
    }
    // (Whoever says no level is of another's sound, and as loud.)
    for row in &mut book.rows {
        let own = loud.get(row.is).ok_or_else(|| one(row))?;
        (row.level, row.raised, row.lifted) = (own.level, own.raised, own.lifted);
    }
    Ok(book)
}

const CHAIRS: [(&str, Role); 6] = [
    ("drums", Role::Drums),
    ("bass", Role::Bass),
    ("chords", Role::Chords),
    ("lead", Role::Lead),
    ("pad", Role::Pad),
    ("colour", Role::Colour),
];

/// What the book says of a row, and its level if it says one.
fn row_said(word: &'static str, said: &[Tree]) -> Result<(Row, Option<f32>), String> {
    let mut row = Row {
        word,
        is: word,
        kin: None,
        chair: None,
        level: 0.0,
        in_song: 0.0,
        raised: 0.0,
        lifted: 0.0,
        lacks: [0.0; 2],
        made_up: false,
        lungs: None,
        quick: true,
        many: true,
        hand: None,
    };
    let (mut level, mut before) = (None, BTreeSet::new());
    for fact in said {
        match fact.list() {
            [Word("kin"), Word(kin)] => row.kin = Some(kin),
            [Word("is"), Word(name)] => row.is = name,
            [Word("slow")] => row.quick = false,
            [Word("one-line")] => row.many = false,
            [Word("level"), Word(x)] => {
                row.level = within(x, -24.0, 24.0)?;
                level = Some(row.level);
            }
            [Word("in-song"), Word(x)] => row.in_song = within(x, -12.0, 12.0)?,
            [Word("raised"), Word(x)] => row.raised = within(x, 0.0, 24.0)?,
            [Word("lifted"), Word(x)] => row.lifted = within(x, 0.0, 12.0)?,
            [Word("lacks"), Word(x)] => row.lacks = [within(x, -1.0, 1.0)?; 2],
            [Word("lacks"), Word(a), Word(b)] => {
                row.lacks = [within(a, -1.0, 1.0)?, within(b, -1.0, 1.0)?];
            }
            [Word("made-up")] => row.made_up = true,
            [Word("chair"), Word(chair)] => {
                let role = CHAIRS.iter().find(|c| c.0 == *chair);
                row.chair = Some(role.ok_or_else(|| format!("no chair `{chair}`"))?.1);
            }
            [Word("under-a-hand"), tone, slap, mute, tap] => {
                let stroke = |s: &Tree| match s {
                    Word(own) => Ok((*own, 0.0)),
                    List(own) => match &own[..] {
                        [Word(own), Word(db)] => Ok((*own, within(db, -24.0, 12.0)?)),
                        _ => Err(format!("{s:?} is no stroke and its dB")),
                    },
                };
                row.hand = Some([stroke(tone)?, stroke(slap)?, stroke(mute)?, stroke(tap)?]);
            }
            [Word("lungs"), Word(x)] => row.lungs = Some(within(x, 1.0, 60.0)?),
            _ => return Err(format!("{fact:?} is nothing a row says")),
        }
        if !before.insert(fact.list().first().map_or("", |w| w.word().unwrap_or(""))) {
            return Err(format!("{fact:?} is said twice"));
        }
    }
    Ok((row, level))
}

/// A number from `least` to `most`.
fn within<X: std::str::FromStr + PartialOrd + std::fmt::Display>(
    said: &str,
    least: X,
    most: X,
) -> Result<X, String> {
    let x = said.parse().map_err(|_| format!("{said} is no number"))?;
    match least <= x && x <= most {
        true => Ok(x),
        false => Err(format!("{said} is not from {least} to {most}")),
    }
}

fn words(all: &[Tree]) -> Result<Vec<&'static str>, String> {
    all.iter().map(Tree::word).collect()
}

fn number(said: &str) -> Result<f32, String> {
    let x = said.parse().ok().filter(|x: &f32| x.is_finite());
    x.ok_or_else(|| format!("{said} is no number"))
}

fn draw(tree: &Tree) -> Result<Draw, String> {
    let [Word("one-of"), all @ ..] = tree.list() else {
        let (word, from, to) = setting(tree)?;
        return Ok(Draw::Word(word, from, to));
    };
    let (columns, by, kinds) = match all.split_first().map(|(first, rest)| (first.list(), rest)) {
        Some(([Word("columns"), names @ ..], rest)) => (words(names)?, 0.0, rest),
        Some(([Word("columns-within"), by, names @ ..], rest)) => {
            (words(names)?, number(by.word()?)?, rest)
        }
        _ => (Vec::new(), 0.0, all),
    };
    let kinds = kinds.iter().map(|tree| {
        let [Word(name), said @ ..] = tree.list() else {
            return Err(format!("{tree:?} is not (name ...)"));
        };
        let line: Result<Vec<_>, String> = if columns.is_empty() {
            said.iter().map(setting).collect()
        } else if columns.len() == said.len() {
            let cells = columns.iter().zip(said);
            let ends = cells.map(|(word, cell)| {
                let cell = cell.word()?;
                let (from, to) = cell.split_once("..").unwrap_or((cell, cell));
                Ok((*word, number(from)? - by, number(to)? + by))
            });
            ends.collect()
        } else {
            Err(format!("{name} has not one of each of {columns:?}"))
        };
        let line: Line = line?.leak();
        Ok((*name, line))
    });
    let kinds: Result<Vec<_>, String> = kinds.collect();
    Ok(Draw::Of(kinds?.leak()))
}

/// `(word 0.1 0.4)`, or a point, `(word 2)`.
fn setting(tree: &Tree) -> Result<(&'static str, f32, f32), String> {
    let (word, from, to) = match tree.list() {
        [Word(word), Word(at)] => (word, at, at),
        [Word(word), Word(from), Word(to)] => (word, from, to),
        _ => return Err(format!("{tree:?} is not (word from to)")),
    };
    Ok((*word, number(from)?, number(to)?))
}
