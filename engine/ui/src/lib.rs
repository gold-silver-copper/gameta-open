//! Widgets for gameta's apps and games, clickable by construction: a widget
//! that draws also records where it is and what a click there does, in the
//! same call, so nothing can be drawn that can't be clicked.
//!
//! # A frame
//!
//! ```no_run
//! # fn f(ui: &mut ui::Ui<u8>, input: &window::Input, p: &mut gpu::Paint, r: gpu::Rect) {
//! // In `Game::frame`: what the last drawn frame's widgets were asked to do.
//! for e in ui.input(input) {
//!     match (e.action, e.kind) {
//!         (1, ui::Kind::Click) => { /* play */ }
//!         (2, ui::Kind::Set(v) | ui::Kind::Drag(v)) => { /* volume = v */ }
//!         _ => {}
//!     }
//! }
//! // In `Game::render`, before drawing:
//! ui.begin();
//! ui.button(p, r, "play", false, 1);
//! # }
//! ```
//!
//! # The rules
//!
//! - **Hits**: what was drawn last, topmost (drawn last) first, takes the
//!   press. Something drawn over the screen (the list, the help sheet)
//!   covers it with a hit that closes it, so nothing behind gets the click.
//! - **Text fits**: [`Ui::label`] draws on one line at the paint's dot, else
//!   wrapped, else at a smaller dot, never cut with a mark. Text that can't
//!   fit even at one pixel a dot is clipped to its rectangle and counted
//!   ([`Ui::clipped`]), so a test can ask a whole screen for 0.
//! - **Sliders** take a press (the value under the pointer), a drag (until
//!   the button is let go, wherever the pointer goes) and the wheel.
//!   A press or the wheel starts a new step ([`Kind::Set`]); a drag goes on
//!   with it ([`Kind::Drag`]), which is what [`keep::History`] merges.

use gpu::{Color, Paint, Rect, rgb};
use window::{Button, Input, MouseButton, font};

pub mod keep;
mod screen;

pub use screen::{Screen, Window, run, shot};

/// How far one line of the wheel moves a slider.
pub const WHEEL_STEP: f32 = 0.025;

/// The colours widgets are drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Panels and the widgets' fill.
    pub panel: Color,
    /// Outlines and slider tracks.
    pub line: Color,
    pub text: Color,
    pub dim: Color,
    /// What is on, hovered or filled.
    pub accent: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
}

/// What happened to a widget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Click,
    RightClick,
    /// A slider set to this value (0..=1) by a press or the wheel: a new step.
    Set(f32),
    /// The slider a press began on, dragged on to this value.
    Drag(f32),
    /// The drag let go.
    Release,
    /// The wheel over something that isn't a slider, in lines (up is positive).
    Scroll(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event<A> {
    pub action: A,
    pub kind: Kind,
    /// The pointer, in pixels.
    pub at: (f32, f32),
}

#[derive(Clone, Debug)]
struct Hit<A> {
    rect: Rect,
    action: A,
    /// A slider's track and value.
    slider: Option<(Rect, f32)>,
    /// Part of a list over the screen, which the wheel scrolls.
    page: Option<Paging>,
}

/// What a part of a list over the screen does besides being clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paging {
    /// A row: its click is its own.
    Row,
    /// The card under the rows: a click there does nothing.
    Body,
    /// An arrow: a click moves the list this many rows.
    Move(i64),
}

/// The widgets of the frame drawn last, and the drag in progress.
pub struct Ui<A> {
    pub theme: Theme,
    /// The smallest dot a text is drawn at. By itself 1: a text that does
    /// not fit its rectangle is drawn smaller until it does. An app that
    /// wants one size of text everywhere sets it to its dot: a text that
    /// does not fit is then cut and counted ([`Ui::clipped`]), never made
    /// smaller.
    pub floor: f32,
    hits: Vec<Hit<A>>,
    hover: Option<Rect>,
    drag: Option<Hit<A>>,
    clipped: usize,
    /// The open list's first row shown (none: no list is open), and the
    /// most it can be.
    from: Option<usize>,
    last_from: usize,
    /// A list over the screen was drawn since [`Ui::begin`].
    listed: bool,
}

impl<A: Clone> Ui<A> {
    pub fn new(theme: Theme) -> Ui<A> {
        Ui {
            theme,
            floor: 1.0,
            hits: Vec::new(),
            hover: None,
            drag: None,
            clipped: 0,
            from: None,
            last_from: 0,
            listed: false,
        }
    }

    /// Starts drawing a frame: the last frame's widgets are forgotten.
    pub fn begin(&mut self) {
        self.hits.clear();
        self.clipped = 0;
        // A list that was closed opens anew next time.
        if !self.listed {
            self.from = None;
        }
        self.listed = false;
    }

    /// Moves the open list by `rows`, within its length.
    fn turn(&mut self, rows: i64) {
        let to = (self.from.unwrap_or(0) as i64 + rows).clamp(0, self.last_from as i64);
        self.from = Some(to.max(0) as usize);
    }

    /// Texts drawn since [`Ui::begin`] that did not fit their rectangle.
    pub fn clipped(&self) -> usize {
        self.clipped
    }

    /// Every clickable rectangle drawn since [`Ui::begin`] and its action,
    /// bottom first (for tests that click everything).
    pub fn targets(&self) -> impl Iterator<Item = (Rect, &A)> {
        self.hits.iter().map(|h| (h.rect, &h.action))
    }

    /// The clickable rectangles drawn since [`Ui::begin`] that are narrower
    /// or lower than `least` pixels (for tests that hold a least size of
    /// what is to click).
    pub fn smaller(&self, least: f32) -> impl Iterator<Item = (Rect, &A)> {
        self.targets()
            .filter(move |(r, _)| r.w < least || r.h < least)
    }

    /// Whether a slider is being dragged.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether the pointer is over a widget.
    pub fn over(&self) -> bool {
        self.hover.is_some()
    }

    /// What the input does to the widgets drawn last.
    pub fn input(&mut self, input: &Input) -> Vec<Event<A>> {
        let left = Button::Mouse(MouseButton::Left);
        let at = input.cursor.map(|[x, y]| (x, y));
        let mut out = Vec::new();
        if let Some(d) = &self.drag {
            if input.held(left) {
                if let (Some(at), Some((track, _))) = (at, d.slider) {
                    out.push(Event {
                        action: d.action.clone(),
                        kind: Kind::Drag(value(track, at.0)),
                        at,
                    });
                }
            } else {
                out.push(Event {
                    action: d.action.clone(),
                    kind: Kind::Release,
                    at: at.unwrap_or_default(),
                });
                self.drag = None;
            }
        }
        let top = at.and_then(|at| self.hits.iter().rev().find(|h| h.rect.contains(at)));
        self.hover = top.map(|h| h.rect);
        let (Some(at), Some(top)) = (at, top.cloned()) else {
            return out;
        };
        let [_, wheel] = input.wheel;
        if let Some(paging) = top.page {
            // A list over the screen: the wheel scrolls it, a line at least.
            if wheel != 0.0 {
                self.turn(-(wheel.signum() * wheel.abs().round().max(1.0)) as i64);
            }
            match paging {
                Paging::Row => {}
                Paging::Move(rows) => {
                    if input.pressed(left) {
                        self.turn(rows);
                    }
                    return out;
                }
                Paging::Body => return out,
            }
        }
        let mut push = |kind| {
            out.push(Event {
                action: top.action.clone(),
                kind,
                at,
            })
        };
        if input.pressed(left) {
            match top.slider {
                Some((track, _)) => {
                    push(Kind::Set(value(track, at.0)));
                    self.drag = Some(top.clone());
                }
                None => push(Kind::Click),
            }
        } else if input.pressed(Button::Mouse(MouseButton::Right)) {
            push(Kind::RightClick);
        }
        if wheel != 0.0 && self.drag.is_none() && top.page.is_none() {
            push(match top.slider {
                Some((_, v)) => Kind::Set((v + wheel * WHEEL_STEP).clamp(0.0, 1.0)),
                None => Kind::Scroll(wheel),
            });
        }
        out
    }

    /// Makes `r` clickable for `action` without drawing anything (a canvas).
    pub fn area(&mut self, r: Rect, action: A) {
        self.hits.push(Hit {
            rect: r,
            action,
            slider: None,
            page: None,
        });
    }

    /// Whether the pointer was over `r`, the topmost widget, last frame.
    pub fn hovered(&self, r: Rect) -> bool {
        self.hover == Some(r)
    }

    /// `text` inside `r` (see the crate's rules), vertically centred.
    pub fn label(&mut self, p: &mut Paint, r: Rect, text: &str, color: Color, align: Align) {
        if !draw_text(p, r, text, color, align, false, self.floor) {
            self.clipped += 1;
        }
    }

    /// A button; `on` lights it (a toggle that is on, the tab shown).
    pub fn button(&mut self, p: &mut Paint, r: Rect, label: &str, on: bool, action: A) {
        let t = self.theme;
        let hot = self.hovered(r);
        let fill = if on {
            t.accent.mix(t.panel, 0.45)
        } else if hot {
            t.panel.mix(t.accent, 0.2)
        } else {
            t.panel
        };
        p.rect(r, fill);
        p.outline(r, 1.0, if on || hot { t.accent } else { t.line });
        self.label(p, inside(p, r), label, t.text, Align::Centre);
        self.area(r, action);
    }

    /// Buttons that read as one row (tabs, a bar): every label at the size
    /// the longest one fits, so they don't change size from one to the next.
    pub fn buttons<'a>(
        &mut self,
        p: &mut Paint,
        items: impl IntoIterator<Item = (Rect, &'a str, bool, A)>,
    ) {
        let items: Vec<_> = items.into_iter().collect();
        let old = p.dot;
        p.dot = sized(
            p,
            items.iter().map(|(r, l, ..)| (inside(p, *r), *l)),
            self.floor,
        );
        for (r, label, on, action) in items {
            self.button(p, r, label, on, action);
        }
        p.dot = old;
    }

    /// A row of a list: its text on the left, lit when `on`.
    pub fn row(&mut self, p: &mut Paint, r: Rect, text: &str, on: bool, action: A) {
        let t = self.theme;
        if on {
            p.rect(r, t.accent.with_alpha(0.25));
            p.rect(Rect::new(r.x, r.y, p.dot.max(2.0), r.h), t.accent);
        } else if self.hovered(r) {
            p.rect(r, t.accent.with_alpha(0.12));
        }
        self.label(p, row_inside(p, r), text, t.text, Align::Left);
        self.area(r, action);
    }

    /// `items` as rows of `row_h` from the top of `r`, as many as fit, the
    /// `picked` one lit. Returns how many were drawn.
    pub fn list<S: AsRef<str>>(
        &mut self,
        p: &mut Paint,
        r: Rect,
        row_h: f32,
        items: &[S],
        picked: Option<usize>,
        action: impl Fn(usize) -> A,
    ) -> usize {
        // Half a pixel to spare: a list sized for its rows keeps them all.
        let n = items
            .len()
            .min(((r.h + 0.5) / row_h.max(1.0)).floor() as usize);
        let row = |i: usize| Rect::new(r.x, r.y + i as f32 * row_h, r.w, row_h);
        let old = p.dot;
        p.dot = sized(
            p,
            items
                .iter()
                .take(n)
                .enumerate()
                .map(|(i, t)| (row_inside(p, row(i)), t.as_ref())),
            self.floor,
        );
        for (i, item) in items.iter().take(n).enumerate() {
            self.row(p, row(i), item.as_ref(), picked == Some(i), action(i));
        }
        p.dot = old;
        n
    }

    /// A slider: its name, the track (`value` in 0..=1) and a readout.
    pub fn slider(
        &mut self,
        p: &mut Paint,
        r: Rect,
        name: &str,
        value: f32,
        readout: &str,
        action: A,
    ) {
        let t = self.theme;
        let v = value.clamp(0.0, 1.0);
        let mut row = r;
        let left = row.take_left(r.w * 0.34);
        self.label(p, left, name, t.text, Align::Left);
        if !readout.is_empty() {
            let right = row.take_right(r.w * 0.16);
            self.label(p, right, readout, t.dim, Align::Centre);
        }
        let pad = p.dot * 3.0;
        let th = (row.h * 0.22).max(2.0);
        let track = Rect::new(
            row.x + pad,
            row.y + (row.h - th) / 2.0,
            row.w - 2.0 * pad,
            th,
        );
        let hot = self.hovered(r) || self.drag.as_ref().is_some_and(|d| d.rect == r);
        p.rect(track, t.line);
        p.rect(Rect::new(track.x, track.y, track.w * v, th), t.accent);
        let kw = (p.dot * 3.0).max(4.0);
        let kh = row.h * 0.7;
        p.rect(
            Rect::new(
                track.x + track.w * v - kw / 2.0,
                row.y + (row.h - kh) / 2.0,
                kw,
                kh,
            ),
            if hot {
                t.text
            } else {
                t.accent.mix(t.text, 0.4)
            },
        );
        self.hits.push(Hit {
            rect: r,
            action,
            slider: Some((track, v)),
            page: None,
        });
    }

    /// A value stepped down and up by two buttons, with its name.
    pub fn stepper(&mut self, p: &mut Paint, r: Rect, name: &str, value: &str, down: A, up: A) {
        let t = self.theme;
        let mut row = r;
        if !name.is_empty() {
            let left = row.take_left(r.w * 0.34);
            self.label(p, left, name, t.text, Align::Left);
        }
        let bw = (row.h * 1.4).min(row.w / 4.0);
        let minus = row.take_left(bw);
        let plus = row.take_right(bw);
        self.button(p, minus, "-", false, down);
        self.button(p, plus, "+", false, up);
        self.label(p, row, value, t.text, Align::Centre);
    }

    /// A card over `screen` with `title`, a close button and a row per item
    /// (as many as fit), the `picked` one lit: the choice as it is now. It
    /// opens showing that row, else from the top. Clicking off the card
    /// closes it.
    #[allow(clippy::too_many_arguments)]
    pub fn pick<S: AsRef<str>>(
        &mut self,
        p: &mut Paint,
        screen: Rect,
        title: &str,
        items: &[S],
        picked: Option<usize>,
        action: impl Fn(usize) -> A,
        close: A,
    ) {
        self.listed = true;
        let card = self.card(p, screen, close.clone(), items.len().max(1));
        let mut inner = card.shrink(p.dot * 4.0);
        let lh = p.line_height();
        let row_h = lh * 1.5;
        let mut head = inner.take_top(lh * 1.6);
        let shut = head.take_right(p.text_width("close") + p.dot * 8.0);
        inner.take_top(p.dot * 2.0);
        // The whole card, its title and edge too: only a click off it closes.
        self.hits.push(Hit {
            rect: card,
            action: close.clone(),
            slider: None,
            page: Some(Paging::Body),
        });
        // Rows that fit; when there are more items, the last row pages.
        let fit = ((inner.h + 0.5) / row_h).floor() as usize;
        let more = items.len() > fit;
        let shown = if more {
            fit.saturating_sub(1).max(1)
        } else {
            fit
        };
        self.last_from = items.len().saturating_sub(shown);
        // Opened now: the page the lit row is on.
        let opens = picked.map_or(0, |k| k - k % shown.max(1));
        let from = self.from.unwrap_or(opens).min(self.last_from);
        self.from = Some(from);
        let title = if more {
            let to = (from + shown).min(items.len());
            format!("{title}  ({}-{to} of {})", from + 1, items.len())
        } else {
            title.to_string()
        };
        self.label(p, head, &title, self.theme.text, Align::Left);
        self.button(p, shut, "close", false, close.clone());
        if items.is_empty() {
            self.label(p, inner, "nothing yet", self.theme.dim, Align::Left);
        }
        let rows = items
            .get(from..(from + shown).min(items.len()))
            .unwrap_or_default();
        let lit = picked.and_then(|k| k.checked_sub(from));
        let drawn = self.list(p, inner, row_h, rows, lit, |i| action(from + i));
        let n = self.hits.len();
        for h in self.hits.iter_mut().skip(n.saturating_sub(drawn)) {
            h.page = Some(Paging::Row);
        }
        if more {
            let mut bar = Rect::new(inner.x, inner.y + shown as f32 * row_h, inner.w, row_h);
            let half = bar.w / 2.0;
            let up = bar.take_left(half).shrink(p.dot);
            let down = bar.shrink(p.dot);
            let step = shown as i64;
            for (r, label, rows) in [(up, "up", -step), (down, "down", step)] {
                self.button(p, r, label, false, close.clone());
                if let Some(h) = self.hits.last_mut() {
                    h.page = Some(Paging::Move(rows));
                }
            }
        }
    }

    /// `text` over `screen` in a card, wrapped (and shrunk) to fit; a click
    /// anywhere closes it. A line break in `text` starts a new line.
    pub fn sheet(&mut self, p: &mut Paint, screen: Rect, text: &str, close: A) {
        let card = screen.shrink(screen.w.min(screen.h) * 0.06);
        p.rect(screen, rgb(0).with_alpha(0.6));
        p.rect(card, self.theme.panel);
        p.outline(card, 2.0, self.theme.accent);
        self.area(screen, close);
        if !draw_text(
            p,
            card.shrink(p.dot * 8.0),
            text,
            self.theme.text,
            Align::Left,
            true,
            self.floor,
        ) {
            self.clipped += 1;
        }
    }

    /// A card centred on `screen` tall enough for `rows` list rows (at most
    /// the screen's 85 %), over a shade that closes it.
    fn card(&mut self, p: &mut Paint, screen: Rect, close: A, rows: usize) -> Rect {
        let lh = p.line_height();
        let w = (screen.w * 0.6).max(p.text_width("x") * 40.0).min(screen.w);
        let h = (lh * (1.6 + 1.5 * rows as f32) + p.dot * 10.0).min(screen.h * 0.85);
        let card = Rect::new(
            screen.x + (screen.w - w) / 2.0,
            screen.y + (screen.h - h) / 2.0,
            w,
            h,
        );
        p.rect(screen, rgb(0).with_alpha(0.6));
        self.area(screen, close);
        p.rect(card, self.theme.panel);
        p.outline(card, 2.0, self.theme.accent);
        card
    }
}

/// Where `x` falls along `track`, 0..=1.
fn value(track: Rect, x: f32) -> f32 {
    ((x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0)
}

/// Where a button's label goes: room for the outline above and below, a
/// little more at the sides.
fn inside(p: &Paint, r: Rect) -> Rect {
    let pad = (p.dot * 2.0).min(r.w * 0.1);
    Rect::new(r.x + pad, r.y + 1.0, r.w - 2.0 * pad, r.h - 2.0)
}

fn row_inside(p: &Paint, r: Rect) -> Rect {
    let pad = p.dot * 3.0;
    Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, r.h)
}

/// The largest dot (at most the paint's) at which every text fits its
/// rectangle; 1 when one fits at no dot (it is then counted where drawn).
/// Set `p.dot` to it to draw a group of labels at one size.
pub fn one_size<'a>(p: &Paint, items: impl IntoIterator<Item = (Rect, &'a str)>) -> f32 {
    sized(p, items, 1.0)
}

/// [`one_size`], never under `floor` ([`Ui::floor`]).
fn sized<'a>(p: &Paint, items: impl IntoIterator<Item = (Rect, &'a str)>, floor: f32) -> f32 {
    let floor = lowest(p, floor);
    items
        .into_iter()
        .map(|(r, t)| fit(p, r, t, floor).map_or(floor, |(d, _)| d))
        .fold(p.dot, f32::min)
}

/// The smallest whole dot a text may take under `floor`: 1 at least, the
/// paint's own at most.
fn lowest(p: &Paint, floor: f32) -> f32 {
    floor.ceil().clamp(1.0, p.dot.floor().max(1.0))
}

/// `text` as it fits `w` pixels on one line at the paint's dot: whole, or
/// its first letters and two dots. For where a text must keep its size and
/// its place has no more room.
pub fn cut(p: &Paint, text: &str, w: f32) -> String {
    if p.text_width(text) - p.dot <= w {
        return text.to_string();
    }
    let adv = p.text_width(" ");
    let dots = p.text_width("..");
    let mut end = 0;
    for (k, (i, ch)) in text.char_indices().enumerate() {
        if (k + 1) as f32 * adv + dots - p.dot > w {
            break;
        }
        end = i + ch.len_utf8();
    }
    format!("{}..", text.get(..end).unwrap_or_default().trim_end())
}

/// Whether `text` fits `r` at some dot (one pixel or more) with no word
/// broken: for text worth showing only whole.
pub fn fits(p: &Paint, r: Rect, text: &str) -> bool {
    fit_at(p, r, text, true, 1.0).is_some()
}

/// The largest whole dot (at most `p.dot`) and column count at which `text`
/// fits `r`, keeping words whole if possible; `None`: not even at `floor`.
fn fit(p: &Paint, r: Rect, text: &str, floor: f32) -> Option<(f32, usize)> {
    fit_at(p, r, text, true, floor).or_else(|| fit_at(p, r, text, false, floor))
}

/// [`fit`], with every word kept `whole` or not.
fn fit_at(p: &Paint, r: Rect, text: &str, whole: bool, floor: f32) -> Option<(f32, usize)> {
    let (advance, line) = (font::ADVANCE as f32, font::LINE as f32);
    let top = p.dot.floor().max(1.0) as u32;
    let longest = text.split_whitespace().map(|w| w.chars().count()).max();
    let low = lowest(p, floor) as u32;
    (low..=top).rev().find_map(|d| {
        let d = d as f32;
        // The last character needs no space after it, the last line none below.
        let cols = ((r.w / d + 1.0) / advance).floor().max(0.0) as usize;
        let rows = ((r.h / d + 2.0) / line).floor().max(0.0) as usize;
        if cols == 0 || (whole && longest.is_some_and(|n| n > cols)) {
            return None;
        }
        (wrap_rows(text, cols) <= rows).then_some((d, cols))
    })
}

/// Draws `text` in `r`, centred vertically unless `top`. False when it
/// didn't fit even at a dot of 1 (it is then clipped to `r`).
fn draw_text(
    p: &mut Paint,
    r: Rect,
    text: &str,
    color: Color,
    align: Align,
    top: bool,
    floor: f32,
) -> bool {
    let (d, cols, fits) = match fit(p, r, text, floor) {
        Some((d, cols)) => (d, cols, true),
        None => {
            let d = lowest(p, floor);
            let cols = ((r.w / d + 1.0) / font::ADVANCE as f32).floor().max(1.0) as usize;
            (d, cols, false)
        }
    };
    let lines = wrap(text, cols);
    let line = font::LINE as f32 * d;
    let block = lines.len() as f32 * line - 2.0 * d;
    let y0 = if top || !fits {
        r.y
    } else {
        r.y + (r.h - block) / 2.0
    } - d;
    let old = p.dot;
    p.dot = d;
    p.push_clip(r);
    for (k, l) in lines.iter().enumerate() {
        let x = match align {
            Align::Left => r.x,
            Align::Centre => r.x + (r.w - p.text_width(l) + d) / 2.0,
        };
        p.text(x, y0 + k as f32 * line, l, color);
    }
    p.pop_clip();
    p.dot = old;
    fits
}

fn wrap_rows(text: &str, cols: usize) -> usize {
    let cols = cols.max(1);
    let mut rows = 0;
    for para in text.split('\n') {
        let mut len = 0;
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let wlen = word.chars().count();
            if len > 0 && len + 1 + wlen <= cols {
                len += 1 + wlen;
            } else {
                if len > 0 {
                    rows += 1;
                }
                let full = wlen.saturating_sub(1) / cols;
                rows += full;
                len = wlen - full * cols;
            }
        }
        rows += 1;
    }
    rows
}

/// `text` broken into lines of at most `cols` characters, at spaces where it
/// can and inside a word only when the word alone is longer; `\n` breaks.
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let cols = cols.max(1);
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        let mut len = 0;
        for mut word in para.split(' ').filter(|w| !w.is_empty()) {
            let wlen = word.chars().count();
            if len > 0 && len + 1 + wlen <= cols {
                line.push(' ');
                line.push_str(word);
                len += 1 + wlen;
                continue;
            }
            if len > 0 {
                lines.push(std::mem::take(&mut line));
            }
            let mut rem = wlen;
            while rem > cols {
                let cut = word.char_indices().nth(cols).map_or(word.len(), |(i, _)| i);
                lines.push(word.get(..cut).unwrap_or_default().to_owned());
                word = word.get(cut..).unwrap_or_default();
                rem -= cols;
            }
            len = rem;
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}
