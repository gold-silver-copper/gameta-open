//! The song as a tracker's rows: a row a sixteenth, the row playing in
//! the middle and the song scrolling through it. A column for the bar
//! and the step, one for the chord (the section where it begins), one
//! for the lane's moves, then one for every tape (the slice its deck
//! plays, what was struck there, its pitch, its speed and what is done
//! to it) and one for every other part (the drums struck, the note
//! begun). A click on a row takes the song to its bar.

use super::cells::{
    ACCENT, AMBER, DIM, LINE, Laid, TEXT, WHITE, band_rgb, bold, deck_rgb, drum_look, fit, ink,
    mark_look, move_rgb, put, role_rgb,
};
use super::decks::{letter, speed, step_codes};
use super::{Act, STEPS, View};
use crate::genre::{self, PartKind, Tone};
use compose::pattern::score::Edit;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;

/// What a column shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// The bar and the step.
    Place,
    Chord,
    Moves,
    /// A tape, by its place among them.
    Deck(usize),
    /// A part that is no tape, by its place in the song.
    Part(usize),
}

/// One column: what it shows, where, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub shows: Shows,
    pub x: u16,
    pub w: u16,
    pub colour: u32,
}

/// The tracker as a frame laid it out: its rows' cells (under the
/// header), the sixteenth each row shows (none: before the song's start
/// or after its end), and its columns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    pub rows: Rect,
    pub steps: Vec<Option<u32>>,
    pub cols: Vec<Col>,
}

impl Grid {
    /// The row (from the top) that shows sixteenth `step`.
    #[cfg(test)]
    pub fn row_of(&self, step: u32) -> Option<usize> {
        self.steps.iter().position(|s| *s == Some(step))
    }

    /// The row in the middle: where the step playing is shown.
    pub fn middle(&self) -> usize {
        self.steps.len() / 2
    }
}

/// The columns' widths: the wide ones where there is room for every
/// part, else the narrow ones.
const PLACE_W: u16 = 7;
const CHORD_W: u16 = 11;
const MOVES_W: u16 = 9;

impl View {
    /// The columns that fit in `width`: the place, the chord and the
    /// moves, every tape, then every other part in the order of the
    /// song (as many as fit whole).
    fn tracker_cols(&self, r: Rect) -> Vec<Col> {
        let sheet = &self.sheet;
        let decks = sheet.tapes.len() as u16;
        let others = sheet.parts.iter().filter(|p| p.kind != PartKind::Tape);
        let others = others.count() as u16;
        let fixed = PLACE_W + CHORD_W + MOVES_W + 3;
        let (deck_w, kit_w, part_w) = if decks == 0 && others > 0 {
            let each = (r.width.saturating_sub(fixed) / others)
                .saturating_sub(1)
                .clamp(6, 28);
            (0, each, each)
        } else {
            let wide = fixed + decks * 21 + others * 7 <= r.width;
            // (Narrow, the tapes share what the first columns leave: every
            // deck has its column before any other part has one.)
            let shared = (r.width.saturating_sub(fixed))
                .checked_div(decks)
                .map_or(12, |w| w.saturating_sub(1).clamp(6, 12));
            if wide { (20, 8, 6) } else { (shared, 5, 4) }
        };
        let mut cols = Vec::new();
        let mut x = r.x;
        let mut add = |shows: Shows, w: u16, colour: u32| {
            if x + w <= r.right() {
                cols.push(Col {
                    shows,
                    x,
                    w,
                    colour,
                });
                x += w + 1;
            }
        };
        add(Shows::Place, PLACE_W, TEXT);
        add(Shows::Chord, CHORD_W, DIM);
        add(Shows::Moves, MOVES_W, AMBER);
        for d in 0..sheet.tapes.len() {
            add(Shows::Deck(d), deck_w, deck_rgb(d));
        }
        let mut band = 0;
        for (k, p) in sheet.parts.iter().enumerate() {
            match p.kind {
                PartKind::Tape => {}
                PartKind::Kit => add(Shows::Part(k), kit_w, super::cells::KICK),
                PartKind::Pitched | PartKind::Voiced => {
                    add(Shows::Part(k), part_w, band_rgb(band));
                    band += 1;
                }
            }
        }
        cols
    }

    /// What column `col` says at the sixteenth from bar `from` to `to`:
    /// runs of text, each in its colour.
    fn tracker_cell(&self, col: &Col, step: u32, (from, to): (f64, f64)) -> Vec<(String, u32)> {
        let sheet = &self.sheet;
        match col.shows {
            Shows::Place => {
                let said = format!("{:03}:{:02}", step / STEPS + 1, step % STEPS + 1);
                let colour = match step % 4 {
                    0 => TEXT,
                    _ => DIM,
                };
                vec![(said, colour)]
            }
            Shows::Chord => {
                let begins = sheet.sections.iter().find(|s| (from..to).contains(&s.from));
                if let Some(s) = begins {
                    return vec![(s.name.to_uppercase(), role_rgb(s.role))];
                }
                match step % STEPS {
                    0 => {
                        let chord = sheet.chords.get((step / STEPS) as usize);
                        vec![(chord.cloned().unwrap_or_default(), TEXT)]
                    }
                    _ => Vec::new(),
                }
            }
            Shows::Moves => {
                let mut moves = sheet.moves_in(from, to);
                match moves.next() {
                    Some(m) if m.from >= from - 1e-9 => vec![(m.code.clone(), move_rgb(m.kind))],
                    Some(m) => vec![("│".into(), move_rgb(m.kind))],
                    None if sheet.moves.is_empty() && step.is_multiple_of(STEPS) => {
                        let changes = sheet.bar_changes(step / STEPS);
                        if let Some(first) = changes.entered.first() {
                            let label = match changes.entered.len() {
                                1 => format!("+{first}"),
                                n => format!("+{first}+{}", n - 1),
                            };
                            vec![(fit(&label, col.w), ACCENT)]
                        } else if let Some(first) = changes.left.first() {
                            let label = match changes.left.len() {
                                1 => format!("-{first}"),
                                n => format!("-{first}-{}", n - 1),
                            };
                            vec![(fit(&label, col.w), AMBER)]
                        } else {
                            Vec::new()
                        }
                    }
                    None => Vec::new(),
                }
            }
            Shows::Deck(d) => {
                let Some(tape) = sheet.tapes.get(d) else {
                    return Vec::new();
                };
                let Some(s) = tape.within(from, to).first() else {
                    return match tape.at(from) {
                        Some(_) => vec![("·".into(), LINE)],
                        None => Vec::new(),
                    };
                };
                if s.held {
                    return vec![(" ┆".into(), col.colour)];
                }
                if s.edits.contains(&Edit::Rest) {
                    return vec![("--".into(), LINE)];
                }
                let mark = tape.slices.get(s.slice).and_then(|x| x.2);
                let (mark_colour, mark_letter, _) = mark_look(mark);
                let mut runs = vec![
                    (format!("{}{:02}", letter(d), s.slice), col.colour),
                    (format!(" {mark_letter}"), mark_colour),
                ];
                let wide = col.w >= 18;
                if wide {
                    let rate = speed(s);
                    let pitched = (rate - 1.0).abs() > 0.004;
                    let said = match pitched {
                        true => format!(" x{rate:.2}"),
                        false => " ....".into(),
                    };
                    runs.push((said, if pitched { WHITE } else { LINE }));
                }
                for (kind, code) in step_codes(s) {
                    runs.push((format!(" {code}"), move_rgb(kind)));
                }
                runs
            }
            Shows::Part(k) => {
                let Some(part) = sheet.parts.get(k) else {
                    return Vec::new();
                };
                let (begun, held) = part.begun(from, to);
                if begun.is_empty() {
                    return match held {
                        true => vec![("┆".into(), col.colour)],
                        false => Vec::new(),
                    };
                }
                let mut runs = Vec::new();
                let mut drums = Vec::new();
                let mut pitched = 0usize;
                let max_pitches = if col.w >= 12 { 3 } else { 1 };
                for (_, _, tone) in begun {
                    match tone {
                        Tone::Drum(d) => {
                            let look = drum_look(*d);
                            if !drums.contains(&look) {
                                drums.push(look);
                            }
                        }
                        Tone::Pitch(p) if pitched < max_pitches => {
                            let sep = if pitched == 0 { "" } else { " " };
                            runs.push((format!("{sep}{}", genre::note_name(*p)), col.colour));
                            pitched += 1;
                        }
                        Tone::Pitch(_) => {
                            runs.push(("+".into(), col.colour));
                            break;
                        }
                        Tone::Hit if runs.is_empty() => runs.push(("HIT".into(), col.colour)),
                        Tone::Hit => {}
                    }
                }
                let spaced = col.w >= 12;
                for (idx, (l, c)) in drums.into_iter().enumerate() {
                    let s = if spaced && idx > 0 {
                        format!(" {l}")
                    } else {
                        l.to_string()
                    };
                    runs.push((s, c));
                }
                runs
            }
        }
    }

    /// A column's heading.
    fn tracker_head(&self, col: &Col) -> String {
        let sheet = &self.sheet;
        match col.shows {
            Shows::Place => "BAR:ST".into(),
            Shows::Chord => "CHORD".into(),
            Shows::Moves => if sheet.moves.is_empty() {
                "CUE".into()
            } else {
                "MOVE".into()
            },
            Shows::Deck(d) => {
                let part = sheet.tapes.get(d).map(|t| t.part);
                let name = part.and_then(|p| sheet.parts.get(p)).map_or("", |p| p.name);
                format!("{} {name}", letter(d))
            }
            Shows::Part(k) => sheet.parts.get(k).map_or("", |p| p.name).to_uppercase(),
        }
    }

    /// The tracker, in `r`.
    pub(super) fn tracker(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        if r.height < 4 {
            return;
        }
        let cols = self.tracker_cols(r);
        let sheet = &self.sheet;
        for col in &cols {
            let muted = match col.shows {
                Shows::Deck(d) => sheet.tapes.get(d).map(|t| t.part),
                Shows::Part(k) => Some(k),
                Shows::Place | Shows::Chord | Shows::Moves => None,
            };
            let name = muted.and_then(|k| sheet.parts.get(k)).map(|p| p.name);
            let is_muted = name.is_some_and(|n| self.muted.contains(&n));
            let style = match is_muted {
                true => ink(LINE),
                false => bold(col.colour),
            };
            let head = fit(&self.tracker_head(col), col.w);
            put(buf, (col.x, r.y), col.x + col.w, &head, style);
            if let Some(part) = muted {
                laid.hits
                    .push((Rect::new(col.x, r.y, col.w, 1), Act::Mute(part)));
            }
        }
        let rows = Rect::new(r.x, r.y + 1, r.width, r.height - 1);
        let middle = i64::from(rows.height / 2);
        let now = i64::from(self.step_now());
        let last = i64::from(self.length()) * i64::from(STEPS);
        let mut steps = Vec::with_capacity(usize::from(rows.height));
        for (k, y) in (rows.y..rows.bottom()).enumerate() {
            let step = now + k as i64 - middle;
            let step = u32::try_from(step).ok().filter(|_| step < last);
            steps.push(step);
            let Some(step) = step else {
                continue;
            };
            let from = f64::from(step) / f64::from(STEPS);
            let span = (from, from + 1.0 / f64::from(STEPS));
            let here = i64::from(step) == now;
            for col in &cols {
                let mut x = col.x;
                for (said, colour) in self.tracker_cell(col, step, span) {
                    let style = match (here, i64::from(step) < now) {
                        (true, _) => bold(colour),
                        (_, true) => ink(colour).add_modifier(tui::ratatui::style::Modifier::DIM),
                        _ => ink(colour),
                    };
                    x = put(buf, (x, y), col.x + col.w, &said, style);
                }
            }
            laid.hits
                .push((Rect::new(r.x, y, r.width, 1), Act::Jump(step / STEPS)));
        }
        let unseen = (3 + sheet.parts.len()).saturating_sub(cols.len());
        if unseen > 0 {
            let said = format!(" +{unseen} wider");
            let x = r.right().saturating_sub(said.len() as u16);
            put(buf, (x, r.y), r.right(), &said, ink(ACCENT));
        }
        laid.tracker = Some(Grid { rows, steps, cols });
    }
}
