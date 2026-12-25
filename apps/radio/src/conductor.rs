//! Writes songs off the playback threads and schedules them at bar boundaries.
//! The successor is written ahead, for both Next and natural song endings.

use crate::route::{Ask, Reason, Route, Station, Target};
use crate::sound::Stats;
use crate::{Band, Sheet, Written};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;
use synth::mixer::Host;
use synth::song::{EngineFrame, SongFrame};
use web_time::Instant;

/// Leave room for the engine, device and a little scheduling jitter.
const MARGIN: f64 = 0.15;
/// Let the last hit and room finish; do not commit the automatic change
/// until it is about to land, since an accepted engine plan can't be recalled.
const TAIL: f64 = 2.5;

pub enum Told<B, S> {
    Landing {
        view: Arc<S>,
        zero: u64,
        asked_at: Option<Instant>,
    },
    Selection(B),
    Busy(String),
    Said(String),
}

struct Job<T> {
    rev: u64,
    tune: T,
    active: Arc<AtomicBool>,
}

impl<T: Copy> Clone for Job<T> {
    fn clone(&self) -> Self {
        Job {
            rev: self.rev,
            tune: self.tune,
            active: self.active.clone(),
        }
    }
}

struct Done<T, S> {
    job: Job<T>,
    written: Result<Written<S>, String>,
}

struct Work<T, S> {
    job: Job<T>,
    ready: Option<Written<S>>,
}

struct Playing<S> {
    view: Arc<S>,
    start: u64,
    zero: u64,
    end: u64,
    starved: bool,
}

pub struct Conductor<B: Band, S> {
    host: Host,
    stats: Arc<Stats>,
    rate: u32,
    asks: Receiver<Ask<B>>,
    tell: Sender<Told<B, S>>,
    jobs: Sender<Job<B::Tune>>,
    done: Receiver<Done<B::Tune, S>>,
    rev: u64,
    work: Vec<Work<B::Tune, S>>,
    route: Route<B>,
    playing: Option<Playing<S>>,
    asked_at: Option<Instant>,
}

/// Where a conductor plays and what it is asked and tells.
pub struct Wired<B: Band, S> {
    pub host: Host,
    pub stats: Arc<Stats>,
    pub rate: u32,
    pub asks: Receiver<Ask<B>>,
    pub tell: Sender<Told<B, S>>,
}

/// How long a turn of the conductor waits for an ask.
const LOOK: Duration = Duration::from_millis(10);

impl<B: Band, S: Sheet> Conductor<B, S> {
    /// A conductor of `wired`, opening on song `initial` of `selection`,
    /// its songs written by `write` on a thread of its own.
    pub fn new(
        wired: Wired<B, S>,
        selection: B,
        initial: B::Tune,
        mut write: impl FnMut(B::Tune) -> Result<Written<S>, String> + Send + 'static,
    ) -> Result<Self, String> {
        let Wired {
            host,
            stats,
            rate,
            asks,
            tell,
        } = wired;
        let (jobs, todo) = mpsc::channel::<Job<B::Tune>>();
        let (finished, done) = mpsc::channel::<Done<B::Tune, S>>();
        let timed = stats.clone();
        let mut yielded = false;
        let started = work::serve("writer", todo, move |job: Job<B::Tune>| {
            if !std::mem::replace(&mut yielded, true) {
                yields();
            }
            if !job.active.load(Ordering::Acquire) {
                return true;
            }
            let began = Instant::now();
            let written = write(job.tune);
            let ms = began.elapsed().as_millis() as u64;
            timed.writes.fetch_add(1, Ordering::Relaxed);
            timed.write_worst_ms.fetch_max(ms, Ordering::Relaxed);
            timed.write_total_ms.fetch_add(ms, Ordering::Relaxed);
            if let Ok(written) = &written {
                for (sum, t) in timed.write_phase_ms.iter().zip(written.took) {
                    sum.fetch_add(t, Ordering::Relaxed);
                }
            }
            finished.send(Done { job, written }).is_ok()
        });
        if !started {
            return Err("the writer's thread did not start".into());
        }
        Ok(Self {
            host,
            stats,
            rate,
            asks,
            tell,
            jobs,
            done,
            rev: 0,
            work: Vec::with_capacity(2),
            route: Route::new(Station {
                selection,
                tune: initial,
            }),
            playing: None,
            asked_at: None,
        })
    }

    /// Conducts, on a thread of its own, for as long as asks may come.
    /// Whether it started.
    pub fn run(mut self) -> bool {
        self.refresh();
        work::again("conductor", move || {
            // (A browser cannot wait here: it waits between turns.)
            let (first, wait) = if cfg!(target_family = "wasm") {
                let ask = self.asks.try_recv().map_err(|e| match e {
                    TryRecvError::Empty => RecvTimeoutError::Timeout,
                    TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
                });
                (ask, LOOK)
            } else {
                (self.asks.recv_timeout(LOOK), Duration::ZERO)
            };
            let first = match first {
                Ok(ask) => Some(ask),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    self.stats.stop.store(true, Ordering::Relaxed);
                    return None;
                }
            };
            self.host.drain();
            if self
                .playing
                .as_ref()
                .is_some_and(|p| self.stats.audible() >= p.zero)
            {
                self.route.hear();
            }
            if let Some(ask) = first {
                self.route.ask(ask);
                while let Ok(ask) = self.asks.try_recv() {
                    self.route.ask(ask);
                }
                self.asked_at = Some(Instant::now());
                self.say(Told::Selection(self.route.selection()));
                if let Some(target) = self.route.wanted() {
                    let tune = target.station.tune;
                    if self.stats.paused.load(Ordering::Relaxed)
                        && self
                            .work
                            .iter()
                            .any(|w| w.job.tune == tune && w.ready.is_some())
                    {
                        self.ready(tune);
                    } else {
                        self.say(Told::Busy(format!("next: {}", B::said(tune))));
                    }
                } else {
                    self.asked_at = None;
                    self.say(Told::Said(String::new()));
                }
            }
            self.refresh();
            while let Ok(d) = self.done.try_recv() {
                self.finished(d);
            }
            self.land_if_ready();
            self.refresh();
            Some(wait)
        })
    }

    fn say(&self, t: Told<B, S>) {
        let _ = self.tell.send(t);
    }

    /// Retain at most one work item per identity, shared by a manual ask
    /// and the fallback. Cancel queued work before handing out new jobs.
    fn refresh(&mut self) {
        let [asked, ahead] = self.route.jobs(Instant::now());
        self.work.retain(|work| {
            let keep = Some(work.job.tune) == asked || Some(work.job.tune) == ahead;
            if !keep {
                work.job.active.store(false, Ordering::Release);
            }
            keep
        });
        for tune in [asked, ahead].into_iter().flatten() {
            if self.work.iter().any(|work| work.job.tune == tune) {
                continue;
            }
            self.rev += 1;
            let job = Job {
                rev: self.rev,
                tune,
                active: Arc::new(AtomicBool::new(true)),
            };
            let work = Work {
                job: job.clone(),
                ready: None,
            };
            if self.jobs.send(job).is_err() {
                self.say(Told::Said("the writer has stopped".into()));
                break;
            }
            self.work.push(work);
        }
    }

    fn ready(&self, tune: B::Tune) {
        self.say(Told::Busy(format!(
            "ready: {} (space plays it)",
            B::said(tune)
        )));
    }

    fn finished(&mut self, done: Done<B::Tune, S>) {
        let Some(work) = self.work.iter_mut().find(|w| w.job.rev == done.job.rev) else {
            return;
        };
        let tune = done.job.tune;
        match done.written {
            Ok(written) => {
                work.ready = Some(written);
                if self.stats.paused.load(Ordering::Relaxed)
                    && self
                        .route
                        .wanted()
                        .is_some_and(|target| target.station.tune == tune)
                {
                    self.ready(tune);
                }
            }
            Err(why) => self.failed(tune, why),
        }
    }

    fn failed(&mut self, tune: B::Tune, why: String) {
        self.work.retain(|w| w.job.tune != tune);
        if let Some(fallback) = self.route.fail(tune, Instant::now()) {
            self.asked_at = None;
            self.say(Told::Selection(fallback));
        }
        self.say(Told::Said(format!("{}: {why}", B::said(tune))));
    }

    fn soon(&self) -> u64 {
        self.stats
            .frame()
            .max(self.host.read().map_or(0, |r| r.frame))
            + (MARGIN * f64::from(self.rate)) as u64
    }

    fn next_bar(&self, soon: u64) -> u64 {
        self.playing.as_ref().map_or(soon, |p| {
            next_bar_after(p.start, soon, p.view.frames_per_bar())
        })
    }

    fn land_if_ready(&mut self) {
        let soon = self.soon();
        let ready = |tune| {
            self.work
                .iter()
                .find(|w| w.job.tune == tune)
                .and_then(|w| w.ready.as_ref())
        };
        let when_ending = self.playing.as_ref().and_then(|p| {
            let successor = self.route.successor()?;
            let latency = ready(successor.station.tune)?.song.latency();
            let end = p.end + (TAIL * f64::from(self.rate)) as u64;
            Some(end.saturating_sub(latency))
        });
        let paused = self.stats.paused.load(Ordering::Relaxed);
        let manual_at = self.next_bar(soon);
        let ending_at = when_ending.map(|at| at.max(soon));
        let commit_by = soon + u64::from(self.rate) / 50;
        if let Some((target, at)) =
            self.route
                .choose(paused, manual_at, ending_at, commit_by, |tune| {
                    ready(tune).is_some()
                })
        {
            if let Some(w) = self
                .work
                .iter_mut()
                .find(|w| w.job.tune == target.station.tune)
                && let Some(written) = w.ready.take()
            {
                self.land(target, written, at);
            }
        } else if let Some(p) = &mut self.playing
            && soon > p.end + (TAIL * f64::from(self.rate)) as u64
            && !p.starved
        {
            p.starved = true;
            self.say(Told::Said("the next song was not ready at the end".into()));
        }
    }

    fn land(&mut self, target: Target<B>, written: Written<S>, at: u64) {
        let tune = target.station.tune;
        if let Err(why) = self
            .host
            .seek_at(&written.song, EngineFrame(at), SongFrame(0))
        {
            self.failed(tune, format!("the engine refused the song: {why:?}"));
            return;
        }
        // Point of no return: this seek is in the engine's FIFO. No further
        // plan can be sent until its first audio is heard.
        self.route.commit(target);
        self.stats.duck(at);
        let view = Arc::new(written.sheet);
        let zero = at + written.song.latency();
        let length = (view.bars() * view.frames_per_bar()).round() as u64;
        self.playing = Some(Playing {
            view: view.clone(),
            start: at,
            zero,
            end: zero + length,
            starved: false,
        });
        let asked_at = if target.reason == Reason::Ending {
            None
        } else {
            self.asked_at.take()
        };
        self.say(Told::Landing {
            view,
            zero,
            asked_at,
        });
    }
}

/// The calling thread gives way to the others: niceness 10 (on Linux a
/// thread's own), so writing a song on a busy machine slows the writing,
/// never the producer that keeps the sound card fed.
fn yields() {
    #[cfg(not(target_family = "wasm"))]
    let _ = rustix::process::nice(10);
}

/// The first bar boundary at or after `soon`, for a song started at `start`
/// whose bars are `frames_per_bar` audio frames long.
pub fn next_bar_after(start: u64, soon: u64, frames_per_bar: f64) -> u64 {
    let bar = frames_per_bar.max(1.0);
    let into = soon.saturating_sub(start) as f64;
    let at = start + ((into / bar).ceil() * bar).round() as u64;
    at.max(soon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Channel;

    impl Band for Channel {
        type Tune = u64;
        type Kind = u64;

        fn tune(self, seed: u64) -> Self::Tune {
            seed
        }
        fn seed(tune: Self::Tune) -> u64 {
            tune
        }
        fn kind(self, tune: Self::Tune) -> Self::Kind {
            tune
        }
        fn said(tune: Self::Tune) -> String {
            tune.to_string()
        }
    }

    struct SlowBar;

    impl Sheet for SlowBar {
        fn frames_per_bar(&self) -> f64 {
            4.0 * f64::from(RATE)
        }
        fn bars(&self) -> f64 {
            32.0
        }
    }

    const RATE: u32 = 48_000;

    fn conducting() -> Conductor<Channel, SlowBar> {
        let (host, _) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
        let wired = Wired {
            host,
            stats: Stats::new(1.0),
            rate: RATE,
            asks: mpsc::channel().1,
            tell: mpsc::channel().0,
        };
        let mut c =
            Conductor::new(wired, Channel, 58000, |_| Err("not written".to_owned())).unwrap();
        c.route.commit(c.route.wanted().unwrap());
        c.route.hear();
        c.playing = Some(Playing {
            view: Arc::new(SlowBar),
            start: 0,
            zero: 0,
            end: 128 * u64::from(RATE),
            starved: false,
        });
        c
    }

    #[test]
    fn manual_landing_does_not_wait_seconds_for_a_slow_bar() {
        let c = conducting();
        for ms in 1..4000 {
            let soon = 48 * ms;
            let at = c.next_bar(soon);
            assert!((soon..=soon + 48 * 50).contains(&at), "{soon} -> {at}");
        }
        assert_eq!(c.next_bar(48 * 3990), 48 * 4000);
    }
}
