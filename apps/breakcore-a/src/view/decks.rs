//! The tapes: each one's take as a waveform with its slices marked by
//! what was struck there, the slice its deck plays lit and the playhead
//! running through it. In the cockpit a few rows each; in the big layout
//! as tall as the window allows, in stereo, beside the scopes.

use super::cells::{
    ACCENT, AMBER, DIM, Inside, LINE, Laid, TEXT, WIDE, bold, deck_rgb, fit, ink, mark_look,
    move_rgb, put,
};
use super::{Act, View};
use crate::genre::{self, StepView, TapeView};
use pattern::score::Edit;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::{Constraint, Layout, Rect};

/// One tape as the last frame laid it out: its place among the tapes,
/// its wave's cells, and whether it is drawn large (the two channels
/// apart).
pub struct TapeAt {
    pub d: usize,
    pub wave: Rect,
    pub big: bool,
}

/// A deck's letter: A the first.
pub fn letter(d: usize) -> char {
    char::from(b'A' + (d % 26) as u8)
}

/// Where a deck is in its take: the slice it plays, how far into the
/// take its head is (a fraction of the take), where the play began, and
/// whether it reads backwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    pub slice: usize,
    pub at: f32,
    pub from: f32,
    pub reversed: bool,
}

impl TapeView {
    /// The play sounding at bar `bar`: the step that struck it (a step
    /// held goes on with the one before it), and how many of that step's
    /// lengths ago.
    pub fn play_at(&self, bar: f64) -> Option<(&StepView, f64)> {
        let upto = self.steps.partition_point(|s| s.at <= bar);
        let now = upto.checked_sub(1)?;
        self.steps.get(now).filter(|s| bar < s.at + s.len)?;
        let upto = self.steps.get(..=now).unwrap_or(&[]);
        let back = upto.iter().rev().take_while(|s| s.held).count();
        let struck = self.steps.get(now.saturating_sub(back))?;
        Some((struck, (bar - struck.at) / struck.len.max(1e-9)))
    }

    /// Where the deck's head is at bar `bar`, if it plays.
    pub fn head(&self, bar: f64) -> Option<Head> {
        let (step, along) = self.play_at(bar)?;
        if step.edits.iter().any(|e| matches!(e, Edit::Rest)) {
            return None;
        }
        let (a, b, _) = *self.slices.get(step.slice)?;
        let reversed = step.edits.contains(&Edit::Reverse);
        let run = (b - a) * along as f32;
        let (from, at) = match reversed {
            true => (b, (b - run).max(0.0)),
            false => (a, (a + run).min(1.0)),
        };
        Some(Head {
            slice: step.slice,
            at,
            from,
            reversed,
        })
    }
}

/// What a step does to its slice, as a badge says it: the pitch, and
/// each edit's code.
pub fn step_codes(step: &StepView) -> Vec<(usize, String)> {
    let pitch = step.edits.iter().find_map(|e| match e {
        Edit::Pitch(p) if p.abs() > 0.05 => Some((9, format!("{p:+.0}st"))),
        _ => None,
    });
    let codes = step.edits.iter().filter_map(genre::edit_code);
    pitch.into_iter().chain(codes).collect()
}

/// How fast a play pitched `semis` semitones off runs, as a record does.
pub fn speed(step: &StepView) -> f32 {
    let semis = step.edits.iter().find_map(|e| match e {
        Edit::Pitch(p) => Some(*p),
        _ => None,
    });
    2f32.powf(semis.unwrap_or(0.0) / 12.0)
}

impl View {
    /// The badge of deck `d`: what it plays now, in `right` columns at
    /// most from `(x, y)`; where it ends.
    fn badge(&self, buf: &mut Buffer, (x, y): (u16, u16), right: u16, tape: &TapeView) -> u16 {
        let at = self.at();
        let Some((step, _)) = tape.play_at(at).filter(|_| self.playing) else {
            let said = if self.playing { " idle " } else { " paused " };
            return put(buf, (x, y), right, said, ink(DIM));
        };
        if step.edits.contains(&Edit::Rest) {
            return put(buf, (x, y), right, " REST ", bold(AMBER));
        }
        let mark = tape.slices.get(step.slice).and_then(|s| s.2);
        let (colour, _, word) = mark_look(mark);
        let said = format!(" ▶ {:02} {word} ", step.slice);
        let style = bold(super::cells::DARK).bg(super::cells::c(colour));
        let mut x = put(buf, (x, y), right, &said, style);
        for (kind, code) in step_codes(step) {
            x = put(buf, (x + 1, y), right, &code, bold(move_rgb(kind)));
        }
        x
    }

    /// The tapes in the top of `r`, `each` rows a tape: its name and what
    /// its deck does at the left, its wave beside them. What is left of
    /// `r` under them.
    pub(super) fn tapes(&self, buf: &mut Buffer, r: Rect, each: u16, laid: &mut Laid) -> Rect {
        let sheet = &self.sheet;
        if sheet.tapes.is_empty() {
            put(buf, (r.x, r.y), r.right(), "TAPES", bold(ACCENT));
            let said = "this song plays no tape: its band is in the voices";
            put(buf, (r.x + 7, r.y), r.right(), said, ink(DIM));
            return r.inner_top(2);
        }
        let label_w = if r.width >= 90 { 22 } else { 15 };
        let mut y = r.y;
        for (d, tape) in sheet.tapes.iter().enumerate() {
            if y + each > r.bottom() {
                break;
            }
            let name = sheet.parts.get(tape.part).map_or("", |p| p.name);
            let right = r.x + label_w - 1;
            let x = put(
                buf,
                (r.x, y),
                right,
                &format!("{} ", letter(d)),
                bold(deck_rgb(d)),
            );
            put(buf, (x, y), right, name, bold(TEXT));
            if each >= 2 {
                self.badge(buf, (r.x, y + 1), right, tape);
            }
            if each >= 3 {
                let said = format!("{:.0} bpm, {} slices", tape.bpm, tape.slices.len());
                put(buf, (r.x, y + 2), right, &said, ink(DIM));
            }
            if each >= 4 {
                put(buf, (r.x, y + 3), right, &tape.fit, ink(DIM));
            }
            let wave = Rect::new(r.x + label_w, y, r.width.saturating_sub(label_w), each);
            laid.hits
                .push((Rect::new(r.x, y, label_w, each), Act::Mute(tape.part)));
            laid.tapes.push(TapeAt {
                d,
                wave,
                big: false,
            });
            y += each;
        }
        Rect::new(r.x, y, r.width, r.bottom().saturating_sub(y))
    }

    /// One tape large in `r`: a line on it and its deck over the wave, a
    /// letter under each slice for what was struck there.
    fn big_tape(&self, buf: &mut Buffer, r: Rect, d: usize, tape: &TapeView, laid: &mut Laid) {
        let sheet = &self.sheet;
        let name = sheet.parts.get(tape.part).map_or("", |p| p.name);
        let muted = self.muted.contains(&name);
        let said = format!(" DECK {} ", letter(d));
        let style = bold(super::cells::DARK).bg(super::cells::c(deck_rgb(d)));
        let mut x = put(buf, (r.x, r.y), r.right(), &said, style);
        x = put(buf, (x + 1, r.y), r.right(), name, bold(TEXT));
        if muted {
            x = put(buf, (x + 1, r.y), r.right(), "MUTED", bold(AMBER));
        }
        x = self.badge(buf, (x + 1, r.y), r.right(), tape);
        if let Some((step, _)) = tape.play_at(self.at()).filter(|_| self.playing) {
            let said = format!("x{:.2}", speed(step));
            x = put(buf, (x + 1, r.y), r.right(), &said, ink(TEXT));
        }
        let about = format!(
            "{:.0} bpm  {} slices  {}",
            tape.bpm,
            tape.slices.len(),
            tape.fit
        );
        let room = r.right().saturating_sub(x + 2);
        let about = fit(&about, room);
        let ax = r.right().saturating_sub(about.chars().count() as u16);
        put(buf, (ax, r.y), r.right(), &about, ink(DIM));
        laid.hits
            .push((Rect::new(r.x, r.y, r.width, 1), Act::Mute(tape.part)));
        let letters = r.height >= 4;
        let wave_h = r.height.saturating_sub(1 + u16::from(letters));
        let wave = Rect::new(r.x, r.y + 1, r.width, wave_h);
        if letters {
            let y = wave.bottom();
            let head = tape.head(self.at()).filter(|_| self.playing);
            let mut free = r.x;
            for (k, (a, _, mark)) in tape.slices.iter().enumerate() {
                let sx = r.x + (f32::from(r.width) * a.clamp(0.0, 1.0)) as u16;
                if sx < free {
                    continue;
                }
                let (colour, letter, _) = mark_look(*mark);
                let lit = head.is_some_and(|h| h.slice == k);
                let said = match lit {
                    true => format!("{letter}{k:02}"),
                    false => letter.to_string(),
                };
                let style = if lit { bold(colour) } else { ink(colour) };
                free = put(buf, (sx, y), r.right(), &said, style) + 1;
            }
        }
        laid.tapes.push(TapeAt { d, wave, big: true });
    }

    /// The big layout: every tape as tall as the window allows, and the
    /// master and every part's scope large beside them (under them, in a
    /// narrow window).
    pub(super) fn decks_view(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        let n = self.sheet.tapes.len() as u16;
        let (tapes, scopes) = match (n, r.width >= WIDE) {
            (0, _) => {
                let rest = self.tapes(buf, r, 0, laid);
                (Rect::new(r.x, r.y, r.width, 0), rest)
            }
            (_, true) => {
                let [tapes, _, scopes] = Layout::horizontal([
                    Constraint::Ratio(3, 5),
                    Constraint::Length(1),
                    Constraint::Min(0),
                ])
                .areas(r);
                (tapes, scopes)
            }
            (_, false) => {
                let voices = self.sheet.parts.len() as u16;
                let below = (r.height * 2 / 5).max(voices + 3).min(r.height / 2);
                let [tapes, scopes] =
                    Layout::vertical([Constraint::Min(0), Constraint::Length(below)]).areas(r);
                (tapes, scopes)
            }
        };
        // (Too low for a line and a wave each: as the cockpit has them.)
        let each = tapes.height.checked_div(n);
        if let Some(each) = each.filter(|each| *each < 3) {
            self.tapes(buf, tapes, each.max(1), laid);
        } else if let Some(each) = each {
            let each = each.min(18);
            let rows = (tapes.y..tapes.bottom()).step_by(usize::from(each));
            for ((d, tape), y) in self.sheet.tapes.iter().enumerate().zip(rows) {
                if y + each > tapes.bottom() {
                    put(
                        buf,
                        (tapes.x, y),
                        tapes.right(),
                        "more tapes: a taller window",
                        ink(LINE),
                    );
                    break;
                }
                // (A row between two tapes, where they are tall.)
                let h = if each >= 6 { each - 1 } else { each };
                self.big_tape(buf, Rect::new(tapes.x, y, tapes.width, h), d, tape, laid);
            }
        }
        laid.panels.push(scopes);
        self.voices(buf, scopes.inner_x(1), true, laid);
    }
}
