//! The screen is the song's page. It scrolls so that what sounds sits a
//! third of the way down; an expression that sounds is lit in its
//! player's ink, the innermost brightest, fading as it ends; what has
//! passed dims and what is to come is quiet. Lines are written a bar
//! before they sound; what a step does is said under it in a short
//! row (or, asked for, the code it wrote) and folds away when it is done; a string's letters light a sixteenth at a
//! time as they are played. Around the page: the song, where it is, the
//! stations and Next.

use crate::band::Selection;
use crate::moving;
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
/// large as still gives this many (keeps dot=2 at 1280x720/browser and dot=3 at 1920x1080).
pub const LEAST: [u16; 2] = [100, 30];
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

    /// Quiet editorial ink for a section role on the form strip.
    pub fn role(role: compose::pattern::score::Role) -> u32 {
        use compose::pattern::score::Role;
        match role {
            Role::Open => 0x6FA8E0,
            Role::Quiet => 0x5FC4B8,
            Role::Lift => 0xE0A85A,
            Role::Gap => 0xA58BE0,
            Role::Hard => 0xE07A8C,
            Role::Close => 0x77705F,
        }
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
    /// The code the steps wrote, or each in short.
    Unfold,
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

/// A row of the screen, and from which column to which.
type Place = (u16, u16, u16);

pub struct View {
    pub page: Arc<Page>,
    /// Where the sound card is in the song (bars).
    pub bar: f64,
    pub selection: Selection,
    pub playing: bool,
    pub volume: f32,
    /// The mix's level now (0..1).
    pub level: f32,
    /// Real audio peak level per player (indexed by `page.players`).
    pub player_levels: Vec<f32>,
    pub busy: String,
    pub note: String,
    pub asked: Vec<Ask>,
    pub closed: bool,
    /// Whether steps are shown as the code they wrote, not in short.
    pub unfolded: bool,
    /// The first row shown, eased toward where it should be.
    scroll: f64,
    settled: bool,
    rows: Vec<Row>,
    active_lits: Vec<usize>,
    glow: Vec<Vec<Glow>>,
    lit: Vec<(Pos, u32, Option<u8>)>,
    hits: Vec<(Rect, Act)>,
    /// How far each cell of the screen last drawn is off its place, row by
    /// row, and how many columns it has.
    pushed: (Vec<[i32; 2]>, u16),
    /// Local melodic/riff/slide wave emphasis (0..255) per screen cell.
    wave: (Vec<u8>, u16),
    /// Where on the screen each player is playing from now (by ink): the row,
    /// and the columns of the line lit brightest in it.
    places: Vec<Option<Place>>,
    /// The page's place on the screen when last drawn.
    pub body: Rect,
    /// First row of the footer when last drawn.
    foot_top: u16,
    /// Where the quiet form timeline and per-player level ticks were drawn.
    pub form_rect: Rect,
    pub meters_rect: Rect,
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
            player_levels: Vec::new(),
            busy: String::new(),
            note: String::new(),
            asked: Vec::new(),
            closed: false,
            unfolded: false,
            scroll: 0.0,
            settled: false,
            rows: Vec::new(),
            active_lits: Vec::new(),
            glow: Vec::new(),
            lit: Vec::new(),
            hits: Vec::new(),
            pushed: (Vec::new(), 0),
            wave: (Vec::new(), 0),
            places: Vec::new(),
            body: Rect::default(),
            foot_top: 0,
            form_rect: Rect::default(),
            meters_rect: Rect::default(),
        }
    }

    /// A new song's page: drawn from its top, at once.
    pub fn show(&mut self, page: Arc<Page>) {
        if !Arc::ptr_eq(&self.page, &page) {
            self.page = page;
            self.player_levels.clear();
            self.settled = false;
        }
    }

    #[cfg(test)]
    pub fn hits(&self) -> &[(Rect, Act)] {
        &self.hits
    }

    /// The steps as they are shown: a row each, or the code.
    pub fn shifts(&self) -> &[Shift] {
        if self.unfolded {
            &self.page.shifts
        } else {
            &self.page.captions
        }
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

    /// Fast lookup for whether `at` is a lit step letter.
    pub fn lit_letter_at(&self, at: Pos) -> Option<(Pos, u32, Option<u8>)> {
        let i = self.lit.binary_search_by_key(&at, |(p, ..)| *p).ok()?;
        self.lit.get(i).copied()
    }

    /// Local melodic/riff/slide wave highlight (`0..1`) at screen cell `(x, y)`.
    pub fn wave(&self, x: u16, y: u16) -> f32 {
        let (cells, across) = &self.wave;
        if x >= *across {
            return 0.0;
        }
        let at = usize::from(y) * usize::from(*across) + usize::from(x);
        f32::from(cells.get(at).copied().unwrap_or(0)) / 255.0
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
        let most = (self.rows.len() as f64 - f64::from(height) * 0.75).max(0.0);
        let target = self.target(height);
        if !self.settled || dt <= 0.0 {
            self.scroll = target;
            self.settled = true;
        } else {
            let k = 1.0 - (-f64::from(dt) * 5.0).exp();
            self.scroll = (self.scroll + (target - self.scroll) * k).clamp(0.0, most);
        }
    }

    /// The rows in order: each line begun to be written (the page grows
    /// as it is written), then what steps wrote under it, as much of each
    /// as is written or not yet folded away.
    fn lay_rows(&mut self) {
        let (page, bar) = (&self.page, self.bar);
        let (shifts, by_line) = if self.unfolded {
            (&page.shifts, &page.shifts_at)
        } else {
            (&page.captions, &page.captions_at)
        };
        self.rows.clear();
        for (l, line) in page.lines.iter().enumerate() {
            if bar < line.written {
                continue;
            }
            self.rows.push(Row::Line(l as u32));
            if let Some(indices) = by_line.get(l) {
                for &k in indices {
                    let Some(s) = shifts.get(k as usize) else {
                        continue;
                    };
                    for r in 0..shown_rows(s, bar) {
                        self.rows.push(Row::Shift(k, r as u32));
                    }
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
        let now = || {
            self.active_lits
                .iter()
                .filter_map(|&i| page.lits.get(i))
                .filter(move |l| bar < l.to && l.depth > 0)
        };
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
        self.active_lits.clear();
        let started = page.lits.partition_point(|l| l.from <= bar);
        let mut lo = u16::MAX;
        let mut hi = 0u16;
        for (i, lit) in page
            .lits
            .get(..started)
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            if bar < lit.to + FADE {
                self.active_lits.push(i);
                if bar < lit.to {
                    lo = lo.min(lit.depth);
                    hi = hi.max(lit.depth);
                }
            }
        }
        for &i in &self.active_lits {
            let Some(lit) = page.lits.get(i) else {
                continue;
            };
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
        // `page.steps` is in document order (`open: Pos`), so each active lit
        // only checks the narrow slice of steps inside `lit.start..=lit.end`.
        for &i in &self.active_lits {
            let Some(lit) = page.lits.get(i) else {
                continue;
            };
            if bar >= lit.to {
                continue;
            }
            let first = page.steps.partition_point(|s| s.open < lit.start);
            for steps in page.steps.get(first..).unwrap_or_default() {
                if steps.open > lit.end {
                    break;
                }
                if Some(lit.depth) != steps.depth {
                    continue;
                }
                let sixteenths = page.step_at(steps.cells.len(), bar - lit.from);
                if let Some(at) = steps.at(sixteenths) {
                    self.lit.push((at, 0, lit.ink));
                }
            }
        }
        // Only unfolded shifts hold step strings; captions never do.
        if self.unfolded {
            for &k in &page.step_shifts {
                let Some(s) = page.shifts.get(k as usize) else {
                    continue;
                };
                if !(s.from <= bar && bar < s.to) {
                    continue;
                }
                for steps in &s.steps {
                    let sixteenths = page.step_at(steps.cells.len(), bar - s.from);
                    if let Some(at) = steps.at(sixteenths) {
                        let line = page.lines.len() as u32 + 1000 * k + at.line;
                        self.lit.push((Pos { line, col: at.col }, 0, s.ink));
                    }
                }
            }
        }
        self.lit.sort_by_key(|(p, ..)| *p);
        self.lit.dedup_by_key(|(p, ..)| *p);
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
            KeyCode::Char('c' | 'C') => self.unfolded = !self.unfolded,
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
            Some(Act::Unfold) => self.unfolded = !self.unfolded,
            Some(Act::Pick(s)) => self.pick(s),
            None => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let stations: Vec<Selection> = Selection::all().collect();
        self.draw_with_stations(frame, &stations);
    }

    /// Draw the screen with an explicit station list (used by tests to verify
    /// narrow layouts with 7+ genres without altering the global genre list).
    pub(crate) fn draw_with_stations(&mut self, frame: &mut Frame, stations: &[Selection]) {
        let area = frame.area();
        self.hits.clear();
        self.form_rect = Rect::default();
        self.meters_rect = Rect::default();
        let buf = frame.buffer_mut();
        for cell in buf.content.iter_mut() {
            // (No ground of its own: the paper is under it all, and a
            // letter off its place is not covered by its neighbour's.)
            cell.reset();
        }
        if area.width < 20 || area.height < 6 {
            return;
        }
        let foot_h = foot_rows(stations, self.playing, self.volume, area.width)
            .min(area.height.saturating_sub(3).max(1));
        let top_h: u16 = if area.height >= 30 { 3 } else { 2 };
        let bottom_gap: u16 = if area.height > top_h + foot_h + 2 {
            1
        } else {
            0
        };
        self.body = Rect::new(
            area.x,
            area.y + top_h,
            area.width,
            area.height.saturating_sub(top_h + foot_h + bottom_gap),
        );
        self.foot_top = area.bottom().saturating_sub(foot_h);
        self.head(buf, Rect::new(area.x, area.y, area.width, 1));
        self.strip(buf, Rect::new(area.x, area.y + 1, area.width, 1));
        self.push(area);
        crate::draw::page(self, buf, self.body);
        self.foot(
            buf,
            Rect::new(area.x, self.foot_top, area.width, foot_h),
            stations,
        );
    }

    /// How far the cell in column `x` of row `y` is off its place now, in
    /// eighths of a dot.
    pub fn nudge(&self, x: u16, y: u16) -> [i32; 2] {
        let (cells, across) = &self.pushed;
        if x >= *across {
            return [0, 0];
        }
        let at = usize::from(y) * usize::from(*across) + usize::from(x);
        cells.get(at).copied().unwrap_or([0, 0])
    }

    /// The cuts sounding now.
    fn cuts(&self) -> impl Iterator<Item = (usize, &Shift)> {
        let bar = self.bar;
        let on = move |s: &Shift| s.from <= bar && bar < s.to;
        (self.page.captions.iter().enumerate()).filter(move |(_, s)| on(s))
    }

    /// Whether line `l` is that of a tape that is taken away just now.
    pub fn is_dark(&self, l: u32) -> bool {
        self.cuts()
            .any(|(_, s)| s.start.line == l && moving::dark(&said(s)))
    }

    /// Works out how far each letter of the page is off its place now
    /// ([`moving`]): the page alone moves, not what is round it.
    fn push(&mut self, area: Rect) {
        self.places = self.playing_from(area);
        let (cells, _) = std::mem::take(&mut self.pushed);
        let (wave, _) = std::mem::take(&mut self.wave);
        let (cells, wave) = self.pushes(area, cells, wave);
        self.pushed = (cells, area.width);
        self.wave = (wave, area.width);
    }

    /// [`View::places`]: of the lines lit for a player the one with the
    /// deepest expression sounding, the first of those.
    fn playing_from(&self, area: Rect) -> Vec<Option<Place>> {
        let mut best: Vec<(u16, Option<Place>)> = vec![(0, None); self.page.players.len()];
        let r = self.body;
        let text = crate::draw::margin_at(&self.page, r) + GUTTER;
        for (y, row) in (r.y..r.bottom()).zip(self.rows.iter().skip(self.top())) {
            let Row::Line(l) = *row else { continue };
            let (Some(line), Some(glow)) =
                (self.page.lines.get(l as usize), self.glow.get(l as usize))
            else {
                continue;
            };
            let (from, to) = (line.indent as u16, line.shown(self.bar) as u16);
            for g in glow.iter().filter(|g| g.heat > 0.3) {
                let slot = g.ink.and_then(|k| best.get_mut(usize::from(k)));
                if let Some((deep, place)) = slot
                    && (place.is_none() || g.depth > *deep)
                {
                    let right = (text + to).min(area.right());
                    (*deep, *place) = (g.depth, Some((y, text + from, right)));
                }
            }
        }
        best.into_iter().map(|b| b.1).collect()
    }

    /// Behind the text: a slow-breathing merged percussion glow (never
    /// flashing), small crisp sparks for hits and notes, real-note accents
    /// for non-cut genres (sliding 808 curves, chasing fugue contours,
    /// marching riff markers, held chord breath), and the current cut or
    /// drop written calm and large behind the code.
    pub fn under(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        use compose::vau::Sound;
        let page = &self.page;
        if page.bars <= 0.0 || self.body.height < 4 {
            return;
        }
        let body = px(self.body);
        let cell = px(Rect::new(self.body.x, self.body.y, 1, 1));
        let now = moving::Now::new(page, self.bar);
        let bar_secs = now.bar_secs();
        let ink_of = |k: u8| gpu::rgb(ink::player(Some(k)));
        let place = |k: u8| self.places.get(usize::from(k)).copied().flatten();
        let row_y = |y: u16| px(Rect::new(self.body.x, y, 1, 1)).y;
        paint.push_clip(body);

        // 1. Quiet per-player line glow driven by real audio peak levels.
        for (k, p) in self.places.iter().enumerate() {
            let (Some((y, a, b)), Some(level)) = (p, self.player_levels.get(k)) else {
                continue;
            };
            let r = px(Rect::new(*a, *y, b.saturating_sub(*a).max(1), 1));
            let c = gpu::rgb(ink::player(u8::try_from(k).ok()));
            let lit = c.with_alpha(0.14 * level.clamp(0.0, 1.0).sqrt());
            let none = c.with_alpha(0.0);
            paint.rect_grad(gpu::Rect::new(r.x, r.y, r.w, r.h), [lit, none, none, lit]);
        }

        // 2. Slow, merged percussion swell: smooth C^1 attack and slow decay
        //    over a 2.4s lookback so rapid 200+ bpm hits merge into a warm
        //    steady glow instead of strobing the screen.
        const SWELL_WIN: f64 = 2.4;
        let sw_first = page
            .beats
            .partition_point(|b| b.at < self.bar - SWELL_WIN / bar_secs);
        let sw_last = page.beats.partition_point(|b| b.at <= self.bar);
        let mut inv = 1.0f32;
        let mut w_sum = 0.0f32;
        let mut y_acc = 0.0f32;
        let mut rgb_acc = [0.0f32; 3];
        for b in page.beats.get(sw_first..sw_last).unwrap_or_default() {
            let weight = match b.what {
                Sound::Kick => 0.65,
                Sound::Snare => 0.24,
                _ => continue,
            };
            let age = ((self.bar - b.at) * bar_secs).max(0.0) as f32;
            // C^1 smooth kernel: zero value & slope at age=0, peaks ~1.0 at 0.36s, slow decay.
            let rise = 1.0 - (-age / 0.18).exp();
            let k = (2.65 * rise * rise * (-age / 0.65).exp()).clamp(0.0, 1.0);
            let contrib = (weight * k).clamp(0.0, 0.95);
            if contrib < 0.002 {
                continue;
            }
            inv *= 1.0 - contrib;
            let by = place(b.ink).map_or(body.y + body.h * 0.5, |p| row_y(p.0));
            let enc = ink_of(b.ink).encoded();
            y_acc += by * contrib;
            rgb_acc[0] += enc[0] * contrib;
            rgb_acc[1] += enc[1] * contrib;
            rgb_acc[2] += enc[2] * contrib;
            w_sum += contrib;
        }
        let swell = (1.0 - inv).clamp(0.0, 1.0);
        if swell > 0.01 && w_sum > 0.0 {
            let mid = (y_acc / w_sum) + cell.h * 0.5;
            let r = ((rgb_acc[0] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let g = ((rgb_acc[1] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let b = ((rgb_acc[2] / w_sum).clamp(0.0, 1.0) * 255.0).round() as u32;
            let c = gpu::rgb((r << 16) | (g << 8) | b);
            let h = cell.h * (2.0 + 2.2 * swell);
            let lit = c.with_alpha(0.095 * swell);
            let none = c.with_alpha(0.0);
            paint.rect_grad(
                gpu::Rect::new(body.x, mid - h, body.w, h),
                [none, none, lit, lit],
            );
            paint.rect_grad(
                gpu::Rect::new(body.x, mid, body.w, h),
                [lit, lit, none, none],
            );
        }

        // 3. Crisp small sparks for hits and notes (tiny area: punchy, zero flashing).
        let mut spark_budget = 64usize;
        for (b, age) in now.felt() {
            if spark_budget == 0 {
                break;
            }
            let own = place(b.ink);
            let c = ink_of(b.ink);
            let y = own.map_or(body.y + body.h * 0.5, |p| row_y(p.0));
            match b.what {
                Sound::Kick => {
                    if age > 0.30 {
                        continue;
                    }
                    let Some((_, from, to)) = own else { continue };
                    let r = px(Rect::new(
                        from,
                        self.body.y,
                        to.saturating_sub(from).max(1),
                        1,
                    ));
                    let x = r.x + r.w * b.at.rem_euclid(1.0) as f32;
                    let w = (cell.w * (3.5 - 5.0 * age)).max(cell.w * 0.8);
                    let a = 0.60 * (-8.0 * age).exp();
                    paint.rect(
                        gpu::Rect::new((x - w * 0.5).max(r.x), y + cell.h * 0.85, w, 2.5),
                        c.with_alpha(a),
                    );
                    spark_budget = spark_budget.saturating_sub(1);
                }
                Sound::Snare => {
                    if age > 0.45 {
                        continue;
                    }
                    let away = moving::RUNS * age * cell.h;
                    let a = 0.55 * (-6.0 * age).exp();
                    let span = own.map_or((body.x + body.w * 0.15, body.w * 0.7), |(_, f, t)| {
                        let r = px(Rect::new(f, self.body.y, t.saturating_sub(f).max(1), 1));
                        (r.x, r.w.max(cell.w * 8.0))
                    });
                    let dash_w = (cell.w * 2.4).min(span.1 * 0.18).max(4.0);
                    for i in 0..4u32 {
                        let frac = (i as f32 + 0.5) / 4.0;
                        let sx = span.0 + span.1 * frac - dash_w * 0.5;
                        for sy in [y - away, y + cell.h + away] {
                            paint.rect(gpu::Rect::new(sx, sy, dash_w, 2.0), c.with_alpha(a));
                        }
                    }
                    spark_budget = spark_budget.saturating_sub(1);
                }
                Sound::Drum => {}
                Sound::Note(pitch) => {
                    let Some((_, from, to)) = own else { continue };
                    let r = px(Rect::new(
                        from,
                        self.body.y,
                        to.saturating_sub(from).max(1),
                        1,
                    ));
                    let (low, high) =
                        (page.reach.get(usize::from(b.ink)).copied()).unwrap_or((0.0, 0.0));
                    let up = if high > low {
                        (pitch - low) / (high - low)
                    } else {
                        0.5
                    };
                    let cycle = if !page.has_drums { 2.0 } else { 1.0 };
                    let x = r.x + r.w * (b.at.rem_euclid(cycle) / cycle) as f32;
                    let rise = (0.35 + 4.2 * age * (0.5 + up)) * cell.h;
                    let long = cell.w * (2.2 - 1.8 * age).max(0.5);
                    paint.rect(
                        gpu::Rect::new(x, y - rise, long, (cell.h * 0.15).max(2.0)),
                        c.with_alpha(0.75 * (-3.2 * age).exp()),
                    );
                    spark_budget = spark_budget.saturating_sub(1);
                }
            }
        }

        // 4. Real-note accents for genres without tape cuts (small area, smooth, zero flashing).
        // 4a. Real 808 / guitar slides: smooth segmented pitch-bend curve along the line.
        for s in now.active_slides() {
            let Some((py, from, to)) = place(s.ink) else {
                continue;
            };
            let r = px(Rect::new(from, py, to.saturating_sub(from).max(1), 1));
            let span = (s.to - s.from).max(1e-6);
            let p = ((self.bar - s.from) / span).clamp(0.0, 1.0) as f32;
            let fade = if self.bar <= s.to {
                (p / 0.15).min(1.0)
            } else {
                let past = ((self.bar - s.to) * bar_secs) as f32;
                (1.0 - past / 0.15).clamp(0.0, 1.0)
            };
            if fade <= 0.02 {
                continue;
            }
            let c = ink_of(s.ink).with_alpha(0.48 * fade);
            let norm = (s.semis / 12.0).clamp(-1.0, 1.0);
            let segs = 10usize;
            let seg_w = (r.w / segs as f32).max(2.0);
            for i in 0..segs {
                let x = (i as f32 + 0.5) / segs as f32;
                let edge = ((x - p + 0.25) / 0.5).clamp(0.0, 1.0);
                let s_curve = edge * edge * (3.0 - 2.0 * edge);
                let dy = -norm * cell.h * 0.85 * (0.25 + 0.75 * p) * s_curve;
                paint.rect(
                    gpu::Rect::new(
                        r.x + i as f32 * seg_w,
                        r.y + cell.h * 0.5 + dy,
                        seg_w - 1.0,
                        2.0,
                    ),
                    c,
                );
            }
        }

        // 4b. Polyphonic voice-chasing contour & counterpoint ties (e.g. baroque fugue)
        //     and sustained held-chord breath (e.g. dungeon synth).
        if !page.has_cuts {
            let mut voice_heads: Vec<(f64, u8, f32, f32)> = Vec::new();
            let mut held_drawn = [false; 16];
            for (b, age) in now.melody() {
                let Sound::Note(pitch) = b.what else { continue };
                let Some((py, from, to)) = place(b.ink) else {
                    continue;
                };
                let r = px(Rect::new(from, py, to.saturating_sub(from).max(1), 1));
                let c = ink_of(b.ink);
                let dur_s = (f64::from(b.len) * bar_secs) as f32;
                // Sustained held chord / drone glow tightly hugging its line.
                if b.len >= 0.45 && age <= dur_s + 0.35 {
                    let slot = usize::from(b.ink);
                    if let Some(done) = held_drawn.get_mut(slot)
                        && !*done
                    {
                        *done = true;
                        let attack = (age / 0.22).min(1.0);
                        let release = if age <= dur_s {
                            1.0
                        } else {
                            (1.0 - (age - dur_s) / 0.35).clamp(0.0, 1.0)
                        };
                        let breath = 0.7 + 0.3 * (age * 1.3).sin();
                        let a = 0.075 * attack * release * breath;
                        let lit = c.with_alpha(a);
                        let none = c.with_alpha(0.0);
                        let h = cell.h * 0.9;
                        paint.rect_grad(
                            gpu::Rect::new(r.x, r.y + cell.h * 0.5 - h, r.w, h),
                            [none, none, lit, lit],
                        );
                        paint.rect_grad(
                            gpu::Rect::new(r.x, r.y + cell.h * 0.5, r.w, h),
                            [lit, lit, none, none],
                        );
                    }
                }
                if !page.has_drums && age <= 1.8 {
                    let (low, high) =
                        (page.reach.get(usize::from(b.ink)).copied()).unwrap_or((0.0, 0.0));
                    let up = if high > low {
                        ((pitch - low) / (high - low)).clamp(0.0, 1.0)
                    } else {
                        0.5
                    };
                    let nx = (b.at.rem_euclid(2.0) / 2.0) as f32;
                    let x = r.x + r.w * nx;
                    let py_off = (0.5 - up) * cell.h * 0.7;
                    let fade = (age / 0.10).min(1.0) * (-1.4 * age).exp();
                    let w = (cell.w * 2.6).min(r.w * 0.25).max(4.0);
                    paint.rect(
                        gpu::Rect::new(x, r.y + cell.h * 0.5 + py_off, w, 2.0),
                        c.with_alpha(0.36 * fade),
                    );
                    if age < 0.85 {
                        voice_heads.push((b.at, b.ink, x, r.y + cell.h * 0.5));
                    }
                } else if page.has_drums && age < 0.32 {
                    // Marching riff step marker under its player's line.
                    let nx = b.at.rem_euclid(1.0) as f32;
                    let x = r.x + r.w * nx;
                    let w = (cell.w * 2.8).min(r.w * 0.22).max(4.0);
                    let fade = (-6.5 * age).exp();
                    paint.rect(
                        gpu::Rect::new(x, r.y + cell.h - 2.0, w, 2.0),
                        c.with_alpha(0.45 * fade),
                    );
                }
            }
            // Counterpoint ties connecting voices that answer each other across lines.
            if voice_heads.len() >= 2 {
                // Keep at most one latest head per voice.
                let mut per_voice: Vec<(f64, u8, f32, f32)> = Vec::new();
                for &(at, ink, x, y) in voice_heads.iter().rev() {
                    if !per_voice.iter().any(|v| v.1 == ink) {
                        per_voice.push((at, ink, x, y));
                    }
                }
                per_voice.sort_by(|a, b| a.0.total_cmp(&b.0));
                for pair in per_voice.windows(2) {
                    if let [(t0, _, x0, y0), (t1, ink1, x1, y1)] = *pair {
                        let gap_s = ((t1 - t0) * bar_secs) as f32;
                        if gap_s > 0.05 && gap_s < 1.2 && (y1 - y0).abs() > cell.h * 0.5 {
                            let top = y0.min(y1);
                            let h = (y1 - y0).abs();
                            let mx = (x0 + x1) * 0.5;
                            let a = 0.18 * (1.0 - gap_s / 1.2);
                            paint.rect(gpu::Rect::new(mx, top, 1.5, h), ink_of(ink1).with_alpha(a));
                        }
                    }
                }
            }
        }

        self.large(body, &now, swell, paint);
        paint.pop_clip();
    }

    /// The word written large behind the page: a drop's as it lands, else
    /// the latest cut's, each letter where the cut puts it. Smoothly
    /// crossfaded across cut switches and drops with calm opacity so it
    /// never flashes even on rapid 240+ bpm cuts.
    fn large(&self, body: gpu::Rect, now: &moving::Now, swell: f32, paint: &mut gpu::Paint) {
        let bar_secs = now.bar_secs();
        let tail_s = 0.45f32;
        let tail_bars = f64::from(tail_s) / bar_secs;
        let smoothstep = |t: f32| {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let mut draw_word = |said: &str, word: &str, color: gpu::Color, p: f32, fade: f32| {
            if word.is_empty() || fade <= 0.01 {
                return;
            }
            let (w, h) = paint.measure_styled(word, 1.0, 0.0);
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let scale = (body.w * 0.84 / w).min(body.h * 0.36 / h);
            let scale = scale * (1.0 + 0.02 * swell);
            let mut x = body.x + (body.w - w * scale) * 0.5;
            let y = body.y + (body.h - h * scale) * 0.5;
            let color = color.with_alpha(0.072 * fade);
            let n = word.chars().count();
            let row = moving::Row {
                ink: None,
                from: 0,
                to: n,
                y: 0.0,
            };
            let mut one = [0u8; 4];
            for (c, ch) in word.chars().enumerate() {
                let [dx, dy] = moving::cut(said, p, row, c);
                let off = |v: f32| (v / 8.0 * scale * 0.32).clamp(-body.h * 0.20, body.h * 0.20);
                x = paint.text_styled(
                    (x + off(dx), y + off(dy)),
                    ch.encode_utf8(&mut one),
                    scale,
                    color,
                    0.0,
                ) - off(dx);
            }
        };

        // Drop landing name: smoothly fades in and out, crossfading over any cut.
        let drop_fade = match now.landed() {
            Some(age) if age < 1.1 => {
                0.75 * smoothstep(age / 0.25) * smoothstep((1.1 - age) / 0.65)
            }
            _ => 0.0,
        };
        if drop_fade > 0.01 {
            let name = self.page.section(self.bar).unwrap_or("");
            let name = name.split(' ').next().unwrap_or("");
            draw_word("", name, gpu::rgb(ink::TITLE), 0.0, drop_fade);
        }

        // Latest two cuts still active or within their 0.45s fade-out tail:
        // crossfade between them so rapid cuts never dip to 0 for a frame.
        let mut active: Vec<(String, &Shift)> = self
            .page
            .captions
            .iter()
            .filter(|s| s.from <= self.bar && self.bar < s.to + tail_bars)
            .map(|s| (said(s), s))
            .filter(|(s, _)| !moving::word(s).is_empty())
            .collect();
        active.sort_by(|a, b| b.1.from.total_cmp(&a.1.from));
        let cut_scale = (1.0 - drop_fade).clamp(0.0, 1.0);
        if let Some((new_said, new_s)) = active.first() {
            let into_s = ((self.bar - new_s.from) * bar_secs).max(0.0) as f32;
            let past_s = ((self.bar - new_s.to) * bar_secs).max(0.0) as f32;
            let fade_in = smoothstep(into_s / 0.25);
            let fade_out = smoothstep(1.0 - past_s / tail_s);
            let new_p = ((self.bar - new_s.from) / (new_s.to - new_s.from).max(1e-6))
                .clamp(0.0, 1.0) as f32;
            if fade_in < 0.99
                && let Some((prev_said, prev_s)) = active.get(1)
            {
                let prev_past = ((self.bar - prev_s.to) * bar_secs).max(0.0) as f32;
                let prev_out = smoothstep(1.0 - prev_past / tail_s);
                let prev_p = ((self.bar - prev_s.from) / (prev_s.to - prev_s.from).max(1e-6))
                    .clamp(0.0, 1.0) as f32;
                draw_word(
                    prev_said,
                    moving::word(prev_said),
                    gpu::rgb(ink::player(prev_s.ink)),
                    prev_p,
                    (1.0 - fade_in) * prev_out * cut_scale,
                );
            }
            draw_word(
                new_said,
                moving::word(new_said),
                gpu::rgb(ink::player(new_s.ink)),
                new_p,
                fade_in * fade_out * cut_scale,
            );
        }
    }

    /// [`View::push`]'s cells and local wave emphasis, in the room of the last ones.
    fn pushes(
        &self,
        area: Rect,
        mut cells: Vec<[i32; 2]>,
        mut wave: Vec<u8>,
    ) -> (Vec<[i32; 2]>, Vec<u8>) {
        let total = usize::from(area.width) * usize::from(area.height);
        cells.clear();
        cells.resize(total, [0, 0]);
        wave.clear();
        wave.resize(total, 0);
        let page = &self.page;
        let now = moving::Now::new(page, self.bar);
        let cuts: Vec<(usize, String, &Shift)> =
            self.cuts().map(|(k, s)| (k, said(s), s)).collect();
        if page.lines.is_empty() || (now.still() && cuts.is_empty()) {
            return (cells, wave);
        }
        let r = self.body;
        if r.height == 0 || r.width == 0 {
            return (cells, wave);
        }
        let text = usize::from(crate::draw::margin_at(page, r) + GUTTER - area.x);
        let seen = || (r.y..r.bottom()).zip(self.rows.iter().skip(self.top()));
        // Whose line each is: whoever is lit brightest on it.
        let whose = |l: u32| {
            let glow = self.glow.get(l as usize)?;
            let best = glow.iter().max_by(|a, b| a.heat.total_cmp(&b.heat))?;
            if best.heat > 0.0 { best.ink } else { None }
        };
        let snare = now.snare().and_then(|ink| {
            let own = |row: &Row| matches!(row, Row::Line(l) if whose(*l) == Some(ink));
            seen().find(|(_, row)| own(row)).map(|(y, _)| f32::from(y))
        });
        let middle = f32::from(r.y) + f32::from(r.height) * 0.5;
        // Pre-filter active notes/slides once per player.
        let row_notes: Vec<moving::RowNotes> = (0..page.players.len())
            .map(|k| {
                u8::try_from(k)
                    .map_or_else(|_| moving::RowNotes::default(), |ink| now.row_notes(ink))
            })
            .collect();
        for (y, row) in seen() {
            let (ink, from, to) = match *row {
                Row::Line(l) => {
                    let Some(line) = page.lines.get(l as usize) else {
                        continue;
                    };
                    (whose(l), line.indent, line.shown(self.bar))
                }
                Row::Shift(k, row) => {
                    let Some(s) = self.shifts().get(k as usize) else {
                        continue;
                    };
                    let long = s.rows.get(row as usize).map_or(0, Vec::len);
                    let from = s.indent as usize + 2;
                    (None, from, from + long)
                }
            };
            let here = moving::Row {
                ink,
                from,
                to,
                y: f32::from(y),
            };
            let own = |cut: &(usize, String, &Shift)| match *row {
                Row::Line(l) => cut.2.start.line == l,
                Row::Shift(k, _) => {
                    if self.unfolded {
                        self.shifts().get(k as usize).is_some_and(|s| {
                            (s.start == cut.2.start || s.under == cut.2.under)
                                && s.from < cut.2.to
                                && cut.2.from < s.to
                        })
                    } else {
                        cut.0 == k as usize
                    }
                }
            };
            let all = now.row(here, middle, snare);
            // (Only the line it is played from lifts/marches/bends with a player's notes.)
            let sings = ink
                .and_then(|k| self.places.get(usize::from(k)).copied().flatten())
                .is_some_and(|p| p.0 == y);
            let notes = if sings {
                ink.and_then(|k| row_notes.get(usize::from(k)))
            } else {
                None
            };
            let first = usize::from(y - area.y) * usize::from(area.width);
            let is_top = y == r.y;
            let is_bottom = y + 1 == r.bottom();
            for c in from..to {
                let x = text + c;
                if x >= usize::from(area.width) {
                    break;
                }
                let ([lx, ly], glow) = notes.map_or(([0.0, 0.0], 0.0), |n| n.letter(here, c));
                let mut by = [all[0] + lx, all[1] + ly];
                for cut in cuts.iter().filter(|c| own(c)) {
                    let (_, said, s) = cut;
                    let p = ((self.bar - s.from) / (s.to - s.from).max(1e-6)) as f32;
                    let [dx, dy] = moving::cut(said, p.clamp(0.0, 1.0), here, c);
                    by = [by[0] + dx, by[1] + dy];
                }
                // Keep letters readable (never crossing over adjacent lines) and
                // strictly inside `self.body` (never over top or bottom chrome rows).
                by[0] = by[0].clamp(-40.0, 40.0);
                by[1] = by[1].clamp(-38.0, 42.0);
                if is_top {
                    by[1] = by[1].max(0.0);
                }
                if is_bottom {
                    by[1] = by[1].min(0.0);
                }
                if x == 0 {
                    by[0] = by[0].max(0.0);
                }
                if x + 1 == usize::from(area.width) {
                    by[0] = by[0].min(0.0);
                }
                if let Some(cell) = cells.get_mut(first + x) {
                    *cell = by.map(|v| v.round() as i32);
                }
                if glow > 0.0
                    && let Some(slot) = wave.get_mut(first + x)
                {
                    *slot = (glow * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        (cells, wave)
    }

    /// The song's name and where it is.
    fn head(&self, buf: &mut Buffer, r: Rect) {
        let page = &self.page;
        let title = if page.name.is_empty() {
            "vau"
        } else {
            page.name.as_str()
        };
        let right_full = match page.section(self.bar.max(0.0)) {
            Some(s) if page.bars > 0.0 => {
                format!(
                    "{s}   bar {} of {}",
                    self.bar.max(0.0).floor() as u64 + 1,
                    page.bars.ceil() as u64
                )
            }
            _ => String::new(),
        };
        let right_short = if page.bars > 0.0 {
            format!(
                "bar {}/{}",
                self.bar.max(0.0).floor() as u64 + 1,
                page.bars.ceil() as u64
            )
        } else {
            String::new()
        };
        let title_w = title.chars().count() as u16;
        let tune_said = page
            .tune
            .map(|t| format!("   {} · {}", t.genre, t.number))
            .unwrap_or_default();
        let tune_w = tune_said.chars().count() as u16;
        let avail = r.width.saturating_sub(4);
        let full_w = right_full.chars().count() as u16;
        let short_w = right_short.chars().count() as u16;
        let (show_tune, right) = if title_w + tune_w + 3 + full_w <= avail {
            (true, right_full)
        } else if title_w + 3 + full_w <= avail {
            (false, right_full)
        } else if title_w + 3 + short_w <= avail {
            (false, right_short)
        } else {
            (false, String::new())
        };
        let right_w = right.chars().count() as u16;
        let right_x = if right.is_empty() {
            r.right()
        } else {
            r.right().saturating_sub(right_w + 2)
        };
        let left_lim = right_x.saturating_sub(2).min(r.right());
        let mut x = r.x + 2;
        x = put(buf, x, r.y, title, ink::TITLE, true, left_lim);
        if show_tune && !tune_said.is_empty() {
            x = put(buf, x, r.y, &tune_said, ink::QUIET, false, left_lim);
        }
        let status = if !self.busy.is_empty() {
            self.busy.as_str()
        } else {
            self.note.as_str()
        };
        let status_w = status.chars().count() as u16;
        if !status.is_empty() {
            let mid_start = x + 3;
            let mid_end = right_x.saturating_sub(2);
            if right.is_empty() || mid_start + status_w > mid_end {
                let sx = r.right().saturating_sub(status_w + 2).max(mid_start);
                put(buf, sx, r.y, status, ink::ALERT, true, r.right());
                return;
            }
            put(buf, mid_start, r.y, status, ink::ALERT, true, mid_end);
        }
        if !right.is_empty() && right_x >= x + 1 {
            put(buf, right_x, r.y, &right, ink::QUIET, false, r.right());
        }
    }

    /// One quiet row under the head: elapsed/total clock, sounding chord,
    /// form timeline with playhead, and small per-player audio level ticks.
    fn strip(&mut self, buf: &mut Buffer, r: Rect) {
        let page = &self.page;
        if page.bars <= 0.0 || r.width < 24 {
            return;
        }
        let mut x = r.x + 2;
        let time = format!(
            "{} / {}",
            clock(page.at_seconds(self.bar)),
            clock(page.seconds())
        );
        x = put(buf, x, r.y, &time, ink::QUIET, false, r.right());
        x += 2;
        let chord_start = x;
        if let Some(chord) = page.chord(self.bar) {
            put(
                buf,
                chord_start,
                r.y,
                chord,
                ink::SOUNDING,
                false,
                r.right(),
            );
        }
        if !page.chords.is_empty() {
            x = chord_start + 6;
        }
        let n_players = page.players.len().min(crate::meter::SLOTS) as u16;
        let avail_right = r.right().saturating_sub(2);
        let max_meters = avail_right.saturating_sub(x + 14) / 2;
        let shown_players = n_players.min(max_meters);
        let meters_w = shown_players * 2;
        let meters_x = avail_right.saturating_sub(meters_w);
        if meters_w > 0 {
            self.meters_rect = Rect::new(meters_x, r.y, meters_w, 1);
        }
        let form_end = if meters_w > 0 {
            meters_x.saturating_sub(2)
        } else {
            avail_right
        };
        if form_end > x + 6 {
            self.form_rect = Rect::new(x, r.y, form_end - x, 1);
        }
    }

    /// The stations; pause (clickable while playing), volume, and Next.
    /// Wraps cleanly on narrow windows or with 7+ genres so nothing clips.
    fn foot(&mut self, buf: &mut Buffer, r: Rect, stations: &[Selection]) {
        if r.height == 0 || r.width < 10 {
            return;
        }
        let right_lim = r.right().saturating_sub(2).max(r.x + 1);
        let mut x = r.x + 2;
        let mut row = 0u16;
        for &s in stations {
            let w = s.name().chars().count() as u16;
            if x > r.x + 2 && x + w > right_lim && row + 1 < r.height {
                row += 1;
                x = r.x + 2;
            }
            let start = x;
            let on = s == self.selection;
            let c = if on { ink::TITLE } else { ink::QUIET };
            x = put(buf, x, r.y + row, s.name(), c, on, right_lim);
            if x > start {
                self.hits
                    .push((Rect::new(start, r.y + row, x - start, 1), Act::Pick(s)));
            }
            x += 2;
        }
        let pause = if self.playing { "pause" } else { "paused" };
        let pause_color = if self.playing { ink::QUIET } else { ink::TITLE };
        let vol = format!("vol {:.0}", self.volume * 100.0);
        let code = if self.unfolded {
            ink::TITLE
        } else {
            ink::QUIET
        };
        let parts: [(&str, u32, bool, Option<Act>); 4] = [
            ("C code", code, self.unfolded, Some(Act::Unfold)),
            (pause, pause_color, !self.playing, Some(Act::Toggle)),
            (&vol, ink::QUIET, false, None),
            ("N next", ink::TITLE, true, Some(Act::Next)),
        ];
        let ctrl_w = controls_width(self.playing, self.volume);
        let ctrl_row = if x + ctrl_w <= right_lim {
            row
        } else {
            (row + 1).min(r.height - 1)
        };
        let mut cx = right_lim.saturating_sub(ctrl_w).max(r.x + 2);
        for (i, (text, color, bold, act)) in parts.into_iter().enumerate() {
            let start = cx;
            cx = put(buf, cx, r.y + ctrl_row, text, color, bold, r.right());
            if let Some(act) = act
                && cx > start
            {
                self.hits
                    .push((Rect::new(start, r.y + ctrl_row, cx - start, 1), act));
            }
            if i + 1 < parts.len() {
                cx += 2;
            }
        }
    }

    /// Quiet GPU layer: form timeline with playhead, per-player level ticks,
    /// and the mix's level line under the page.
    pub fn over(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        if self.form_rect.width >= 4 && self.page.bars > 0.0 {
            let r = px(self.form_rect);
            let now = (self.bar / self.page.bars).clamp(0.0, 1.0) as f32;
            let bar_h = (r.h * 0.22).clamp(2.0, 4.0);
            let y = r.y + (r.h - bar_h) * 0.5;
            for s in &self.page.sections {
                let a = (s.from / self.page.bars).clamp(0.0, 1.0) as f32;
                let b = (s.to / self.page.bars).clamp(0.0, 1.0) as f32;
                let col = gpu::rgb(ink::role(s.role));
                let sx = r.x + r.w * a;
                let sw = (r.w * (b - a) - 1.5).max(1.0);
                paint.rect(gpu::Rect::new(sx, y, sw, bar_h), col.with_alpha(0.32));
                if now > a {
                    let pw = (r.w * (b.min(now) - a) - 1.5).max(1.0).min(sw);
                    paint.rect(gpu::Rect::new(sx, y, pw, bar_h), col.with_alpha(0.85));
                }
            }
            let hx = r.x + r.w * now;
            let hh = (r.h * 0.68).max(5.0);
            paint.rect(
                gpu::Rect::new(hx - 1.0, r.y + (r.h - hh) * 0.5, 2.0, hh),
                gpu::rgb(ink::TITLE),
            );
        }
        if self.meters_rect.width >= 2 {
            let slots = usize::from(self.meters_rect.width / 2);
            for k in 0..slots {
                let cell = Rect::new(
                    self.meters_rect.x + (k as u16) * 2,
                    self.meters_rect.y,
                    1,
                    1,
                );
                let r = px(cell);
                let col = gpu::rgb(ink::player(u8::try_from(k).ok()));
                let base_h = 1.5f32;
                let pad_x = (r.w * 0.22).max(1.0);
                let w = (r.w - 2.0 * pad_x).max(2.0);
                let bottom = r.y + r.h * 0.82;
                paint.rect(
                    gpu::Rect::new(r.x + pad_x, bottom - base_h, w, base_h),
                    col.with_alpha(0.28),
                );
                let level = self
                    .player_levels
                    .get(k)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0)
                    .sqrt();
                if level > 0.01 {
                    let h = (r.h * 0.72 * level).max(base_h);
                    paint.rect(
                        gpu::Rect::new(r.x + pad_x, bottom - h, w, h),
                        col.with_alpha(0.92),
                    );
                }
            }
        }
        if self.body.bottom() < self.foot_top {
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

/// What a step's short row says.
fn said(s: &Shift) -> String {
    s.rows
        .first()
        .map(|r| r.iter().collect())
        .unwrap_or_default()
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

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

fn controls_width(playing: bool, volume: f32) -> u16 {
    let pause = if playing { "pause" } else { "paused" };
    let vol = format!("vol {:.0}", volume * 100.0);
    ("C code".len() + 2 + pause.len() + 2 + vol.len() + 2 + "N next".len()) as u16
}

fn foot_rows(stations: &[Selection], playing: bool, volume: f32, width: u16) -> u16 {
    let right_lim = width.saturating_sub(2).max(1);
    let mut x = 2u16;
    let mut rows = 1u16;
    for &s in stations {
        let w = s.name().chars().count() as u16;
        if x > 2 && x + w > right_lim {
            rows += 1;
            x = 2;
        }
        x += w + 2;
    }
    if x + controls_width(playing, volume) > right_lim {
        rows += 1;
    }
    rows
}

/// Relative perceived brightness of an sRGB color weighted by its alpha,
/// representing how much light a translucent mark adds over dark paper.
fn mark_luma([r, g, b, a]: [f32; 4]) -> f32 {
    let l = 0.2126 * r.clamp(0.0, 1.0) + 0.7152 * g.clamp(0.0, 1.0) + 0.0722 * b.clamp(0.0, 1.0);
    l * a.clamp(0.0, 1.0)
}

/// Clips a convex polygon against one axis-aligned half-plane.
fn clip_poly(
    pts: &[[f32; 2]],
    inside: impl Fn([f32; 2]) -> bool,
    hit: impl Fn([f32; 2], [f32; 2]) -> [f32; 2],
) -> Vec<[f32; 2]> {
    let mut out = Vec::with_capacity(pts.len() + 1);
    if pts.is_empty() {
        return out;
    }
    let mut prev = *pts.last().unwrap_or(&[0.0, 0.0]);
    let mut prev_in = inside(prev);
    for &cur in pts {
        let cur_in = inside(cur);
        if cur_in != prev_in {
            out.push(hit(prev, cur));
        }
        if cur_in {
            out.push(cur);
        }
        prev = cur;
        prev_in = cur_in;
    }
    out
}

/// Area of a triangle clipped to `clip`.
fn clipped_tri_area(tri: [[f32; 2]; 3], clip: gpu::Rect) -> f32 {
    if clip.w <= 0.0 || clip.h <= 0.0 {
        return 0.0;
    }
    let (x0, y0, x1, y1) = (clip.x, clip.y, clip.right(), clip.bottom());
    let lerp =
        |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let p = clip_poly(
        &tri,
        |q| q[0] >= x0,
        |a, b| lerp(a, b, (x0 - a[0]) / (b[0] - a[0])),
    );
    let p = clip_poly(
        &p,
        |q| q[0] <= x1,
        |a, b| lerp(a, b, (x1 - a[0]) / (b[0] - a[0])),
    );
    let p = clip_poly(
        &p,
        |q| q[1] >= y0,
        |a, b| lerp(a, b, (y0 - a[1]) / (b[1] - a[1])),
    );
    let p = clip_poly(
        &p,
        |q| q[1] <= y1,
        |a, b| lerp(a, b, (y1 - a[1]) / (b[1] - a[1])),
    );
    if p.len() < 3 {
        return 0.0;
    }
    let mut area2 = 0.0f32;
    for i in 0..p.len() {
        let (Some(&a), Some(&b)) = (p.get(i), p.get((i + 1) % p.len())) else {
            continue;
        };
        area2 += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * area2.abs()
}

/// Area-weighted brightness added by [`View::under`] inside `body`:
/// `sum(clipped_area * added_brightness) / area(body)`.
pub fn under_light(paint: &gpu::Paint, body: gpu::Rect) -> f32 {
    let body_area = body.w * body.h;
    if body_area <= 0.0 {
        return 0.0;
    }
    let mut total = 0.0f32;
    for batch in &paint.batches {
        let clip = batch.clip.intersect(&body);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            continue;
        }
        for mark in paint.marks.get(batch.start..batch.end).unwrap_or_default() {
            let (area, luma) = match mark.shape {
                gpu::Shape::Rect([x0, y0, x1, y1]) => {
                    let r = gpu::Rect::new(x0, y0, x1 - x0, y1 - y0).intersect(&clip);
                    (r.w * r.h, mark_luma(mark.color))
                }
                gpu::Shape::Tri(tri) => (clipped_tri_area(tri, clip), mark_luma(mark.color)),
                gpu::Shape::Shaded(tri, cols) => {
                    let mean = (mark_luma(cols[0]) + mark_luma(cols[1]) + mark_luma(cols[2])) / 3.0;
                    (clipped_tri_area(tri, clip), mean)
                }
            };
            total += area * luma;
        }
    }
    total / body_area
}

/// Counts the most large bright changes (hysteresis-tracked rises or falls of
/// at least `threshold` in area-weighted brightness) occurring within any
/// 1-second window of `samples` sampled at `fps` frames per second.
/// Returns `(max_changes_in_any_second, max_single_frame_delta, peak_light)`.
pub fn large_bright_changes(samples: &[f32], fps: usize, threshold: f32) -> (usize, f32, f32) {
    let Some(&first) = samples.first() else {
        return (0, 0.0, 0.0);
    };
    if fps == 0 {
        return (0, 0.0, 0.0);
    }
    let mut max_step = 0.0f32;
    let mut peak_light = first;
    for w in samples.windows(2) {
        if let [a, b] = *w {
            max_step = max_step.max((b - a).abs());
            peak_light = peak_light.max(b);
        }
    }
    // Hysteresis extremum tracker: each reversal after moving by >= `threshold`
    // records a large bright change (rise or fall) at the frame it completes.
    let mut events: Vec<usize> = Vec::new();
    let mut dir: i8 = 0; // 1 = rising, -1 = falling, 0 = undecided
    let mut anchor = first;
    let mut ext = first;
    for (i, &v) in samples.iter().enumerate().skip(1) {
        match dir {
            0 => {
                if v - anchor >= threshold {
                    dir = 1;
                    ext = v;
                    events.push(i);
                } else if anchor - v >= threshold {
                    dir = -1;
                    ext = v;
                    events.push(i);
                }
            }
            1 => {
                if v >= ext {
                    ext = v;
                } else if ext - v >= threshold {
                    dir = -1;
                    anchor = ext;
                    ext = v;
                    events.push(i);
                }
            }
            _ => {
                if v <= ext {
                    ext = v;
                } else if v - ext >= threshold {
                    dir = 1;
                    anchor = ext;
                    ext = v;
                    events.push(i);
                }
            }
        }
    }
    let _ = anchor;
    // Sliding 1-second window over recorded change frames.
    let mut best = 0usize;
    let mut left = 0usize;
    for (right, &ev_r) in events.iter().enumerate() {
        while events
            .get(left)
            .is_some_and(|&ev_l| ev_r.saturating_sub(ev_l) >= fps)
        {
            left += 1;
        }
        best = best.max(right - left + 1);
    }
    (best, max_step, peak_light)
}

/// Spatial flash-grid resolution over `body`: 32 x 18 cells (576 places).
pub const FLASH_COLS: usize = 32;
pub const FLASH_ROWS: usize = 18;
pub const FLASH_CELLS: usize = FLASH_COLS * FLASH_ROWS;

/// Converts an sRGB channel (0..=1) to linear light.
fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear relative luminance (ITU-R BT.709 / WCAG 2.1) of linear RGB.
fn linear_luminance([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Evaluates barycentric weights `(w0, w1, w2)` of `p` inside triangle `[a, b, c]`,
/// returning `None` if outside.
fn barycentric(p: [f32; 2], [a, b, c]: [[f32; 2]; 3]) -> Option<[f32; 3]> {
    let v0 = [b[0] - a[0], b[1] - a[1]];
    let v1 = [c[0] - a[0], c[1] - a[1]];
    let v2 = [p[0] - a[0], p[1] - a[1]];
    let det = v0[0] * v1[1] - v1[0] * v0[1];
    if det.abs() < 1e-6 {
        return None;
    }
    let inv = 1.0 / det;
    let w1 = (v2[0] * v1[1] - v1[0] * v2[1]) * inv;
    let w2 = (v0[0] * v2[1] - v2[0] * v0[1]) * inv;
    let w0 = 1.0 - w1 - w2;
    (w0 >= -1e-4 && w1 >= -1e-4 && w2 >= -1e-4).then_some([w0, w1, w2])
}

/// Samples `paint` onto a `32 x 18` grid over `body` in linear light (composited
/// over `ink::PAPER`), returning each cell's relative linear luminance `Y`.
pub fn sample_under_grid(paint: &gpu::Paint, body: gpu::Rect) -> [f32; FLASH_CELLS] {
    let paper = gpu::rgb(ink::PAPER).linear();
    let mut rgb = [[paper[0], paper[1], paper[2]]; FLASH_CELLS];
    if body.w <= 0.0 || body.h <= 0.0 {
        return [linear_luminance([paper[0], paper[1], paper[2]]); FLASH_CELLS];
    }
    let cw = body.w / FLASH_COLS as f32;
    let ch = body.h / FLASH_ROWS as f32;
    let blend_cell = |dst: &mut [f32; 3], src_srgb: [f32; 4], mode: gpu::Blend| {
        let a = src_srgb[3].clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let sr = srgb_to_linear(src_srgb[0]);
        let sg = srgb_to_linear(src_srgb[1]);
        let sb = srgb_to_linear(src_srgb[2]);
        match mode {
            gpu::Blend::Over => {
                dst[0] = sr * a + dst[0] * (1.0 - a);
                dst[1] = sg * a + dst[1] * (1.0 - a);
                dst[2] = sb * a + dst[2] * (1.0 - a);
            }
            gpu::Blend::Add => {
                dst[0] = (dst[0] + sr * a).min(1.0);
                dst[1] = (dst[1] + sg * a).min(1.0);
                dst[2] = (dst[2] + sb * a).min(1.0);
            }
        }
    };
    let cell_range = |lo: f32, hi: f32, origin: f32, step: f32, limit: usize| -> (usize, usize) {
        let a = (((lo - origin) / step - 0.5).floor().max(0.0) as usize).min(limit);
        let b = ((((hi - origin) / step - 0.5).ceil() as isize + 1).max(0) as usize).min(limit);
        (a, b)
    };
    for batch in &paint.batches {
        let clip = batch.clip.intersect(&body);
        if clip.w <= 0.0 || clip.h <= 0.0 {
            continue;
        }
        for mark in paint.marks.get(batch.start..batch.end).unwrap_or_default() {
            match mark.shape {
                gpu::Shape::Rect([x0, y0, x1, y1]) => {
                    let r = gpu::Rect::new(x0, y0, x1 - x0, y1 - y0).intersect(&clip);
                    if r.w <= 0.0 || r.h <= 0.0 {
                        continue;
                    }
                    let (cx0, cx1) = cell_range(r.x, r.right(), body.x, cw, FLASH_COLS);
                    let (cy0, cy1) = cell_range(r.y, r.bottom(), body.y, ch, FLASH_ROWS);
                    for cy in cy0..cy1 {
                        let py = body.y + (cy as f32 + 0.5) * ch;
                        if py < r.y || py > r.bottom() {
                            continue;
                        }
                        for cx in cx0..cx1 {
                            let px = body.x + (cx as f32 + 0.5) * cw;
                            if px < r.x || px > r.right() {
                                continue;
                            }
                            if let Some(dst) = rgb.get_mut(cy * FLASH_COLS + cx) {
                                blend_cell(dst, mark.color, batch.blend);
                            }
                        }
                    }
                }
                gpu::Shape::Tri(tri) => {
                    let bx0 = tri[0][0].min(tri[1][0]).min(tri[2][0]).max(clip.x);
                    let bx1 = tri[0][0].max(tri[1][0]).max(tri[2][0]).min(clip.right());
                    let by0 = tri[0][1].min(tri[1][1]).min(tri[2][1]).max(clip.y);
                    let by1 = tri[0][1].max(tri[1][1]).max(tri[2][1]).min(clip.bottom());
                    if bx1 <= bx0 || by1 <= by0 {
                        continue;
                    }
                    let (cx0, cx1) = cell_range(bx0, bx1, body.x, cw, FLASH_COLS);
                    let (cy0, cy1) = cell_range(by0, by1, body.y, ch, FLASH_ROWS);
                    for cy in cy0..cy1 {
                        let py = body.y + (cy as f32 + 0.5) * ch;
                        for cx in cx0..cx1 {
                            let px = body.x + (cx as f32 + 0.5) * cw;
                            if barycentric([px, py], tri).is_some()
                                && let Some(dst) = rgb.get_mut(cy * FLASH_COLS + cx)
                            {
                                blend_cell(dst, mark.color, batch.blend);
                            }
                        }
                    }
                }
                gpu::Shape::Shaded(tri, cols) => {
                    let bx0 = tri[0][0].min(tri[1][0]).min(tri[2][0]).max(clip.x);
                    let bx1 = tri[0][0].max(tri[1][0]).max(tri[2][0]).min(clip.right());
                    let by0 = tri[0][1].min(tri[1][1]).min(tri[2][1]).max(clip.y);
                    let by1 = tri[0][1].max(tri[1][1]).max(tri[2][1]).min(clip.bottom());
                    if bx1 <= bx0 || by1 <= by0 {
                        continue;
                    }
                    let (cx0, cx1) = cell_range(bx0, bx1, body.x, cw, FLASH_COLS);
                    let (cy0, cy1) = cell_range(by0, by1, body.y, ch, FLASH_ROWS);
                    for cy in cy0..cy1 {
                        let py = body.y + (cy as f32 + 0.5) * ch;
                        for cx in cx0..cx1 {
                            let px = body.x + (cx as f32 + 0.5) * cw;
                            if let Some([w0, w1, w2]) = barycentric([px, py], tri)
                                && let Some(dst) = rgb.get_mut(cy * FLASH_COLS + cx)
                            {
                                let interp = [
                                    cols[0][0] * w0 + cols[1][0] * w1 + cols[2][0] * w2,
                                    cols[0][1] * w0 + cols[1][1] * w1 + cols[2][1] * w2,
                                    cols[0][2] * w0 + cols[1][2] * w1 + cols[2][2] * w2,
                                    cols[0][3] * w0 + cols[1][3] * w1 + cols[2][3] * w2,
                                ];
                                blend_cell(dst, interp, batch.blend);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out = [0.0f32; FLASH_CELLS];
    for (o, c) in out.iter_mut().zip(rgb.iter()) {
        *o = linear_luminance(*c);
    }
    out
}

/// Counts opposing luminance change pairs of at least `threshold` (linear light)
/// in each of the `32 x 18` cells independently across 1-second windows (`fps` frames).
/// Returns `(worst_fraction_over_3_pairs_in_1s, worst_cell_pairs_in_1s, max_cell_delta)`.
pub fn spatial_flash_stats(
    frames: &[[f32; FLASH_CELLS]],
    fps: usize,
    threshold: f32,
) -> (f32, usize, f32) {
    if frames.is_empty() || fps == 0 {
        return (0.0, 0, 0.0);
    }
    let n = frames.len();
    // For each cell, find frames where an opposing pair completes (a rise >= threshold
    // followed by a fall >= threshold, or fall followed by rise).
    let mut cell_pairs: Vec<Vec<usize>> = vec![Vec::new(); FLASH_CELLS];
    let mut max_delta = 0.0f32;
    for cell in 0..FLASH_CELLS {
        let Some(first_frame) = frames.first() else {
            continue;
        };
        let first = first_frame.get(cell).copied().unwrap_or(0.0);
        let mut dir: i8 = 0;
        let mut ext = first;
        let mut transitions = 0usize;
        for (f, frame) in frames.iter().enumerate().skip(1) {
            let v = frame.get(cell).copied().unwrap_or(0.0);
            let prev = frames
                .get(f - 1)
                .and_then(|p| p.get(cell).copied())
                .unwrap_or(0.0);
            max_delta = max_delta.max((v - prev).abs());
            match dir {
                0 => {
                    if v - ext >= threshold {
                        dir = 1;
                        ext = v;
                        transitions = 1;
                    } else if ext - v >= threshold {
                        dir = -1;
                        ext = v;
                        transitions = 1;
                    }
                }
                1 => {
                    if v >= ext {
                        ext = v;
                    } else if ext - v >= threshold {
                        dir = -1;
                        ext = v;
                        transitions += 1;
                        if transitions >= 2
                            && let Some(slot) = cell_pairs.get_mut(cell)
                        {
                            slot.push(f);
                            transitions = 0;
                        }
                    }
                }
                _ => {
                    if v <= ext {
                        ext = v;
                    } else if v - ext >= threshold {
                        dir = 1;
                        ext = v;
                        transitions += 1;
                        if transitions >= 2
                            && let Some(slot) = cell_pairs.get_mut(cell)
                        {
                            slot.push(f);
                            transitions = 0;
                        }
                    }
                }
            }
        }
    }
    // Check every 1-second window `[start .. start + fps)` for fraction of cells with > 3 pairs.
    let windows = n.saturating_sub(fps) + 1;
    let mut worst_frac = 0.0f32;
    let mut worst_pairs = 0usize;
    let mut cursors = vec![(0usize, 0usize); FLASH_CELLS];
    for start in 0..windows {
        let end = start + fps;
        let mut over = 0usize;
        for (cell, pairs) in cell_pairs.iter().enumerate() {
            let Some((lo, hi)) = cursors.get_mut(cell) else {
                continue;
            };
            while pairs.get(*lo).is_some_and(|&f| f < start) {
                *lo += 1;
            }
            while pairs.get(*hi).is_some_and(|&f| f < end) {
                *hi += 1;
            }
            let count = hi.saturating_sub(*lo);
            worst_pairs = worst_pairs.max(count);
            if count > 3 {
                over += 1;
            }
        }
        worst_frac = worst_frac.max(over as f32 / FLASH_CELLS as f32);
    }
    (worst_frac, worst_pairs, max_delta)
}
