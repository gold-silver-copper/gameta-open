//! What a row may sound like where nobody says: of each what is drawn when it is
//! hired, so that no two songs have it alike. What that is stands in a book beside
//! the instruments, `kinds.vau`, and is read here.
//!
//! The ranges are musical ones, not the ports': all of a range is in tune, clean
//! and about as loud, so that whatever is drawn from it can stay as it is.

use std::sync::OnceLock;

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
pub type Row = (&'static str, &'static [Draw]);

pub(super) const BOOK: &str = include_str!("kinds.vau");

/// Every row anything is drawn of. (A law reads the book: here one that cannot be
/// read has no rows.)
pub fn all() -> impl Iterator<Item = &'static Row> {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| read(BOOK).unwrap_or_default()).iter()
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

/// The rows of a book, as its head says they are written.
pub(super) fn read(text: &'static str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for tree in trees(text)? {
        let [Word("kinds"), who, draws @ ..] = tree.list() else {
            return Err(format!("{tree:?} is not (kinds row ...)"));
        };
        let who = match who {
            Word(row) => vec![*row],
            List(rows) => words(rows)?,
        };
        let draws: Result<Vec<Draw>, String> = draws.iter().map(draw).collect();
        let draws = draws.map_err(|e| format!("{who:?}: {e}"))?;
        // (Read once, and there for good.)
        let draws: &'static [Draw] = draws.leak();
        rows.extend(who.into_iter().map(|row| (row, draws)));
    }
    Ok(rows)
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
