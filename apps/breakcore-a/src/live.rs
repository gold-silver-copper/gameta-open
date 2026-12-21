//! The window's app: the screen ([`View`]) and, where there is music, what
//! plays it ([`Live`]: the conductor's channel, the audio threads' numbers,
//! the songs landing and landed). Each frame the screen's asks are carried
//! out and what the conductor said is taken in; a picture has a screen and
//! no music behind it.

use crate::conductor::{Ask, Conductor, Told};
use crate::deal::{Dealer, Drawn};
use crate::ears::{Ears, Mark};
use crate::genre::{Identity, Sheet, Tune};
use crate::sound::{self, Deck, Device, Stats};
use crate::view::{self, Layout, View};
use compose::pattern::lower::LEVELS;
use synth::song::{EngineFrame, SongFrame};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tui::crossterm::event::Event;
use tui::ratatui::Frame;
use tui::ratatui::layout::Rect;

/// How a window's music starts.
pub struct Opening {
    pub gain: f32,
    pub paused: bool,
    pub ears: PathBuf,
    /// N deals by likeness (else the next seed).
    pub varied: bool,
}

/// A song landing or landed.
struct Shown {
    tune: Box<dyn Tune>,
    sheet: Arc<Sheet>,
    at: u64,
    zero: i64,
}

/// What plays the music, and what the screen is told of it.
pub struct Live {
    asks: Sender<Ask>,
    told: Receiver<Told>,
    stats: Arc<Stats>,
    output: Option<synth::play::Output>,
    device: String,
    rate: u32,
    ears: Arc<Ears>,
    deal: Arc<Mutex<Dealer>>,
    shown: Option<Shown>,
    landing: Vec<Shown>,
    /// A new song asked for and when; how long new songs took from the ask
    /// to being heard (count, total and worst ms).
    asked_at: Option<(Identity, Instant)>,
    to_heard: (u64, u64, u64),
    /// The song the parts' levels were last set for, and with what muted.
    levelled: Option<(Arc<Sheet>, Vec<&'static str>)>,
}

/// The screen, and the music behind it if there is any.
pub struct App {
    pub view: View,
    live: Option<Live>,
}

/// The engine, its sound, its conductor and the window's state, started on
/// `tune`.
pub fn start(
    tune: Box<dyn Tune>,
    opening: &Opening,
    device: &Device,
    layout: Layout,
) -> Result<App, String> {
    let rate = compose::pattern::lower::RATE;
    let (host, engine) =
        synth::mixer::Host::new(&sound::engine_config(rate)).map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(opening.gain);
    stats.paused.store(opening.paused, Ordering::Relaxed);
    let deck = Deck::new(engine, host.words(), stats.clone(), rate);
    let output = sound::start(device, rate, deck, stats.clone())?;
    let (asks, asked_rx) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    let ears = Arc::new(Ears::at(opening.ears.clone()));
    let deal = Arc::new(Mutex::new(Dealer::new(opening.varied)));
    let conductor = Conductor::new(
        host,
        stats.clone(),
        rate,
        asked_rx,
        tell,
        ears.clone(),
        deal.clone(),
    )?;
    std::thread::Builder::new()
        .name("conductor".into())
        .spawn(move || conductor.run())
        .map_err(|e| format!("the conductor's thread: {e}"))?;
    asks.send(Ask::Start(tune.copy()))
        .map_err(|_| "the conductor stopped at once".to_owned())?;
    let name = match device {
        Device::Default => "default".to_owned(),
        Device::Named(n) => n.clone(),
        Device::Null(None) => "null".to_owned(),
        Device::Null(Some(r)) => format!("null at {r} Hz"),
    };
    let mut view = View::new(tune, Arc::new(Sheet::default()));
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
        ears,
        deal,
        shown: None,
        landing: Vec::new(),
        asked_at: None,
        to_heard: (0, 0, 0),
        levelled: None,
    };
    Ok(App {
        view,
        live: Some(live),
    })
}

/// The screen of `tune` with no music thread behind it, `at` seconds into
/// the song: the song written, and the engine played by hand up to that
/// moment (from a beat or two before it), so the scopes hold its sound.
pub fn pictured(tune: Box<dyn Tune>, at: f64) -> Result<View, String> {
    let w = tune.write(&[], true, &mut compose::pattern::lower::Tapes::default())?;
    let sheet = Arc::new(w.sheet);
    let rate = compose::pattern::lower::RATE;
    let fpb = sheet.frames_per_bar().max(1.0);
    let bar = (at * f64::from(rate) / fpb).min(sheet.bars);
    let (mut host, engine) =
        synth::mixer::Host::new(&sound::engine_config(rate)).map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(1.0);
    let mut deck = Deck::new(engine, host.words(), stats, rate);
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
    let mut view = View::new(tune, sheet);
    view.bar = bar;
    view.listen(0.0);
    Ok(view)
}

impl App {
    /// A screen with no music behind it.
    pub fn pictured(view: View) -> App {
        App { view, live: None }
    }

    /// The soak's hand: turn `k` presses a key of the screen, by turns a new
    /// seed, a redraw, a setting moved, the song before, a section on, the
    /// next genre, and pause and play again.
    pub fn steer(&mut self, k: u64) {
        let keys: &[char] = match k % 7 {
            0 => &['n'],
            1 => &['r'],
            2 => &['\'', ']'],
            3 => &['p'],
            4 => &['.'],
            5 if (k / 7).is_multiple_of(2) => &['g'],
            5 => &[' ', ' '],
            _ => &['0'],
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
            "{live}  rss {mem}  [{}]  {}  {}",
            self.view.tune.identity(),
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
        v.audio = self.status();
        if let Ok(d) = self.deal.lock() {
            v.dealing = d.on;
        }
        if let Some(s) = &self.shown {
            let into = self.audible() as f64 - s.zero as f64;
            v.bar = (into / s.sheet.frames_per_bar().max(1.0)).max(0.0);
            if !Arc::ptr_eq(&v.sheet, &s.sheet) {
                v.show(s.tune.copy(), s.sheet.clone());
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
                self.asked_at = None;
                self.ask(v, Ask::Next);
            }
            view::Ask::Start(tune) => {
                self.asked_at = Some((tune.identity(), Instant::now()));
                self.ask(v, Ask::Start(tune));
            }
            view::Ask::Change(tune) => self.ask(v, Ask::Change(tune)),
            view::Ask::Jump(bar) => self.ask(v, Ask::Jump(bar)),
            view::Ask::Export => {
                // (The song heard now, whatever has been asked since.)
                let Some(heard) = self.shown.as_ref().map(|s| s.tune.copy()) else {
                    v.note = "nothing is playing to export".into();
                    return;
                };
                let name = format!("{}-{}.wav", heard.genre().name(), heard.seed());
                let path = PathBuf::from("exports").join(name);
                v.note = format!(
                    "exporting {} {} whole, at full level, to {}",
                    heard.genre().name(),
                    heard.seed(),
                    path.display()
                );
                let muted = v.muted.clone();
                self.ask(v, Ask::Export(heard, muted, path));
            }
            view::Ask::Mark(keep) => self.mark(v, keep),
            view::Ask::Deal => {
                if let Ok(mut d) = self.deal.lock() {
                    d.on = !d.on;
                    v.note = d.said();
                }
                self.ask(v, Ask::Redeal);
            }
        }
    }

    /// K or X: the song heard now written to the ears log, the next deals
    /// leaned toward it or away from it, and the next song dealt again.
    fn mark(&mut self, v: &mut View, keep: bool) {
        let mark = if keep { Mark::Keep } else { Mark::Bad };
        let Some(heard) = self.shown.as_ref() else {
            v.note = format!("{}: nothing is playing", mark.word());
            return;
        };
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let section = heard.sheet.section(v.bar).map_or("-", |(_, s)| s.name);
        let muted = match v.muted.is_empty() {
            true => "-".to_owned(),
            false => v.muted.join(","),
        };
        let song = heard.tune.identity().to_string();
        let line = format!(
            "{when} {} seed {} bar {:.0} section {section} muted {muted} song {song}\n",
            mark.word(),
            heard.tune.seed(),
            v.bar.floor() + 1.0,
        );
        v.note = match self.ears.mark(mark, &line, &song) {
            Ok(()) => format!(
                "{}: {} {} (in {})",
                mark.word(),
                heard.tune.genre().name(),
                heard.tune.seed(),
                self.ears.path.display()
            ),
            Err(e) => format!("{}: {e}", self.ears.path.display()),
        };
        let drawn = Drawn::of(
            heard.tune.genre(),
            heard.tune.seed(),
            heard.sheet.bpm,
            &heard.sheet.drawn,
        );
        if let Ok(mut d) = self.deal.lock() {
            d.lean(drawn, keep);
        }
        self.ask(v, Ask::Redeal);
    }

    fn hear(&mut self, v: &mut View) {
        while let Ok(t) = self.told.try_recv() {
            match t {
                Told::Landing {
                    tune,
                    view,
                    at,
                    zero,
                } => {
                    v.busy.clear();
                    self.landing.push(Shown {
                        tune,
                        sheet: view,
                        at,
                        zero,
                    });
                }
                Told::Busy(b) => v.busy = b,
                Told::Said(s) => {
                    v.busy.clear();
                    v.note = s;
                }
            }
        }
        self.levels(v);
        let now = self.audible();
        while let Some(k) = self.landing.iter().position(|s| s.at <= now) {
            let s = self.landing.remove(k);
            if let Some((id, when)) = &self.asked_at
                && s.tune.identity() == *id
            {
                let ms = when.elapsed().as_millis() as u64;
                let (n, total, worst) = self.to_heard;
                self.to_heard = (n + 1, total + ms, worst.max(ms));
                self.asked_at = None;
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

    /// The parts' levels set for the song being rendered (the latest landed
    /// where the engine is), muted by name.
    fn levels(&mut self, v: &View) {
        let rendered = self.stats.frame();
        let newest = (self.landing.iter())
            .filter(|s| s.at <= rendered)
            .map(|s| s.sheet.clone())
            .next_back()
            .or_else(|| self.shown.as_ref().map(|s| s.sheet.clone()));
        let Some(sheet) = newest else { return };
        if (self.levelled.as_ref()).is_some_and(|(s, m)| Arc::ptr_eq(s, &sheet) && *m == v.muted) {
            return;
        }
        for k in 0..LEVELS {
            let on = (sheet.parts.get(k)).is_none_or(|p| !v.muted.contains(&p.name));
            self.stats.level(k, if on { 1.0 } else { 0.0 });
        }
        self.levelled = Some((sheet, v.muted.clone()));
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
