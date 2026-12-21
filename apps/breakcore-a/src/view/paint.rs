//! The shapes, in pixels, where `cells.rs` laid them out: under the
//! text the panels, the form's blocks and heat, the tapes' waves with
//! their slices, the tracker's rows, the script's blocks, the scopes,
//! the meters and the faders; over it the playheads and the veil behind
//! an open list.

use super::cells::{
    ACCENT, AMBER, BUTTON, BarAt, DARK, LINE, MasterAt, PANEL, TEXT, VoiceAt, WHITE, drum_look,
    lanes, mark_look, move_rgb, role_rgb,
};
use super::decks::{LaneAt, TapeAt};
use super::tracker::{Grid, Shows};
use super::{STEPS, View, listen};
use crate::genre::{PartKind, Tone};
use synth::instruments::node::kit::Drum;
use gpu::{Color, Paint, Rect, rgb};
use tui::ratatui::layout::Rect as Cells;

/// Pixels of any area of cells.
type Px<'a> = &'a dyn Fn(Cells) -> Rect;

const GREEN: u32 = 0x4fd06a;
const RED: u32 = 0xff4f4f;
/// The ground of a wave or a scope: a step darker than a panel.
const WELL: u32 = 0x100d16;
/// The dB a part's meter shows, and the master's.
const VOICE_RANGE: f32 = 48.0;
const MASTER_RANGE: f32 = 60.0;

fn tint(colour: u32, alpha: f32) -> Color {
    rgb(colour).with_alpha(alpha)
}

/// A row of `r`'s cells: row `k` of `rows` equal ones.
fn row(r: Rect, k: usize, rows: usize) -> Rect {
    let h = r.h / rows.max(1) as f32;
    Rect::new(r.x, r.y + h * k as f32, r.w, h)
}

/// The stretch of `r` from fraction `a` to `b` of its width.
fn stretch(r: Rect, a: f32, b: f32) -> Rect {
    let (a, b) = (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
    Rect::new(r.x + r.w * a, r.y, (r.w * (b - a)).max(0.0), r.h)
}

impl View {
    /// What is drawn under the text.
    pub fn under(&self, px: Px, paint: &mut Paint) {
        let laid = &self.laid;
        for panel in &laid.panels {
            paint.rect(px(*panel), rgb(PANEL));
        }
        if let Some(form) = laid.form {
            self.form_shapes(px(form), paint);
        }
        for tape in &laid.tapes {
            self.tape_shapes(tape, px(tape.wave), paint);
        }
        for lane in &laid.lanes {
            self.lane_shapes(lane, px(lane.wave), paint);
        }
        if let Some(grid) = &laid.tracker {
            self.tracker_shapes(grid, px, paint);
        }
        for bar in &laid.script {
            self.bar_shapes(bar, px, paint);
        }
        if let Some(strip) = laid.strip {
            self.strip_shapes(px(strip), paint);
        }
        if let Some(master) = &laid.master {
            self.master_shapes(master, px, paint);
        }
        for voice in &laid.voices {
            self.voice_shapes(voice, px, paint);
        }
        for (track, value, dragged) in &laid.faders {
            fader_shapes(px(*track), *value, *dragged, paint);
        }
    }

    /// What is drawn over the text: the screen dimmed round an open list.
    pub fn over(&self, px: Px, paint: &mut Paint) {
        let Some(dialog) = self.laid.dialog else {
            return;
        };
        let (all, d) = (px(self.laid.screen), px(dialog));
        let veil = tint(DARK, 0.62);
        paint.rect(Rect::new(all.x, all.y, all.w, (d.y - all.y).max(0.0)), veil);
        let under = (all.bottom() - d.bottom()).max(0.0);
        paint.rect(Rect::new(all.x, d.bottom(), all.w, under), veil);
        paint.rect(Rect::new(all.x, d.y, (d.x - all.x).max(0.0), d.h), veil);
        let right = (all.right() - d.right()).max(0.0);
        paint.rect(Rect::new(d.right(), d.y, right, d.h), veil);
        paint.outline(d, 2.0, rgb(ACCENT));
    }

    /// The form: a block a section (the part played brighter), under
    /// them how busy each is, and the playhead.
    fn form_shapes(&self, r: Rect, paint: &mut Paint) {
        let bars = self.sheet.bars.max(1e-9);
        let along = |bar: f64| (bar / bars) as f32;
        let now = along(self.at());
        let (top, heat) = (row(r, 0, 2), row(r, 1, 2));
        for s in &self.sheet.sections {
            let colour = role_rgb(s.role);
            let (a, b) = (along(s.from), along(s.to));
            let mut block = stretch(top, a, b);
            block.w = (block.w - 1.0).max(1.0);
            paint.rect(block, rgb(colour).mix(rgb(DARK), 0.62));
            paint.rect(stretch(top, a, b.min(now)), rgb(colour).mix(rgb(DARK), 0.2));
            let mut busy = stretch(heat, a, b);
            busy.w = (busy.w - 1.0).max(1.0);
            let h = busy.h * (0.12 + 0.88 * s.energy.clamp(0.0, 1.0));
            let busy = Rect::new(busy.x, busy.bottom() - h, busy.w, h);
            paint.rect(busy, tint(colour, 0.38));
        }
        let x = r.x + r.w * now.clamp(0.0, 1.0);
        paint.adding(|p| p.rect(Rect::new(x - 4.0, r.y, 8.0, r.h), tint(WHITE, 0.18)));
        paint.rect(Rect::new(x - 1.0, r.y, 2.0, r.h), rgb(WHITE));
    }

    /// A tape: its slices as regions in the colour of what was struck
    /// there, its wave (the two channels apart where it is drawn large),
    /// the slice its deck plays lit, and the head with the trail it left.
    fn tape_shapes(&self, at: &TapeAt, r: Rect, paint: &mut Paint) {
        let Some(tape) = self.sheet.tapes.get(at.d) else {
            return;
        };
        let name = self.sheet.parts.get(tape.part).map_or("", |p| p.name);
        let loud = if self.muted.contains(&name) {
            0.35
        } else {
            1.0
        };
        let deck = rgb(super::cells::deck_rgb(at.d));
        paint.rect(r, rgb(WELL));
        paint.push_clip(r);
        for (k, (a, b, mark)) in tape.slices.iter().enumerate() {
            let (colour, _, _) = mark_look(*mark);
            let region = stretch(r, *a, *b);
            let shade = if k % 2 == 0 { 0.13 } else { 0.07 };
            paint.rect(region, tint(colour, shade * loud));
            // (What was struck there, as a band along the top.)
            let band = if at.big { 4.0 } else { 2.0 };
            let top = Rect::new(region.x, r.y, (region.w - 1.0).max(1.0), band);
            paint.rect(top, tint(colour, 0.9 * loud));
            paint.rect(Rect::new(region.x, r.y, 1.0, r.h), tint(LINE, 0.9));
        }
        let n = ((r.w / 2.0) as usize).clamp(1, 1024);
        let w = r.w / n as f32;
        let mut slice = 0;
        for j in 0..n {
            let x = (j as f32 + 0.5) / n as f32;
            while tape.slices.get(slice).is_some_and(|s| s.1 <= x) {
                slice += 1;
            }
            let mark = tape.slices.get(slice).and_then(|s| s.2);
            let colour = rgb(mark_look(mark).0).mix(deck, 0.4).with_alpha(loud);
            let [l0, l1, r0, r1] = tape.column(j, n);
            let px = r.x + w * j as f32;
            let mut lane = |centre: f32, half: f32, lo: f32, hi: f32| {
                let (lo, hi) = (lo.clamp(-1.0, 1.0), hi.clamp(-1.0, 1.0));
                let y = r.y + r.h * centre - hi * r.h * half;
                let h = ((hi - lo) * r.h * half).max(1.0);
                paint.rect(Rect::new(px, y, (w - 0.5).max(1.0), h), colour);
            };
            match at.big {
                true => {
                    lane(0.28, 0.2, l0, l1);
                    lane(0.74, 0.2, r0, r1);
                }
                false => lane(0.53, 0.44, l0.min(r0), l1.max(r1)),
            }
        }
        if at.big {
            let mid = r.y + r.h * 0.51;
            paint.rect(Rect::new(r.x, mid, r.w, 1.0), tint(LINE, 0.8));
        }
        if let Some(head) = tape.head(self.at()).filter(|_| self.playing) {
            let (a, b, mark) = tape
                .slices
                .get(head.slice)
                .copied()
                .unwrap_or((0.0, 0.0, None));
            let colour = mark_look(mark).0;
            let lit = stretch(r, a, b);
            paint.adding(|p| p.rect(lit, tint(colour, 0.2 * loud)));
            paint.outline(lit, 2.0, tint(colour, loud));
            // The trail: from where the play began to the head, fading
            // back from it.
            const TRAIL: usize = 12;
            let (lo, hi) = (head.from.min(head.at), head.from.max(head.at));
            for k in 0..TRAIL {
                let (t0, t1) = (k as f32 / TRAIL as f32, (k + 1) as f32 / TRAIL as f32);
                let near = match head.reversed {
                    true => 1.0 - t0,
                    false => t1,
                };
                let part = stretch(r, lo + (hi - lo) * t0, lo + (hi - lo) * t1);
                paint.adding(|p| p.rect(part, tint(WHITE, 0.3 * near * near * loud)));
            }
            let x = r.x + r.w * head.at.clamp(0.0, 1.0);
            paint.rect(Rect::new(x - 1.0, r.y, 2.0, r.h), rgb(WHITE));
        }
        paint.pop_clip();
    }

    /// One non-tape part drawn as a deck lane over `at.from..at.to`: bar/beat
    /// grid, drum hits / piano-roll notes / voiced pulses with active notes
    /// highlighted, and a sweeping playhead with trail.
    fn lane_shapes(&self, at: &LaneAt, r: Rect, paint: &mut Paint) {
        if r.w < 1.0 || r.h < 1.0 {
            return;
        }
        let Some(part) = self.sheet.parts.get(at.part) else {
            return;
        };
        let muted = self.muted.contains(&part.name);
        let loud = if muted { 0.3 } else { 1.0 };
        let span = (at.to - at.from).max(1e-6);
        paint.push_clip(r);
        paint.rect(r, rgb(WELL));
        let bar_lo = at.from.floor() as i64;
        let bar_hi = at.to.ceil() as i64;
        let bar_now = i64::from(self.bar_now());
        for b in bar_lo..bar_hi {
            let a = ((b as f64 - at.from) / span) as f32;
            let e = (((b + 1) as f64 - at.from) / span) as f32;
            let region = stretch(r, a, e);
            let shade = if b % 2 == 0 { 0.09 } else { 0.03 };
            paint.rect(region, tint(at.colour, shade * loud));
            if b == bar_now && self.playing {
                let band = if at.big { 3.0 } else { 2.0 };
                let top = Rect::new(region.x, r.y, (region.w - 1.0).max(1.0), band);
                paint.rect(top, tint(at.colour, 0.85 * loud));
            }
            paint.rect(Rect::new(region.x, r.y, 1.0, r.h), tint(LINE, 0.9));
            for beat in 1..4 {
                let bx = ((b as f64 + f64::from(beat) / 4.0 - at.from) / span) as f32;
                let x = r.x + r.w * bx.clamp(0.0, 1.0);
                paint.rect(Rect::new(x, r.y, 1.0, r.h), tint(LINE, 0.28));
            }
        }
        let now = self.at();
        match part.kind {
            PartKind::Kit => {
                let a = part.cells.partition_point(|n| n.0 < at.from - 1e-6);
                let b = part.cells.partition_point(|n| n.0 < at.to - 1e-6);
                let window = part.cells.get(a..b).unwrap_or(&[]);
                let used: Vec<Drum> = Drum::ALL
                    .iter()
                    .copied()
                    .filter(|d| window.iter().any(|(_, _, t)| *t == Tone::Drum(*d)))
                    .collect();
                let n_rows = used.len().max(1);
                let row_h = r.h / n_rows as f32;
                let max_thick = (r.h * 0.55).max(2.5);
                let thick = (row_h * 0.72).clamp(2.5, max_thick);
                for (idx, (n_at, n_len, tone)) in window.iter().enumerate()
                {
                    let Tone::Drum(d) = *tone else { continue };
                    let (_, col) = drum_look(d);
                    let row = used.iter().position(|x| *x == d).unwrap_or(0);
                    let slot = n_rows.saturating_sub(1 + row);
                    let vel = part.notes.get(a + idx).map_or(0.8, |n| n[3]).clamp(0.0, 1.0);
                    let dur = n_len.max(1.0 / 16.0);
                    let mut box_r = stretch(
                        r,
                        ((n_at - at.from) / span) as f32,
                        ((n_at + dur - at.from) / span) as f32,
                    );
                    box_r.w = (box_r.w - 1.0).max(3.0);
                    let y = r.y + slot as f32 * row_h + (row_h - thick) * 0.5;
                    let hit = Rect::new(box_r.x, y, box_r.w, thick);
                    let lit = self.playing && *n_at <= now && now < n_at + dur;
                    let shade = if lit { 1.0 } else { (0.4 + 0.6 * vel) * loud };
                    paint.rect(hit, tint(col, shade));
                    if lit {
                        paint.outline(hit, 1.5, rgb(WHITE));
                    }
                }
            }
            PartKind::Pitched => {
                let from_f = at.from as f32;
                let to_f = at.to as f32;
                let span_f = span as f32;
                let a = part.notes.partition_point(|n| n[0] < from_f - 1e-4);
                let b = part.notes.partition_point(|n| n[0] < to_f - 1e-4);
                let thick = if at.big {
                    (r.h / 7.0).clamp(4.0, 10.0)
                } else {
                    (r.h / 5.0).clamp(2.5, 6.0)
                };
                let pre = a.saturating_sub(16);
                for [n_at, n_len, height, vel] in part.notes.get(pre..b).unwrap_or(&[]) {
                    if *n_at + *n_len <= from_f + 1e-4 {
                        continue;
                    }
                    let mut note = stretch(r, (n_at - from_f) / span_f, (n_at + n_len - from_f) / span_f);
                    note.w = (note.w - 1.0).max(3.0);
                    let y = r.bottom() - thick - (r.h - thick) * height.clamp(0.0, 1.0);
                    let box_r = Rect::new(note.x, y, note.w, thick);
                    let lit = self.playing
                        && f64::from(*n_at) <= now
                        && now < f64::from(*n_at + *n_len);
                    let shade = if lit {
                        1.0
                    } else {
                        (0.38 + 0.62 * vel.clamp(0.0, 1.0)) * loud
                    };
                    paint.rect(box_r, tint(at.colour, shade));
                    if lit {
                        paint.adding(|p| p.rect(box_r, tint(WHITE, 0.25 * loud)));
                        paint.outline(box_r, 1.5, rgb(WHITE));
                    }
                }
            }
            PartKind::Voiced | PartKind::Tape => {
                let from_f = at.from as f32;
                let to_f = at.to as f32;
                let span_f = span as f32;
                let a = part.notes.partition_point(|n| n[0] < from_f - 1e-4);
                let b = part.notes.partition_point(|n| n[0] < to_f - 1e-4);
                let mid = r.y + r.h / 2.0;
                paint.rect(Rect::new(r.x, mid, r.w, 1.0), tint(LINE, 0.5));
                for [n_at, n_len, _, vel] in part.notes.get(a..b).unwrap_or(&[]) {
                    let dur = n_len.max(1.0 / 16.0);
                    let mut note = stretch(r, (n_at - from_f) / span_f, (n_at + dur - from_f) / span_f);
                    note.w = (note.w - 1.0).max(3.0);
                    let h = (r.h * (0.28 + 0.64 * vel.clamp(0.0, 1.0))).max(3.0);
                    let box_r = Rect::new(note.x, mid - h / 2.0, note.w, h);
                    let lit = self.playing
                        && f64::from(*n_at) <= now
                        && now < f64::from(*n_at + dur);
                    let shade = if lit {
                        1.0
                    } else {
                        (0.42 + 0.58 * vel.clamp(0.0, 1.0)) * loud
                    };
                    paint.rect(box_r, tint(at.colour, shade));
                    if lit {
                        paint.outline(box_r, 1.5, rgb(WHITE));
                    }
                }
            }
        }
        if self.playing && (at.from..at.to).contains(&now) {
            let pos = ((now - at.from) / span).clamp(0.0, 1.0) as f32;
            const TRAIL: usize = 10;
            let lo = (pos - 0.06).max(0.0);
            for k in 0..TRAIL {
                let (t0, t1) = (k as f32 / TRAIL as f32, (k + 1) as f32 / TRAIL as f32);
                let part_r = stretch(r, lo + (pos - lo) * t0, lo + (pos - lo) * t1);
                paint.adding(|p| p.rect(part_r, tint(WHITE, 0.25 * t1 * t1 * loud)));
            }
            let x = r.x + r.w * pos;
            paint.rect(Rect::new(x - 1.0, r.y, 2.0, r.h), rgb(WHITE));
        }
        paint.pop_clip();
    }

    /// The tracker's rows: a line over each bar's first, a band on each
    /// beat, each part's column faintly in its colour, and the row
    /// playing lit.
    fn tracker_shapes(&self, grid: &Grid, px: Px, paint: &mut Paint) {
        let all = px(grid.rows);
        let n = grid.steps.len();
        for col in &grid.cols {
            if matches!(col.shows, Shows::Deck(_) | Shows::Part(_)) {
                let cells = Cells::new(col.x, grid.rows.y, col.w, grid.rows.height);
                paint.rect(px(cells), tint(col.colour, 0.05));
            }
        }
        for (k, step) in grid.steps.iter().enumerate() {
            let Some(step) = step else {
                continue;
            };
            let r = row(all, k, n);
            if step % STEPS == 0 {
                paint.rect(r, tint(WHITE, 0.07));
                paint.rect(Rect::new(r.x, r.y, r.w, 1.0), tint(TEXT, 0.5));
            } else if step % 4 == 0 {
                paint.rect(r, tint(WHITE, 0.035));
            }
        }
        if grid.steps.get(grid.middle()).is_some_and(Option::is_some) {
            let r = row(all, grid.middle(), n);
            paint.rect(r, tint(ACCENT, 0.3));
            paint.rect(Rect::new(r.x, r.y, r.w, 1.0), rgb(ACCENT));
            paint.rect(Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0), rgb(ACCENT));
        }
    }

    /// One bar of the script: the steps' lines, its moves as blocks over
    /// the steps they take, each tape's slices as blocks in the colour of
    /// what was struck there, the band's notes, and the playhead.
    fn bar_shapes(&self, at: &BarAt, px: Px, paint: &mut Paint) {
        let sheet = &self.sheet;
        let from = f64::from(at.bar);
        let now = at.bar == self.bar_now();
        let grid = px(at.grid);
        if now {
            paint.rect(px(at.area), rgb(PANEL));
        }
        for step in 0..STEPS {
            let x = grid.x + grid.w * step as f32 / STEPS as f32;
            let shade = if step % 4 == 0 { 0.9 } else { 0.35 };
            paint.rect(Rect::new(x, grid.y, 1.0, grid.h), tint(LINE, shade));
        }
        let cell = |line: u16| px(Cells::new(at.grid.x, at.grid.y + line, at.grid.width, 1));
        let span = |a: f64, b: f64| ((a - from) as f32, (b - from) as f32);
        let (moves, _) = lanes(self.moves_from(at.bar));
        for (lane, m) in moves {
            let (a, b) = span(m.from, m.to);
            let block = stretch(cell(lane as u16), a, b);
            paint.rect(block, tint(move_rgb(m.kind), 0.22));
            paint.rect(
                Rect::new(block.x, block.y, 3.0, block.h),
                rgb(move_rgb(m.kind)),
            );
        }
        let mut line = at.lanes;
        for d in &at.decks {
            let Some(tape) = sheet.tapes.get(*d) else {
                continue;
            };
            let lane = cell(line);
            for s in tape.within(from, from + 1.0) {
                let (a, b) = span(s.at, s.at + s.len);
                let mut block = stretch(lane, a, b);
                block.w = (block.w - 1.0).max(1.0);
                let mark = tape.slices.get(s.slice).and_then(|x| x.2);
                let lit = now && s.at <= self.at() && self.at() < s.at + s.len;
                let shade = match (lit, s.held) {
                    (true, _) => 1.0,
                    (_, true) => 0.22,
                    _ => 0.5,
                };
                let inset = Rect::new(block.x, block.y + 1.0, block.w, (block.h - 2.0).max(1.0));
                paint.rect(inset, tint(mark_look(mark).0, shade));
            }
            line += 1;
        }
        if at.band {
            let lane = cell(line);
            if at.decks.is_empty() {
                let inset = Rect::new(lane.x, lane.y + 1.0, lane.w, (lane.h - 2.0).max(1.0));
                paint.rect(inset, tint(WELL, 0.85));
            }
            let voices = self.voice_rows();
            let band = voices
                .iter()
                .filter(|v| (sheet.parts.get(v.part)).is_some_and(|p| p.kind != PartKind::Tape));
            for v in band {
                self.notes_shapes(v.part, v.colour, lane, (from, 1.0), paint);
            }
        }
        if now {
            let x = grid.x + grid.w * (self.at() - from) as f32;
            paint.rect(Rect::new(x - 1.0, grid.y, 2.0, grid.h), rgb(WHITE));
        }
    }

    /// A part's notes that begin in the `bars` bars from `from`, across
    /// `r`: each as long as it lasts, as high as it is, as bright as it
    /// is loud.
    fn notes_shapes(&self, part: usize, colour: u32, r: Rect, span: (f64, f64), paint: &mut Paint) {
        let Some(part) = self.sheet.parts.get(part) else {
            return;
        };
        let (from, bars) = (span.0 as f32, span.1 as f32);
        let a = part.notes.partition_point(|n| n[0] < from - 1e-4);
        let b = part.notes.partition_point(|n| n[0] < from + bars - 1e-4);
        let thick = (r.h / 5.0).clamp(2.0, 5.0);
        for [at, len, height, loud] in part.notes.get(a..b).unwrap_or(&[]) {
            let mut note = stretch(r, (at - from) / bars, (at + len - from) / bars);
            note.w = (note.w - 1.0).max(2.0);
            let y = r.bottom() - thick - (r.h - thick) * height.clamp(0.0, 1.0);
            let shade = 0.35 + 0.65 * loud.clamp(0.0, 1.0);
            paint.rect(Rect::new(note.x, y, note.w, thick), tint(colour, shade));
        }
    }

    /// The moves of this bar and the next, over the voices' lanes.
    fn strip_shapes(&self, r: Rect, paint: &mut Paint) {
        if self.sheet.moves.is_empty() {
            paint.rect(Rect::new(r.x + r.w / 2.0, r.y, 1.0, r.h), rgb(LINE));
            return;
        }
        let from = f64::from(self.bar_now());
        for m in self.sheet.moves_in(from, from + 2.0) {
            let (a, b) = ((m.from - from) / 2.0, (m.to - from) / 2.0);
            paint.rect(stretch(r, a as f32, b as f32), tint(move_rgb(m.kind), 0.25));
        }
    }

    /// The master: the mix's last moments as the lowest and the highest
    /// of each column, and its meter along a row (its RMS inside its
    /// peak, a tick where the peak is held, a mark every 12 dB).
    fn master_shapes(&self, at: &MasterAt, px: Px, paint: &mut Paint) {
        let master = &self.ears.master;
        let scope = px(at.scope);
        paint.rect(scope, rgb(WELL));
        let mid = scope.y + scope.h / 2.0;
        paint.rect(Rect::new(scope.x, mid, scope.w, 1.0), tint(LINE, 0.9));
        let n = master.columns.len().max(1) as f32;
        let w = scope.w / n;
        paint.push_clip(scope);
        for (k, (lo, hi)) in master.columns.iter().enumerate() {
            let (lo, hi) = (lo.clamp(-1.0, 1.0), hi.clamp(-1.0, 1.0));
            let y = mid - hi * scope.h * 0.48;
            let h = ((hi - lo) * scope.h * 0.48).max(1.0);
            let x = scope.x + w * k as f32;
            paint.rect(Rect::new(x, y, (w - 0.5).max(1.0), h), rgb(ACCENT));
        }
        paint.pop_clip();
        let cells = px(at.meter);
        let inset = (cells.h * 0.25).min(6.0);
        let meter = Rect::new(cells.x, cells.y + inset, cells.w, cells.h - 2.0 * inset);
        paint.rect(meter, rgb(BUTTON));
        let level = |x: f32| listen::meter(x, MASTER_RANGE);
        let zones: [(f32, f32, u32); 3] = [(0.0, 0.8, GREEN), (0.8, 0.95, AMBER), (0.95, 1.0, RED)];
        let peak = level(master.peak);
        for (a, b, colour) in zones {
            paint.rect(stretch(meter, a, b.min(peak)), tint(colour, 0.55));
        }
        let rms = stretch(meter, 0.0, level(master.rms));
        let inner = Rect::new(rms.x, rms.y + rms.h * 0.3, rms.w, rms.h * 0.4);
        paint.rect(inner, rgb(TEXT));
        for db in (0..=4).map(|k| k as f32 * 12.0) {
            let x = meter.x + meter.w * (1.0 - db / MASTER_RANGE);
            paint.rect(Rect::new(x - 1.0, meter.y, 1.0, meter.h), tint(DARK, 0.9));
        }
        let held = level(master.held.peak);
        if master.held.peak > 1e-4 {
            let x = meter.x + meter.w * held;
            let colour = if master.held.peak >= 1.0 { RED } else { WHITE };
            paint.rect(Rect::new(x - 1.0, cells.y, 2.0, cells.h), rgb(colour));
        }
    }

    /// A part's row: its scope's trace, its meter (a tick where its peak
    /// is held), and this bar and the next of what it plays.
    fn voice_shapes(&self, at: &VoiceAt, px: Px, paint: &mut Paint) {
        let name = self.sheet.parts.get(at.part).map_or("", |p| p.name);
        let muted = self.muted.contains(&name);
        let colour = if muted { LINE } else { at.colour };
        let scope = px(at.scope);
        let well = Rect::new(scope.x, scope.y + 1.0, scope.w, (scope.h - 2.0).max(1.0));
        paint.rect(well, rgb(WELL));
        let heard = self.ears.of(at.part);
        let mid = well.y + well.h / 2.0;
        let trace = heard.map_or(&[][..], |h| h.trace.as_slice());
        if trace.len() >= 2 {
            let most: f32 = trace.iter().fold(0.05, |m, x| m.max(x.abs()));
            // (Quiet parts are drawn larger, never so much that noise
            // looks like a note.)
            let gain = (0.9 / most).min(6.0f32);
            let step = well.w / (trace.len() - 1) as f32;
            let points: Vec<(f32, f32)> = (trace.iter().enumerate())
                .map(|(k, x)| {
                    let y = mid - (x * gain).clamp(-1.0, 1.0) * well.h * 0.46;
                    (well.x + step * k as f32, y)
                })
                .collect();
            paint.push_clip(well);
            paint.polyline(&points, 1.5, rgb(colour));
            paint.pop_clip();
        } else {
            paint.rect(Rect::new(well.x, mid, well.w, 1.0), tint(colour, 0.5));
        }
        let meter = px(at.meter);
        let meter = Rect::new(meter.x + 2.0, well.y, (meter.w - 4.0).max(2.0), well.h);
        paint.rect(meter, rgb(BUTTON));
        if let Some(heard) = heard {
            let level = listen::meter(heard.peak, VOICE_RANGE);
            let h = meter.h * level;
            let top = if heard.peak >= 1.0 { RED } else { colour };
            paint.rect(Rect::new(meter.x, meter.bottom() - h, meter.w, h), rgb(top));
            if heard.held.peak > 1e-4 {
                let y = meter.bottom() - meter.h * listen::meter(heard.held.peak, VOICE_RANGE);
                paint.rect(Rect::new(meter.x - 1.0, y, meter.w + 2.0, 2.0), rgb(WHITE));
            }
        }
        if at.lane.width == 0 {
            return;
        }
        let lane = px(at.lane);
        let lane = Rect::new(lane.x, lane.y + 1.0, lane.w, (lane.h - 2.0).max(1.0));
        paint.rect(lane, tint(WELL, 0.9));
        paint.rect(
            Rect::new(lane.x + lane.w / 2.0, lane.y, 1.0, lane.h),
            rgb(LINE),
        );
        let from = f64::from(self.bar_now());
        self.notes_shapes(at.part, colour, lane, (from, 2.0), paint);
        let x = lane.x + lane.w * ((self.at() - from) / 2.0) as f32;
        paint.rect(Rect::new(x, lane.y, 1.0, lane.h), tint(WHITE, 0.8));
    }
}

/// A fader: its track, the part of it under its value, and its knob
/// (amber while it is dragged).
fn fader_shapes(r: Rect, value: f32, dragged: bool, paint: &mut Paint) {
    let colour = if dragged { AMBER } else { ACCENT };
    let track = Rect::new(r.x, r.y + r.h * 0.42, r.w, (r.h * 0.16).max(2.0));
    paint.rect(track, rgb(BUTTON));
    paint.rect(stretch(track, 0.0, value), rgb(colour));
    let x = r.x + (r.w - 6.0).max(0.0) * value.clamp(0.0, 1.0);
    paint.rect(Rect::new(x, r.y + r.h * 0.18, 6.0, r.h * 0.64), rgb(TEXT));
}
