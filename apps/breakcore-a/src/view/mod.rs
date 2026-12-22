//! The window: a sampler's face on whatever genre plays. The tapes as
//! waveforms with their slices lighting as the decks play them, the edit
//! script a bar at a time under them with every move named over the steps
//! it takes, the form and its heat along the top, the genre's own controls
//! (a lock for every group it declares, a fader or a list for every
//! setting), and every part with a live scope and a mute.
//!
//! It has three layouts ([`Layout`]: Tab, `v`, or the tabs along the top):
//! the cockpit (all of the above at once), the tracker (the song a row a
//! sixteenth, the row playing in the middle: `tracker.rs`) and the big
//! decks and scopes (`decks.rs`, `listen.rs`). Under the form, in each, a
//! strip says what the section is and what the bar does (`why.rs`).
//!
//! Every word is in ratatui's cells (`cells.rs`); pixels draw only shapes
//! (`paint.rs`): the waves, the slice blocks, the scopes, the form's heat.
//! Nothing here names a genre: the genres, their lock groups and their
//! settings are read from the generator's own types (`crate::genre`), and
//! one list (`pick.rs`) offers every genre and every choice a genre has.

mod cells;
pub mod decks;
pub mod listen;
mod paint;
pub mod pick;
pub mod tracker;
mod why;

#[cfg(test)]
pub use cells::Panels;
use crate::genre::{self, GenreId, PartKind, Sheet, Tune};
use compose::pattern::settings::{Kind, Value};
use pick::{Choice, Picker, Row};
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

/// A continuous control dragged with the mouse: the volume, or a number
/// setting of the genre (by its place among the settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fader {
    Volume,
    Field(usize),
}

/// Modal input state of the screen: at most one of seed typing, the open
/// list, or a fader drag (and the value it is dragged to) at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Idle,
    Entry(String),
    Pick(Picker),
    Drag(Fader, f64),
}

/// What a click on a place does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Play,
    Next,
    Prev,
    Export,
    SeedBy(i64),
    /// The seed is typed.
    SeedType,
    Fader(Fader),
    /// The list opened: on the genres, or on a setting's choices.
    Open(Option<usize>),
    /// The setting the keys move.
    Field(usize),
    Lock(usize),
    Regen,
    Anew,
    /// A part (by its place in the song) muted or let sound again.
    Mute(usize),
    /// The song goes to this bar.
    Jump(u32),
    Tab(Tab),
    Show(Layout),
    /// A row of the open list (a choice, by its place among them).
    Pick(usize),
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
    Steer,
    Voices,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Script, Tab::Steer, Tab::Voices];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Script => "tapes & script",
            Tab::Steer => "steer",
            Tab::Voices => "voices",
        }
    }
}

/// What the view asks of whoever plays the music.
pub enum Ask {
    Toggle,
    /// The next song as dealt.
    Next,
    /// This song, from its start (another seed, another genre).
    Start(Box<dyn Tune>),
    /// This song, changed from the one playing (a redraw, a setting).
    Change(Box<dyn Tune>),
    Volume(f32),
    Export,
    /// The song playing, from this bar.
    Jump(f64),
    /// The song heard marked kept (true) or bad.
    Mark(bool),
    /// The deal by likeness turned on or off.
    Deal,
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
    /// The song as it was last asked for (what the controls show), and
    /// which of its groups are held.
    pub tune: Box<dyn Tune>,
    pub locks: Vec<bool>,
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
    /// N deals by likeness.
    pub dealing: bool,
    /// The parts muted (by name: they stay muted in the next song), the
    /// part's row the arrows are on, and the setting the keys move.
    pub muted: Vec<&'static str>,
    pub cursor: usize,
    pub field: usize,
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
    pub fn new(tune: Box<dyn Tune>, sheet: Arc<Sheet>) -> View {
        View {
            locks: vec![false; tune.groups().len()],
            tune,
            sheet,
            bar: 0.0,
            playing: true,
            volume: 0.8,
            mode: Mode::Idle,
            asked: Vec::new(),
            note: String::new(),
            busy: String::new(),
            audio: String::new(),
            dealing: true,
            muted: Vec::new(),
            cursor: 0,
            field: 0,
            layout: Layout::default(),
            tab: Tab::default(),
            closed: false,
            ears: listen::Ears::default(),
            laid: cells::Laid::default(),
        }
    }

    /// A song is heard: it is the one shown. Where the music moved on by
    /// itself (the next song came in), the controls follow it.
    pub fn show(&mut self, tune: Box<dyn Tune>, sheet: Arc<Sheet>) {
        let parts_changed = tune.genre() != self.tune.genre()
            || tune.band() != self.tune.band()
            || (!self.sheet.genre.is_empty() && sheet.genre != self.sheet.genre);
        if tune.seed() != self.tune.seed()
            || tune.genre() != self.tune.genre()
            || tune.band() != self.tune.band()
        {
            self.adopt(tune);
        }
        if parts_changed {
            self.muted
                .retain(|name| sheet.parts.iter().any(|p| p.name == *name));
        }
        self.sheet = sheet;
        self.cursor = self.cursor.min(self.voice_rows().len().saturating_sub(1));
    }

    /// `tune` is what the controls show from now on. Across a genre switch,
    /// keep the selected setting where the new genre has the same one (or the
    /// equivalent style/world choice) and keep locks for shared group names.
    fn adopt(&mut self, tune: Box<dyn Tune>) {
        if tune.genre() != self.tune.genre() {
            let old_groups = self.tune.groups();
            let new_groups = tune.groups();
            self.locks = new_groups
                .iter()
                .map(|(name, _)| {
                    old_groups
                        .iter()
                        .position(|(old, _)| old == name)
                        .and_then(|k| self.locks.get(k).copied())
                        .unwrap_or(false)
                })
                .collect();
            let was = self
                .tune
                .fields()
                .get(self.field)
                .map(|(s, _)| genre::last(s.path));
            let next_fields = tune.fields();
            let matched = was.and_then(|w| {
                next_fields
                    .iter()
                    .position(|(s, _)| genre::last(s.path) == w)
                    .or_else(|| {
                        matches!(w, "style" | "world")
                            .then(|| {
                                next_fields.iter().position(|(s, _)| {
                                    matches!(genre::last(s.path), "style" | "world")
                                })
                            })
                            .flatten()
                    })
            });
            self.field = matched.unwrap_or(0);
        } else if tune.groups().len() != self.locks.len() {
            self.locks = vec![false; tune.groups().len()];
        }
        self.tune = tune;
    }

    /// Another song from its start.
    fn start(&mut self, tune: Box<dyn Tune>) {
        self.adopt(tune.copy());
        self.asked.push(Ask::Start(tune));
    }

    /// The song playing, changed.
    fn change(&mut self, tune: Box<dyn Tune>) {
        self.tune = tune.copy();
        self.asked.push(Ask::Change(tune));
    }

    /// The tracker as the last frame laid it out.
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

    pub fn picker(&self) -> Option<&Picker> {
        match &self.mode {
            Mode::Pick(p) => Some(p),
            Mode::Idle | Mode::Entry(_) | Mode::Drag(..) => None,
        }
    }

    /// Where the song is, in bars: never past its end, whatever the clock
    /// says.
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
    pub fn choices(&self) -> Vec<Choice> {
        let mut all: Vec<Choice> = (GenreId::ALL.iter())
            .map(|g| Choice {
                group: "genre",
                name: g.name(),
                says: "",
                pick: pick::Pick::Genre(*g),
            })
            .collect();
        for (k, (spec, _)) in self.tune.fields().iter().enumerate() {
            let Kind::Choice { names } = spec.kind else {
                continue;
            };
            all.extend(names.iter().enumerate().map(|(i, name)| Choice {
                group: genre::last(spec.path),
                name,
                says: spec.says,
                pick: pick::Pick::Set(k, i),
            }));
        }
        all
    }

    /// Whether `pick` is what the song has now.
    pub fn chosen(&self, pick: pick::Pick) -> bool {
        match pick {
            pick::Pick::Genre(g) => g == self.tune.genre(),
            pick::Pick::Set(k, i) => {
                matches!(self.tune.fields().get(k), Some((_, Value::Choice(now))) if *now == i)
            }
        }
    }

    /// The list opened, cued on the genre playing, or on what setting
    /// `field` has now.
    fn open(&mut self, field: Option<usize>) {
        let choices = self.choices();
        let on = |c: &Choice| match (field, c.pick) {
            (None, pick::Pick::Genre(_)) => self.chosen(c.pick),
            (Some(f), pick::Pick::Set(k, _)) => k == f && self.chosen(c.pick),
            _ => false,
        };
        let cue = choices.iter().position(on).unwrap_or(0);
        self.mode = Mode::Pick(Picker::new(cue));
    }

    /// The cued row is taken (a genre from its start, a setting into the
    /// song playing), and the list closes. A row that is what the song has
    /// already changes nothing.
    fn commit(&mut self) {
        let Mode::Pick(p) = std::mem::take(&mut self.mode) else {
            return;
        };
        let Some(pick) = self.choices().get(p.cue).map(|c| c.pick) else {
            return;
        };
        if self.chosen(pick) {
            return;
        }
        match pick {
            pick::Pick::Genre(g) => self.start(g.tune(self.tune.seed()).with_band(self.tune.band())),
            pick::Pick::Set(k, i) => self.set(k, Value::Choice(i)),
        }
    }

    /// Setting `k` at `v`, into the song playing; a refusal is said.
    fn set(&mut self, k: usize, v: Value) {
        match self.tune.set(k, v) {
            Ok(tune) => self.change(tune),
            Err(why) => self.note = why,
        }
    }

    /// Setting `k` a step on (or back): a number by its own step within its
    /// range, a choice to the next name (wrapping at the ends).
    fn step(&mut self, k: usize, by: i64) {
        let Some((spec, v)) = self.tune.fields().get(k).copied() else {
            return;
        };
        match (spec.kind, v) {
            (Kind::Number { lo, hi, step }, Value::Number(x)) => {
                let to = (x + by as f64 * step).clamp(lo, hi);
                let to = (to / step.max(1e-9)).round() * step;
                self.set(k, Value::Number(to.clamp(lo, hi)));
            }
            (Kind::Choice { names }, Value::Choice(i)) => {
                let n = names.len().max(1) as i64;
                let to = (i as i64 + by.signum()).rem_euclid(n) as usize;
                if to != i {
                    self.set(k, Value::Choice(to));
                }
            }
            _ => {}
        }
    }

    /// Lock-and-regenerate: every group that is not held is drawn again.
    fn regenerate(&mut self) {
        let mut tune = self.tune.copy();
        for (k, locked) in self.locks.iter().enumerate() {
            if !locked {
                tune = tune.redrawn(k);
            }
        }
        self.change(tune);
    }

    /// The song goes to the section `by` after (or before) the one playing.
    fn jump(&mut self, by: i64) {
        let at = self.sheet.section(self.at()).map_or(0, |(k, _)| k) as i64;
        let to = (at + by).max(0) as usize;
        if let Some(s) = self.sheet.sections.get(to) {
            self.asked.push(Ask::Jump(s.from));
        }
    }

    fn mute(&mut self, part: usize) {
        let Some(name) = self.sheet.parts.get(part).map(|p| p.name) else {
            return;
        };
        match self.muted.iter().position(|m| *m == name) {
            Some(k) => {
                self.muted.remove(k);
            }
            None => self.muted.push(name),
        }
    }

    /// The band killed (every player of it muted), or let back in.
    fn kill_band(&mut self) {
        let band: Vec<&'static str> = (self.sheet.parts.iter())
            .filter(|p| p.band)
            .map(|p| p.name)
            .collect();
        let all = band.iter().all(|n| self.muted.contains(n));
        self.muted.retain(|m| !band.contains(m));
        if !all {
            self.muted.extend(band);
        }
    }

    /// The next stop of Tab (or the one before): each pane the cockpit
    /// showed one at a time in the last frame, then the other layouts.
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

    /// A click (or its key) on `act`.
    fn act(&mut self, act: Act) {
        let seed = self.tune.seed();
        match act {
            Act::Play => self.asked.push(Ask::Toggle),
            Act::Next => self.asked.push(Ask::Next),
            Act::Prev => self.start(self.tune.reseeded(seed.saturating_sub(1))),
            Act::Export => self.asked.push(Ask::Export),
            Act::SeedBy(by) => self.start(self.tune.reseeded(seed.saturating_add_signed(by))),
            Act::SeedType => self.mode = Mode::Entry(String::new()),
            Act::Open(field) => self.open(field),
            Act::Field(k) => self.field = k,
            Act::Lock(k) => {
                if let Some(lock) = self.locks.get_mut(k) {
                    *lock = !*lock;
                }
            }
            Act::Regen => self.regenerate(),
            Act::Anew => self.change(self.tune.anew()),
            Act::Mute(part) => {
                if let Some(k) = self.voice_rows().iter().position(|v| v.part == part) {
                    self.cursor = k;
                }
                self.mute(part);
            }
            Act::Jump(bar) => self.asked.push(Ask::Jump(f64::from(bar))),
            Act::Tab(tab) => (self.layout, self.tab) = (Layout::Cockpit, tab),
            Act::Show(layout) => self.layout = layout,
            Act::Pick(row) => {
                if let Mode::Pick(p) = &mut self.mode {
                    p.cue = row;
                }
                self.commit();
            }
            // (Faders are set by where they are pressed and dragged.)
            Act::Fader(_) => {}
        }
    }

    #[cfg(test)]
    pub fn act_for_test(&mut self, act: Act) {
        self.act(act);
    }

    /// A fader pressed or dragged at column `x`: its value there. The
    /// volume moves at once; a setting when it is let go.
    fn slide(&mut self, fader: Fader, x: u16) {
        let Some((area, _)) = self.laid.hits.iter().find(|(_, a)| *a == Act::Fader(fader)) else {
            return;
        };
        let along = f64::from(x.saturating_sub(area.x)) / f64::from(area.width.max(2) - 1);
        let along = along.clamp(0.0, 1.0);
        let v = match fader {
            Fader::Volume => {
                let v = (along * 20.0).round() / 20.0;
                self.asked.push(Ask::Volume(v as f32));
                v
            }
            Fader::Field(k) => match self.tune.fields().get(k).map(|f| f.0.kind) {
                Some(Kind::Number { lo, hi, step }) => {
                    let v = lo + (hi - lo) * along;
                    ((v / step.max(1e-9)).round() * step).clamp(lo, hi)
                }
                _ => return,
            },
        };
        self.mode = Mode::Drag(fader, v);
    }

    fn mouse(&mut self, m: MouseEvent) {
        let at = Position::new(m.column, m.row);
        let hit = self.laid.hit(at);
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) if matches!(self.mode, Mode::Pick(_)) => {
                match hit {
                    Some(Act::Pick(row)) => self.act(Act::Pick(row)),
                    _ if self.laid.dialog.is_some_and(|d| d.contains(at)) => {}
                    _ => self.mode = Mode::Idle,
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if hit != Some(Act::SeedType) && matches!(self.mode, Mode::Entry(_)) {
                    self.mode = Mode::Idle;
                }
                match hit {
                    Some(Act::Fader(fader)) => {
                        if let Fader::Field(k) = fader {
                            self.field = k;
                        }
                        self.slide(fader, m.column);
                    }
                    Some(act) => self.act(act),
                    None => {}
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Mode::Drag(fader, _) = self.mode {
                    self.slide(fader, m.column);
                }
            }
            // A setting changes the song when it is let go, not at every
            // cell of the drag.
            MouseEventKind::Up(MouseButton::Left) => {
                if let Mode::Drag(fader, v) = self.mode {
                    self.mode = Mode::Idle;
                    if let Fader::Field(k) = fader {
                        self.set(k, Value::Number(v));
                    }
                }
            }
            MouseEventKind::ScrollDown => self.step_cue(1),
            MouseEventKind::ScrollUp => self.step_cue(-1),
            _ => {}
        }
    }

    /// The cue of the open list moved `by` rows.
    fn step_cue(&mut self, by: isize) {
        let choices = self.choices();
        if let Mode::Pick(p) = &mut self.mode {
            let rows = p.rows(&choices);
            p.step(&rows, by);
        }
    }

    /// A key in the open list: the arrows cue, typing filters, Enter
    /// commits, Escape closes it with nothing changed.
    fn pick_key(&mut self, code: KeyCode) {
        let by = match code {
            KeyCode::Up => -1,
            KeyCode::Down => 1,
            KeyCode::PageUp => -10,
            KeyCode::PageDown => 10,
            KeyCode::Home => isize::MIN / 2,
            KeyCode::End => isize::MAX / 2,
            KeyCode::Enter => return self.commit(),
            KeyCode::Esc => return self.mode = Mode::Idle,
            KeyCode::Backspace | KeyCode::Char(_) => {
                let choices = self.choices();
                let Mode::Pick(p) = &mut self.mode else {
                    return;
                };
                match code {
                    KeyCode::Char(c) if !c.is_control() && p.filter.chars().count() < 24 => {
                        p.filter.push(c);
                    }
                    KeyCode::Backspace => drop(p.filter.pop()),
                    _ => {}
                }
                let rows = p.rows(&choices);
                p.keep_cue(&rows);
                return;
            }
            _ => return,
        };
        self.step_cue(by);
    }

    /// A key typed while the seed is: digits, Backspace, Enter, Escape.
    fn entry_key(&mut self, code: KeyCode) {
        let Mode::Entry(entry) = &mut self.mode else {
            return;
        };
        match code {
            KeyCode::Char(c) if c.is_ascii_digit() && entry.len() < 19 => entry.push(c),
            KeyCode::Backspace => drop(entry.pop()),
            KeyCode::Enter => {
                let seed = entry.parse::<u64>();
                self.mode = Mode::Idle;
                if let Ok(seed) = seed {
                    self.start(self.tune.reseeded(seed));
                }
            }
            KeyCode::Esc => self.mode = Mode::Idle,
            _ => {}
        }
    }

    /// A key going down (or repeating).
    pub fn key(&mut self, code: KeyCode, repeat: bool) {
        match self.mode {
            Mode::Entry(_) => return self.entry_key(code),
            Mode::Pick(_) => return self.pick_key(code),
            Mode::Idle | Mode::Drag(..) => {}
        }
        let rows = self.voice_rows().len().max(1);
        let fields = self.tune.fields().len().max(1);
        let code = match code {
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
            other => other,
        };
        // (Held, only the arrows and the steps go on: the rest act once.)
        match code {
            KeyCode::Down => self.cursor = (self.cursor + 1) % rows,
            KeyCode::Up => self.cursor = (self.cursor + rows - 1) % rows,
            KeyCode::Char('\'') => self.field = (self.field + 1) % fields,
            KeyCode::Char(';') => self.field = (self.field + fields - 1) % fields,
            KeyCode::Char(c @ ('-' | '=')) => {
                let by = if c == '-' { -0.05 } else { 0.05 };
                let to = (self.volume + by).clamp(0.0, 1.0);
                self.asked.push(Ask::Volume(to));
            }
            _ if repeat => {}
            KeyCode::Char(' ') => self.act(Act::Play),
            KeyCode::Char('n') => self.act(Act::Next),
            KeyCode::Char('p') | KeyCode::Backspace => self.act(Act::Prev),
            KeyCode::Char('e') => self.act(Act::Export),
            KeyCode::Char('s') => self.act(Act::SeedType),
            KeyCode::Char('c') => self.open(None),
            KeyCode::Enter => self.open(Some(self.field)),
            KeyCode::Char('g') => self.start(self.tune.genre().next().tune(self.tune.seed()).with_band(self.tune.band())),
            KeyCode::Char('0') => self.act(Act::Anew),
            KeyCode::Char(c @ '1'..='9') => {
                let k = (c as usize).saturating_sub('1' as usize);
                self.act(Act::Lock(k));
            }
            KeyCode::Char('r') => self.regenerate(),
            KeyCode::Char('[') => self.step(self.field, -1),
            KeyCode::Char(']') => self.step(self.field, 1),
            KeyCode::Char('m') => {
                if let Some(part) = self.voice_rows().get(self.cursor).map(|v| v.part) {
                    self.mute(part);
                }
            }
            KeyCode::Char('b') => self.kill_band(),
            KeyCode::Char(',') => self.jump(-1),
            KeyCode::Char('.') => self.jump(1),
            KeyCode::Char('k') => self.asked.push(Ask::Mark(true)),
            KeyCode::Char('x') => self.asked.push(Ask::Mark(false)),
            KeyCode::Char('d') => self.asked.push(Ask::Deal),
            KeyCode::Tab | KeyCode::BackTab => self.step_view(code == KeyCode::BackTab),
            KeyCode::Char('v') => {
                let at = Layout::ALL.iter().position(|l| *l == self.layout);
                let next = Layout::ALL.get((at.unwrap_or(0) + 1) % Layout::ALL.len());
                self.layout = next.copied().unwrap_or_default();
            }
            KeyCode::Esc => self.closed = true,
            _ => {}
        }
    }

    /// A key or the mouse, in cells.
    pub fn event(&mut self, event: &Event) {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Release => {}
            Event::Key(key) => self.key(key.code, key.kind == KeyEventKind::Repeat),
            Event::Mouse(m) => self.mouse(*m),
            _ => {}
        }
        self.cursor = self.cursor.min(self.voice_rows().len().saturating_sub(1));
    }

    /// The frame's words, in cells.
    pub fn draw(&mut self, frame: &mut Frame) {
        self.laid = self.lay(frame);
    }

    /// The keys that work now, for the line at the bottom.
    fn help(&self) -> &'static [(&'static str, &'static str)] {
        match self.mode {
            Mode::Entry(_) => &[
                ("digits", "the seed"),
                ("enter", "play it"),
                ("esc", "leave it"),
            ],
            Mode::Pick(_) => &[
                ("up down", "cue (nothing changes yet)"),
                ("type", "filter"),
                ("enter/click", "take it"),
                ("esc", "cancel"),
            ],
            Mode::Idle | Mode::Drag(..) => &[
                ("space", "play"),
                ("n p", "next, previous"),
                ("s", "seed"),
                ("g", "genre"),
                ("c", "genres & choices"),
                ("1-9", "hold a group"),
                ("r", "redraw the rest"),
                ("0", "all from the seed"),
                ("; '", "setting"),
                ("[ ]", "move it"),
                ("up down m", "mute a part"),
                ("b", "kill the band"),
                (", .", "section"),
                ("k x", "keep, bad"),
                ("d", "deal"),
                ("e", "export"),
                ("- =", "volume"),
                ("tab v", "view"),
                ("esc", "quit"),
            ],
        }
    }

    /// One line on its state, for a script's `status`.
    pub fn status(&self) -> String {
        let sheet = &self.sheet;
        let entry = match &self.mode {
            Mode::Entry(s) => s.as_str(),
            Mode::Idle | Mode::Pick(_) | Mode::Drag(..) => "-",
        };
        let locks: String = (self.locks.iter())
            .map(|l| if *l { 'L' } else { '-' })
            .collect();
        format!(
            "genre={} seed={} bar={} of={} section={} playing={} volume={:.2} locks={locks} \
             parts={} tapes={} moves={} entry={entry} muted={:?} voice={} field={} view={} \
             tab={:?} list={} song=[{}] busy=[{}] note=[{}]",
            sheet.genre,
            sheet.seed,
            self.bar_now() + 1,
            self.length(),
            sheet
                .section(self.at())
                .map_or("-".into(), |(_, s)| s.name.replace(' ', "-")),
            self.playing,
            self.volume,
            sheet.parts.len(),
            sheet.tapes.len(),
            sheet.moves.len(),
            self.muted,
            self.cursor,
            self.field,
            self.layout.word(),
            self.tab,
            self.picker().map_or("-".to_string(), |p| p.cue.to_string()),
            self.tune.identity(),
            self.busy,
            self.note,
        )
    }

    /// The rows of the open list.
    fn rows(&self) -> Vec<Row> {
        let choices = self.choices();
        self.picker().map_or_else(Vec::new, |p| p.rows(&choices))
    }
}

/// Sixteenths in a bar.
pub const STEPS: u32 = 16;
