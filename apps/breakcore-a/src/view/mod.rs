//! Watch-only score, arrangement, decks and scopes, with shared transport.

mod cells;
pub mod decks;
pub mod listen;
mod paint;
pub mod tracker;
mod why;

use crate::genre::{PartKind, Selection, Sheet};
#[cfg(test)]
pub use cells::Panels;
use std::sync::Arc;
use tui::crossterm::event::{
    Event, KeyCode, KeyEventKind, MouseButton, MouseEvent, MouseEventKind,
};
use tui::ratatui::Frame;
use tui::ratatui::layout::Position;

/// The fewest columns and rows the window is laid out for.
pub const LEAST: [u16; 2] = [106, 32];

/// The colours of the cells: the text and the ground.
pub fn theme() -> tui::Theme {
    tui::Theme {
        foreground: gpu::rgb(cells::TEXT),
        background: gpu::rgb(cells::DARK),
        ..tui::Theme::default()
    }
}

/// The key that types `c`.
pub fn char_key(c: char) -> KeyCode {
    KeyCode::Char(c)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Idle,
    Pick(usize),
    Volume,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Play,
    Next,
    Volume,
    Open,
    Tab(Tab),
    Show(Layout),
    Pick(Selection),
}

/// What the window shows: everything at once, the song as a tracker's
/// rows, or the tapes and the scopes large.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Cockpit,
    Tracker,
    Decks,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Cockpit, Layout::Tracker, Layout::Decks];

    /// Its name on its tab.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Cockpit => "COCKPIT",
            Layout::Tracker => "TRACKER",
            Layout::Decks => "DECKS & SCOPES",
        }
    }

    /// The word it is asked for by (`BREAKCORE_VIEW`).
    pub fn word(self) -> &'static str {
        match self {
            Layout::Cockpit => "cockpit",
            Layout::Tracker => "tracker",
            Layout::Decks => "decks",
        }
    }

    pub fn parse(word: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.word() == word)
    }
}

/// The panes of the cockpit, shown one at a time where they do not all fit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Script,
    Voices,
}

impl Tab {
    pub const ALL: [Tab; 2] = [Tab::Script, Tab::Voices];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Script => "tapes & script",
            Tab::Voices => "voices",
        }
    }
}

/// What the view asks of whoever plays the music.
pub enum Ask {
    Toggle,
    Next,
    Genre(Selection),
    Volume(f32),
}

/// How a part comes to be heard: a deck playing a tape, the drums, or a
/// player of the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wired {
    Deck,
    Drums,
    Band,
}

impl Wired {
    pub fn name(self) -> &'static str {
        match self {
            Wired::Deck => "DECK",
            Wired::Drums => "DRUMS",
            Wired::Band => "BAND",
        }
    }

    pub fn colour(self) -> u32 {
        match self {
            Wired::Deck => 0xffd23f,
            Wired::Drums => 0xff5a36,
            Wired::Band => 0x6fe07a,
        }
    }
}

/// One part's row: what it is called, what plays it, its colour, its place
/// in the song, how it is heard, and whether it sounds in the bar playing.
pub struct Voice {
    pub name: &'static str,
    pub patch: String,
    pub colour: u32,
    pub part: usize,
    pub wired: Wired,
    pub sounds: bool,
}

/// The screen.
pub struct View {
    pub selection: Selection,
    /// The song shown (the one heard), and where it is, in bars.
    pub sheet: Arc<Sheet>,
    pub bar: f64,
    pub playing: bool,
    pub volume: f32,
    pub mode: Mode,
    pub asked: Vec<Ask>,
    /// The last thing that happened, what is being done, and how the audio
    /// threads are doing.
    pub note: String,
    pub busy: String,
    pub audio: String,
    pub layout: Layout,
    /// The pane the cockpit shows where its panes do not all fit.
    pub tab: Tab,
    /// Esc was pressed: the window closes.
    pub closed: bool,
    /// What each part was last heard to sound.
    ears: listen::Ears,
    /// Where the last frame put everything.
    laid: cells::Laid,
}

impl View {
    pub fn new(selection: Selection, sheet: Arc<Sheet>) -> View {
        View {
            selection,
            sheet,
            bar: 0.0,
            playing: true,
            volume: 0.8,
            mode: Mode::Idle,
            asked: Vec::new(),
            note: String::new(),
            busy: String::new(),
            audio: String::new(),
            layout: Layout::default(),
            tab: Tab::default(),
            closed: false,
            ears: listen::Ears::default(),
            laid: cells::Laid::default(),
        }
    }

    #[cfg(test)]
    pub fn tracker_grid(&self) -> Option<&tracker::Grid> {
        self.laid.tracker.as_ref()
    }

    /// Where the last frame drew each tape: its place among the tapes and
    /// its wave's cells.
    #[cfg(test)]
    pub fn tapes_laid(&self) -> Vec<(usize, tui::ratatui::layout::Rect)> {
        let tapes = self.laid.tapes.iter();
        tapes.map(|t| (t.d, t.wave)).collect()
    }

    /// Where the last frame drew every deck lane (tapes or principal parts).
    #[cfg(test)]
    pub fn decks_laid(&self) -> Vec<tui::ratatui::layout::Rect> {
        self.laid
            .tapes
            .iter()
            .map(|t| t.wave)
            .chain(self.laid.lanes.iter().map(|l| l.wave))
            .collect()
    }

    /// The screen's main panel rectangles as the last frame laid them out.
    #[cfg(test)]
    pub fn panels(&self) -> &Panels {
        &self.laid.panels_at
    }

    /// What a click lands on where the last frame put it (the last laid
    /// out first).
    #[cfg(test)]
    pub fn hits(&self) -> &[(tui::ratatui::layout::Rect, Act)] {
        &self.laid.hits
    }

    pub(crate) fn at(&self) -> f64 {
        self.bar.clamp(0.0, (self.sheet.bars - 1e-6).max(0.0))
    }

    /// The bar playing (0 the first).
    pub(crate) fn bar_now(&self) -> u32 {
        self.at().floor() as u32
    }

    /// The sixteenth playing, from the song's start.
    pub(crate) fn step_now(&self) -> u32 {
        (self.at() * f64::from(STEPS)).floor() as u32
    }

    /// The song's length in whole bars (a part of a bar at its end counts).
    pub(crate) fn length(&self) -> u32 {
        self.sheet.bars.ceil().max(0.0) as u32
    }

    /// Every genre, and every choice each of the song's choice settings
    /// has, in the order the list shows them.
    fn step_view(&mut self, back: bool) {
        let mut stops: Vec<(Layout, Option<Tab>)> = match self.laid.panes.as_slice() {
            [] => vec![(Layout::Cockpit, None)],
            panes => panes.iter().map(|t| (Layout::Cockpit, Some(*t))).collect(),
        };
        stops.extend([(Layout::Tracker, None), (Layout::Decks, None)]);
        let here =
            |(l, t): &(Layout, Option<Tab>)| *l == self.layout && t.is_none_or(|t| t == self.tab);
        let at = stops.iter().position(here);
        let at = at.or_else(|| stops.iter().position(|(l, _)| *l == self.layout));
        let by = if back { stops.len() - 1 } else { 1 };
        if let Some((layout, tab)) = stops.get((at.unwrap_or(0) + by) % stops.len()) {
            self.layout = *layout;
            self.tab = tab.unwrap_or(self.tab);
        }
    }

    /// Every part of the song, in the order of its rows: the decks, the
    /// drums, the band.
    pub fn voice_rows(&self) -> Vec<Voice> {
        let bar = f64::from(self.bar_now());
        let sheet = &self.sheet;
        let mut band = 0;
        let mut rows: Vec<Voice> = (sheet.parts.iter().enumerate())
            .map(|(k, p)| {
                let tape = sheet.tapes.iter().position(|t| t.part == k);
                let (wired, colour) = match (p.kind, tape) {
                    (PartKind::Tape, d) => (Wired::Deck, cells::deck_rgb(d.unwrap_or(0))),
                    (PartKind::Kit, _) => (Wired::Drums, cells::KICK),
                    _ => {
                        band += 1;
                        (Wired::Band, cells::band_rgb(band - 1))
                    }
                };
                let sounds = match tape.and_then(|d| sheet.tapes.get(d)) {
                    Some(t) => !t.within(bar, bar + 1.0).is_empty() || t.at(self.at()).is_some(),
                    None => p.sounds(bar, bar + 1.0),
                };
                Voice {
                    name: p.name,
                    patch: p.patch.clone(),
                    colour,
                    part: k,
                    wired,
                    sounds,
                }
            })
            .collect();
        let rank = |w: Wired| match w {
            Wired::Deck => 0,
            Wired::Drums => 1,
            Wired::Band => 2,
        };
        rows.sort_by_key(|v| rank(v.wired));
        rows
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Play => self.asked.push(Ask::Toggle),
            Act::Next => self.asked.push(Ask::Next),
            Act::Volume => {}
            Act::Open => {
                let cue = Selection::all().position(|choice| choice == self.selection);
                self.mode = Mode::Pick(cue.unwrap_or(0));
            }
            Act::Tab(tab) => self.tab = tab,
            Act::Show(layout) => self.layout = layout,
            Act::Pick(choice) => {
                self.mode = Mode::Idle;
                if self.selection != choice {
                    self.selection = choice;
                    self.asked.push(Ask::Genre(choice));
                }
            }
        }
    }

    fn volume(&mut self, to: f32) {
        self.volume = to.clamp(0.0, 1.0);
        self.asked.push(Ask::Volume(self.volume));
    }

    fn slide(&mut self, x: u16) {
        if let Some((area, _)) = self.laid.hits.iter().find(|(_, a)| *a == Act::Volume) {
            let along = f32::from(x.saturating_sub(area.x)) / f32::from(area.width.max(2) - 1);
            self.volume((along * 20.0).round() / 20.0);
        }
    }

    fn mouse(&mut self, m: MouseEvent) {
        let at = Position::new(m.column, m.row);
        let hit = self.laid.hit(at);
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) if matches!(self.mode, Mode::Pick(_)) => {
                match hit {
                    Some(act @ Act::Pick(_)) => self.act(act),
                    _ if self.laid.dialog.is_some_and(|d| d.contains(at)) => {}
                    _ => self.mode = Mode::Idle,
                }
            }
            MouseEventKind::Down(MouseButton::Left) => match hit {
                Some(Act::Volume) => {
                    self.mode = Mode::Volume;
                    self.slide(m.column);
                }
                Some(act) => self.act(act),
                None => {}
            },
            MouseEventKind::Drag(MouseButton::Left) if self.mode == Mode::Volume => {
                self.slide(m.column)
            }
            MouseEventKind::Up(MouseButton::Left) if self.mode == Mode::Volume => {
                self.mode = Mode::Idle
            }
            MouseEventKind::ScrollDown => self.step_cue(1),
            MouseEventKind::ScrollUp => self.step_cue(-1),
            _ => {}
        }
    }

    fn step_cue(&mut self, by: isize) {
        if let Mode::Pick(k) = &mut self.mode {
            *k = k
                .saturating_add_signed(by)
                .min(Selection::all().count().saturating_sub(1));
        }
    }

    pub fn key(&mut self, code: KeyCode, repeat: bool) {
        if let Mode::Pick(k) = self.mode {
            match code {
                KeyCode::Up => self.step_cue(-1),
                KeyCode::Down => self.step_cue(1),
                KeyCode::Enter => {
                    if let Some(choice) = Selection::all().nth(k) {
                        self.act(Act::Pick(choice));
                    }
                }
                KeyCode::Esc => self.mode = Mode::Idle,
                _ => {}
            }
            return;
        }
        let code = match code {
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
            other => other,
        };
        match code {
            KeyCode::Char('-') => self.volume(self.volume - 0.05),
            KeyCode::Char('=') => self.volume(self.volume + 0.05),
            _ if repeat => {}
            KeyCode::Char(' ') => self.act(Act::Play),
            KeyCode::Char('n') => self.act(Act::Next),
            KeyCode::Char('c') => self.act(Act::Open),
            KeyCode::Char('g') => self.act(Act::Pick(self.selection.next())),
            KeyCode::Tab | KeyCode::BackTab => self.step_view(code == KeyCode::BackTab),
            KeyCode::Char('v') => {
                let at = Layout::ALL
                    .iter()
                    .position(|l| *l == self.layout)
                    .unwrap_or(0);
                self.layout = Layout::ALL
                    .get((at + 1) % Layout::ALL.len())
                    .copied()
                    .unwrap_or_default();
            }
            KeyCode::Esc => self.closed = true,
            _ => {}
        }
    }

    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                self.key(key.code, key.kind == KeyEventKind::Repeat)
            }
            Event::Mouse(m) => self.mouse(*m),
            _ => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        self.laid = self.lay(frame);
    }

    fn help(&self) -> &'static [(&'static str, &'static str)] {
        if matches!(self.mode, Mode::Pick(_)) {
            return &[
                ("up/down", "choose"),
                ("enter/click", "play genre"),
                ("esc", "cancel"),
            ];
        }
        &[
            ("space", "pause/play"),
            ("n", "next song"),
            ("c/g", "choose/cycle genre"),
            ("- =", "volume"),
            ("tab/v", "view"),
            ("esc", "quit"),
        ]
    }

    pub fn status(&self) -> String {
        let sheet = &self.sheet;
        format!(
            "genre={} seed={} selection={} bar={} of={} playing={} volume={:.2} \
             parts={} tapes={} moves={} view={} tab={:?} busy=[{}] note=[{}]",
            sheet.genre,
            sheet.seed,
            self.selection.name(),
            self.bar_now() + 1,
            self.length(),
            self.playing,
            self.volume,
            sheet.parts.len(),
            sheet.tapes.len(),
            sheet.moves.len(),
            self.layout.word(),
            self.tab,
            self.busy,
            self.note,
        )
    }
}

/// Sixteenths in a bar.
pub const STEPS: u32 = 16;
