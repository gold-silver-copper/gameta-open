//! A song's page laid out in time: for each expression that sounds, the
//! characters it covers and when; for each line, when it is written; for
//! each string of steps, which letter is played when; for each step, the
//! lines it writes under its expression. Made once, on the writer's
//! thread, so a frame only looks things up.

use crate::band::Tune;
use crate::read::{Class, Pos, Read};
use compose::vau::Piece;
use std::collections::HashSet;

/// How long before it sounds a section's lines are written, and a step's
/// (bars); how long the opening takes to write at the most.
pub const LEAD: f64 = 1.0;
pub const OPENING: f64 = 2.0;
/// The fewest letters written in a bar.
pub const PACE: f64 = 48.0;
/// The widest a row a step wrote is, past its indent.
pub const WIDTH: usize = 72;

/// An expression sounding: the characters from `start` to `end` (both
/// in), from bar `from` to `to`, `depth` brackets deep, given to player
/// `ink` (none: the band as a whole).
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    pub from: f64,
    pub to: f64,
    pub start: Pos,
    pub end: Pos,
    pub depth: u16,
    pub ink: Option<u8>,
}

impl Lit {
    pub fn holds(&self, p: Pos) -> bool {
        self.start <= p && p <= self.end
    }
}

/// A line of the page.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub chars: Vec<char>,
    pub class: Vec<Class>,
    /// For each character, when the innermost expression around it that
    /// ever sounds first begins and last ends (bars; none if none does).
    pub heard: Vec<Option<(f32, f32)>>,
    /// The bar its first letter is written, and letters a bar after.
    pub written: f64,
    pub pace: f64,
    /// Its indent, written at once.
    pub indent: usize,
    /// The bar an expression on it first sounds.
    pub first: Option<f64>,
    /// Where a player is named at the head of a form (`(break ...`): from
    /// and to (columns, the end out) and its ink.
    pub names: Vec<(u32, u32, u8)>,
}

impl Line {
    /// The ink of the player named at column `c`, if one is.
    pub fn named(&self, c: u32) -> Option<u8> {
        let at = self.names.iter().find(|(a, b, _)| (*a..*b).contains(&c));
        at.map(|n| n.2)
    }
}

impl Line {
    /// How many of its characters are written at `bar`: its indent, then
    /// a few letters each sixteenth.
    pub fn shown(&self, bar: f64) -> usize {
        if bar < self.written {
            return 0;
        }
        let sixteenths = ((bar - self.written) * 16.0).floor() + 1.0;
        let letters = (sixteenths * self.pace / 16.0).ceil() as usize;
        (self.indent + letters).min(self.chars.len())
    }
}

/// A string whose letters are steps: where it opens, and the places of
/// its steps in order (bars' marks and spaces are not steps; it may run
/// over several lines).
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    pub open: Pos,
    pub cells: Vec<Pos>,
    /// How deep the deepest expression that sounds around it is: its
    /// letters are played while one as deep sounds.
    pub depth: Option<u16>,
}

impl Steps {
    /// The string of `lines` between the quotes at `open` and `close`.
    pub fn of(lines: &[Vec<char>], read: &Read, open: Pos, close: Pos) -> Steps {
        let mut cells = Vec::new();
        for l in open.line..=close.line {
            let Some(line) = lines.get(l as usize) else {
                continue;
            };
            for (c, ch) in line.iter().enumerate() {
                let at = Pos {
                    line: l,
                    col: c as u32,
                };
                let letter = read.class(at) == Some(Class::Letter);
                if open < at && at < close && letter && !matches!(ch, '|' | ' ') {
                    cells.push(at);
                }
            }
        }
        Steps {
            open,
            cells,
            depth: None,
        }
    }

    pub fn pos(&self) -> Pos {
        self.open
    }

    /// The place played `sixteenths` after it began.
    pub fn at(&self, sixteenths: i64) -> Option<Pos> {
        let n = self.cells.len() as i64;
        let k = sixteenths.rem_euclid(n.max(1));
        self.cells.get(k as usize).copied()
    }
}

/// An expression rewriting itself: what it wrote, shown under the line
/// where it ends, indented to its own column.
#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    pub from: f64,
    pub to: f64,
    pub ink: Option<u8>,
    /// The line it is written under, and its indent.
    pub under: u32,
    pub indent: u32,
    pub start: Pos,
    /// What it wrote, as rows of text, and their strings of steps (their
    /// line is the row).
    pub rows: Vec<Vec<char>>,
    pub steps: Vec<Steps>,
}

impl Shift {
    /// When it begins to be written.
    pub fn written(&self) -> f64 {
        (self.from - LEAD).max(0.0)
    }

    /// Letters it writes a bar: all of it in its lead, at the least pace.
    pub fn pace(&self) -> f64 {
        let letters: usize = self.rows.iter().map(Vec::len).sum();
        let lead = (self.from - self.written()).max(0.5);
        (letters as f64 / lead).max(PACE)
    }
}

/// One section of a song on the form timeline (in real bars).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub from: f64,
    pub to: f64,
    pub name: &'static str,
    pub role: compose::pattern::score::Role,
}

/// A song's page and its timings: what the screen draws. All bar positions
/// and lengths are in real musical bars (`meter` of a 4/4 whole bar).
#[derive(Clone, Debug)]
pub struct Page {
    pub tune: Option<Tune>,
    pub name: String,
    pub bpm: f64,
    /// Fraction of a 4/4 bar kept per musical bar (`1.0`, `0.75` for 3/4, `0.875` for 7/8).
    pub meter: f64,
    pub bars: f64,
    pub lines: Vec<Line>,
    /// In the order they begin.
    pub lits: Vec<Lit>,
    pub steps: Vec<Steps>,
    pub shifts: Vec<Shift>,
    /// The same in short: a row for each edit done to a tape while it is
    /// heard, and a row for any other step.
    pub captions: Vec<Shift>,
    /// The song's sections, in real bars.
    pub sections: Vec<Section>,
    /// Sounding chords `(at_real_bar, symbol)`, sorted by time.
    pub chords: Vec<(f64, String)>,
    /// The players, in the order they are first heard: an ink each.
    pub players: Vec<String>,
    /// What is struck and sung, in time, and by whom.
    pub beats: Vec<Beat>,
    /// The lowest and the highest note of each player.
    pub reach: Vec<(f32, f32)>,
    /// Real pitch slides/bends (808 glides, guitar bends) in real bars.
    pub slides: Vec<Slide>,
    /// Longest duration (real bars) among `slides`, for safe `from`-based lookup.
    pub max_slide_bars: f64,
    /// Shift indices (`shifts`) anchored under each line `l`.
    pub shifts_at: Vec<Vec<u32>>,
    /// Caption indices (`captions`) anchored under each line `l`.
    pub captions_at: Vec<Vec<u32>>,
    /// Indices into `shifts` that contain step strings (`!s.steps.is_empty()`).
    pub step_shifts: Vec<u32>,
    /// Width (in chars) of the widest line on the page.
    pub widest: u16,
    /// Whether the song has percussion (`Kick`/`Snare`).
    pub has_drums: bool,
    /// Whether the song has named tape cuts.
    pub has_cuts: bool,
    /// Player ink of whoever carries the song harmonically/melodically.
    pub carrier: Option<u8>,
    /// Song-wide chord knock schedule `(at_real_bar, weight)` with a strict
    /// minimum gap of [`MIN_KNOCK_GAP_S`] seconds between accepted knocks.
    pub knocks: Vec<(f64, f32)>,
}

/// Minimum spacing (seconds) between consecutive chord knocks so any 1-second
/// window holds at most 3 knocks, independent of the current playhead moment.
pub const MIN_KNOCK_GAP_S: f64 = 0.36;

/// A stroke or a note of player `ink` at bar `at`, lasting `len` real bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub at: f64,
    pub len: f32,
    pub ink: u8,
    pub what: compose::vau::Sound,
}

/// A real pitch slide (e.g. 808 glide or guitar bend) on player `ink`,
/// moving `semis` semitones over real bars `from..to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    pub from: f64,
    pub to: f64,
    pub ink: u8,
    pub semis: f32,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            tune: None,
            name: String::new(),
            bpm: 0.0,
            meter: 1.0,
            bars: 0.0,
            lines: Vec::new(),
            lits: Vec::new(),
            steps: Vec::new(),
            shifts: Vec::new(),
            captions: Vec::new(),
            sections: Vec::new(),
            chords: Vec::new(),
            players: Vec::new(),
            beats: Vec::new(),
            reach: Vec::new(),
            slides: Vec::new(),
            max_slide_bars: 0.0,
            shifts_at: Vec::new(),
            captions_at: Vec::new(),
            step_shifts: Vec::new(),
            widest: 0,
            has_drums: false,
            has_cuts: false,
            carrier: None,
            knocks: Vec::new(),
        }
    }
}

impl radio::Sheet for Page {
    fn frames_per_bar(&self) -> f64 {
        let meter = if self.meter > 0.0 { self.meter } else { 1.0 };
        meter * 4.0 * 60.0 / self.bpm.max(1.0) * f64::from(compose::pattern::lower::RATE)
    }

    fn bars(&self) -> f64 {
        self.bars
    }
}

/// The ink of player `who`, a new one if it is new.
fn ink(players: &mut Vec<String>, who: Option<&String>) -> Option<u8> {
    let who = who?;
    let at = match players.iter().position(|p| p == who) {
        Some(k) => k,
        None => {
            players.push(who.clone());
            players.len() - 1
        }
    };
    u8::try_from(at).ok()
}

impl Page {
    pub fn of(tune: Tune, piece: &Piece) -> Page {
        let meter = song_meter(&piece.page);
        let chars: Vec<Vec<char>> = piece.page.lines().map(|l| l.chars().collect()).collect();
        let read = Read::of(&chars);
        let mut players = Vec::new();
        let mut lits = Vec::with_capacity(piece.lit.len());
        // (What sounds from a phrase's later version has its place in that.)
        for l in piece.lit.iter().filter(|l| l.version.is_none()) {
            let start = Pos {
                line: l.line.saturating_sub(1),
                col: l.col.saturating_sub(1),
            };
            let Some(end) = read.end(start) else { continue };
            let depth = depth_at(&read, start);
            let ink = ink(&mut players, l.who.as_ref());
            lits.push(Lit {
                from: l.from / meter,
                to: l.to / meter,
                start,
                end,
                depth,
                ink,
            });
        }
        let known: HashSet<&str> = piece.page.lines().map(str::trim).collect();
        let on_page: Vec<_> = (piece.steps.iter())
            .filter(|s| s.version.is_none())
            .cloned()
            .collect();
        let mut shifts: Vec<Shift> = (on_page.iter())
            .filter_map(|s| shift(&read, &mut players, &known, s, meter))
            .collect();
        nest(&mut shifts);
        let short = captions(&read, &mut players, &on_page, meter);
        let mut steps: Vec<Steps> = (read.strings().into_iter())
            .map(|(o, c)| Steps::of(&chars, &read, o, c))
            .filter(|s| !s.cells.is_empty())
            .collect();
        for s in &mut steps {
            let around = lits.iter().filter(|l| l.holds(s.pos()));
            s.depth = around.map(|l| l.depth).max();
        }
        let chart = &piece.score.chart;
        let sections = (chart.sections.iter())
            .map(|s| Section {
                from: s.span.from().to_f64() / meter,
                to: s.span.to().to_f64() / meter,
                name: s.name,
                role: s.role,
            })
            .collect();
        let chords = song_chords(&piece.page, meter);
        let (slides, durations) = score_gestures(&piece.score, &players, meter);
        let beats: Vec<Beat> = (piece.beats.iter())
            .filter_map(|b| {
                let ink = players.iter().position(|p| *p == b.who)?;
                let at = b.at / meter;
                let len = match b.what {
                    compose::vau::Sound::Note(_) => note_duration(&durations, ink, at),
                    _ => 0.125,
                };
                Some(Beat {
                    at,
                    len,
                    ink: u8::try_from(ink).ok()?,
                    what: b.what,
                })
            })
            .collect();
        let has_drums = beats.iter().any(|b| {
            matches!(
                b.what,
                compose::vau::Sound::Kick | compose::vau::Sound::Snare
            )
        });
        let has_cuts = short.iter().any(|s| {
            let line: String = s
                .rows
                .first()
                .map(|r| r.iter().collect())
                .unwrap_or_default();
            !crate::moving::word(&line).is_empty()
        });
        let mut reach = vec![(f32::MAX, f32::MIN); players.len()];
        for b in &beats {
            if let (compose::vau::Sound::Note(p), Some(r)) =
                (b.what, reach.get_mut(usize::from(b.ink)))
            {
                *r = (r.0.min(p), r.1.max(p));
            }
        }
        let line_count = chars.len();
        let widest = chars
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .min(usize::from(u16::MAX)) as u16;
        let max_slide_bars = slides
            .iter()
            .map(|s| (s.to - s.from).max(0.0))
            .fold(0.0f64, f64::max);
        let shifts_at = index_shifts(&shifts, line_count);
        let captions_at = index_shifts(&short, line_count);
        let step_shifts: Vec<u32> = shifts
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.steps.is_empty())
            .filter_map(|(k, _)| u32::try_from(k).ok())
            .collect();
        let mut melodic_weight = vec![0.0f64; players.len()];
        for b in &beats {
            if matches!(b.what, compose::vau::Sound::Note(_))
                && let Some(slot) = melodic_weight.get_mut(usize::from(b.ink))
            {
                *slot += f64::from(b.len.max(0.05));
            }
        }
        let carrier = melodic_weight
            .iter()
            .enumerate()
            .filter(|(_, w)| **w > 0.0)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .and_then(|(i, _)| u8::try_from(i).ok())
            .or_else(|| (!players.is_empty()).then_some(0));
        let knocks = compute_knocks(&beats, chart.bpm.get(), meter, has_drums);
        let mut page = Page {
            tune: Some(tune),
            name: piece.name.clone(),
            bpm: chart.bpm.get(),
            meter,
            bars: chart.end.to_f64() / meter,
            lines: Vec::new(),
            lits,
            steps,
            shifts,
            captions: short,
            sections,
            chords,
            players,
            beats,
            reach,
            slides,
            max_slide_bars,
            shifts_at,
            captions_at,
            step_shifts,
            widest,
            has_drums,
            has_cuts,
            carrier,
            knocks,
        };
        page.lines = lines(chars, &read, &page.lits);
        for line in &mut page.lines {
            line.names = names(line, &page.players);
        }
        // (A form given to no one that names a player is that player's.)
        for lit in &mut page.lits {
            let line = page.lines.get(lit.start.line as usize);
            if lit.ink.is_none() {
                lit.ink = line.and_then(|l| l.named(lit.start.col + 1));
            }
        }
        page
    }

    /// The section bar `bar` is in.
    pub fn section(&self, bar: f64) -> Option<&'static str> {
        let s = self.sections.iter().find(|s| (s.from..s.to).contains(&bar));
        s.map(|s| s.name)
    }

    /// The chord sounding at real bar `bar`, if the song publishes harmony.
    pub fn chord(&self, bar: f64) -> Option<&str> {
        let past = self.chords.partition_point(|(at, _)| *at <= bar + 1e-9);
        self.chords
            .get(past.checked_sub(1)?)
            .map(|(_, symbol)| symbol.as_str())
    }

    /// Total duration of the song in seconds.
    pub fn seconds(&self) -> f64 {
        let rate = f64::from(compose::pattern::lower::RATE);
        self.bars * radio::Sheet::frames_per_bar(self) / rate
    }

    /// Position `bar` (in real bars) in seconds.
    pub fn at_seconds(&self, bar: f64) -> f64 {
        let rate = f64::from(compose::pattern::lower::RATE);
        bar.clamp(0.0, self.bars) * radio::Sheet::frames_per_bar(self) / rate
    }

    /// The step index inside a string of `len` cells at `into` real bars
    /// after its expression began.
    pub fn step_at(&self, len: usize, into: f64) -> i64 {
        let meter = if self.meter > 0.0 { self.meter } else { 1.0 };
        let into = into.max(0.0);
        if len.is_multiple_of(16) && meter < 1.0 {
            (into.floor() as i64) * 16 + (into.fract() * 16.0 * meter).floor() as i64
        } else {
            (into * 16.0 * meter).floor() as i64
        }
    }

    #[cfg(test)]
    pub fn char(&self, p: Pos) -> Option<char> {
        let line = self.lines.get(p.line as usize)?;
        line.chars.get(p.col as usize).copied()
    }
}

/// The depth of the expression that opens at `p` (a word's: where it is).
fn depth_at(read: &Read, p: Pos) -> u16 {
    let deep = read.depth.get(p.line as usize);
    deep.and_then(|d| d.get(p.col as usize))
        .copied()
        .unwrap_or(0)
}

/// The song's meter from its `(song ... (meter q) ...)` form: fraction of a
/// 4/4 whole bar kept per musical bar (1.0 when unspecified).
fn song_meter(text: &str) -> f64 {
    let Ok(nodes) = compose::vau::read::read("page", text) else {
        return 1.0;
    };
    nodes
        .iter()
        .find_map(|n| {
            let song = n.list().filter(|_| n.head() == Some("song"))?;
            let meter = song.iter().find(|l| l.head() == Some("meter"))?;
            match meter.list()? {
                [
                    _,
                    compose::vau::read::Node {
                        form: compose::vau::read::Form::Num(q, _),
                        ..
                    },
                ] => Some(q.to_f64()),
                _ => None,
            }
        })
        .filter(|m| m.is_finite() && *m > 0.0 && *m <= 1.0)
        .unwrap_or(1.0)
}

/// A step as the screen shows it: what it wrote broken into rows that fit
/// beside its indent.
fn shift(
    read: &Read,
    players: &mut Vec<String>,
    known: &HashSet<&str>,
    s: &compose::vau::Step,
    meter: f64,
) -> Option<Shift> {
    let start = Pos {
        line: s.line.saturating_sub(1),
        col: s.col.saturating_sub(1),
    };
    let end = read.end(start).unwrap_or(start);
    let rows: Vec<Vec<char>> = (differs(&s.wrote, known).iter())
        .flat_map(|r| wrap(r, WIDTH))
        .collect();
    let wrote_read = Read::of(&rows);
    let steps = (wrote_read.strings().into_iter())
        .map(|(o, c)| Steps::of(&rows, &wrote_read, o, c))
        .filter(|s| !s.cells.is_empty())
        .collect();
    Some(Shift {
        from: s.from / meter,
        to: s.to / meter,
        ink: ink(players, s.who.as_ref()),
        under: end.line,
        indent: start.col,
        start,
        rows,
        steps,
    })
}

/// The longest a caption is, its mark and all.
pub const CAPTION: usize = 48;

/// Words that only put edits where they go: what they place is said of each.
const PLACING: [&str; 22] = [
    "on",
    "within",
    "where",
    "cuts",
    "cut-up",
    "handing",
    "tightening",
    "unwinding",
    "teasing",
    "by-round",
    "develop",
    "eased",
    "scene-chopped",
    "scene-stabbed",
    "scene-stops",
    "stabs",
    "dub",
    "for",
    "seq",
    "again",
    "roll",
    "stutter",
];

/// A step in short: for an edit put on a stretch of tape (`on`), what is
/// done there, for as long as it is; for a step that is no edit, what it
/// turned into. Each in one row.
fn captions(
    read: &Read,
    players: &mut Vec<String>,
    steps: &[compose::vau::Step],
    meter: f64,
) -> Vec<Shift> {
    use compose::vau::read::{Form, Node};
    let number = |n: &Node| match n.form {
        Form::Num(q, _) => Some(q.to_f64()),
        _ => None,
    };
    let edits: HashSet<(u32, u32)> = (steps.iter())
        .filter(|s| s.said.starts_with("(on "))
        .map(|s| (s.line, s.col))
        .collect();
    let mut out: Vec<Shift> = Vec::new();
    for s in steps {
        let Ok(said) = compose::vau::read::read("step", &s.said) else {
            continue;
        };
        let Some(call) = said.first() else { continue };
        let head = call.head().unwrap_or("");
        let (from, to, text) = if head == "on" {
            let Some([_, a, b, how, ..]) = call.list() else {
                continue;
            };
            let (Some(a), Some(b)) = (number(a), number(b)) else {
                continue;
            };
            // `(on a b ..)` offsets are written in bars of four while `s.from`/`s.to`
            // are already metered; fold each offset through the bar meter before clamping.
            let keep = |t: f64| t.floor() * meter + (t - t.floor()).min(meter);
            let r = s.from.rem_euclid(meter);
            let from = (s.from - r + keep(r + a)).min(s.to);
            let to = (s.from - r + keep(r + b)).min(s.to);
            (from, to, edit(how))
        } else if PLACING.contains(&head) || edits.contains(&(s.line, s.col)) {
            continue;
        } else {
            let wrote = s.wrote.split_whitespace().collect::<Vec<_>>().join(" ");
            (s.from, s.to, wrote)
        };
        if from >= to {
            continue;
        }
        let start = Pos {
            line: s.line.saturating_sub(1),
            col: s.col.saturating_sub(1),
        };
        let mut row: Vec<char> = format!("> {text}").chars().collect();
        if row.len() > CAPTION {
            row.truncate(CAPTION - 1);
            row.push('…');
        }
        let shift = Shift {
            from: from / meter,
            to: to / meter,
            ink: ink(players, s.who.as_ref()),
            under: read.end(start).unwrap_or(start).line,
            indent: start.col,
            start,
            rows: vec![row],
            steps: Vec::new(),
        };
        if !out.contains(&shift) {
            out.push(shift);
        }
    }
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}

/// What an edit is called on the page's margin: its own word and what it is
/// given, a roll by how it sounds.
fn edit(how: &compose::vau::read::Node) -> String {
    let Some(list) = how.list() else {
        return match how.word() {
            Some("taken-out") => "cut to silence".into(),
            Some("cleared") => "cleared for the kick".into(),
            _ => how.to_string(),
        };
    };
    let part = |k: usize| list.get(k).map(ToString::to_string).unwrap_or_default();
    match how.head() {
        Some("eased") => list.get(1).map(edit).unwrap_or_default(),
        Some("roll") if part(2) == "1" => climbs(format!("stutter x{}", part(1)), &part(3)),
        Some("roll" | "tuned-roll") => climbs(format!("roll x{}", part(1)), &part(3)),
        Some("stutter" | "scratch") => format!("{} x{}", part(0), part(1)),
        Some("again") => format!("loop of {} bar", part(1)),
        Some("transpose") => format!("pitched {}", part(1)),
        Some("borrowed") => "another bar of the tape".into(),
        Some("vau") => "an edit of its own".into(),
        _ => (list.iter().map(ToString::to_string))
            .collect::<Vec<_>>()
            .join(" ")
            .replace('"', ""),
    }
}

fn climbs(said: String, by: &str) -> String {
    match by {
        "" | "0" => said,
        by if by.starts_with('-') => format!("{said}, falling"),
        _ => format!("{said}, climbing"),
    }
}

/// The lines laid out in time: what sounds where, and when each is
/// written.
fn lines(chars: Vec<Vec<char>>, read: &Read, lits: &[Lit]) -> Vec<Line> {
    let mut lines: Vec<Line> = chars
        .into_iter()
        .zip(&read.class)
        .map(|(chars, class)| Line {
            heard: vec![None; chars.len()],
            indent: chars.iter().take_while(|c| c.is_whitespace()).count(),
            class: class.clone(),
            chars,
            ..Line::default()
        })
        .collect();
    // (Each character's innermost sounding expression: outer ones first,
    // a deeper one taking over, one as deep widening the time.)
    let mut deepest: Vec<Vec<Option<u16>>> =
        lines.iter().map(|l| vec![None; l.chars.len()]).collect();
    let mut order: Vec<&Lit> = lits.iter().collect();
    order.sort_by_key(|l| l.depth);
    for lit in order {
        let (from, to) = (lit.from as f32, lit.to as f32);
        for l in lit.start.line..=lit.end.line {
            let (Some(line), Some(deep)) = (lines.get_mut(l as usize), deepest.get_mut(l as usize))
            else {
                continue;
            };
            let a = if l == lit.start.line {
                lit.start.col
            } else {
                0
            } as usize;
            let b = if l == lit.end.line {
                lit.end.col as usize + 1
            } else {
                line.chars.len()
            };
            for c in a..b.min(line.chars.len()) {
                let (Some(h), Some(d)) = (line.heard.get_mut(c), deep.get_mut(c)) else {
                    continue;
                };
                *h = match (*d, *h) {
                    (Some(was), Some((f, t))) if was == lit.depth => Some((f.min(from), t.max(to))),
                    (Some(was), h) if was > lit.depth => h,
                    _ => Some((from, to)),
                };
                *d = Some(lit.depth.max(d.unwrap_or(0)));
            }
        }
    }
    // (A line first sounds when an expression on it does: one that opens
    // on it, or one it is inside, below the song's own.)
    for lit in lits {
        let last = if lit.depth == 0 {
            lit.start.line
        } else {
            lit.end.line
        };
        for l in lit.start.line..=last {
            if let Some(line) = lines.get_mut(l as usize) {
                line.first = Some(line.first.map_or(lit.from, |f| f.min(lit.from)));
            }
        }
    }
    schedule(&mut lines);
    lines
}

/// When each line is written: a bar before it first sounds (the opening
/// as the song begins); a line that never sounds with the next one that
/// does. Lines written at one bar are written one after another, fast
/// enough to be done when they sound.
fn schedule(lines: &mut [Line]) {
    let mut at = vec![0.0; lines.len()];
    let mut next = None;
    for (k, line) in lines.iter().enumerate().rev() {
        if let Some(f) = line.first {
            next = Some((f - LEAD).max(0.0));
        }
        if let (Some(n), Some(a)) = (next, at.get_mut(k)) {
            *a = n;
        }
    }
    let mut k = 0;
    while k < lines.len() {
        let when = at.get(k).copied().unwrap_or(0.0);
        let mut j = k;
        while at.get(j) == Some(&when) {
            j += 1;
        }
        let batch = lines.get_mut(k..j).unwrap_or(&mut []);
        let letters: usize = batch.iter().map(|l| l.chars.len() - l.indent).sum();
        let sounds = batch.iter().filter_map(|l| l.first).reduce(f64::min);
        let span = sounds.map_or(OPENING, |s| s - when).clamp(0.5, OPENING);
        let pace = (letters as f64 / span).max(PACE);
        let mut done = 0usize;
        for line in batch {
            line.written = when + done as f64 / pace;
            line.pace = pace;
            done += line.chars.len() - line.indent;
        }
        k = j.max(k + 1);
    }
}

/// Where `line` names a player at the head of a form.
fn names(line: &Line, players: &[String]) -> Vec<(u32, u32, u8)> {
    let mut out = Vec::new();
    let opens = line
        .class
        .iter()
        .enumerate()
        .filter(|(_, k)| **k == Class::Open);
    for (c, _) in opens {
        let from = c + 1;
        let word = line.chars.iter().skip(from);
        let len = word
            .take_while(|ch| !ch.is_whitespace() && **ch != '(' && **ch != ')')
            .count();
        let name: String = line.chars.iter().skip(from).take(len).collect();
        if let Some(k) = players.iter().position(|p| *p == name)
            && let Ok(k) = u8::try_from(k)
        {
            out.push((from as u32, (from + len) as u32, k));
        }
    }
    out
}

/// What a step wrote, a row a line, but only what differs from the page:
/// a run of lines the page already has (a section written out whole) is
/// one row of `…`, at the run's indent.
fn differs(wrote: &str, known: &HashSet<&str>) -> Vec<Vec<char>> {
    let lines: Vec<&str> = wrote.lines().filter(|r| !r.trim().is_empty()).collect();
    if lines.len() <= 2 {
        return lines.iter().map(|r| r.chars().collect()).collect();
    }
    let mut rows: Vec<Vec<char>> = Vec::new();
    let mut skipping = false;
    for (k, line) in lines.iter().enumerate() {
        // (The first and last lines are kept: what it is, and its end.)
        let same = k > 0 && k + 1 < lines.len() && known.contains(line.trim());
        if same && !skipping {
            let indent = line.len() - line.trim_start().len();
            rows.push(
                " ".repeat(indent)
                    .chars()
                    .chain(std::iter::once('…'))
                    .collect(),
            );
        }
        if !same {
            rows.push(line.chars().collect());
        }
        skipping = same;
    }
    rows
}

/// Steps at one place, one begun while others go on (the outer first): each a
/// little further in than any it is inside.
fn nest(shifts: &mut [Shift]) {
    for k in 0..shifts.len() {
        let Some(s) = shifts.get(k) else { continue };
        let (start, from) = (s.start, s.from);
        let around = (shifts.iter().take(k))
            .filter(|o| o.start == start && o.from <= from && from < o.to)
            .map(|o| o.indent + 2)
            .max();
        if let (Some(s), Some(indent)) = (shifts.get_mut(k), around) {
            s.indent = s.indent.max(indent);
        }
    }
}

/// A row cut into rows of at most `width`: after a bar's mark `|` where
/// there is one, else at a space; what follows inside a string goes on
/// under the string's first letter, and otherwise a little further in.
pub fn wrap(row: &[char], width: usize) -> Vec<Vec<char>> {
    let mut out = Vec::new();
    let mut rest: Vec<char> = row.to_vec();
    let indent = row.iter().take_while(|c| c.is_whitespace()).count();
    let (mut inside, mut quote) = (false, indent + 2);
    while rest.len() > width.max(indent + 8) {
        let head = rest.get(..width).unwrap_or(&rest);
        // (Past what it is set in by: a cut in that would leave it as it was.)
        let lead = head.iter().take_while(|c| c.is_whitespace()).count();
        let cut = (head.iter().rposition(|c| *c == '|').map(|k| k + 1))
            .filter(|k| *k > lead + 1)
            .or_else(|| head.iter().rposition(|c| *c == ' ').filter(|k| *k > lead))
            .unwrap_or(width);
        for (k, c) in rest.iter().enumerate().take(cut) {
            if *c == '"' {
                inside = !inside;
                quote = k + 1;
            }
        }
        let under = if inside { quote } else { indent + 2 };
        // (A string that opens at the edge has no room under its first letter.)
        let under = under.min(width.max(indent + 8) - 4);
        let tail: Vec<char> = rest.get(cut..).unwrap_or(&[]).to_vec();
        let mut line: Vec<char> = rest.get(..cut).unwrap_or(&[]).to_vec();
        while line.last() == Some(&' ') {
            line.pop();
        }
        out.push(line);
        let tail = tail.iter().skip_while(|c| **c == ' ');
        rest = std::iter::repeat_n(' ', under)
            .chain(tail.copied())
            .collect();
    }
    out.push(rest);
    out
}

/// Song-wide riff/kick knock schedule `(at_real_bar, weight)` with a strict
/// minimum gap of [`MIN_KNOCK_GAP_S`] seconds between accepted hits.
pub(crate) fn compute_knocks(
    beats: &[Beat],
    bpm: f64,
    meter: f64,
    has_drums: bool,
) -> Vec<(f64, f32)> {
    use compose::vau::Sound;
    let bar_secs = (240.0 * meter / bpm.max(1.0)).max(0.01);
    let min_gap_bars = MIN_KNOCK_GAP_S / bar_secs;
    let unison_bars = 0.045 / bar_secs;
    let mut out: Vec<(f64, f32)> = Vec::new();
    for (i, b) in beats.iter().enumerate() {
        let is_riff =
            matches!(b.what, Sound::Kick) || (has_drums && matches!(b.what, Sound::Note(_)));
        if !is_riff {
            continue;
        }
        if out
            .last()
            .is_some_and(|&(prev_at, _)| b.at - prev_at < min_gap_bars - 1e-9)
        {
            continue;
        }
        let mut unison = false;
        for o in beats.get(..i).unwrap_or_default().iter().rev() {
            if b.at - o.at > unison_bars {
                break;
            }
            if o.ink != b.ink {
                unison = true;
                break;
            }
        }
        if !unison {
            for o in beats.get(i + 1..).unwrap_or_default() {
                if o.at - b.at > unison_bars {
                    break;
                }
                if o.ink != b.ink {
                    unison = true;
                    break;
                }
            }
        }
        out.push((b.at, if unison { 1.35 } else { 1.0 }));
    }
    out
}

/// Sounding chords from `vau`'s own symbolic ground, converted to real bars.
pub(crate) fn song_chords(text: &str, meter: f64) -> Vec<(f64, String)> {
    let Ok(facts) = compose::vau::facts::facts("page", text, compose::vau::shelf) else {
        return Vec::new();
    };
    let mut raw: Vec<(f64, String)> = facts
        .sections
        .iter()
        .flat_map(|s| s.chords.iter())
        .map(|c| (c.at.to_f64() / meter, format_chord(*c)))
        .filter(|(_, name)| !name.is_empty())
        .collect();
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, String)> = Vec::with_capacity(raw.len());
    for (at, name) in raw {
        if out
            .last()
            .is_some_and(|(prev_at, _)| (at - prev_at).abs() < 1e-6)
        {
            if let Some(last) = out.last_mut() {
                last.1 = name;
            }
            continue;
        }
        if out.last().is_some_and(|(_, prev)| *prev == name) {
            continue;
        }
        out.push((at, name));
    }
    out
}

fn format_chord(chord: compose::vau::ground::Chord) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let root = usize::try_from(chord.root.rem_euclid(12)).unwrap_or(0);
    let name = NAMES.get(root).copied().unwrap_or("");
    let has = |up: i32| chord.has_class(chord.root + up);
    let suffix = match (has(3), has(4), has(7), has(10), has(11)) {
        (false, true, true, false, true) => "maj7",
        (true, false, true, true, false) => "m7",
        (false, true, true, true, false) => "7",
        (false, true, true, _, _) => "",
        (true, false, true, _, _) => "m",
        (true, false, false, _, _) if has(6) => "dim",
        (false, true, false, _, _) if has(8) => "aug",
        (false, false, true, _, _) if has(5) => "sus4",
        (false, false, true, _, _) if has(2) => "sus2",
        (false, false, true, _, _) => "5",
        _ => "",
    };
    format!("{name}{suffix}")
}

/// Groups shift indices by the line `under` they sit beneath.
fn index_shifts(shifts: &[Shift], line_count: usize) -> Vec<Vec<u32>> {
    let mut out = vec![Vec::new(); line_count];
    for (k, s) in shifts.iter().enumerate() {
        if let (Some(slot), Ok(idx)) = (out.get_mut(s.under as usize), u32::try_from(k)) {
            slot.push(idx);
        }
    }
    out
}

/// Extracts real pitch slides (`Slide`) and per-player `(at, len)` note
/// durations (in real bars) from `score`.
fn score_gestures(
    score: &compose::pattern::score::Score,
    players: &[String],
    meter: f64,
) -> (Vec<Slide>, Vec<Vec<(f64, f32)>>) {
    use compose::pattern::score::{Part, Voiced};
    use synth::instruments::node::band::Band;
    let slots = crate::meter::slots_for(score, players);
    let mut slides = Vec::new();
    let mut durations: Vec<Vec<(f64, f32)>> = vec![Vec::new(); players.len()];
    let mut push_slide = |ink: u8, at: f64, len: f64, glide: compose::pattern::score::Glide| {
        let semis = glide.to() - glide.from();
        if semis.abs() < 0.5 || len <= 0.0 {
            return;
        }
        let from = (at + len * glide.start().to_f64()) / meter;
        let to = (at + len * glide.end().to_f64()) / meter;
        if to > from {
            slides.push(Slide {
                from,
                to,
                ink,
                semis,
            });
        }
    };
    for (pi, (_, part)) in score.parts().iter().enumerate() {
        let Some(slot) = slots.get(pi).copied().flatten() else {
            continue;
        };
        let Ok(ink) = u8::try_from(slot) else {
            continue;
        };
        let mut dur_slot = durations.get_mut(usize::from(slot));
        match part {
            Part::Guitars(g) => {
                for n in &g.notes {
                    let (at, len) = (n.at.to_f64(), n.len.to_f64());
                    if let Some(d) = dur_slot.as_deref_mut() {
                        d.push((at / meter, (len / meter) as f32));
                    }
                    if let Some(glide) = n.v.glide {
                        push_slide(ink, at, len, glide);
                    }
                }
            }
            Part::Pads(p) => {
                for n in &p.notes {
                    if let Some(d) = dur_slot.as_deref_mut() {
                        d.push((n.at.to_f64() / meter, (n.len.to_f64() / meter) as f32));
                    }
                }
            }
            Part::Wobble(w) => {
                for n in &w.notes {
                    if let Some(d) = dur_slot.as_deref_mut() {
                        d.push((n.at.to_f64() / meter, (n.len.to_f64() / meter) as f32));
                    }
                }
            }
            Part::Voiced { voice, .. } => {
                if let Some(d) = dur_slot {
                    for (at, len, _) in voice.placed() {
                        d.push((at.to_f64() / meter, (len.to_f64() / meter) as f32));
                    }
                }
                if let Some(band) = voice.any().downcast_ref::<Voiced<Band>>() {
                    for n in &band.notes {
                        if let Some(glide) = n.v.glide {
                            push_slide(ink, n.at.to_f64(), n.len.to_f64(), glide);
                        }
                    }
                }
            }
            Part::Kit(_) | Part::Tape { .. } => {}
        }
    }
    slides.sort_by(|a, b| a.from.total_cmp(&b.from));
    for d in &mut durations {
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    (slides, durations)
}

/// Looks up the real duration (bars) of a note of player `ink` starting at `at`.
fn note_duration(durations: &[Vec<(f64, f32)>], ink: usize, at: f64) -> f32 {
    let Some(list) = durations.get(ink) else {
        return 0.25;
    };
    let i = list.partition_point(|(t, _)| *t < at - 0.03);
    let mut best: Option<(f64, f32)> = None;
    for &(t, len) in list.get(i..).unwrap_or_default().iter().take(6) {
        let diff = (t - at).abs();
        if diff <= 0.04 {
            if best.is_none_or(|(bd, _)| diff < bd) {
                best = Some((diff, len));
            }
        } else if t > at + 0.04 {
            break;
        }
    }
    best.map_or(0.25, |(_, len)| len.max(0.05))
}
