//! The radio started: the engine, its sound, its conductor, and what a
//! window asks of them and is told. Each frame the window calls
//! [`Live::tick`]: what the conductor said is handed to it, and the song
//! heard now and where in it the sound card is are there to read
//! ([`Live::now`]).

use crate::conductor::{Conductor, Told, Wired};
use crate::route::Ask;
use crate::sound::{self, Deck, Device, Ear, Stats};
use crate::{Band, Sheet, Written};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::task::Poll;
use web_time::Instant;

/// How a radio's music starts.
pub struct Opening<B> {
    pub gain: f32,
    pub paused: bool,
    pub selection: B,
}

/// What the conductor said, as a window hears it.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard<B> {
    /// A song is landing: what was being done and said is over.
    Landing,
    /// The station is this now.
    Selection(B),
    /// What it is doing (writing, ready).
    Busy(String),
    /// What happened (a song that failed, the writer gone).
    Said(String),
}

/// A song landing or landed.
struct Shown<S> {
    sheet: Arc<S>,
    zero: u64,
    asked_at: Option<Instant>,
}

/// What plays the music, and what a window is told of it.
pub struct Live<B: Band, S> {
    asks: Sender<Ask<B>>,
    told: Receiver<Told<B, S>>,
    pub stats: Arc<Stats>,
    output: Option<synth::play::Output>,
    device: String,
    pub rate: u32,
    shown: Option<Shown<S>>,
    landing: Vec<Shown<S>>,
    /// How long new songs took from the ask to being heard (count, total,
    /// worst ms).
    to_heard: (u64, u64, u64),
}

/// The engine, its sound on `device` (heard first by `ear`), and its
/// conductor, opening on song `tune`, every song written by `write`.
pub fn start<B: Band, S: Sheet>(
    tune: B::Tune,
    opening: &Opening<B>,
    device: &Device,
    ear: Ear,
    mut write: impl FnMut(B::Tune) -> Result<Written<S>, String> + Send + 'static,
) -> Result<Live<B, S>, String> {
    start_staged(tune, opening, device, ear, Ok, move |t, _| {
        write(*t).map(Poll::Ready)
    })
}

/// As [`start`], but a writer can yield between preparation and finishing,
/// or partway through a long recording. `finish` may stop when its flag
/// goes false. Returning `Pending` on a browser yields to the event loop.
pub fn start_staged<B: Band, S: Sheet, P: Send + 'static>(
    tune: B::Tune,
    opening: &Opening<B>,
    device: &Device,
    ear: Ear,
    prepare: impl FnMut(B::Tune) -> Result<P, String> + Send + 'static,
    finish: impl FnMut(&mut P, &AtomicBool) -> Result<Poll<Written<S>>, String> + Send + 'static,
) -> Result<Live<B, S>, String> {
    let rate = compose::pattern::lower::RATE;
    let (host, engine) = synth::mixer::Host::new(&sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(opening.gain);
    stats.paused.store(opening.paused, Ordering::Relaxed);
    let deck = Deck::new(engine, stats.clone(), rate, ear);
    let output = sound::start(device, rate, deck, stats.clone())?;
    let (asks, asked_rx) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    let wired = Wired {
        host,
        stats: stats.clone(),
        rate,
        asks: asked_rx,
        tell,
    };
    let conductor = Conductor::staged(wired, opening.selection, tune, prepare, finish)?;
    if !conductor.run() {
        return Err("the conductor's thread did not start".into());
    }
    let name = match device {
        Device::Default => "default".to_owned(),
        Device::Named(n) => n.clone(),
        Device::Null(None) => "null".to_owned(),
        Device::Null(Some(r)) => format!("null at {r} Hz"),
    };
    Ok(Live {
        asks,
        told,
        stats,
        output: Some(output),
        device: name,
        rate,
        shown: None,
        landing: Vec::new(),
        to_heard: (0, 0, 0),
    })
}

impl<B: Band, S: Sheet> Live<B, S> {
    /// Asks the conductor; why not, if it has stopped.
    pub fn ask(&self, a: Ask<B>) -> Result<(), String> {
        self.asks
            .send(a)
            .map_err(|_| "the conductor has stopped".to_owned())
    }

    pub fn toggle(&self) {
        self.stats.paused.fetch_xor(true, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.stats.paused.load(Ordering::Relaxed)
    }

    pub fn set_gain(&self, to: f32) {
        let to = to.clamp(0.0, 1.0);
        self.stats.gain.store(to.to_bits(), Ordering::Relaxed);
    }

    pub fn gain(&self) -> f32 {
        f32::from_bits(self.stats.gain.load(Ordering::Relaxed))
    }

    /// One frame: the device's latency told to the numbers, what the
    /// conductor said handed to `heard`, and the song now heard taken in.
    pub fn tick(&mut self, mut heard: impl FnMut(Heard<B>)) {
        let late = self
            .output
            .as_ref()
            .and_then(|o| o.latency())
            .map_or(0, |l| (l.as_secs_f64() * f64::from(self.rate)) as u64);
        self.stats.output_lag.store(late, Ordering::Relaxed);
        while let Ok(t) = self.told.try_recv() {
            match t {
                Told::Landing {
                    view,
                    zero,
                    asked_at,
                } => {
                    heard(Heard::Landing);
                    self.landing.push(Shown {
                        sheet: view,
                        zero,
                        asked_at,
                    });
                }
                Told::Selection(selection) => heard(Heard::Selection(selection)),
                Told::Busy(b) => heard(Heard::Busy(b)),
                Told::Said(s) => heard(Heard::Said(s)),
            }
        }
        let now = self.stats.audible();
        while let Some(k) = self.landing.iter().position(|s| s.zero <= now) {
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

    /// The song heard now, and how far into it the sound card is, in bars
    /// (under 0 before it is heard).
    pub fn now(&self) -> Option<(&Arc<S>, f64)> {
        let s = self.shown.as_ref()?;
        let into = self.stats.audible() as f64 - s.zero as f64;
        Some((&s.sheet, into / s.sheet.frames_per_bar().max(1.0)))
    }

    /// The audio threads, in a line for the screen.
    pub fn status(&self) -> String {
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
    pub fn report(&self) -> String {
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

pub fn reference<B: Band, S: Sheet>(
    tune: B::Tune,
    opening: &Opening<B>,
    device: &Device,
    ear: Ear,
    write: impl FnMut(B::Tune) -> Result<Written<S>, String> + Send + 'static,
) -> Result<Live<B, S>, String> {
    let rate = compose::pattern::lower::RATE;
    let (host, engine) = synth::mixer::Host::new(&sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = Stats::new(opening.gain);
    stats.paused.store(opening.paused, Ordering::Relaxed);
    let deck = Deck::new(engine, stats.clone(), rate, ear);
    let output = sound::start(device, rate, deck, stats.clone())?;
    let (asks, asked_rx) = mpsc::channel();
    let (tell, told) = mpsc::channel();
    let wired = Wired {
        host,
        stats: stats.clone(),
        rate,
        asks: asked_rx,
        tell,
    };
    let conductor = crate::reference::Conductor::new(wired, opening.selection, tune, write)?;
    if !conductor.run() {
        return Err("the conductor's thread did not start".into());
    }
    let name = match device {
        Device::Default => "default".to_owned(),
        Device::Named(n) => n.clone(),
        Device::Null(None) => "null".to_owned(),
        Device::Null(Some(r)) => format!("null at {r} Hz"),
    };
    Ok(Live {
        asks,
        told,
        stats,
        output: Some(output),
        device: name,
        rate,
        shown: None,
        landing: Vec::new(),
        to_heard: (0, 0, 0),
    })
}
