//! The screen is the song's page. It scrolls so that what sounds sits a
//! third of the way down; an expression that sounds is lit in its
//! player's ink, the innermost brightest, fading as it ends; what has
//! passed dims and what is to come is quiet. Lines are written a bar
//! before they sound; a step's new expression is written under it and
//! folds away when it is done; a string's letters light a sixteenth at a
//! time as they are played. Around the page: the song, where it is, the
//! stations and Next.

use crate::band::Selection;
use crate::page::{Page, Shift};
use crate::read::Pos;
use std::sync::Arc;
use tui::crossterm::event::{
    Event, KeyCode, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use tui::ratatui::Frame;
use tui::ratatui::buffer::Buffer;
use tui::ratatui::layout::Rect;
use tui::ratatui::style::Modifier;

/// The fewest columns and rows the page is laid out for: the font is as
/// large as still gives this many.
pub const LEAST: [u16; 2] = [100, 34];
/// How long a sounding expression takes to fade when it ends, and a step
/// to fold away (bars).
pub const FADE: f64 = 0.5;
pub const FOLD: f64 = 0.5;
/// The margin's width: a line's first bar.
pub const GUTTER: u16 = 6;

/// The paper and the inks.
pub mod ink {
    pub const PAPER: u32 = 0x0E0D0B;
    /// Text that never sounds itself (a tempo, the players).
    pub const FRAME: u32 = 0x77705F;
    pub const TO_COME: u32 = 0x6A6457;
    pub const SOUNDING: u32 = 0x9C937E;
    pub const PASSED: u32 = 0x46423A;
    pub const REMARK: u32 = 0x56604F;
    pub const TITLE: u32 = 0xE8DFC8;
    pub const QUIET: u32 = 0x6A6457;
    pub const ALERT: u32 = 0xE0A85A;
    /// The band's own ink, for what no one player is given.
    pub const BAND: u32 = 0xE8DFC8;
    /// The players' inks, in the order they are first heard.
    pub const PLAYERS: [u32; 9] = [
        0xE0A85A, 0x5FC4B8, 0xE07A8C, 0xA58BE0, 0x9CC46A, 0x6FA8E0, 0xD98A5F, 0xD8CFA0, 0xC77FC0,
    ];

    pub fn player(k: Option<u8>) -> u32 {
        k.and_then(|k| PLAYERS.get(usize::from(k) % PLAYERS.len()).copied())
            .unwrap_or(BAND)
    }

    /// `a`, `t` of the way to `b`.
    pub fn mix(a: u32, b: u32, t: f32) -> u32 {
        let t = t.clamp(0.0, 1.0);
        let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
        let m = |s: u32| (ch(a, s) + (ch(b, s) - ch(a, s)) * t).round() as u32;
        (m(16) << 16) | (m(8) << 8) | m(0)
    }

    pub fn cell(c: u32) -> tui::ratatui::style::Color {
        let [_, r, g, b] = c.to_be_bytes();
        tui::ratatui::style::Color::Rgb(r, g, b)
    }
}

/// What the screen asks of the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Next,
    Toggle,
    Genre(Selection),
    Volume(f32),
}

/// What a place on the screen does when clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Next,
    Toggle,
    Pick(Selection),
}

/// A row of the screen's page: a line of the page, or a row a step wrote
/// under one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row {
    Line(u32),
    Shift(u32, u32),
}

/// How brightly a character is lit now, and in whose ink.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    pub heat: f32,
    pub depth: u16,
    pub ink: Option<u8>,
}

pub struct View {
    pub page: Arc<Page>,
    /// Where the sound card is in the song (bars).
    pub bar: f64,
    pub selection: Selection,
    pub playing: bool,
    pub volume: f32,
    /// The mix's level now (0..1).
    pub level: f32,
    pub busy: String,
    pub note: String,
    pub asked: Vec<Ask>,
    pub closed: bool,
    /// The first row shown, eased toward where it should be.
    scroll: f64,
    settled: bool,
    rows: Vec<Row>,
    glow: Vec<Vec<Glow>>,
    lit: Vec<(Pos, u32, Option<u8>)>,
    hits: Vec<(Rect, Act)>,
    /// The page's place on the screen when last drawn.
    pub body: Rect,
}

impl View {
    pub fn new(selection: Selection, page: Arc<Page>) -> View {
        View {
            page,
            bar: 0.0,
            selection,
            playing: true,
            volume: 0.8,
            level: 0.0,
            busy: String::new(),
            note: String::new(),
            asked: Vec::new(),
            closed: false,
            scroll: 0.0,
            settled: false,
            rows: Vec::new(),
            glow: Vec::new(),
            lit: Vec::new(),
            hits: Vec::new(),
            body: Rect::default(),
        }
    }

    /// A new song's page: drawn from its top, at once.
    pub fn show(&mut self, page: Arc<Page>) {
        if !Arc::ptr_eq(&self.page, &page) {
            self.page = page;
            self.settled = false;
        }
    }

    #[cfg(test)]
    pub fn hits(&self) -> &[(Rect, Act)] {
        &self.hits
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn glow(&self, p: Pos) -> Glow {
        let line = self.glow.get(p.line as usize);
        line.and_then(|l| l.get(p.col as usize))
            .copied()
            .unwrap_or_default()
    }

    /// The letters of strings lit now: where, the step's index there, and
    /// whose. For a step's row the line is the page's line count plus its
    /// shift's place times a thousand, plus its row.
    pub fn lit_letters(&self) -> &[(Pos, u32, Option<u8>)] {
        &self.lit
    }

    /// The first row shown now.
    pub fn top(&self) -> usize {
        self.scroll.round().max(0.0) as usize
    }

    /// A frame's time goes by: everything that depends on the bar worked
    /// out, the scroll eased toward its place (`dt` seconds).
    pub fn listen(&mut self, dt: f32) {
        self.lay_rows();
        self.light();
        let height = if self.body.height > 0 {
            self.body.height
        } else {
            LEAST[1] - 4
        };
        let target = self.target(height);
        if !self.settled || dt <= 0.0 {
            self.scroll = target;
            self.settled = true;
        } else {
            let k = 1.0 - (-f64::from(dt) * 5.0).exp();
            self.scroll += (target - self.scroll) * k;
        }
    }

    /// The rows in order: each line begun to be written (the page grows
    /// as it is written), then what steps wrote under it, as much of each
    /// as is written or not yet folded away.
    fn lay_rows(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.rows.clear();
        for (l, line) in page.lines.iter().enumerate() {
            if bar < line.written {
                continue;
            }
            self.rows.push(Row::Line(l as u32));
            for (k, s) in page.shifts.iter().enumerate() {
                if s.under as usize != l {
                    continue;
                }
                for r in 0..shown_rows(s, bar) {
                    self.rows.push(Row::Shift(k as u32, r as u32));
                }
            }
        }
    }

    /// The row the eye should be on, a third of the way down: the start of
    /// the busiest expression sounding (below the song's own), the one
    /// with the most sounding inside it; of those, the latest begun.
    fn target(&self, height: u16) -> f64 {
        let page = &self.page;
        let bar = self.bar;
        let now = || (page.lits.iter()).filter(move |l| l.from <= bar && bar < l.to && l.depth > 0);
        let busy = |o: &crate::page::Lit| now().filter(|l| o.holds(l.start)).count();
        let focus = now().max_by(|a, b| {
            (busy(a), a.from)
                .partial_cmp(&(busy(b), b.from))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let line = focus.map_or(0, |l| l.start.line);
        let row = self
            .rows
            .iter()
            .position(|r| *r == Row::Line(line))
            .unwrap_or(0);
        let third = f64::from(height) / 3.0;
        let most = (self.rows.len() as f64 - f64::from(height) * 0.75).max(0.0);
        (row as f64 - third).clamp(0.0, most)
    }

    /// How brightly each character is lit now: every expression sounding
    /// (or fading), the deepest of them brightest.
    fn light(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.glow.resize(page.lines.len(), Vec::new());
        for (g, line) in self.glow.iter_mut().zip(&page.lines) {
            g.clear();
            g.resize(line.chars.len(), Glow::default());
        }
        let on = |l: &&crate::page::Lit| l.from <= bar && bar < l.to + FADE;
        let sounding = page.lits.iter().filter(on).filter(|l| bar < l.to);
        let (lo, hi) = sounding.fold((u16::MAX, 0), |(a, b), l| (a.min(l.depth), b.max(l.depth)));
        for lit in page.lits.iter().filter(on) {
            let fade = if bar < lit.to {
                1.0
            } else {
                1.0 - (bar - lit.to) / FADE
            };
            let rel = match hi > lo {
                true => f64::from(lit.depth.saturating_sub(lo)) / f64::from(hi - lo),
                false => 1.0,
            };
            if rel <= 0.0 && hi > lo {
                continue;
            }
            let heat = (rel.powf(0.8) * fade) as f32;
            for l in lit.start.line..=lit.end.line {
                let Some(g) = self.glow.get_mut(l as usize) else {
                    continue;
                };
                let a = if l == lit.start.line {
                    lit.start.col as usize
                } else {
                    0
                };
                let b = if l == lit.end.line {
                    lit.end.col as usize + 1
                } else {
                    g.len()
                };
                for cell in g.iter_mut().take(b).skip(a) {
                    let deeper = lit.depth > cell.depth;
                    if deeper || (lit.depth == cell.depth && heat > cell.heat) {
                        *cell = Glow {
                            heat,
                            depth: lit.depth,
                            ink: lit.ink,
                        };
                    }
                }
            }
        }
        self.light_letters();
    }

    /// Each string's letter played now: the sixteenth since the
    /// expression that plays it began (the deepest around it).
    fn light_letters(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        self.lit.clear();
        for steps in &page.steps {
            let at = steps.pos();
            let around = page
                .lits
                .iter()
                .filter(|l| l.from <= bar && bar < l.to && l.holds(at))
                .filter(|l| Some(l.depth) == steps.depth);
            let Some(lit) = around.max_by_key(|l| l.depth) else {
                continue;
            };
            let sixteenths = page.step_at(steps.cells.len(), bar - lit.from);
            if let Some(at) = steps.at(sixteenths) {
                self.lit.push((at, 0, lit.ink));
            }
        }
        for (k, s) in page.shifts.iter().enumerate() {
            if !(s.from <= bar && bar < s.to) {
                continue;
            }
            for steps in &s.steps {
                let sixteenths = page.step_at(steps.cells.len(), bar - s.from);
                if let Some(at) = steps.at(sixteenths) {
                    let line = page.lines.len() as u32 + 1000 * k as u32 + at.line;
                    self.lit.push((Pos { line, col: at.col }, 0, s.ink));
                }
            }
        }
    }

    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                self.key(key.code, key.kind == KeyEventKind::Repeat);
            }
            Event::Mouse(m) => self.mouse(*m),
            _ => {}
        }
    }

    pub fn key(&mut self, code: KeyCode, repeat: bool) {
        let step = |v: &View, by: f32| Ask::Volume((v.volume + by).clamp(0.0, 1.0));
        match code {
            KeyCode::Char('-' | '_') | KeyCode::Down => {
                let a = step(self, -0.05);
                self.asked.push(a);
            }
            KeyCode::Char('=' | '+') | KeyCode::Up => {
                let a = step(self, 0.05);
                self.asked.push(a);
            }
            _ if repeat => {}
            KeyCode::Char('n' | 'N') => self.asked.push(Ask::Next),
            KeyCode::Char(' ') => self.asked.push(Ask::Toggle),
            KeyCode::Char('g' | 'G') => self.pick(self.selection.next()),
            KeyCode::Char(c @ '0'..='9') => {
                let k = c as usize - '0' as usize;
                if let Some(s) = Selection::all().nth(k) {
                    self.pick(s);
                }
            }
            KeyCode::Esc => self.closed = true,
            _ => {}
        }
    }

    fn pick(&mut self, s: Selection) {
        self.selection = s;
        self.asked.push(Ask::Genre(s));
    }

    fn mouse(&mut self, m: MouseEvent) {
        if m.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let at = (m.column, m.row).into();
        let hit = self.hits.iter().find(|(r, _)| r.contains(at)).map(|h| h.1);
        match hit {
            Some(Act::Next) => self.asked.push(Ask::Next),
            Some(Act::Toggle) => self.asked.push(Ask::Toggle),
            Some(Act::Pick(s)) => self.pick(s),
            None => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        self.hits.clear();
        let buf = frame.buffer_mut();
        for cell in buf.content.iter_mut() {
            cell.reset();
            cell.set_bg(ink::cell(ink::PAPER));
        }
        if area.width < 20 || area.height < 6 {
            return;
        }
        self.body = Rect::new(
            area.x,
            area.y + 2,
            area.width,
            area.height.saturating_sub(4),
        );
        self.head(buf, Rect::new(area.x, area.y, area.width, 1));
        crate::draw::page(self, buf, self.body);
        self.foot(buf, Rect::new(area.x, area.bottom() - 1, area.width, 1));
    }

    /// The song's name and where it is.
    fn head(&self, buf: &mut Buffer, r: Rect) {
        let page = &self.page;
        let mut x = r.x + 2;
        let title = if page.name.is_empty() {
            "vau"
        } else {
            page.name.as_str()
        };
        x = put(buf, x, r.y, title, ink::TITLE, true, r.right());
        if let Some(t) = page.tune {
            let said = format!("   {} · {}", t.genre, t.number);
            x = put(buf, x, r.y, &said, ink::QUIET, false, r.right());
        }
        let right = match page.section(self.bar.max(0.0)) {
            Some(s) if page.bars > 0.0 => {
                format!(
                    "{s}   bar {} of {}",
                    self.bar.max(0.0).floor() as u64 + 1,
                    page.bars.ceil() as u64
                )
            }
            _ => String::new(),
        };
        let status = if !self.busy.is_empty() {
            self.busy.as_str()
        } else {
            self.note.as_str()
        };
        let right_w = right.chars().count() as u16;
        let status_w = status.chars().count() as u16;
        if !status.is_empty() {
            let mid_start = x + 3;
            let mid_end = r.right().saturating_sub(right_w + 4);
            if right.is_empty() || mid_start + status_w > mid_end {
                let sx = r.right().saturating_sub(status_w + 2).max(mid_start);
                put(buf, sx, r.y, status, ink::ALERT, true, r.right());
                return;
            }
            put(buf, mid_start, r.y, status, ink::ALERT, true, mid_end);
        }
        if !right.is_empty() {
            put(
                buf,
                r.right().saturating_sub(right_w + 2),
                r.y,
                &right,
                ink::QUIET,
                false,
                r.right(),
            );
        }
    }

    /// The stations; pause, the volume and Next.
    fn foot(&mut self, buf: &mut Buffer, r: Rect) {
        let mut x = r.x + 2;
        for s in Selection::all() {
            let on = s == self.selection;
            let c = if on { ink::TITLE } else { ink::QUIET };
            let start = x;
            x = put(buf, x, r.y, s.name(), c, on, r.right());
            self.hits
                .push((Rect::new(start, r.y, x - start, 1), Act::Pick(s)));
            x += 2;
        }
        let pause = if self.playing { "" } else { "paused" };
        let vol = format!("vol {:.0}", self.volume * 100.0);
        let parts: [(&str, u32, Option<Act>); 3] = [
            (pause, ink::TITLE, Some(Act::Toggle)),
            (&vol, ink::QUIET, None),
            ("N next", ink::TITLE, Some(Act::Next)),
        ];
        let width: u16 = (parts.iter())
            .map(|(t, ..)| t.chars().count() as u16 + 3)
            .sum();
        let mut x = r.right().saturating_sub(width).max(x + 1);
        for (text, color, act) in parts {
            if text.is_empty() {
                continue;
            }
            let start = x;
            x = put(buf, x, r.y, text, color, false, r.right());
            if let Some(act) = act {
                self.hits.push((Rect::new(start, r.y, x - start, 1), act));
            }
            x += 3;
        }
    }

    /// The mix's level: one quiet line under the page.
    pub fn over(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        let under = Rect::new(self.body.x, self.body.bottom(), self.body.width, 1);
        let r = px(under);
        let w = r.w * self.level.clamp(0.0, 1.0);
        let y = r.y + r.h * 0.5;
        let quiet = gpu::rgb(ink::PASSED).with_alpha(0.6);
        paint.rect(
            gpu::Rect::new(r.x + (r.w - w) * 0.5, y, w, (r.h / 11.0).max(1.0)),
            quiet,
        );
    }

    pub fn status(&self) -> String {
        format!(
            "song={} bar={:.2} of={} selection={} playing={} volume={:.2} rows={} top={} busy=[{}] note=[{}]",
            self.page.name,
            self.bar,
            self.page.bars,
            self.selection.name(),
            self.playing,
            self.volume,
            self.rows.len(),
            self.top(),
            self.busy,
            self.note
        )
    }
}

/// How many rows of what a step wrote show at `bar`: as many as are
/// written, then fewer as it folds away.
pub fn shown_rows(s: &Shift, bar: f64) -> usize {
    let n = s.rows.len();
    if bar < s.written() || bar >= s.to + FOLD {
        return 0;
    }
    if bar >= s.to {
        let left = 1.0 - (bar - s.to) / FOLD;
        return ((n as f64 * left).ceil() as usize).min(n);
    }
    let typed = written_letters(s, bar);
    let mut seen = 0;
    let mut rows = 0;
    for row in &s.rows {
        if typed <= seen && rows > 0 {
            break;
        }
        seen += row.len();
        rows += 1;
    }
    rows
}

/// Letters of a step's rows written at `bar`, a few each sixteenth.
pub fn written_letters(s: &Shift, bar: f64) -> usize {
    let sixteenths = ((bar - s.written()) * 16.0).floor() + 1.0;
    (sixteenths.max(0.0) * s.pace() / 16.0).ceil() as usize
}

/// Text put at (`x`, `y`) up to `right`: where it ends.
pub fn put(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    text: &str,
    color: u32,
    bold: bool,
    right: u16,
) -> u16 {
    let mut x = x;
    for c in text.chars() {
        if x >= right {
            break;
        }
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_char(c).set_fg(ink::cell(color));
            if bold {
                cell.set_style(Modifier::BOLD);
            }
        }
        x += 1;
    }
    x
}
