//! The window's app: the screen ([`View`]) and, where there is music, what
//! plays it ([`Live`]: the conductor's channel, the audio threads' numbers,
//! the songs landing and landed). Each frame the screen's asks are carried
//! out and what the conductor said is taken in; a picture has a screen and
//! no music behind it.

use crate::conductor::{Ask, Conductor, Told};
use crate::genre::{Selection, Sheet, Tune};
use crate::sound::{self, Deck, Device, Stats};
use crate::view::{self, Layout, View};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;
use synth::song::{EngineFrame, SongFrame};
use tui::crossterm::event::Event;
use tui::ratatui::Frame;
use tui::ratatui::layout::Rect;

/// How a window's music starts.
pub struct Opening {
    pub gain: f32,
    pub paused: bool,
    pub selection: Selection,
}

/// A song landing or landed.
struct Shown {
    sheet: Arc<Sheet>,
    at: u64,
    zero: i64,
    asked_at: Option<Instant>,
}

/// What plays the music, and what the screen is told of it.
pub struct Live {
    asks: Sender<Ask>,
    told: Receiver<Told>,
    stats: Arc<Stats>,
    output: Option<synth::play::Output>,
    device: String,
    rate: u32,
    shown: Option<Shown>,
    landing: Vec<Shown>,
    /// How long new songs took from the ask to being heard (count, total, worst ms).
    to_heard: (u64, u64, u64),
}

/// The screen, and the music behind it if there is any.
pub struct App {
    pub view: View,
    live: Option<Live>,
}

/// The app's window, with F11 reserved for borderless fullscreen.
pub struct Radio(tui::Shell<App>);

impl Radio {
    pub fn new(app: App) -> Self {
        Self(tui::Shell::new(app))
    }
}

impl window::Game for Radio {
    fn open(&mut self, ctx: &mut window::Ctx) -> Result<(), String> {
        self.0.open(ctx)
    }

    fn resized(&mut self, ctx: &mut window::Ctx, size: [u32; 2]) {
        self.0.resized(ctx, size);
    }

    fn frame(&mut self, ctx: &mut window::Ctx, input: &mut window::Input, dt: f32) {
        if input.take(window::Button::Key(window::KeyCode::F11))
            && let Some(w) = ctx.window()
        {
            use window::winit::window::Fullscreen;
            let fullscreen = w
                .fullscreen()
                .is_none()
                .then_some(Fullscreen::Borderless(None));
            w.set_fullscreen(fullscreen);
        }
        self.0.frame(ctx, input, dt);
    }

    fn render(&mut self, ctx: &mut window::Ctx, blend: f32) -> Result<(), String> {
        self.0.render(ctx, blend)
    }

    fn status(&self) -> String {
        self.0.status()
    }
}

/// The engine, its sound, its conductor and the window's state, started on
/// `tune`.
pub fn start(
    tune: Tune,
    opening: &Opening,
    device: &Device,
    layout: Layout,
) -> Result<App, String> {
    let rate = compose::pattern::lower::RATE;
    let (host, engine) = synth::mixer::Host::new(&sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(opening.gain);
    stats.paused.store(opening.paused, Ordering::Relaxed);
    let deck = Deck::new(engine, stats.clone(), rate);
    let output = sound::start(device, rate, deck, stats.clone())?;
    let (asks, asked_rx) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    let conductor = Conductor::new(
        host,
        stats.clone(),
        rate,
        asked_rx,
        tell,
        opening.selection,
        tune,
    )?;
    std::thread::Builder::new()
        .name("conductor".into())
        .spawn(move || conductor.run())
        .map_err(|e| format!("the conductor's thread: {e}"))?;
    let name = match device {
        Device::Default => "default".to_owned(),
        Device::Named(n) => n.clone(),
        Device::Null(None) => "null".to_owned(),
        Device::Null(Some(r)) => format!("null at {r} Hz"),
    };
    let mut view = View::new(opening.selection, Arc::new(Sheet::default()));
    view.layout = layout;
    view.volume = opening.gain;
    view.playing = !opening.paused;
    view.busy = "writing the first song".into();
    let live = Live {
        asks,
        told,
        stats,
        output: Some(output),
        device: name,
        rate,
        shown: None,
        landing: Vec::new(),
        to_heard: (0, 0, 0),
    };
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
    let mut deck = Deck::new(engine, stats, rate);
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
                live.tick(&mut self.view);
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

impl Live {
    fn ask(&mut self, v: &mut View, a: Ask) {
        if self.asks.send(a).is_err() {
            v.note = "the conductor has stopped".into();
        }
    }

    /// One frame: the screen's asks carried out, what the conductor said
    /// taken in, and the screen told where the music is.
    fn tick(&mut self, v: &mut View) {
        for ask in std::mem::take(&mut v.asked) {
            self.serve(v, ask);
        }
        self.hear(v);
        v.playing = !self.stats.paused.load(Ordering::Relaxed);
        v.volume = f32::from_bits(self.stats.gain.load(Ordering::Relaxed));
        if let Some(s) = &self.shown {
            let into = self.audible() as f64 - s.zero as f64;
            v.bar = (into / s.sheet.frames_per_bar().max(1.0)).max(0.0);
            if !Arc::ptr_eq(&v.sheet, &s.sheet) {
                v.sheet = s.sheet.clone();
            }
        }
    }

    fn serve(&mut self, v: &mut View, ask: view::Ask) {
        match ask {
            view::Ask::Toggle => {
                self.stats.paused.fetch_xor(true, Ordering::Relaxed);
            }
            view::Ask::Volume(to) => {
                let to = to.clamp(0.0, 1.0);
                self.stats.gain.store(to.to_bits(), Ordering::Relaxed);
            }
            view::Ask::Next => {
                self.ask(v, Ask::Next);
            }
            view::Ask::Genre(selection) => {
                self.ask(v, Ask::Genre(selection));
            }
        }
    }

    fn hear(&mut self, v: &mut View) {
        while let Ok(t) = self.told.try_recv() {
            match t {
                Told::Landing {
                    view,
                    at,
                    zero,
                    asked_at,
                } => {
                    v.busy.clear();
                    v.note.clear();
                    self.landing.push(Shown {
                        sheet: view,
                        at,
                        zero,
                        asked_at,
                    });
                }
                Told::Busy(b) => v.busy = b,
                Told::Said(s) => {
                    v.busy.clear();
                    v.note = s;
                }
            }
        }
        let now = self.audible();
        while let Some(k) = self.landing.iter().position(|s| s.at <= now) {
            let s = self.landing.remove(k);
            if let Some(when) = s.asked_at {
                let ms = when.elapsed().as_millis() as u64;
                let (n, total, worst) = self.to_heard;
                self.to_heard = (n + 1, total + ms, worst.max(ms));
            }
            self.shown = Some(s);
        }
        if self.shown.is_none() && !self.landing.is_empty() {
            self.shown = Some(self.landing.remove(0));
        }
    }

    /// The engine frame heard now: the last one handed to the device, less
    /// the device's latency (pause padding is no engine frame: it never
    /// moves it).
    fn audible(&self) -> u64 {
        let late = (self.output.as_ref().and_then(|o| o.latency()))
            .map_or(0, |l| (l.as_secs_f64() * f64::from(self.rate)) as u64);
        self.stats.heard().saturating_sub(late)
    }

    /// The audio threads, in a line for the screen.
    fn status(&self) -> String {
        let s = &self.stats;
        let n = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        let (q99, _) = s.quantum_ns(0.99);
        let deadline = synth::song::Q as f64 / f64::from(self.rate) * 1e6;
        let latency = (self.output.as_ref())
            .and_then(|o| o.latency())
            .map_or("?".into(), |l| format!("{:.0} ms", l.as_secs_f64() * 1e3));
        let state = match self.output.as_ref().map(|o| o.state()) {
            Some(synth::play::State::Playing) | None => "",
            Some(synth::play::State::Reopening) => " LOST, opening it again",
            Some(synth::play::State::Failed) => " LOST: trying again every 5 s",
            Some(synth::play::State::Done) => " stopped",
        };
        format!(
            "audio {}{state}: load {:.0}%, quantum p99 {:.0} of {deadline:.0} us, underruns {}, latency {latency}",
            self.device,
            100.0 * s.load(),
            q99 as f64 / 1e3,
            n(&s.underruns),
        )
    }

    /// Every number of the audio threads and the writer, for a soak.
    fn report(&self) -> String {
        let s = &self.stats;
        let n = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        let us = |ns: u64| ns as f64 / 1e3;
        let (q50, quanta) = s.quantum_ns(0.5);
        let (c50, calls) = s.call_ns(0.5);
        let (c99, _) = s.call_ns(0.99);
        let mean = s.mean_load(self.rate);
        let xruns = self.output.as_ref().map_or(0, |o| o.xruns());
        let reserve = match n(&s.reserve) {
            u64::MAX => "-".to_owned(),
            r => format!("{:.0} ms", r as f64 / f64::from(self.rate) * 1e3),
        };
        let writes = n(&s.writes);
        let phase = |k: usize| s.write_phase_ms.get(k).map_or(0, n) / writes.max(1);
        format!(
            "{}  mean load: wall {:.0}%, processor {:.0}%; quantum median {:.0} us, max {:.0} us; processor p99 {:.0} us, max {:.0} us ({quanta})  callback median {:.0} us, p99 {:.0} us, max {:.0} us of {:.0} us ({calls})  ring reserve {reserve}  late wakes {}  xruns {xruns}  songs written {writes}, mean {} ms (score {}, lowering and takes {}, sheet {}), worst {} ms  ask to heard {} songs, mean {} ms, worst {} ms",
            self.status(),
            100.0 * mean.0,
            100.0 * mean.1,
            us(q50),
            us(n(&s.worst_ns)),
            us(s.cpu_ns_at(0.99)),
            us(n(&s.cpu_worst_ns)),
            us(c50),
            us(c99),
            us(n(&s.call_worst_ns)),
            us(n(&s.deadline_ns)),
            n(&s.gaps),
            n(&s.write_total_ms) / writes.max(1),
            phase(0),
            phase(1),
            phase(2),
            n(&s.write_worst_ms),
            self.to_heard.0,
            self.to_heard.1 / self.to_heard.0.max(1),
            self.to_heard.2,
        )
    }
}
