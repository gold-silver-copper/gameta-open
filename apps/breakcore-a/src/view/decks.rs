//! The decks: for a tape-based song, each take as a waveform with its slices
//! marked by what was struck there, the slice its deck plays lit and the
//! playhead running through it; for a song without tapes, its principal parts
//! as same-sized note/hit lanes over the current section window. In the
//! cockpit a few rows each; in the big layout as tall as the window allows,
//! beside the scopes.

use super::cells::{
    ACCENT, AMBER, DARK, DIM, Inside, LINE, Laid, TEXT, bold, c, deck_rgb, drum_look, fit, ink,
    mark_look, move_rgb, put,
};
use super::{Act, View, Voice};
use crate::genre::{self, PartKind, StepView, TapeView, Tone};
use compose::pattern::score::Edit;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;

/// One tape as the last frame laid it out: its place among the tapes,
/// its wave's cells, and whether it is drawn large (the two channels
/// apart).
pub struct TapeAt {
    pub d: usize,
    pub wave: Rect,
    pub big: bool,
}

/// One non-tape part laid out as a deck lane: its part index, colour, the
/// bar window `(from, to)` it shows, its drawing cells, and whether it is
/// drawn large.
pub struct LaneAt {
    pub part: usize,
    pub colour: u32,
    pub from: f64,
    pub to: f64,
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
    /// The bar window a non-tape deck lane shows: the current section where
    /// it fits in 8 bars, else the aligned 8-bar page containing the playhead.
    pub(super) fn lane_window(&self) -> (f64, f64, &'static str) {
        let at = self.at();
        let Some((_, sec)) = self.sheet.section(at) else {
            return (0.0, self.sheet.bars.clamp(1.0, 8.0), "");
        };
        let len = (sec.to - sec.from).max(1.0);
        if len <= 8.0 + 1e-9 {
            return (sec.from, (sec.from + len).max(sec.from + 1.0), sec.name);
        }
        let page = ((at - sec.from) / 8.0).floor().max(0.0) * 8.0;
        let to = (sec.from + page + 8.0).min(sec.to);
        let from = (to - 8.0).max(sec.from);
        (from, to.max(from + 1.0), sec.name)
    }

    /// Up to `max` principal parts for a tapeless song's deck lanes: all parts
    /// when they fit, else the busiest parts kept in voice order.
    fn principal_parts(&self, max: usize) -> Vec<Voice> {
        let mut rows = self.voice_rows();
        if rows.len() <= max {
            return rows;
        }
        let mut ranked: Vec<(usize, usize)> = rows
            .iter()
            .enumerate()
            .map(|(idx, v)| {
                let count = self.sheet.parts.get(v.part).map_or(0, |p| p.notes.len());
                (idx, count)
            })
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut keep: Vec<usize> = ranked.into_iter().take(max).map(|(idx, _)| idx).collect();
        keep.sort_unstable();
        let mut out = Vec::with_capacity(keep.len());
        let mut iter = rows.drain(..).enumerate();
        for want in keep {
            for (idx, voice) in iter.by_ref() {
                if idx == want {
                    out.push(voice);
                    break;
                }
            }
        }
        out
    }

    /// The badge of a tape deck: what it plays now, in `right` columns at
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
        let style = bold(DARK).bg(c(colour));
        let mut x = put(buf, (x, y), right, &said, style);
        for (kind, code) in step_codes(step) {
            x = put(buf, (x + 1, y), right, &code, bold(move_rgb(kind)));
        }
        x
    }

    /// The live badge of a non-tape part lane: what sounds at the playhead now.
    fn part_badge(&self, buf: &mut Buffer, (x, y): (u16, u16), right: u16, voice: &Voice) -> u16 {
        if self.muted.contains(&voice.name) {
            return put(buf, (x, y), right, " MUTED ", bold(AMBER));
        }
        if !self.playing {
            return put(buf, (x, y), right, " paused ", ink(DIM));
        }
        let Some(part) = self.sheet.parts.get(voice.part) else {
            return put(buf, (x, y), right, " idle ", ink(DIM));
        };
        let tones = part.sounding_at(self.at());
        if tones.is_empty() {
            return put(buf, (x, y), right, " idle ", ink(DIM));
        }
        let said = match part.kind {
            PartKind::Pitched => {
                let first = tones.iter().find_map(|t| match t {
                    Tone::Pitch(p) => Some(genre::note_name(*p)),
                    _ => None,
                });
                match (first, tones.len()) {
                    (Some(name), n) if n > 1 => format!(" ▶ {name} +{} ", n - 1),
                    (Some(name), _) => format!(" ▶ {name} "),
                    (None, _) => " ▶ NOTE ".to_owned(),
                }
            }
            PartKind::Kit => {
                let letters: String = tones
                    .iter()
                    .filter_map(|t| match t {
                        Tone::Drum(d) => Some(drum_look(*d).0),
                        _ => None,
                    })
                    .take(4)
                    .collect();
                format!(" ▶ {letters} ")
            }
            PartKind::Voiced | PartKind::Tape => " ▶ HIT ".to_owned(),
        };
        let style = bold(DARK).bg(c(voice.colour));
        put(buf, (x, y), right, &said, style)
    }

    /// The decks strip in `r`: tape decks where the song has tapes, or its
    /// principal parts as equal-sized lanes where it does not.
    pub(super) fn decks_strip(&self, buf: &mut Buffer, r: Rect, laid: &mut Laid) {
        if r.height == 0 || r.width < 20 {
            return;
        }
        let sheet = &self.sheet;
        let label_w = if r.width >= 90 { 22 } else { 15 };
        if !sheet.tapes.is_empty() {
            let n = sheet.tapes.len() as u16;
            let base = r.height / n.max(1);
            let rem = r.height % n.max(1);
            let mut y = r.y;
            for (d, tape) in sheet.tapes.iter().enumerate() {
                let each = (base + u16::from((d as u16) < rem)).max(1);
                if y + each > r.bottom() {
                    break;
                }
                let name = sheet.parts.get(tape.part).map_or("", |p| p.name);
                let muted = self.muted.contains(&name);
                let right = r.x + label_w - 1;
                let x = put(
                    buf,
                    (r.x, y),
                    right,
                    &format!("{} ", letter(d)),
                    bold(deck_rgb(d)),
                );
                put(buf, (x, y), right, name, bold(if muted { AMBER } else { TEXT }));
                if each >= 2 {
                    if muted {
                        put(buf, (r.x, y + 1), right, " MUTED ", bold(AMBER));
                    } else {
                        self.badge(buf, (r.x, y + 1), right, tape);
                    }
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
            return;
        }
        let max = (r.height / 2).clamp(1, 4) as usize;
        let parts = self.principal_parts(max);
        if parts.is_empty() {
            put(buf, (r.x, r.y), r.right(), "DECKS", bold(ACCENT));
            put(buf, (r.x + 7, r.y), r.right(), "loading...", ink(DIM));
            return;
        }
        let (from, to, sec_name) = self.lane_window();
        let n = parts.len() as u16;
        let base = r.height / n.max(1);
        let rem = r.height % n.max(1);
        let mut y = r.y;
        for (d, voice) in parts.iter().enumerate() {
            let each = (base + u16::from((d as u16) < rem)).max(1);
            if y + each > r.bottom() {
                break;
            }
            let muted = self.muted.contains(&voice.name);
            let right = r.x + label_w - 1;
            let x = put(
                buf,
                (r.x, y),
                right,
                &format!("{} ", letter(d)),
                bold(voice.colour),
            );
            put(
                buf,
                (x, y),
                right,
                voice.name,
                bold(if muted { AMBER } else { TEXT }),
            );
            if each >= 2 {
                self.part_badge(buf, (r.x, y + 1), right, voice);
            }
            if each >= 3 {
                let notes = sheet.parts.get(voice.part).map_or(0, |p| p.notes.len());
                let said = format!("{}, {notes} notes", voice.patch);
                put(buf, (r.x, y + 2), right, &said, ink(DIM));
            }
            if each >= 4 {
                let said = format!("bars {:.0}-{:.0} {sec_name}", from + 1.0, to);
                put(buf, (r.x, y + 3), right, &said, ink(DIM));
            }
            let wave = Rect::new(r.x + label_w, y, r.width.saturating_sub(label_w), each);
            laid.hits
                .push((Rect::new(r.x, y, label_w, each), Act::Mute(voice.part)));
            laid.lanes.push(LaneAt {
                part: voice.part,
                colour: voice.colour,
                from,
                to,
                wave,
                big: false,
            });
            y += each;
        }
    }

    /// One tape large in `r`: a line on it and its deck over the wave, a
    /// letter under each slice for what was struck there.
    fn big_tape(&self, buf: &mut Buffer, r: Rect, d: usize, tape: &TapeView, laid: &mut Laid) {
        let sheet = &self.sheet;
        let name = sheet.parts.get(tape.part).map_or("", |p| p.name);
        let muted = self.muted.contains(&name);
        let said = format!(" DECK {} ", letter(d));
        let style = bold(DARK).bg(c(deck_rgb(d)));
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

    /// One non-tape part large in `r`: header over the note/hit lane, bar
    /// numbers and chords along the bottom ruler.
    fn big_lane(
        &self,
        buf: &mut Buffer,
        r: Rect,
        d: usize,
        voice: &Voice,
        (from, to, sec_name): (f64, f64, &'static str),
        laid: &mut Laid,
    ) {
        let sheet = &self.sheet;
        let muted = self.muted.contains(&voice.name);
        let said = format!(" LANE {} ", letter(d));
        let style = bold(DARK).bg(c(voice.colour));
        let mut x = put(buf, (r.x, r.y), r.right(), &said, style);
        x = put(buf, (x + 1, r.y), r.right(), voice.name, bold(TEXT));
        if muted {
            x = put(buf, (x + 1, r.y), r.right(), "MUTED", bold(AMBER));
        } else {
            x = self.part_badge(buf, (x + 1, r.y), r.right(), voice);
        }
        let notes = sheet.parts.get(voice.part).map_or(0, |p| p.notes.len());
        let about = format!(
            "{}  {notes} notes  bars {:.0}-{:.0} ({sec_name})",
            voice.patch,
            from + 1.0,
            to
        );
        let room = r.right().saturating_sub(x + 2);
        let about = fit(&about, room);
        let ax = r.right().saturating_sub(about.chars().count() as u16);
        put(buf, (ax, r.y), r.right(), &about, ink(DIM));
        laid.hits
            .push((Rect::new(r.x, r.y, r.width, 1), Act::Mute(voice.part)));
        let ruler = r.height >= 4;
        let wave_h = r.height.saturating_sub(1 + u16::from(ruler));
        let wave = Rect::new(r.x, r.y + 1, r.width, wave_h);
        if ruler {
            let y = wave.bottom();
            let span = (to - from).max(1.0);
            let bar_now = self.bar_now();
            let mut free = r.x;
            for b in from.floor() as u32..to.ceil() as u32 {
                let along = ((f64::from(b) - from) / span).clamp(0.0, 1.0);
                let sx = r.x + (f64::from(r.width) * along) as u16;
                if sx < free {
                    continue;
                }
                let chord = sheet.chords.get(b as usize).map_or("", String::as_str);
                let label = match chord.is_empty() {
                    true => format!("b{}", b + 1),
                    false => format!("b{} {chord}", b + 1),
                };
                let style = if b == bar_now { bold(TEXT) } else { ink(DIM) };
                free = put(buf, (sx, y), r.right(), &label, style) + 1;
            }
        }
        laid.lanes.push(LaneAt {
            part: voice.part,
            colour: voice.colour,
            from,
            to,
            wave,
            big: true,
        });
    }

    /// The big layout: every tape or principal part lane as tall as `decks`
    /// allows, and the master and every part's scope large in `scopes`.
    pub(super) fn decks_view(&self, buf: &mut Buffer, decks: Rect, scopes: Rect, laid: &mut Laid) {
        if !self.sheet.tapes.is_empty() {
            let n = self.sheet.tapes.len() as u16;
            let each = decks.height.checked_div(n);
            if each.is_none_or(|e| e < 3) {
                self.decks_strip(buf, decks, laid);
            } else if let Some(each) = each {
                let each = each.min(18);
                let rows = (decks.y..decks.bottom()).step_by(usize::from(each));
                for ((d, tape), y) in self.sheet.tapes.iter().enumerate().zip(rows) {
                    if y + each > decks.bottom() {
                        put(
                            buf,
                            (decks.x, y),
                            decks.right(),
                            "more tapes: a taller window",
                            ink(LINE),
                        );
                        break;
                    }
                    let h = if each >= 6 { each - 1 } else { each };
                    self.big_tape(buf, Rect::new(decks.x, y, decks.width, h), d, tape, laid);
                }
            }
        } else {
            let max = (decks.height / 3).clamp(1, 6) as usize;
            let parts = self.principal_parts(max);
            let n = parts.len() as u16;
            let each = decks.height.checked_div(n);
            if each.is_none_or(|e| e < 3) {
                self.decks_strip(buf, decks, laid);
            } else if let Some(each) = each {
                let window = self.lane_window();
                let each = each.min(18);
                let rows = (decks.y..decks.bottom()).step_by(usize::from(each));
                for ((d, voice), y) in parts.iter().enumerate().zip(rows) {
                    if y + each > decks.bottom() {
                        break;
                    }
                    let h = if each >= 6 { each - 1 } else { each };
                    self.big_lane(
                        buf,
                        Rect::new(decks.x, y, decks.width, h),
                        d,
                        voice,
                        window,
                        laid,
                    );
                }
            }
        }
        laid.panels.push(scopes);
        self.voices(buf, scopes.inner_x(1), true, laid);
    }
}
