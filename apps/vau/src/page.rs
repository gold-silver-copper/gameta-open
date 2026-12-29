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
    /// The bar it is given its row: those written at one bar all at once, so
    /// that none pushes another down as it is typed.
    pub laid: f64,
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

/// One token of a phrase version's rendered text, for token-level diffing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub row: u16,
    pub col: u16,
    pub is_string: bool,
}

/// A kept character mapping from old `(row, col)` to new `(row, col)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeptChar {
    pub ch: char,
    pub old_row: u16,
    pub old_col: u16,
    pub new_row: u16,
    pub new_col: u16,
    pub class: Class,
}

/// A deleted character from the old version (fades and falls out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoneChar {
    pub ch: char,
    pub row: u16,
    pub col: u16,
    pub class: Class,
}

/// An inserted character in the new version (types itself in).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewChar {
    pub ch: char,
    pub row: u16,
    pub col: u16,
    pub class: Class,
}

/// Precomputed token-level diff between two consecutive versions of a phrase.
#[derive(Clone, Debug, Default)]
pub struct VersionDiff {
    pub kept: Vec<KeptChar>,
    pub gone: Vec<GoneChar>,
    pub added: Vec<NewChar>,
}

/// Where a `(rewrite ...)` line that produced a phrase version stands:
/// `within == None` means on the page; `Some((phrase_idx, ver_idx))` means
/// inside another phrase version.
#[derive(Clone, Copy, Debug)]
pub struct RewriteSite {
    pub within: Option<(u32, u32)>,
    pub start: Pos,
    pub end: Pos,
}

/// One version of a living phrase (`versions[0]` is the initial text on the
/// page; `versions[1..]` are rewrites in chronological order).
#[derive(Clone, Debug)]
pub struct PhraseVersion {
    /// Index into `Piece.versions` (`None` for the initial page version).
    pub piece_version: Option<u32>,
    /// Real bar when this version is first in force (`0.0` for initial).
    pub from: f64,
    /// Real bar when the in-place rewrite animation into this version starts.
    pub anim_start: f64,
    /// Real bar when the in-place rewrite animation finishes (`<= from`).
    pub anim_end: f64,
    /// Rendered lines of the full phrase (including header/prefix/suffix).
    pub rows: Vec<Vec<char>>,
    /// Syntax class of each character in `rows`.
    pub class: Vec<Vec<Class>>,
    /// Player name spans `(from_col, to_col, ink)` on each row.
    pub names: Vec<Vec<(u32, u32, u8)>>,
    /// Sounding expressions inside this version (coordinates relative to `rows`).
    pub lits: Vec<Lit>,
    /// Step strings (`"..."`) inside this version (coordinates relative to `rows`).
    pub steps: Vec<Steps>,
    /// Child edit spans `(start, end)` inside `(then e1 e2 ...)` for lighting
    /// the edit now being made.
    pub rule_edits: Vec<(Pos, Pos)>,
    /// Where the `(rewrite ...)` line that produced this version stands.
    pub by_site: Option<RewriteSite>,
    /// Which phrase (if any) is named as the rule/edit in `said`.
    pub uses_rule: Option<u32>,
    /// Token-level diff from the previous version into this one (`None` for v0).
    pub diff: Option<VersionDiff>,
}

/// Musical role of a living phrase, used to prioritize what stays pinned when
/// vertical room is tight: tune first, then edited last, then drums, low end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhraseRole {
    Tune,
    Drums,
    LowEnd,
    Other,
}

/// A phrase on a self-writing page that rewrites in place and/or stays pinned.
#[derive(Clone, Debug)]
pub struct Phrase {
    #[cfg(test)]
    pub name: String,
    /// Original page lines `(first_line, last_line)` inclusive, replaced by this phrase.
    pub page_span: Option<(u32, u32)>,
    /// Whether this phrase acts as a rewrite rule (kept in view, edits lit).
    pub is_rule: bool,
    /// Whether this phrase belongs in the pinned top block (false for section phrases).
    pub pinned: bool,
    /// Musical role for tight-window pinning priority.
    pub role: PhraseRole,
    /// Primary player ink associated with this phrase.
    pub ink: Option<u8>,
    /// Chronological versions (`versions[0]` initial, `versions[1..]` rewrites).
    pub versions: Vec<PhraseVersion>,
}

impl Phrase {
    /// The version in force before version `v` (one of several written at the
    /// same bar is never heard).
    pub fn before(&self, v: usize) -> usize {
        let from = |k: usize| self.versions.get(k).map_or(0.0, |v| v.from);
        let mut k = v.saturating_sub(1);
        while k > 0 && (from(k) - from(v)).abs() < 1e-6 {
            k -= 1;
        }
        k
    }
}

/// One section of a song on the form timeline (in real bars).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub from: f64,
    pub to: f64,
    pub name: &'static str,
    pub role: compose::pattern::score::Role,
    /// How loud it is reckoned to be (LUFS).
    pub loud: f32,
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
    /// Living phrases on pages with `Piece.versions` (empty on classic pages).
    pub phrases: Vec<Phrase>,
    /// For each original page line `l`, `Some(phrase_idx)` if owned by a `Phrase`.
    pub line_phrase: Vec<Option<u32>>,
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
            phrases: Vec::new(),
            line_phrase: Vec::new(),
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

    /// Up to [`MOST_LIFTED`], as far as it falls by more than [`FALLS`]; and after
    /// [`AWAY`], or by its first loud section, it is as it is.
    fn lifted(&self, last: &Page, bar: f64) -> Option<(f32, f64)> {
        let loud = self
            .sections
            .iter()
            .map(|s| s.loud)
            .fold(f32::MIN, f32::max);
        let first = self.sections.iter().find(|s| s.loud > loud - NEARLY)?;
        let was = last
            .sections
            .iter()
            .find(|s| (s.from..s.to).contains(&bar))?;
        let falls = was.loud - self.sections.first()?.loud;
        let lift = (falls - FALLS).clamp(0.0, MOST_LIFTED);
        let bar = radio::Sheet::frames_per_bar(self) / f64::from(compose::pattern::lower::RATE);
        let until = first.from.min(AWAY / bar);
        (falls.is_finite() && lift > 0.0 && until > 0.0).then_some((lift, until))
    }
}

/// How far a song can fall from the last into its opening (dB) and nobody reaches for
/// the volume (a listener: 6 to 7 is natural, 10 is not), and the most that is taken
/// off a longer fall: the quiet is meant.
const FALLS: f32 = 7.0;
const MOST_LIFTED: f32 = 4.0;
/// Seconds a lift is there for at the most. (Whoever reaches for the volume does so as
/// the song begins; and of 84 lifts that stayed until the first loud section 60 had to
/// give way to a peak at once, and were heard to.)
const AWAY: f64 = 8.0;
/// A section this near the loudest of its song (dB) is a loud one.
const NEARLY: f32 = 3.0;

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
        // Register every player in first-heard order (including version lits),
        // and collect page-level lits here; version lits attach to `phrases`.
        for l in &piece.lit {
            let who_ink = ink(&mut players, l.who.as_ref());
            if l.version.is_some() {
                continue;
            }
            let start = Pos {
                line: l.line.saturating_sub(1),
                col: l.col.saturating_sub(1),
            };
            let Some(end) = read.end(start) else { continue };
            let depth = depth_at(&read, start);
            lits.push(Lit {
                from: l.from / meter,
                to: l.to / meter,
                start,
                end,
                depth,
                ink: who_ink,
            });
        }
        let known: HashSet<&str> = piece.page.lines().map(str::trim).collect();
        let has_versions = !piece.versions.is_empty();
        let on_page: Vec<_> = (piece.steps.iter())
            .filter(|s| s.version.is_none())
            .cloned()
            .collect();
        let mut shifts: Vec<Shift> = (on_page.iter())
            .filter_map(|s| shift(&read, &mut players, &known, s, meter))
            .collect();
        nest(&mut shifts);
        let caption_steps: Vec<_> = (on_page.iter())
            .filter(|s| !(has_versions && s.said.starts_with("(rewrite ")))
            .cloned()
            .collect();
        let mut short = captions(&read, &mut players, &caption_steps, meter);
        // (A cut in what a phrase has become is a cut all the same: it has its
        // place where that phrase stands on the page.)
        let later: Vec<_> = (piece.steps.iter())
            .filter(|s| s.said.starts_with("(on "))
            .filter_map(|s| {
                let v = piece.versions.get(s.version? as usize)?;
                (v.line > 0 && v.col > 0).then(|| compose::vau::Step {
                    line: v.line,
                    col: v.col,
                    ..s.clone()
                })
            })
            .collect();
        short.extend(captions(&read, &mut players, &later, meter));
        short.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut steps: Vec<Steps> = (read.strings().into_iter())
            .map(|(o, c)| Steps::of(&chars, &read, o, c))
            .filter(|s| !s.cells.is_empty())
            .collect();
        for s in &mut steps {
            let around = lits.iter().filter(|l| l.holds(s.pos()));
            s.depth = around.map(|l| l.depth).max();
        }
        let chart = &piece.score.chart;
        let sections = (chart.sections.iter().zip(&piece.score.loud))
            .map(|(s, loud)| Section {
                from: s.span.from().to_f64() / meter,
                to: s.span.to().to_f64() / meter,
                name: s.name,
                role: s.role,
                loud: *loud,
            })
            .collect();
        let chords = song_chords(&piece.chords, meter);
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
        let (phrases, line_phrase) = if has_versions {
            build_phrases(
                &chars,
                &read,
                piece,
                &mut players,
                &lits,
                meter,
                chart.bpm.get(),
            )
        } else {
            (Vec::new(), vec![None; line_count])
        };
        for lit in lead_into_lines(&phrases, &chars, &lits) {
            let at = lits.partition_point(|l| l.from <= lit.from);
            lits.insert(at, lit);
        }
        let phrase_widest = phrases
            .iter()
            .flat_map(|p| p.versions.iter())
            .flat_map(|v| v.rows.iter())
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .min(96);
        let widest = chars
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(phrase_widest)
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
            phrases,
            line_phrase,
        };
        page.lines = lines(chars, &read, &page.lits, &page.phrases);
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
        // Refresh player-name highlights inside phrase versions using final players list.
        for phrase in &mut page.phrases {
            for pv in &mut phrase.versions {
                pv.names = phrase_names(&pv.rows, &pv.class, &page.players);
                for lit in &mut pv.lits {
                    if lit.ink.is_none()
                        && let Some(row_names) = pv.names.get(lit.start.line as usize)
                    {
                        lit.ink = row_names
                            .iter()
                            .find(|(a, b, _)| (*a..*b).contains(&(lit.start.col + 1)))
                            .map(|n| n.2);
                    }
                }
            }
            if phrase.ink.is_none() {
                phrase.ink = phrase
                    .versions
                    .iter()
                    .flat_map(|v| v.lits.iter())
                    .find_map(|l| l.ink);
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
pub(crate) fn song_meter(text: &str) -> f64 {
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
fn lines(chars: Vec<Vec<char>>, read: &Read, lits: &[Lit], phrases: &[Phrase]) -> Vec<Line> {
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
    // (And a phrase when any version of it does: written over before it is ever
    // played as it stands here, it was not on the page until it was, if at all.)
    for phrase in phrases {
        let lits = phrase.versions.iter().flat_map(|v| &v.lits);
        let first = lits.map(|l| l.from).reduce(f64::min);
        let (Some(first), Some((from, to))) = (first, phrase.page_span) else {
            continue;
        };
        for l in from..=to {
            if let Some(line) = lines.get_mut(l as usize) {
                line.first = Some(line.first.map_or(first, |f| f.min(first)));
            }
        }
    }
    schedule(&mut lines);
    lines
}

/// When each line is written: a bar before it first sounds (the opening
/// as the song begins); a line that never sounds with the next one that
/// does. Lines written at one bar are written one after another, fast
/// enough to be done when they sound; those that sound before the rest could
/// be (a song's first) come before it.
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
        let (at_once, rest): (Vec<_>, Vec<_>) = batch
            .iter_mut()
            .partition(|l| l.first.is_some_and(|f| f < when + span));
        for line in at_once.into_iter().chain(rest) {
            line.laid = when;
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
pub(crate) fn song_chords(
    chords: &[compose::vau::ground::Chord],
    meter: f64,
) -> Vec<(f64, String)> {
    let mut raw: Vec<(f64, String)> = chords
        .iter()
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
    use compose::pattern::score::{Part, Rigged, Voiced};
    use synth::instruments::node::Eights;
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
        let dur_slot = durations.get_mut(usize::from(slot));
        match part {
            Part::Voiced { voice, .. } => {
                if let Some(d) = dur_slot {
                    for (at, len, _) in voice.placed() {
                        d.push((at.to_f64() / meter, (len.to_f64() / meter) as f32));
                    }
                }
                let any = voice.any();
                for n in any.downcast_ref::<Rigged>().iter().flat_map(|g| &g.notes) {
                    if let Some(glide) = n.v.glide {
                        push_slide(ink, n.at.to_f64(), n.len.to_f64(), glide);
                    }
                }
                let glides = (any.downcast_ref::<Voiced<Band>>())
                    .map(|b| &b.notes)
                    .or_else(|| any.downcast_ref::<Voiced<Eights>>().map(|b| &b.notes));
                for n in glides.into_iter().flatten() {
                    if let Some(glide) = n.v.glide {
                        push_slide(ink, n.at.to_f64(), n.len.to_f64(), glide);
                    }
                }
            }
            Part::Tape { .. } => {}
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

/// Metadata for a `(phrase name ...)` form found on the original page.
struct ScannedPhrase {
    name: String,
    open: Pos,
    close: Pos,
    body_open: Option<Pos>,
    body_head: Option<String>,
    /// If the body is a bare single word naming another phrase (e.g. `(phrase theme motif)`),
    /// that target phrase's name.
    alias_target: Option<String>,
}

/// A phrase's own rows of the page, without what else stands on them: moved to
/// where its line begins.
#[derive(Clone, Copy)]
struct Alone {
    open: Pos,
    close: Pos,
    /// How far its first row is moved to the left.
    by: u32,
}

impl Alone {
    fn of(chars: &[Vec<char>], phrase: &ScannedPhrase) -> Self {
        let line = chars.get(phrase.open.line as usize);
        let indent = line.map_or(0, |r| r.iter().take_while(|c| c.is_whitespace()).count());
        Self {
            open: phrase.open,
            close: phrase.close,
            by: phrase.open.col.saturating_sub(indent as u32),
        }
    }

    /// A place on the page in these rows.
    fn map(&self, p: Pos) -> Pos {
        let line = p.line.saturating_sub(self.open.line);
        let by = if line == 0 { self.by } else { 0 };
        Pos {
            line,
            col: p.col.saturating_sub(by),
        }
    }

    fn rows(&self, chars: &[Vec<char>]) -> Vec<Vec<char>> {
        let (a, b) = (self.open.line as usize, self.close.line as usize);
        let own = chars.get(a..=b.min(chars.len().saturating_sub(1)));
        let mut rows = own.unwrap_or(&[]).to_vec();
        if let Some(last) = rows.last_mut() {
            last.truncate((self.close.col as usize).saturating_add(1));
        }
        if let Some(first) = rows.first_mut() {
            let to = (self.open.col as usize).min(first.len());
            first.drain(to - (self.by as usize).min(to)..to);
        }
        rows
    }
}

/// Scans top-level `(phrase name ...)` forms on the page.
fn scan_page_phrases(chars: &[Vec<char>], read: &Read) -> Vec<ScannedPhrase> {
    let mut out = Vec::new();
    for (l, line) in chars.iter().enumerate() {
        for (c, _) in line.iter().enumerate() {
            let open = Pos {
                line: l as u32,
                col: c as u32,
            };
            if read.class(open) != Some(Class::Open) || depth_at(read, open) > 1 {
                continue;
            }
            if word_at(chars, open.line, open.col + 1) != Some("phrase") {
                continue;
            }
            let Some(close) = read.end(open) else {
                continue;
            };
            let mut cursor = Pos {
                line: open.line,
                col: open.col + 1 + "phrase".len() as u32,
            };
            let Some((name_pos, name)) = next_word(chars, read, cursor, close) else {
                continue;
            };
            cursor = Pos {
                line: name_pos.line,
                col: name_pos.col + name.chars().count() as u32,
            };
            let body_open = next_form(chars, read, cursor, close);
            let body_head = body_open.and_then(|p| {
                if read.class(p) == Some(Class::Open) {
                    word_at(chars, p.line, p.col + 1).map(str::to_owned)
                } else {
                    word_at(chars, p.line, p.col).map(str::to_owned)
                }
            });
            let alias_target = body_open.and_then(|p| {
                if read.class(p) != Some(Class::Word) {
                    return None;
                }
                let (_, word) = next_word(chars, read, p, close)?;
                let after = Pos {
                    line: p.line,
                    col: p.col + word.chars().count() as u32,
                };
                next_form(chars, read, after, close)
                    .is_none()
                    .then_some(word)
            });
            out.push(ScannedPhrase {
                name,
                open,
                close,
                body_open,
                body_head,
                alias_target,
            });
        }
    }
    out
}

fn word_at(chars: &[Vec<char>], line: u32, col: u32) -> Option<&str> {
    let row = chars.get(line as usize)?;
    let rest = row.get(col as usize..)?;
    let len = rest
        .iter()
        .take_while(|ch| !ch.is_whitespace() && !matches!(**ch, '(' | ')' | '"' | ';'))
        .count();
    if len == 0 {
        return None;
    }
    // Only ASCII slices can be returned as `&str` without allocation, so we
    // check specific ASCII head words directly.
    let s: String = rest.iter().take(len).collect();
    match s.as_str() {
        "phrase" => Some("phrase"),
        "then" => Some("then"),
        "section" => Some("section"),
        "tune" => Some("tune"),
        "grid" => Some("grid"),
        "pulse" => Some("pulse"),
        "chords" => Some("chords"),
        _ => None,
    }
}

fn next_word(chars: &[Vec<char>], read: &Read, from: Pos, limit: Pos) -> Option<(Pos, String)> {
    let p = next_form(chars, read, from, limit)?;
    if read.class(p) != Some(Class::Word) {
        return None;
    }
    let row = chars.get(p.line as usize)?;
    let word: String = row
        .iter()
        .skip(p.col as usize)
        .take_while(|ch| !ch.is_whitespace() && !matches!(**ch, '(' | ')' | '"' | ';'))
        .collect();
    (!word.is_empty()).then_some((p, word))
}

fn next_form(chars: &[Vec<char>], read: &Read, from: Pos, limit: Pos) -> Option<Pos> {
    for l in from.line..=limit.line {
        let Some(row) = chars.get(l as usize) else {
            continue;
        };
        let c0 = if l == from.line { from.col as usize } else { 0 };
        let c1 = if l == limit.line {
            (limit.col as usize).min(row.len())
        } else {
            row.len()
        };
        for c in c0..c1 {
            let p = Pos {
                line: l,
                col: c as u32,
            };
            match read.class(p) {
                Some(Class::Space | Class::Remark) => continue,
                Some(Class::Open | Class::Word | Class::Quote) => return Some(p),
                _ => return None,
            }
        }
    }
    None
}

/// Extracts word names referenced as edits in `(rewrite target edit...)`.
fn parse_rewrite_edits(said: &str) -> Vec<String> {
    let Ok(nodes) = compose::vau::read::read("said", said) else {
        return Vec::new();
    };
    let Some(list) = nodes.first().and_then(|n| n.list()) else {
        return Vec::new();
    };
    if list.len() < 3 || list.first().and_then(|n| n.word()) != Some("rewrite") {
        return Vec::new();
    }
    list.get(2..)
        .unwrap_or_default()
        .iter()
        .filter_map(|n| n.word().map(str::to_owned))
        .collect()
}

/// Extracts child edit spans `(start, end)` inside a rule body `(then e1 e2 ...)`.
fn extract_rule_edits(chars: &[Vec<char>], read: &Read, body_pos: Pos) -> Vec<(Pos, Pos)> {
    let Some(body_end) = read.end(body_pos) else {
        return Vec::new();
    };
    if read.class(body_pos) == Some(Class::Open)
        && word_at(chars, body_pos.line, body_pos.col + 1) == Some("then")
    {
        let mut out = Vec::new();
        let mut cursor = Pos {
            line: body_pos.line,
            col: body_pos.col + 1 + "then".len() as u32,
        };
        while let Some(child) = next_form(chars, read, cursor, body_end) {
            let Some(end) = read.end(child) else {
                break;
            };
            out.push((child, end));
            cursor = Pos {
                line: end.line,
                col: end.col + 1,
            };
            if cursor >= body_end {
                break;
            }
        }
        return out;
    }
    vec![(body_pos, body_end)]
}

/// Player name highlights on every row of a phrase version.
fn phrase_names(
    rows: &[Vec<char>],
    classes: &[Vec<Class>],
    players: &[String],
) -> Vec<Vec<(u32, u32, u8)>> {
    rows.iter()
        .zip(classes)
        .map(|(chars, class)| {
            let mut out = Vec::new();
            for (c, k) in class.iter().enumerate() {
                if *k != Class::Open {
                    continue;
                }
                let from = c + 1;
                let len = chars
                    .iter()
                    .skip(from)
                    .take_while(|ch| !ch.is_whitespace() && **ch != '(' && **ch != ')')
                    .count();
                let name: String = chars.iter().skip(from).take(len).collect();
                if let Some(k) = players.iter().position(|p| *p == name)
                    && let Ok(k) = u8::try_from(k)
                {
                    out.push((from as u32, (from + len) as u32, k));
                }
            }
            out
        })
        .collect()
}

/// Coordinate mapping from raw `Version.text` (0-based) into a `PhraseVersion`'s rendered rows.
#[derive(Clone, Copy)]
struct VersionLayout {
    header_len: u32,
    prefix_len: u32,
    cont_indent: u32,
}

impl VersionLayout {
    fn map(&self, p: Pos) -> Pos {
        let col_off = if p.line == 0 {
            self.prefix_len
        } else {
            self.cont_indent
        };
        Pos {
            line: self.header_len + p.line,
            col: p.col + col_off,
        }
    }
}

/// Builds all living phrases, their versions, version lits/steps, rule edits,
/// rewrite timings, and precomputed token-level diffs.
fn build_phrases(
    chars: &[Vec<char>],
    read: &Read,
    piece: &Piece,
    players: &mut Vec<String>,
    page_lits: &[Lit],
    meter: f64,
    bpm: f64,
) -> (Vec<Phrase>, Vec<Option<u32>>) {
    let scanned = scan_page_phrases(chars, read);
    let mut rule_names: HashSet<String> = HashSet::new();
    let mut rewritten_names: HashSet<String> = HashSet::new();
    for v in &piece.versions {
        rewritten_names.insert(v.phrase.clone());
        for edit_name in parse_rewrite_edits(&v.said) {
            rule_names.insert(edit_name);
        }
    }

    struct Draft {
        name: String,
        page_span: Option<(u32, u32)>,
        /// Page line span whose source & lits stand in for v0 (resolving bare
        /// aliases like `(phrase theme motif)` to `motif`'s actual notes, or
        /// `None` to hide secondary idle aliases like `(phrase shadow motif)`
        /// until their first rewrite).
        v0_span: Option<Alone>,
        header_lines: Vec<Vec<char>>,
        prefix: Vec<char>,
        suffix: Vec<char>,
        cont_indent: usize,
        body_pos_v0: Option<Pos>,
        is_rule: bool,
        pinned: bool,
        /// Piece version indices belonging to this phrase, in time order.
        ver_indices: Vec<usize>,
    }

    let mut drafts: Vec<Draft> = Vec::new();
    let mut name_to_draft: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let scanned_by_name: std::collections::HashMap<&str, &ScannedPhrase> =
        scanned.iter().map(|sp| (sp.name.as_str(), sp)).collect();
    let mut claimed_alias_targets: HashSet<String> = HashSet::new();

    // 1. Add scanned page phrases that are rewritten or referenced as a rule.
    for sp in &scanned {
        let is_rewritten = rewritten_names.contains(&sp.name);
        let is_rule = rule_names.contains(&sp.name)
            || sp.name == "rule"
            || sp.body_head.as_deref() == Some("then");
        // (One that stays as it is, on a line of one that does not, is shown as
        // that one is: the line itself no longer is.)
        let beside = |o: &ScannedPhrase| {
            let moves = rewritten_names.contains(&o.name)
                || rule_names.contains(&o.name)
                || o.name == "rule"
                || o.body_head.as_deref() == Some("then");
            moves && o.open.line <= sp.close.line && sp.open.line <= o.close.line
        };
        let named = |o: &ScannedPhrase| o.alias_target.as_deref() == Some(sp.name.as_str());
        let left_out = scanned.iter().any(beside) && !scanned.iter().any(named);
        if !is_rewritten && !is_rule && !left_out {
            continue;
        }
        // Resolve bare alias phrases like `(phrase theme motif)` to the real
        // notes of `motif` on v0; hide duplicate/idle aliases like
        // `(phrase shadow motif)` until they rewrite into their own notes.
        let v0_span = if let Some(target_name) = sp.alias_target.as_deref() {
            let mut cur = target_name;
            let mut resolved: Option<&ScannedPhrase> = None;
            for _ in 0..4 {
                let Some(&cand) = scanned_by_name.get(cur) else {
                    break;
                };
                if let Some(next) = cand.alias_target.as_deref() {
                    cur = next;
                } else {
                    resolved = Some(cand);
                    break;
                }
            }
            match resolved {
                Some(target)
                    if !rewritten_names.contains(&target.name)
                        && claimed_alias_targets.insert(target.name.clone()) =>
                {
                    Some(Alone::of(chars, target))
                }
                Some(_) => None,
                None => Some(Alone::of(chars, sp)),
            }
        } else {
            Some(Alone::of(chars, sp))
        };
        let alone = Alone::of(chars, sp);
        // Check if any piece.version points to a specific body_start for this phrase.
        let v_site = piece
            .versions
            .iter()
            .find(|v| v.phrase == sp.name && v.line > 0 && v.col > 0)
            .map(|v| Pos {
                line: v.line.saturating_sub(1),
                col: v.col.saturating_sub(1),
            });
        let (header_lines, prefix, suffix, cont_indent, body_pos_v0) = match v_site.or(sp.body_open)
        {
            Some(bs) if bs == sp.open => {
                // Multi-expression phrase where version site points to `(phrase ...)`.
                let indent = " ".repeat(sp.open.col as usize);
                let pref: Vec<char> = format!("{indent}(phrase {} ", sp.name).chars().collect();
                let ci = sp.open.col as usize + 2;
                let body_v0 = sp.body_open.map(|b| alone.map(b));
                (Vec::new(), pref, vec![')'], ci, body_v0)
            }
            Some(bs) => {
                let be = read.end(bs).unwrap_or(bs);
                // (Its own rows: what stands beside it on them is not its.)
                let rows = alone.rows(chars);
                let (b, e) = (alone.map(bs), alone.map(be));
                let header: Vec<Vec<char>> = rows.get(..b.line as usize).unwrap_or(&[]).to_vec();
                let pref: Vec<char> = (rows.get(b.line as usize))
                    .and_then(|r| r.get(..b.col as usize))
                    .unwrap_or(&[])
                    .to_vec();
                let suff: Vec<char> = (rows.get(e.line as usize))
                    .and_then(|r| r.get(e.col as usize + 1..))
                    .unwrap_or(&[])
                    .to_vec();
                let pref_spaces = pref.iter().all(|c| c.is_whitespace());
                let pref_indent = pref.iter().take_while(|c| c.is_whitespace()).count();
                let ci = if pref_spaces {
                    pref.len()
                } else {
                    pref_indent + 2
                };
                (header, pref, suff, ci, Some(b))
            }
            None => {
                let indent = " ".repeat(sp.open.col as usize);
                let pref: Vec<char> = format!("{indent}(phrase {} ", sp.name).chars().collect();
                (Vec::new(), pref, vec![')'], sp.open.col as usize + 2, None)
            }
        };
        let pinned = sp.body_head.as_deref() != Some("section");
        let idx = drafts.len();
        name_to_draft.insert(sp.name.clone(), idx);
        drafts.push(Draft {
            name: sp.name.clone(),
            page_span: Some((sp.open.line, sp.close.line)),
            v0_span,
            header_lines,
            prefix,
            suffix,
            cont_indent,
            body_pos_v0,
            is_rule,
            pinned,
            ver_indices: Vec::new(),
        });
    }

    // 2. Add any rewritten phrase not found as a top-level `(phrase ...)` on the page.
    for (vi, v) in piece.versions.iter().enumerate() {
        let idx = if let Some(&existing) = name_to_draft.get(&v.phrase) {
            existing
        } else {
            let (page_span, prefix, suffix, cont_indent, body_pos_v0) = if v.line > 0 && v.col > 0 {
                let bs = Pos {
                    line: v.line.saturating_sub(1),
                    col: v.col.saturating_sub(1),
                };
                let be = read.end(bs).unwrap_or(bs);
                let pref: Vec<char> = chars
                    .get(bs.line as usize)
                    .and_then(|r| r.get(..bs.col as usize))
                    .unwrap_or(&[])
                    .to_vec();
                let suff: Vec<char> = chars
                    .get(be.line as usize)
                    .and_then(|r| r.get(be.col as usize + 1..))
                    .unwrap_or(&[])
                    .to_vec();
                let pref_indent = pref.iter().take_while(|c| c.is_whitespace()).count();
                let ci = if pref.iter().all(|c| c.is_whitespace()) {
                    pref.len()
                } else {
                    pref_indent + 2
                };
                (
                    Some((bs.line, be.line)),
                    pref,
                    suff,
                    ci,
                    Some(Pos {
                        line: 0,
                        col: bs.col,
                    }),
                )
            } else {
                let pref: Vec<char> = format!("(phrase {} ", v.phrase).chars().collect();
                (None, pref, vec![')'], 2, None)
            };
            let is_rule = rule_names.contains(&v.phrase)
                || v.phrase == "rule"
                || v.text.trim_start().starts_with("(then ");
            let pinned = !v.text.trim_start().starts_with("(section ");
            let i = drafts.len();
            name_to_draft.insert(v.phrase.clone(), i);
            drafts.push(Draft {
                name: v.phrase.clone(),
                page_span,
                // (Not a phrase the page opens: its lines, whole.)
                v0_span: page_span.map(|(a, b)| Alone {
                    open: Pos { line: a, col: 0 },
                    close: Pos {
                        line: b,
                        col: u32::MAX,
                    },
                    by: 0,
                }),
                header_lines: Vec::new(),
                prefix,
                suffix,
                cont_indent,
                body_pos_v0,
                is_rule,
                pinned,
                ver_indices: Vec::new(),
            });
            i
        };
        if let Some(d) = drafts.get_mut(idx) {
            d.ver_indices.push(vi);
        }
    }

    // Sort drafts in stable page order (book-only phrases last).
    drafts.sort_by_key(|d| d.page_span.map_or(u32::MAX, |s| s.0));
    let mut phrase_by_name: std::collections::HashMap<String, u32> =
        std::collections::HashMap::new();
    let mut line_phrase = vec![None; chars.len()];
    for (pi, d) in drafts.iter().enumerate() {
        let p_u32 = pi as u32;
        phrase_by_name.insert(d.name.clone(), p_u32);
        let shown = d.v0_span.map(|s| (s.open.line, s.close.line));
        for (a, b) in [d.page_span, shown].into_iter().flatten() {
            for slot in line_phrase
                .iter_mut()
                .take((b as usize + 1).min(chars.len()))
                .skip(a as usize)
            {
                if slot.is_none() {
                    *slot = Some(p_u32);
                }
            }
        }
    }

    // 3. Build versions for each phrase and record mapping from Piece.versions index.
    let mut piece_ver_map: Vec<Option<(u32, u32, VersionLayout)>> =
        vec![None; piece.versions.len()];
    let mut raw_reads: Vec<Option<Read>> = vec![None; piece.versions.len()];
    let mut phrases: Vec<Phrase> = Vec::with_capacity(drafts.len());

    // Pre-group piece.lit by version index for O(1) lookup per version.
    let mut lits_by_ver: Vec<Vec<&compose::vau::Lit>> = vec![Vec::new(); piece.versions.len()];
    for l in &piece.lit {
        if let Some(vi) = l.version
            && let Some(bucket) = lits_by_ver.get_mut(vi as usize)
        {
            bucket.push(l);
        }
    }

    for (pi, d) in drafts.iter().enumerate() {
        let mut versions: Vec<PhraseVersion> = Vec::with_capacity(1 + d.ver_indices.len());

        // Version 0: initial text extracted from the page (or resolved alias
        // target's notes; empty for book-only or secondary idle aliases).
        let v0_rows: Vec<Vec<char>> = match d.v0_span {
            Some(alone) => alone.rows(chars),
            None => Vec::new(),
        };
        let v0_read = Read::of(&v0_rows);
        let mut v0_lits = Vec::new();
        if let Some(alone) = d.v0_span {
            for l in page_lits {
                if l.start >= alone.open && l.end <= alone.close {
                    let start = alone.map(l.start);
                    let end = alone.map(l.end);
                    v0_lits.push(Lit {
                        from: l.from,
                        to: l.to,
                        start,
                        end,
                        depth: depth_at(&v0_read, start),
                        ink: l.ink,
                    });
                }
            }
        }
        v0_lits.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut v0_steps: Vec<Steps> = v0_read
            .strings()
            .into_iter()
            .map(|(o, c)| Steps::of(&v0_rows, &v0_read, o, c))
            .filter(|s| !s.cells.is_empty())
            .collect();
        for s in &mut v0_steps {
            s.depth = v0_lits
                .iter()
                .filter(|l| l.holds(s.pos()))
                .map(|l| l.depth)
                .max();
        }
        let v0_rule_edits = d
            .body_pos_v0
            .map(|bp| extract_rule_edits(&v0_rows, &v0_read, bp))
            .unwrap_or_default();
        versions.push(PhraseVersion {
            piece_version: None,
            from: 0.0,
            anim_start: 0.0,
            anim_end: 0.0,
            rows: v0_rows,
            class: v0_read.class,
            names: Vec::new(),
            lits: v0_lits,
            steps: v0_steps,
            rule_edits: v0_rule_edits,
            by_site: None,
            uses_rule: None,
            diff: None,
        });

        // Versions 1..: each rewrite from `piece.versions`.
        for &vi in &d.ver_indices {
            let Some(v) = piece.versions.get(vi) else {
                continue;
            };
            let raw_lines: Vec<Vec<char>> = v.text.lines().map(|l| l.chars().collect()).collect();
            let raw_read = Read::of(&raw_lines);
            let layout = VersionLayout {
                header_len: d.header_lines.len() as u32,
                prefix_len: d.prefix.len() as u32,
                cont_indent: d.cont_indent as u32,
            };
            let mut rows: Vec<Vec<char>> = d.header_lines.clone();
            if raw_lines.is_empty() {
                let mut row = d.prefix.clone();
                row.extend_from_slice(&d.suffix);
                rows.push(row);
            } else {
                for (ri, raw_row) in raw_lines.iter().enumerate() {
                    let mut row = if ri == 0 {
                        d.prefix.clone()
                    } else {
                        vec![' '; d.cont_indent]
                    };
                    row.extend_from_slice(raw_row);
                    if ri + 1 == raw_lines.len() {
                        row.extend_from_slice(&d.suffix);
                    }
                    rows.push(row);
                }
            }
            let full_read = Read::of(&rows);
            let mut vlits = Vec::new();
            if let Some(raw_lits) = lits_by_ver.get(vi) {
                for l in raw_lits {
                    let v_start = Pos {
                        line: l.line.saturating_sub(1),
                        col: l.col.saturating_sub(1),
                    };
                    let Some(v_end) = raw_read.end(v_start) else {
                        continue;
                    };
                    let start = layout.map(v_start);
                    let end = layout.map(v_end);
                    let depth = depth_at(&full_read, start);
                    let who_ink = ink(players, l.who.as_ref());
                    vlits.push(Lit {
                        from: l.from / meter,
                        to: l.to / meter,
                        start,
                        end,
                        depth,
                        ink: who_ink,
                    });
                }
            }
            vlits.sort_by(|a, b| a.from.total_cmp(&b.from));
            let mut vsteps: Vec<Steps> = full_read
                .strings()
                .into_iter()
                .map(|(o, c)| Steps::of(&rows, &full_read, o, c))
                .filter(|s| !s.cells.is_empty())
                .collect();
            for s in &mut vsteps {
                s.depth = vlits
                    .iter()
                    .filter(|l| l.holds(s.pos()))
                    .map(|l| l.depth)
                    .max();
            }
            let body_pos = layout.map(Pos { line: 0, col: 0 });
            let rule_edits = extract_rule_edits(&rows, &full_read, body_pos);
            let uses_rule = parse_rewrite_edits(&v.said)
                .into_iter()
                .find_map(|edit_name| phrase_by_name.get(&edit_name).copied());
            let local_ver = versions.len() as u32;
            if let Some(slot) = piece_ver_map.get_mut(vi) {
                *slot = Some((pi as u32, local_ver, layout));
            }
            if let Some(slot) = raw_reads.get_mut(vi) {
                *slot = Some(raw_read);
            }
            let from = v.from / meter;
            versions.push(PhraseVersion {
                piece_version: Some(vi as u32),
                from,
                anim_start: from,
                anim_end: from,
                rows,
                class: full_read.class,
                names: Vec::new(),
                lits: vlits,
                steps: vsteps,
                rule_edits,
                by_site: None,
                uses_rule,
                diff: None,
            });
        }

        let primary_ink = versions
            .iter()
            .flat_map(|v| v.lits.iter())
            .find_map(|l| l.ink);
        let role = classify_phrase_role(&d.name, &versions);
        phrases.push(Phrase {
            #[cfg(test)]
            name: d.name.clone(),
            page_span: d.page_span,
            is_rule: d.is_rule,
            pinned: d.pinned,
            role,
            ink: primary_ink,
            versions,
        });
    }

    for phrase in &mut phrases {
        carry_lits(phrase);
    }
    lead_in(&mut phrases, chars, page_lits);

    // 4. Resolve `by_site`, compute rewrite timings (with rule-first stagger), and precompute diffs.
    let bar_secs = (240.0 * meter / bpm.max(1.0)).max(0.01);
    // (By the second, in short bars too: at 0.9 of a bar of 3/4 the page moved, and
    // moved back at the edit, within one.)
    let lead = (1.2 / bar_secs).clamp(0.45, 1.5);

    // Collect timestamps where a rule phrase rewrites, so simultaneous target rewrites stagger cleanly.
    let mut rule_rewrite_bars: Vec<f64> = Vec::new();
    for p in &phrases {
        if p.is_rule {
            for pv in p.versions.iter().skip(1) {
                rule_rewrite_bars.push(pv.from);
            }
        }
    }

    for phrase in &mut phrases {
        let is_rule = phrase.is_rule;
        for vi in 1..phrase.versions.len() {
            let Some((pv_idx, from)) = phrase
                .versions
                .get(vi)
                .map(|v| (v.piece_version.map(|k| k as usize), v.from))
            else {
                continue;
            };
            let by_site = pv_idx.and_then(|k| {
                let v = piece.versions.get(k)?;
                if v.by.0 == 0 || v.by.1 == 0 {
                    return None;
                }
                let raw_start = Pos {
                    line: v.by.0.saturating_sub(1),
                    col: v.by.1.saturating_sub(1),
                };
                match v.within {
                    None => {
                        let end = read.end(raw_start).unwrap_or(raw_start);
                        Some(RewriteSite {
                            within: None,
                            start: raw_start,
                            end,
                        })
                    }
                    Some(w) => {
                        let (parent_p, parent_v, layout) =
                            piece_ver_map.get(w as usize)?.as_ref()?;
                        let raw_end = raw_reads
                            .get(w as usize)
                            .and_then(|r| r.as_ref())
                            .and_then(|r| r.end(raw_start))
                            .unwrap_or(raw_start);
                        Some(RewriteSite {
                            within: Some((*parent_p, *parent_v)),
                            start: layout.map(raw_start),
                            end: layout.map(raw_end),
                        })
                    }
                }
            });
            let prev_from = phrase.versions.get(vi - 1).map_or(0.0, |v| v.from);
            let next_same = phrase
                .versions
                .get(vi + 1)
                .is_some_and(|n| (n.from - from).abs() < 1e-6);
            let (anim_start, anim_end) = if from <= prev_from + 1e-6 || next_same {
                (from, from)
            } else {
                let shares_with_rule = rule_rewrite_bars.iter().any(|&rb| (rb - from).abs() < 1e-6);
                let (s, e) = if is_rule {
                    // Rule finishes slightly ahead so its new edit is visible as targets morph.
                    (
                        (from - lead).max(prev_from),
                        (from - 0.28 * lead).max(prev_from),
                    )
                } else if shares_with_rule {
                    ((from - 0.78 * lead).max(prev_from), from)
                } else {
                    ((from - lead).max(prev_from), from)
                };
                (s.max(0.0), e.max(s).min(from))
            };
            // Diff against the last version strictly before this timestamp (handles same-bar chains).
            let prev_i = phrase.before(vi);
            let diff = match (phrase.versions.get(prev_i), phrase.versions.get(vi)) {
                (Some(prev_v), Some(cur_v)) => Some(diff_versions(
                    &prev_v.rows,
                    &prev_v.class,
                    &cur_v.rows,
                    &cur_v.class,
                )),
                _ => None,
            };
            if let Some(cur) = phrase.versions.get_mut(vi) {
                cur.by_site = by_site;
                cur.anim_start = anim_start;
                cur.anim_end = anim_end;
                cur.diff = diff;
            }
        }
    }

    (phrases, line_phrase)
}

/// Every expression of `rows`: what it says (its line ends as spaces), and
/// from where to where, in the order they open.
fn expressions(rows: &[Vec<char>]) -> Vec<(String, Pos, Pos)> {
    let read = Read::of(rows);
    let mut out = Vec::new();
    for (l, row) in rows.iter().enumerate() {
        for c in 0..row.len() {
            let start = Pos {
                line: l as u32,
                col: c as u32,
            };
            if read.class(start) != Some(Class::Open) {
                continue;
            }
            let Some(end) = read.end(start) else {
                continue;
            };
            let mut said = String::new();
            for k in start.line..=end.line {
                let Some(row) = rows.get(k as usize) else {
                    continue;
                };
                let from = if k == start.line {
                    start.col as usize
                } else {
                    0
                };
                let to = match k == end.line {
                    true => (end.col as usize + 1).min(row.len()),
                    false => row.len(),
                };
                said.extend(row.get(from..to).unwrap_or_default());
                said.push(' ');
            }
            let said: Vec<&str> = said.split_whitespace().collect();
            out.push((said.join(" "), start, end));
        }
    }
    out
}

/// What a rewriting leaves as it was goes on sounding from where it was first
/// written: it is lit where the same expression stands in the version now in
/// force (the k-th of those that say the same as the k-th).
fn carry_lits(phrase: &mut Phrase) {
    for v in 1..phrase.versions.len() {
        let before = phrase.before(v);
        let (Some(old), Some(new)) = (phrase.versions.get(before), phrase.versions.get(v)) else {
            continue;
        };
        let still = |l: &&Lit| l.to > new.from + 1e-6;
        if !old.lits.iter().any(|l| still(&l)) {
            continue;
        }
        let (was, now) = (expressions(&old.rows), expressions(&new.rows));
        let read = Read::of(&new.rows);
        let mut carried = Vec::new();
        for l in old.lits.iter().filter(still) {
            let Some(at) = was.iter().position(|e| e.1 == l.start) else {
                continue;
            };
            let Some((said, ..)) = was.get(at) else {
                continue;
            };
            let nth = was.iter().take(at).filter(|e| e.0 == *said).count();
            let same: Vec<_> = now.iter().filter(|e| e.0 == *said).collect();
            let Some((_, start, end)) = same.get(nth).or(same.last()) else {
                continue;
            };
            let own =
                |o: &Lit| (o.start, o.ink) == (*start, l.ink) && o.from < l.to && l.from < o.to;
            if !new.lits.iter().any(own) {
                carried.push(Lit {
                    from: l.from.max(new.from),
                    to: l.to,
                    start: *start,
                    end: *end,
                    depth: depth_at(&read, *start),
                    ink: l.ink,
                });
            }
        }
        if carried.is_empty() {
            continue;
        }
        if let Some(new) = phrase.versions.get_mut(v) {
            new.lits.extend(carried);
            new.lits.sort_by(|a, b| a.from.total_cmp(&b.from));
            for s in &mut new.steps {
                let around = new.lits.iter().filter(|l| l.holds(s.pos()));
                s.depth = around.map(|l| l.depth).max();
            }
        }
    }
}

/// The scene that comes after the seam `lit` stands on, if it does on one.
fn seam_into(page: &[Vec<char>], lit: &Lit) -> Option<String> {
    let line = page.get(lit.start.line as usize)?;
    let said: String = line.iter().skip(lit.start.col as usize).collect();
    let mut words = said.split_whitespace();
    let seam = words.next() == Some("(seam");
    words.nth(1).filter(|_| seam).map(str::to_owned)
}

/// The same ([`lead_in`]) of a scene that is never written over, and so is no phrase
/// that lives but lines of the page: who is lit there besides.
fn lead_into_lines(phrases: &[Phrase], page: &[Vec<char>], lits: &[Lit]) -> Vec<Lit> {
    let head = |line: &Vec<char>| -> Option<String> {
        let said: String = line.iter().collect();
        let mut words = said.split_whitespace();
        (words.next() == Some("(phrase")).then(|| words.next().map(str::to_owned))?
    };
    let heads: Vec<(usize, String)> = (page.iter().enumerate())
        .filter_map(|(l, line)| Some((l, head(line)?)))
        .collect();
    let lives = |l: usize| {
        let on = |(a, b): (u32, u32)| (a as usize..=b as usize).contains(&l);
        phrases.iter().any(|p| p.page_span.is_some_and(on))
    };
    let mut out = Vec::new();
    for lit in lits.iter().filter(|l| l.ink.is_some()) {
        let Some(coming) = seam_into(page, lit) else {
            continue;
        };
        let Some(at) = heads.iter().position(|h| h.1 == coming) else {
            continue;
        };
        let Some(&(first, _)) = heads.get(at).filter(|h| !lives(h.0)) else {
            continue;
        };
        let next = heads.get(at + 1).map_or(page.len(), |h| h.0);
        let here = |l: &&Lit| (first..next).contains(&(l.start.line as usize)) && l.ink == lit.ink;
        let far = |l: &&Lit| (l.from - lit.to).abs();
        let own = lits.iter().filter(here);
        let own = own.min_by(|a, b| far(a).total_cmp(&far(b)).then(b.depth.cmp(&a.depth)));
        let (start, end, depth) = own.map_or_else(
            || {
                let line = first as u32;
                let end = page.get(first).map_or(0, |l| l.len().saturating_sub(1)) as u32;
                (Pos { line, col: 0 }, Pos { line, col: end }, 1)
            },
            |l| (l.start, l.end, l.depth),
        );
        out.push(Lit {
            start,
            end,
            depth,
            ..lit.clone()
        });
    }
    out
}

/// Who plays out of a seam, `(seam climb drop (upbeat 2 lead))`, leads into the
/// scene that comes, or rings on into it: they are lit there too, where they will
/// begin, or at its head if they have no line in it (yet, or any more).
fn lead_in(phrases: &mut [Phrase], page: &[Vec<char>], lits: &[Lit]) {
    for lit in lits.iter().filter(|l| l.ink.is_some()) {
        let Some(coming) = seam_into(page, lit) else {
            continue;
        };
        let called = |p: &&mut Phrase| {
            // (One that is written on the way has nothing in its first.)
            let head = p.versions.iter().find_map(|v| v.rows.first());
            let head: String = head.into_iter().flatten().collect();
            let mut words = head.split_whitespace();
            words.next() == Some("(phrase") && words.next() == Some(&coming)
        };
        let Some(scene) = phrases.iter_mut().find(called) else {
            continue;
        };
        let then = scene.versions.iter().rposition(|v| v.from <= lit.to + 1e-6);
        let Some(then) = then else { continue };
        // (Until it is written, what stands there is what it was before.)
        let before = Some(scene.before(then)).filter(|v| *v != then);
        for v in std::iter::once(then).chain(before) {
            let Some(v) = scene.versions.get_mut(v) else {
                continue;
            };
            let inner = |l: &&Lit| {
                let within = |o: &Lit| o.depth > l.depth && l.holds(o.start);
                l.ink == lit.ink && !v.lits.iter().any(within)
            };
            let far = |l: &&Lit| (l.from - lit.to).abs();
            let begins = v.lits.iter().filter(inner);
            let begins = begins.min_by(|a, b| far(a).total_cmp(&far(b))).cloned();
            if v.rows.is_empty() {
                continue;
            }
            let head = || {
                let end = v.rows.first().map_or(0, |r| r.len().saturating_sub(1)) as u32;
                let (start, end) = (Pos { line: 0, col: 0 }, Pos { line: 0, col: end });
                Lit {
                    start,
                    end,
                    depth: 1,
                    ..lit.clone()
                }
            };
            let mut begins = begins.unwrap_or_else(head);
            (begins.from, begins.to) = (lit.from, lit.to);
            let at = v.lits.partition_point(|l| l.from <= begins.from);
            v.lits.insert(at, begins);
        }
    }
}

/// Classifies a living phrase's musical role for tight-window pinning priority.
fn classify_phrase_role(name: &str, versions: &[PhraseVersion]) -> PhraseRole {
    let mut has_tune = false;
    let mut has_drums = false;
    let mut has_pulse = false;
    for pv in versions {
        for row in &pv.rows {
            let s: String = row.iter().collect();
            if s.contains("(tune ") {
                has_tune = true;
            }
            if s.contains("(grid ") || s.contains("(razor ") || s.contains("(chop ") {
                has_drums = true;
            }
            if s.contains("(pulse ") || s.contains("(roots ") {
                has_pulse = true;
            }
        }
    }
    if has_tune || matches!(name, "theme" | "motif" | "shadow" | "lead" | "figure") {
        PhraseRole::Tune
    } else if has_drums
        || matches!(
            name,
            "beat" | "groove" | "cuts" | "run" | "stomp" | "feet" | "hat-bars" | "drums"
        )
    {
        PhraseRole::Drums
    } else if has_pulse || matches!(name, "low-line" | "bass" | "sub" | "picking" | "deep") {
        PhraseRole::LowEnd
    } else {
        PhraseRole::Other
    }
}

/// Tokenizes rendered phrase rows into s-expression tokens: `(`, `)`, quoted
/// string literals `"..."`, and atoms (words/numbers). Whitespace is skipped.
pub fn tokenize_rows(rows: &[Vec<char>]) -> Vec<Token> {
    let mut out = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        let mut c = 0usize;
        while let Some(&ch) = row.get(c) {
            if ch.is_whitespace() {
                c += 1;
                continue;
            }
            if ch == ';' {
                let text: String = row.get(c..).unwrap_or_default().iter().collect();
                out.push(Token {
                    text,
                    row: r as u16,
                    col: c as u16,
                    is_string: false,
                });
                break;
            }
            if ch == '(' || ch == ')' {
                out.push(Token {
                    text: ch.to_string(),
                    row: r as u16,
                    col: c as u16,
                    is_string: false,
                });
                c += 1;
                continue;
            }
            if ch == '"' {
                let start = c;
                c += 1;
                let mut escaped = false;
                while let Some(&cur) = row.get(c) {
                    c += 1;
                    if cur == '"' && !escaped {
                        break;
                    }
                    escaped = cur == '\\' && !escaped;
                }
                let text: String = row.get(start..c).unwrap_or_default().iter().collect();
                out.push(Token {
                    text,
                    row: r as u16,
                    col: start as u16,
                    is_string: true,
                });
                continue;
            }
            let start = c;
            while let Some(&cur) = row.get(c) {
                if cur.is_whitespace() || matches!(cur, '(' | ')' | '"' | ';') {
                    break;
                }
                c += 1;
            }
            let text: String = row.get(start..c).unwrap_or_default().iter().collect();
            out.push(Token {
                text,
                row: r as u16,
                col: start as u16,
                is_string: false,
            });
        }
    }
    out
}

/// Computes a token-level diff between two phrase versions: matching tokens
/// stay (and glide if moved), removed tokens fade out, new tokens type in.
/// Paired same-length string literals (drum grids / pulses) preserve unchanged
/// step characters in place so only altered strokes animate.
pub fn diff_versions(
    old_rows: &[Vec<char>],
    old_class: &[Vec<Class>],
    new_rows: &[Vec<char>],
    new_class: &[Vec<Class>],
) -> VersionDiff {
    let old_toks = tokenize_rows(old_rows);
    let new_toks = tokenize_rows(new_rows);
    let m = old_toks.len();
    let n = new_toks.len();

    let class_at = |cls: &[Vec<Class>], r: u16, c: u16| -> Class {
        cls.get(usize::from(r))
            .and_then(|row| row.get(usize::from(c)))
            .copied()
            .unwrap_or(Class::Word)
    };

    // Match tokens with LCS (contiguity + proximity tie-breaking), with a
    // fast prefix/suffix fallback if a pathological phrase exceeds 100k cells.
    let pairs: Vec<(usize, usize)> = if m * n <= 100_000 {
        let stride = n + 1;
        let mut dp = vec![0i64; (m + 1) * stride];
        let score_match = |i: usize, j: usize, dp: &[i64]| -> Option<i64> {
            let ot = old_toks.get(i)?;
            let nt = new_toks.get(j)?;
            if ot.text != nt.text {
                return None;
            }
            let cont = match (old_toks.get(i + 1), new_toks.get(j + 1)) {
                (Some(a), Some(b)) if a.text == b.text => 2_000,
                _ => 0,
            };
            let dr = (i32::from(ot.row) - i32::from(nt.row)).abs();
            let dc = (i32::from(ot.col) - i32::from(nt.col)).abs();
            let dist = i64::from((dr * 20 + dc).min(500));
            let next = dp.get((i + 1) * stride + (j + 1)).copied().unwrap_or(0);
            Some(1_000_000 + cont - dist + next)
        };
        for i in (0..m).rev() {
            for j in (0..n).rev() {
                let down = dp.get((i + 1) * stride + j).copied().unwrap_or(0);
                let right = dp.get(i * stride + (j + 1)).copied().unwrap_or(0);
                let mut best = down.max(right);
                if let Some(cand) = score_match(i, j, &dp)
                    && cand > best
                {
                    best = cand;
                }
                if let Some(slot) = dp.get_mut(i * stride + j) {
                    *slot = best;
                }
            }
        }
        let mut matched = Vec::new();
        let (mut i, mut j) = (0usize, 0usize);
        while i < m && j < n {
            let cur = dp.get(i * stride + j).copied().unwrap_or(0);
            if let Some(cand) = score_match(i, j, &dp)
                && cur == cand
            {
                matched.push((i, j));
                i += 1;
                j += 1;
                continue;
            }
            let down = dp.get((i + 1) * stride + j).copied().unwrap_or(0);
            let right = dp.get(i * stride + (j + 1)).copied().unwrap_or(0);
            if down >= right {
                i += 1;
            } else {
                j += 1;
            }
        }
        matched
    } else {
        let mut matched = Vec::new();
        let pre = old_toks
            .iter()
            .zip(&new_toks)
            .take_while(|(a, b)| a.text == b.text)
            .count();
        for k in 0..pre {
            matched.push((k, k));
        }
        let suf = old_toks
            .get(pre..)
            .unwrap_or_default()
            .iter()
            .rev()
            .zip(new_toks.get(pre..).unwrap_or_default().iter().rev())
            .take_while(|(a, b)| a.text == b.text)
            .count();
        for k in (0..suf).rev() {
            matched.push((m - 1 - k, n - 1 - k));
        }
        matched
    };

    let mut diff = VersionDiff::default();
    let push_gap = |diff: &mut VersionDiff, oi0: usize, oi1: usize, nj0: usize, nj1: usize| {
        if oi1 == oi0 + 1
            && nj1 == nj0 + 1
            && let (Some(ot), Some(nt)) = (old_toks.get(oi0), new_toks.get(nj0))
            && ot.is_string
            && nt.is_string
        {
            let oc: Vec<char> = ot.text.chars().collect();
            let nc: Vec<char> = nt.text.chars().collect();
            if oc.len() == nc.len() {
                for (k, (&och, &nch)) in oc.iter().zip(&nc).enumerate() {
                    let ocol = ot.col + k as u16;
                    let ncol = nt.col + k as u16;
                    if och == nch {
                        diff.kept.push(KeptChar {
                            ch: nch,
                            old_row: ot.row,
                            old_col: ocol,
                            new_row: nt.row,
                            new_col: ncol,
                            class: class_at(new_class, nt.row, ncol),
                        });
                    } else {
                        diff.gone.push(GoneChar {
                            ch: och,
                            row: ot.row,
                            col: ocol,
                            class: class_at(old_class, ot.row, ocol),
                        });
                        diff.added.push(NewChar {
                            ch: nch,
                            row: nt.row,
                            col: ncol,
                            class: class_at(new_class, nt.row, ncol),
                        });
                    }
                }
                return;
            }
        }
        for ot in old_toks.get(oi0..oi1).unwrap_or_default() {
            for (k, ch) in ot.text.chars().enumerate() {
                let col = ot.col + k as u16;
                diff.gone.push(GoneChar {
                    ch,
                    row: ot.row,
                    col,
                    class: class_at(old_class, ot.row, col),
                });
            }
        }
        for nt in new_toks.get(nj0..nj1).unwrap_or_default() {
            for (k, ch) in nt.text.chars().enumerate() {
                let col = nt.col + k as u16;
                diff.added.push(NewChar {
                    ch,
                    row: nt.row,
                    col,
                    class: class_at(new_class, nt.row, col),
                });
            }
        }
    };

    let (mut prev_o, mut prev_n) = (0usize, 0usize);
    for (oi, nj) in pairs {
        push_gap(&mut diff, prev_o, oi, prev_n, nj);
        if let (Some(ot), Some(nt)) = (old_toks.get(oi), new_toks.get(nj)) {
            for (k, ch) in nt.text.chars().enumerate() {
                let ocol = ot.col + k as u16;
                let ncol = nt.col + k as u16;
                diff.kept.push(KeptChar {
                    ch,
                    old_row: ot.row,
                    old_col: ocol,
                    new_row: nt.row,
                    new_col: ncol,
                    class: class_at(new_class, nt.row, ncol),
                });
            }
        }
        prev_o = oi + 1;
        prev_n = nj + 1;
    }
    push_gap(&mut diff, prev_o, m, prev_n, n);
    diff
}
