//! The window's app: the screen ([`View`]) and, where there is music, what
//! plays it (the shared radio's [`radio::live::Live`]). Each frame the
//! screen's asks are carried out and what the conductor said is taken in; a
//! picture has a screen and no music behind it.

use crate::genre::{Selection, Sheet, Tune};
use crate::view::{self, Layout, View};
use radio::live::Heard;
use radio::route::Ask;
use radio::sound::{self, Deck, Device, Stats};
use std::sync::Arc;
use synth::song::{EngineFrame, SongFrame};
use tui::crossterm::event::Event;
use tui::ratatui::Frame;
use tui::ratatui::layout::Rect;

pub type Opening = radio::live::Opening<Selection>;
type Live = radio::live::Live<Selection, Sheet>;

/// The screen, and the music behind it if there is any.
pub struct App {
    pub view: View,
    live: Option<Live>,
}

/// The app's window, with F11 reserved for borderless fullscreen.
pub type Radio = radio::Window<App>;

/// What the producer renders, heard by the master's scope.
fn ear(frames: &[[f32; 2]]) {
    crate::scope::MASTER.hear(frames.iter().copied());
}

/// The engine, its sound, its conductor and the window's state, started on
/// `tune`.
pub fn start(
    tune: Tune,
    opening: &Opening,
    device: &Device,
    layout: Layout,
) -> Result<App, String> {
    let mut tapes = compose::pattern::lower::Tapes::default();
    let write = move |tune: Tune| tune.write(true, &mut tapes);
    let live = radio::live::start(tune, opening, device, ear, write)?;
    let mut view = View::new(opening.selection, Arc::new(Sheet::default()));
    view.layout = layout;
    view.volume = opening.gain;
    view.playing = !opening.paused;
    view.busy = "writing the first song".into();
    Ok(App {
        view,
        live: Some(live),
    })
}

/// The screen of `tune` with no music thread behind it, `at` seconds into
/// the song: the song written, and the engine played by hand up to that
/// moment (from a beat or two before it), so the scopes hold its sound.
pub fn pictured(tune: Tune, at: f64) -> Result<View, String> {
    let w = tune.write(true, &mut compose::pattern::lower::Tapes::default())?;
    let sheet = Arc::new(w.sheet);
    let rate = compose::pattern::lower::RATE;
    let fpb = sheet.frames_per_bar().max(1.0);
    let bar = (at * f64::from(rate) / fpb).min(sheet.bars);
    let (mut host, engine) = synth::mixer::Host::new(&sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(1.0);
    let mut deck = Deck::new(engine, stats, rate, ear);
    // (Played from half a bar before the moment, landed a few quanta in.)
    let lead = (0.5 * fpb).min(bar * fpb);
    let from = (bar * fpb - lead).max(0.0).round() as u64;
    let land = 4 * synth::song::Q as u64;
    host.seek_at(&w.song, EngineFrame(land), SongFrame(from))
        .map_err(|e| format!("the engine refused the song: {e:?}"))?;
    let frames = land as usize + w.song.latency() as usize + lead.round() as usize;
    let mut block = [0.0f32; 2 * synth::song::Q];
    for _ in 0..frames.div_ceil(synth::song::Q) {
        deck.fill(&mut block);
        host.drain();
    }
    let mut view = View::new(Selection::Genre(tune.genre), sheet);
    view.bar = bar;
    view.listen(0.0);
    Ok(view)
}

impl App {
    /// A screen with no music behind it.
    pub fn pictured(view: View) -> App {
        App { view, live: None }
    }

    /// Exercise the surviving playback controls in a headless soak.
    pub fn exercise(&mut self, k: u64) {
        let keys: &[char] = match k % 7 {
            1 => &['g'],
            3 | 5 => &[' '],
            _ => &['n'],
        };
        for key in keys {
            self.view.key(view::char_key(*key), false);
        }
    }

    /// The audio thread's numbers and the process's memory, on one line.
    pub fn report(&self) -> String {
        let mem = window::memory().map_or("?".into(), |m| format!("{m:.0} MB"));
        let live = self.live.as_ref().map_or(String::new(), Live::report);
        format!(
            "{live}  rss {mem}  [{}: {} #{}]  {}  {}",
            self.view.selection.name(),
            self.view.sheet.genre,
            self.view.sheet.seed,
            self.view.busy,
            self.view.note
        )
    }
}

impl tui::App for App {
    const NAME: &'static str = crate::NAME;
    const GRID: [u16; 2] = view::LEAST;

    fn theme() -> tui::Theme {
        view::theme()
    }

    fn frame(&mut self, dt: f32) {
        match &mut self.live {
            Some(live) => {
                tick(live, &mut self.view);
                self.view.listen(dt);
            }
            // (A picture has no one to ask, and was heard once: at its
            // moment.)
            None => self.view.asked.clear(),
        }
    }

    fn event(&mut self, event: &Event) {
        self.view.event(event);
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.view.draw(frame);
    }

    fn under(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.under(px, paint);
    }

    fn over(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.over(px, paint);
    }

    fn closed(&self) -> bool {
        self.view.closed
    }

    fn status(&self) -> String {
        self.view.status()
    }
}

/// One frame: the screen's asks carried out, what the conductor said
/// taken in, and the screen told where the music is.
fn tick(live: &mut Live, v: &mut View) {
    for ask in std::mem::take(&mut v.asked) {
        let asked = match ask {
            view::Ask::Toggle => {
                live.toggle();
                Ok(())
            }
            view::Ask::Volume(to) => {
                live.set_gain(to);
                Ok(())
            }
            view::Ask::Next => live.ask(Ask::Next),
            view::Ask::Genre(selection) => live.ask(Ask::Genre(selection)),
        };
        if let Err(why) = asked {
            v.note = why;
        }
    }
    live.tick(|heard| match heard {
        Heard::Landing => {
            v.busy.clear();
            v.note.clear();
        }
        Heard::Selection(selection) => v.selection = selection,
        Heard::Busy(b) => v.busy = b,
        Heard::Said(s) => {
            v.busy.clear();
            v.note = s;
        }
    });
    v.playing = !live.paused();
    v.volume = live.gain();
    if let Some((sheet, bar)) = live.now() {
        v.bar = bar.max(0.0);
        if !Arc::ptr_eq(&v.sheet, sheet) {
            v.sheet = sheet.clone();
        }
    }
}
