//! Writes the successor off the playback threads for Next and natural song
//! endings. Only when that is ready may the writer prepare a station change.

use crate::lift::Lift;
use crate::route::{Ask, Reason, Route, Station, Target};
use crate::sound::{Stats, makes_way};
use crate::{Band, Sheet, Step, Written};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;
use synth::mixer::Host;
use synth::song::{EngineFrame, SongFrame};
use synth::tape::Needs;
use web_time::Instant;

/// The producer is already a ring ahead of the device. Allow the host time
/// to build its seek plan, plus the ten millisecond dip before the seek.
const MARGIN: f64 = 0.05;
/// Let a burst replace even an already prepared request before sending the
/// engine a seek it cannot take back. Writing proceeds during this wait.
const SETTLE: Duration = Duration::from_millis(70);
/// Seconds of a song before the next one is written, unless it is asked for:
/// in a browser that holds the picture up, and not just as a song comes in.
const BREATH: u64 = if cfg!(target_family = "wasm") { 2 } else { 0 };

/// How long the writer waits at the most until an output that keeps sound ahead
/// has enough of it to last while a song is written ([`Ahead::deep`]): with nobody
/// waiting for that song, and with somebody. (A page that makes sound hardly faster
/// than it is heard never has it. Then a song is written all the same.)
///
/// [`Ahead::deep`]: synth::play::Ahead::deep
const PATIENCE: Duration = Duration::from_secs(5);
const HURRY: Duration = Duration::from_millis(500);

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
    tune: T,
    active: Arc<AtomicBool>,
}

struct Ready<T, S> {
    tune: T,
    written: Written<S>,
    rest: Rest,
}

/// The writer goes on with the rest of a song for as long as this is kept (and while
/// it is true: false, it could not).
struct Rest(Arc<AtomicBool>);

impl Drop for Rest {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct Playing<S> {
    view: Arc<S>,
    start: u64,
    zero: u64,
    end: u64,
    starved: bool,
    /// What it needs of reels that are still being recorded, and who records them.
    needs: Needs,
    rest: Rest,
}

pub struct Conductor<B: Band, S> {
    host: Host,
    stats: Arc<Stats>,
    rate: u32,
    asks: Receiver<Ask<B>>,
    tell: Sender<Told<B, S>>,
    jobs: Sender<Job<B::Tune>>,
    done: Receiver<Result<Written<S>, String>>,
    writing: Option<Job<B::Tune>>,
    /// Since when the next song to write has waited for sound in hand.
    filling: Option<Instant>,
    work: Vec<Ready<B::Tune, S>>,
    missed: Option<B::Tune>,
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
    /// A conductor of `wired`, opening on song `initial` of `selection`, its
    /// songs prepared and finished on a thread of its own.
    pub(crate) fn new<P: Send + 'static>(
        wired: Wired<B, S>,
        selection: B,
        initial: B::Tune,
        mut prepare: impl FnMut(B::Tune) -> Result<P, String> + Send + 'static,
        mut finish: impl FnMut(&mut P, &AtomicBool) -> Result<Step<S>, String> + Send + 'static,
    ) -> Result<Self, String> {
        let Wired {
            host,
            stats,
            rate,
            asks,
            tell,
        } = wired;
        let (jobs, todo) = mpsc::channel::<Job<B::Tune>>();
        let (finished, done) = mpsc::channel();
        let timed = stats.clone();
        let mut yielded = false;
        let mut pending = None;
        let mut resting: Option<(Arc<AtomicBool>, P)> = None;
        let started = work::again("writer", move || {
            if !std::mem::replace(&mut yielded, true) {
                yields();
            }
            // The browser shares a timer thread with input and playback.
            // Give it a turn between scoring and lowering. Native writers
            // block on their own channel and never block the conductor.
            const TURN: Duration = Duration::from_millis(16);
            // (First what a song that may be heard already still needs; and somebody
            // who has skipped waits for the next one beside it.)
            if let Some((active, mut plan)) = resting.take()
                && active.load(Ordering::Acquire)
            {
                match finish(&mut plan, &active) {
                    Ok(more @ (Step::More | Step::Rest(_))) => {
                        resting = Some((active, plan));
                        if !timed.asked.load(Ordering::Relaxed) {
                            return Some(match more {
                                Step::Rest(rest) => rest,
                                _ => Duration::ZERO,
                            });
                        }
                    }
                    Ok(_) => {}
                    Err(_) => active.store(false, Ordering::Release),
                }
            }
            let (job, began, plan) = if let Some(pending) = pending.take() {
                pending
            } else {
                let job = if cfg!(target_family = "wasm") {
                    match todo.try_recv() {
                        Ok(job) => job,
                        Err(TryRecvError::Empty) if resting.is_some() => {
                            return Some(Duration::ZERO);
                        }
                        Err(TryRecvError::Empty) => return Some(TURN),
                        Err(TryRecvError::Disconnected) => return None,
                    }
                } else {
                    todo.recv().ok()?
                };
                let began = Instant::now();
                let plan = job
                    .active
                    .load(Ordering::Acquire)
                    .then(|| prepare(job.tune));
                if cfg!(target_family = "wasm") && matches!(plan, Some(Ok(_))) {
                    pending = Some((job, began, plan));
                    return Some(TURN);
                }
                (job, began, plan)
            };
            let Some(plan) = plan.filter(|_| job.active.load(Ordering::Acquire)) else {
                finished.send(Err("cancelled".into())).ok()?;
                return Some(Duration::ZERO);
            };
            let written = match plan {
                Err(why) => Err(why),
                Ok(mut plan) => match finish(&mut plan, &job.active) {
                    Ok(Step::More | Step::Rest(_)) => {
                        pending = Some((job, began, Some(Ok(plan))));
                        return Some(Duration::ZERO);
                    }
                    Ok(Step::Written(written)) => Ok(written),
                    Ok(Step::Ahead(written)) => {
                        resting = Some((job.active, plan));
                        Ok(written)
                    }
                    Ok(Step::Through) => Err("a song through before it was written".into()),
                    Err(why) => Err(why),
                },
            };
            let ms = began.elapsed().as_millis() as u64;
            timed.writes.fetch_add(1, Ordering::Relaxed);
            timed.write_worst_ms.fetch_max(ms, Ordering::Relaxed);
            timed.write_total_ms.fetch_add(ms, Ordering::Relaxed);
            if let Ok(written) = &written {
                for (sum, t) in timed.write_phase_ms.iter().zip(written.took) {
                    sum.fetch_add(t, Ordering::Relaxed);
                }
            }
            finished.send(written).ok()?;
            Some(Duration::ZERO)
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
            writing: None,
            filling: None,
            missed: None,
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
                    if let Some(job) = &self.writing {
                        job.active.store(false, Ordering::Release);
                    }
                    self.stats.stop.store(true, Ordering::Relaxed);
                    return None;
                }
            };
            self.host.drain();
            self.hold_back();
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
                        && self.work.iter().any(|w| w.tune == tune)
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
            if !self.route.look() {
                self.land_if_ready();
            }
            self.refresh();
            Some(wait)
        })
    }

    /// The sound goes no further than its reels are recorded.
    fn hold_back(&mut self) {
        let until = self.playing.as_mut().and_then(|p| {
            // (With nobody to record them it would stand for ever: better without.)
            let comes = p.rest.0.load(Ordering::Acquire);
            let until = p.needs.until().filter(|_| comes)?;
            Some(p.start + until)
        });
        let until = until.unwrap_or(u64::MAX);
        self.stats.until.store(until, Ordering::Release);
    }

    fn say(&self, t: Told<B, S>) {
        let _ = self.tell.send(t);
    }

    /// A single outstanding write, even if the keys arrive faster than the
    /// writer runs. The current route *is* the queue. Cancel work that fell
    /// off it, and only dispatch again once the writer has answered.
    fn refresh(&mut self) {
        let [asked, ahead] = self.route.jobs(Instant::now());
        self.stats.asked.store(asked.is_some(), Ordering::Relaxed);
        // Never spend a browser frame on an unrequested genre.
        let neighbor =
            if cfg!(target_family = "wasm") || self.route.wanted().is_some() || ahead.is_none() {
                None
            } else {
                self.route.neighbor()
            };
        if self.missed != neighbor {
            self.missed = None;
        }
        // Keep a completed fallback, but do not make an explicit skip wait
        // behind a recording we are about to discard. Preserve the fallback
        // job if there is less than one long take left in the current song.
        let urgent = self
            .playing
            .as_ref()
            .is_some_and(|p| self.stats.frame() + 8 * u64::from(self.rate) >= p.end);
        let begun = BREATH == 0
            || (self.playing.as_ref())
                .is_none_or(|p| self.stats.audible() >= p.zero + BREATH * u64::from(self.rate));
        let fallback = ahead.filter(|_| urgent || (asked.is_none() && begun));
        let wanted = [
            asked,
            fallback,
            neighbor.filter(|n| Some(*n) != self.missed),
        ];
        self.work
            .retain(|w| Some(w.tune) == ahead || wanted.contains(&Some(w.tune)));
        if let Some(job) = &self.writing {
            if !wanted.contains(&Some(job.tune)) {
                job.active.store(false, Ordering::Release);
            }
            return;
        }
        let missing = |tune: &B::Tune| !self.work.iter().any(|w| w.tune == *tune);
        let Some(tune) = wanted.into_iter().flatten().find(missing) else {
            self.let_run_down();
            return;
        };
        if !self.stocked(asked.is_some() || urgent) {
            return;
        }
        let active = Arc::new(AtomicBool::new(true));
        let job = Job {
            tune,
            active: active.clone(),
        };
        if self.jobs.send(job).is_err() {
            self.say(Told::Said("the writer has stopped".into()));
        } else {
            self.writing = Some(Job { tune, active });
        }
    }

    /// Whether a song may be written now: a page makes no sound meanwhile, so its
    /// output is asked for more in hand and waited for. What it holds is taken back
    /// when somebody skips ([`Stats::cut_to`]): that is heard as soon as ever.
    fn stocked(&mut self, hurry: bool) -> bool {
        let ahead = &self.stats.ahead;
        let still = self.playing.is_none() || self.stats.paused.load(Ordering::Relaxed);
        if still || !ahead.keeps.load(Ordering::Relaxed) {
            return true;
        }
        ahead.deep.store(true, Ordering::Relaxed);
        let since = *self.filling.get_or_insert_with(Instant::now);
        let most = if hurry { HURRY } else { PATIENCE };
        ahead.full.load(Ordering::Relaxed) || since.elapsed() >= most
    }

    /// No more in hand than otherwise: nothing is written.
    fn let_run_down(&mut self) {
        self.filling = None;
        self.stats.ahead.deep.store(false, Ordering::Relaxed);
    }

    fn ready(&self, tune: B::Tune) {
        self.say(Told::Busy(format!(
            "ready: {} (space plays it)",
            B::said(tune)
        )));
    }

    fn finished(&mut self, result: Result<Written<S>, String>) {
        let Some(job) = self.writing.take() else {
            return;
        };
        self.let_run_down();
        if !job.active.load(Ordering::Acquire) {
            return;
        }
        let tune = job.tune;
        match result {
            Ok(written) => {
                let rest = Rest(job.active);
                self.work.push(Ready {
                    tune,
                    written,
                    rest,
                });
                if self.stats.paused.load(Ordering::Relaxed)
                    && self
                        .route
                        .wanted()
                        .is_some_and(|target| target.station.tune == tune)
                {
                    self.ready(tune);
                }
            }
            // A speculative miss is silent. Retry it only on a real ask.
            Err(_) if !self.route.jobs(Instant::now()).contains(&Some(tune)) => {
                self.missed = Some(tune);
            }
            Err(why) => self.failed(tune, why),
        }
    }

    fn failed(&mut self, tune: B::Tune, why: String) {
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

    fn manual_at(&self, soon: u64) -> u64 {
        self.playing.as_ref().map_or(soon, |p| {
            // Take a nearby barline, but a skip is not a request to wait
            // another whole bar. The same dip protects a mid-bar seek.
            let bar = next_bar_after(p.start, soon, p.view.frames_per_bar());
            if bar - soon <= u64::from(self.rate) / 20 {
                bar
            } else {
                soon
            }
        })
    }

    fn land_if_ready(&mut self) {
        let soon = self.soon();
        let ready = |tune| {
            self.work
                .iter()
                .find(|w| w.tune == tune)
                .map(|w| &w.written)
        };
        let when_ending = self.playing.as_ref().and_then(|p| {
            let successor = self.route.successor()?;
            let latency = ready(successor.station.tune)?.song.latency();
            let loud = self.stats.loud.load(Ordering::Relaxed);
            let way = makes_way(p.end, loud, f64::from(self.rate));
            Some(way.saturating_sub(latency))
        });
        let paused = self.stats.paused.load(Ordering::Relaxed);
        let manual_at = self.manual_at(soon);
        let ending_at = when_ending.map(|at| at.max(soon));
        let commit_by = soon + u64::from(self.rate) / 50;
        if self.asked_at.is_some_and(|when| when.elapsed() < SETTLE)
            && ending_at.is_none_or(|at| at > commit_by)
        {
            return;
        }
        if let Some((target, at)) =
            self.route
                .choose(paused, manual_at, ending_at, commit_by, |tune| {
                    ready(tune).is_some()
                })
        {
            if let Some(k) = self.work.iter().position(|w| w.tune == target.station.tune) {
                let Ready { written, rest, .. } = self.work.swap_remove(k);
                self.land(target, written, rest, at);
            }
        } else if let Some(p) = &mut self.playing
            && soon > makes_way(p.end, u64::MAX, f64::from(self.rate))
            && !p.starved
        {
            p.starved = true;
            self.say(Told::Said("the next song was not ready at the end".into()));
        }
    }

    fn land(&mut self, target: Target<B>, written: Written<S>, rest: Rest, at: u64) {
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
        // Announce the dip before looking up any more styles: committing
        // the route can itself have to read the next song's book.
        self.stats.duck(at);
        if target.reason != Reason::Ending {
            self.stats.cut_to(at);
        }
        self.route.commit(target);
        let view = Arc::new(written.sheet);
        let zero = at + written.song.latency();
        // (Whoever only lets it play hears one song end and the other begin, as they
        // are.)
        let lifted = (self.playing.as_ref())
            .filter(|_| matches!(target.reason, Reason::Next | Reason::Genre))
            .and_then(|p| {
                let bar = at.saturating_sub(p.zero) as f64 / p.view.frames_per_bar().max(1.0);
                view.lifted(&p.view, bar)
            });
        let (db, bars) = lifted.unwrap_or_default();
        self.stats.lifts(Lift {
            from: at,
            until: zero + (bars * view.frames_per_bar()) as u64,
            db,
        });
        let length = (view.bars() * view.frames_per_bar()).round() as u64;
        self.stats.end.store(zero + length, Ordering::Release);
        self.playing = Some(Playing {
            view: view.clone(),
            start: at,
            zero,
            end: zero + length,
            starved: false,
            needs: Needs::of(&written.song),
            rest,
        });
        self.hold_back();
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
    use synth::song::{Activity, Beat, Node, Run, Shape, SongBuilder, Tempo, TempoMap};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Channel(bool);

    impl Band for Channel {
        type Tune = u64;
        type Kind = u64;

        fn tune(self, seed: u64) -> Self::Tune {
            seed + if self.0 { 500 } else { 0 }
        }
        fn neighbor(self) -> Option<Self> {
            Some(Self(!self.0))
        }
        fn seed(tune: Self::Tune) -> u64 {
            58000 + tune % 500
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
        fn lifted(&self, _: &SlowBar, bar: f64) -> Option<(f32, f64)> {
            (bar < 32.0).then_some((3.0, 8.0))
        }
    }

    const RATE: u32 = 48_000;

    fn wired() -> Wired<Channel, SlowBar> {
        let (host, _) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
        Wired {
            host,
            stats: Stats::new(1.0),
            rate: RATE,
            asks: mpsc::channel().1,
            tell: mpsc::channel().0,
        }
    }

    fn rest() -> Rest {
        Rest(Arc::new(AtomicBool::new(true)))
    }

    fn conducting() -> Conductor<Channel, SlowBar> {
        let mut c = Conductor::new(wired(), Channel(false), 58000, Ok, |_, _| {
            Ok(Step::Written(test_song(0.5)))
        })
        .unwrap();
        c.route.commit(c.route.wanted().unwrap());
        c.route.hear();
        c.playing = Some(Playing {
            view: Arc::new(SlowBar),
            start: 0,
            zero: 0,
            end: 128 * u64::from(RATE),
            starved: false,
            needs: Needs::default(),
            rest: rest(),
        });
        c
    }

    #[test]
    fn manual_landing_does_not_wait_seconds_for_a_slow_bar() {
        let c = conducting();
        for ms in 1..4000 {
            let soon = 48 * ms;
            let at = c.manual_at(soon);
            assert!((soon..=soon + 48 * 50).contains(&at), "{soon} -> {at}");
        }
        assert_eq!(c.manual_at(48 * 3990), 48 * 4000);
    }

    /// A song that rings makes way when it is not heard any more, one that
    /// stops dead not at once, and one that never falls quiet has gone down by
    /// the time it must.
    #[test]
    fn a_song_rings_out_before_the_next() {
        use crate::sound::{makes_way, ringing};
        let rate = f64::from(RATE);
        let at = |secs: f64| (secs * rate) as u64;
        let way = |loud: f64| makes_way(at(100.0), at(loud), rate) as f64 / rate - 100.0;
        assert_eq!([90.0, 103.0, 120.0].map(way), [1.5, 3.5, 6.0]);
        let level = |secs: f64| ringing(at(100.0 + secs), at(100.0), rate);
        assert_eq!(
            [-50.0, 0.0, 5.0, 5.5, 6.0].map(level),
            [1.0, 1.0, 1.0, 0.5, 0.0]
        );

        // (Heard: a level that never falls quiet, by a deck told where it ends.)
        let (mut host, engine) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
        host.seek_at(&test_song(0.5).song, EngineFrame(0), SongFrame(0))
            .unwrap();
        let stats = Stats::new(1.0);
        stats.end.store(at(1.0), Ordering::Release);
        let mut deck = crate::sound::Deck::new(engine, stats.clone(), RATE, |_| {});
        let mut out = vec![0.0; 2 * at(7.5) as usize];
        deck.fill(&mut out);
        let heard = |secs: f64| out[2 * at(secs) as usize];
        assert_eq!([5.9, 7.2].map(heard), [0.5, 0.0]);
        assert!((heard(6.5) - 0.25).abs() < 1e-3, "{}", heard(6.5));
        assert_eq!(stats.loud.load(Ordering::Relaxed), at(7.5) - 1);
    }

    /// Opposite constant levels make a stray old sample or discontinuity
    /// visible even when a seek falls inside a render quantum.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Level(f32);

    synth::song::kind!(Level {
        hit: (),
        ports: {},
        shape: |_| Shape {
            audio_out: 1,
            ..Shape::default()
        },
        make: |k, _| *k,
        playable: |_| false,
    });

    impl Node for Level {
        fn reset(&mut self) {}
        fn run(&mut self, cx: &mut Run<'_>) -> Activity {
            cx.output(0).fill(self.0);
            Activity::Advance
        }
    }

    fn test_song(level: f32) -> Written<SlowBar> {
        let tempo = Tempo::hold(120_000).unwrap();
        let map =
            TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)]).unwrap();
        let mut s = SongBuilder::new(map);
        let node = s.add(Level(level));
        s.output(node, 0, 0);
        Written {
            song: s.build().unwrap(),
            sheet: SlowBar,
            took: [0; 3],
        }
    }

    #[test]
    fn a_mid_bar_skip_fades_without_a_gap_or_old_voice_after_the_seek() {
        let (host, engine) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
        let mut c = conducting();
        c.host = host;
        let mut deck = crate::sound::Deck::new(engine, c.stats.clone(), RATE, |_| {});
        c.host
            .seek_at(&test_song(0.5).song, EngineFrame(0), SongFrame(0))
            .unwrap();
        c.route.ask(Ask::Next);
        c.work.push(Ready {
            tune: c.route.wanted().unwrap().station.tune,
            written: test_song(-0.5),
            rest: rest(),
        });
        let at = c.soon();
        assert!(!at.is_multiple_of(synth::song::Q as u64));
        c.land_if_ready();
        let mut out = [0.0; 8192];
        deck.fill(&mut out);
        for (k, pair) in out.as_chunks::<2>().0.iter().enumerate().skip(600) {
            let expected = (0.5 * (at as f32 - k as f32) / 480.0).clamp(-0.5, 0.5);
            assert!(
                (pair[0] - expected).abs() < 0.0001,
                "{k}: {pair:?} != {expected}"
            );
        }
    }

    /// The old song's level is 0.5, and the new one's `level`: what an output is
    /// given after a skip, and whether it keeps sound ahead.
    fn given_after_a_skip(keeps: bool, level: f32) -> Vec<f32> {
        let (host, engine) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
        let mut c = conducting();
        c.host = host;
        c.stats.ahead.keeps.store(keeps, Ordering::Relaxed);
        let deck = crate::sound::Deck::new(engine, c.stats.clone(), RATE, |_| {});
        let begun = Arc::new(AtomicBool::new(true));
        let (mut feeder, mut tap) = crate::sound::split(deck, c.stats.clone(), RATE, begun);
        c.host
            .seek_at(&test_song(0.5).song, EngineFrame(0), SongFrame(0))
            .unwrap();
        // (For a few seconds, to be heard; and partway into a block.)
        for _ in 0..200 {
            while feeder.feed() {}
            tap.fill(&mut [0.0; 2 * 1024]);
        }
        while feeder.feed() {}
        let mut old = [0.0; 2 * 1000];
        tap.fill(&mut old);
        // (The song sounds on the left alone.)
        let last = old.iter().rev().nth(1);
        assert!(last.is_some_and(|x| (x - 0.5).abs() < 0.001));
        while feeder.feed() {}
        c.route.ask(Ask::Next);
        c.work.push(Ready {
            tune: c.route.wanted().unwrap().station.tune,
            written: test_song(level),
            rest: rest(),
        });
        c.land_if_ready();
        assert_eq!(c.stats.ahead.cut.load(Ordering::Relaxed), keeps);
        let mut out = Vec::new();
        for _ in 0..40 {
            tap.fill(&mut []);
            while feeder.feed() {}
            let ready = c.stats.ahead.stock.load(Ordering::Relaxed) as usize;
            let mut block = vec![0.0; 2 * ready.min(1024)];
            tap.fill(&mut block);
            out.extend(block);
        }
        out
    }

    /// Where the output keeps sound ahead, nothing of the old song goes out
    /// once the new one has landed; where it does not, what is in the ring is
    /// played to its end (which shows that this would hear it).
    #[test]
    fn a_skip_takes_back_what_was_handed_over() {
        let [kept, played] = [true, false].map(|keeps| given_after_a_skip(keeps, -0.5));
        let loudest = |out: &[f32]| out.iter().fold(0.0f32, |a, b| a.max(*b));
        assert!(loudest(&kept) < 0.01, "the old song at {}", loudest(&kept));
        assert!(kept.iter().any(|x| *x < -0.49), "the new song never came");
        assert!(
            loudest(&played) > 0.49,
            "the ring held none of the old song"
        );
    }

    /// A song asked for begins lifted, as its sheet says; one that follows the last by
    /// itself does not.
    #[test]
    fn a_song_asked_for_is_lifted_and_one_that_follows_is_not() {
        let lowest = |level: f32| {
            let out = given_after_a_skip(true, level);
            out.iter().fold(0.0f32, |a, b| a.min(*b)) / level
        };
        let quiet = lowest(-0.25);
        assert!((quiet - crate::lift::gain(3.0)).abs() < 0.02, "{quiet}");
        // (One as loud as the last is not, whatever its sheet says.)
        assert!((lowest(-0.5) - 1.0).abs() < 0.02);
        for (reason, db) in [(Reason::Next, 3.0), (Reason::Ending, 0.0)] {
            let mut c = conducting();
            let (host, _engine) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
            c.host = host;
            c.route.ask(Ask::Next);
            let mut target = c.route.wanted().unwrap();
            target.reason = reason;
            c.land(target, test_song(0.5), rest(), 9_600);
            let bar = 4 * u64::from(RATE);
            let lift = c.stats.lift();
            assert_eq!((lift.from, lift.db), (9_600, db), "{reason:?}");
            let zero = c.playing.as_ref().unwrap().zero;
            assert_eq!(lift.until, zero + if db > 0.0 { 8 * bar } else { 0 });
        }
    }

    #[test]
    fn the_successor_then_one_neighbor_are_ready_and_a_burst_can_replace_them() {
        let mut c = conducting();
        for tune in [58001, 58500] {
            c.refresh();
            assert_eq!(c.writing.as_ref().unwrap().tune, tune);
            let result = c.done.recv_timeout(Duration::from_secs(5)).unwrap();
            c.finished(result);
        }
        c.refresh();
        assert_eq!(c.work.len(), 2);
        assert!(c.writing.is_none());
        c.route.ask(Ask::Genre(Channel(true)));
        c.refresh();
        assert!(c.writing.is_none());
        c.asked_at = Some(Instant::now());
        c.land_if_ready();
        assert_eq!(c.stats.duck_next.load(Ordering::Relaxed), 0);
        c.route.ask(Ask::Next);
        c.refresh();
        assert_eq!(c.work.len(), 1);
        assert_eq!(c.work[0].tune, 58001);
        assert_eq!(c.writing.as_ref().unwrap().tune, 58501);
    }

    /// A song whose tape is still being recorded is not played past what is on it: the
    /// sound stands where the recording does, and goes on with it, and no head has
    /// come to where nothing was. (The fault: nobody holds it back, and heads do.)
    #[test]
    fn a_song_waits_for_its_tape() {
        use synth::song::Pair;
        use synth::tape::{Capture, Material, Reach, Recording, Tap, TapeBeat};
        const BEAT: u64 = RATE as u64 / 2;
        let heard = |held: bool| {
            let span = Capture {
                from: Beat::ZERO,
                to: Beat::whole(16),
                tail: Beat::ZERO,
                tap: Tap::Master,
            };
            let mut recording = Recording::new(&test_song(0.5).song, span).unwrap();
            let taken = recording.taken();
            let mut s = SongBuilder::new(test_song(0.0).song.map().clone());
            let mut m = Material::<()>::captured(&mut s, &taken, []).unwrap();
            let grid = m.grid(TapeBeat::sixteenths(1)).unwrap();
            let straight = m.straight(&grid, Reach::Span).unwrap();
            m.write(&mut s, Beat::ZERO, Beat::parts::<4>(1), &straight)
                .unwrap();
            let sound: Pair = m.deck().pair();
            s.output_pair(sound, [0, 1]);
            let song = s.build().unwrap();

            let (host, engine) = Host::new(&crate::sound::engine_config(RATE)).unwrap();
            let mut c = conducting();
            c.host = host;
            let deck = crate::sound::Deck::new(engine, c.stats.clone(), RATE, |_| {});
            let begun = Arc::new(AtomicBool::new(true));
            let (mut feeder, mut tap) = crate::sound::split(deck, c.stats.clone(), RATE, begun);
            c.route.ask(Ask::Next);
            c.work.push(Ready {
                tune: c.route.wanted().unwrap().station.tune,
                written: Written {
                    song,
                    ..test_song(0.0)
                },
                rest: rest(),
            });
            c.land_if_ready();
            let start = c.playing.as_ref().unwrap().start;
            let mut stands = Vec::new();
            let mut block = vec![0.0; 2 * 1024];
            for turn in 0..1200 {
                // (It is recorded for a while, not at all for a while, and to its end.)
                if !(40..=400).contains(&turn) {
                    recording.advance();
                }
                if held {
                    c.hold_back();
                } else {
                    c.stats.until.store(u64::MAX, Ordering::Relaxed);
                }
                while feeder.feed() {}
                tap.fill(&mut block);
                let (at, there) = (c.stats.frame(), taken.reel().recorded());
                if held && there < taken.reel().frames() {
                    assert!(at <= start + there, "{at} past {start} + {there}");
                }
                if turn == 200 || turn == 400 {
                    stands.push(at);
                }
            }
            (stands, c.stats.frame() - start, taken.reel().missed())
        };
        let (stands, played, missed) = heard(true);
        assert_eq!(stands.first(), stands.last(), "it did not stand");
        assert!(played > 16 * BEAT, "it stood for good at {played}");
        assert_eq!(missed, 0);
        assert!(heard(false).2 > 0, "nobody would have noticed");
    }

    /// Where the output keeps sound ahead a song is written once there is enough of
    /// it, or nobody can wait any longer: whoever has skipped waits half a second at
    /// the most. Written, the output goes back to what it holds otherwise. (Any other
    /// output waits for nothing: the laws beside this one.)
    #[test]
    fn a_song_is_written_once_there_is_sound_enough_in_hand() {
        let asked = |c: &Conductor<_, _>| c.stats.ahead.deep.load(Ordering::Relaxed);
        let waited =
            |c: &mut Conductor<_, _>, by: Duration| c.filling = Instant::now().checked_sub(by);
        let keeping = || {
            let c = conducting();
            c.stats.ahead.keeps.store(true, Ordering::Relaxed);
            c
        };

        let mut c = keeping();
        c.refresh();
        assert!(c.writing.is_none() && asked(&c));
        c.stats.ahead.full.store(true, Ordering::Relaxed);
        c.refresh();
        assert!(c.writing.is_some() && asked(&c));
        let result = c.done.recv_timeout(Duration::from_secs(5)).unwrap();
        c.finished(result);
        assert!(!asked(&c) && c.filling.is_none());

        // (Never enough: half a second is long enough for one who has skipped, and
        // not for one who has not.)
        for (skips, by, writes) in [
            (false, HURRY, false),
            (true, HURRY / 2, false),
            (true, HURRY, true),
            (false, PATIENCE, true),
        ] {
            let mut c = keeping();
            if skips {
                c.route.ask(Ask::Next);
            }
            waited(&mut c, by);
            c.refresh();
            assert_eq!(c.writing.is_some(), writes, "skips {skips}, after {by:?}");
        }

        // (In a pause nothing is heard, and nothing need be in hand.)
        let mut c = keeping();
        c.stats.pause(true);
        c.refresh();
        assert!(c.writing.is_some() && !asked(&c));
    }

    #[test]
    fn a_missed_prediction_does_not_spin_or_disable_an_explicit_request() {
        let mut c = Conductor::new(wired(), Channel(false), 58000, Ok, |t, _| {
            if *t == 58500 {
                Err("missing".into())
            } else {
                Ok(Step::Written(test_song(0.5)))
            }
        })
        .unwrap();
        c.route.commit(c.route.wanted().unwrap());
        c.route.hear();
        for _ in 0..2 {
            c.refresh();
            let result = c.done.recv_timeout(Duration::from_secs(5)).unwrap();
            c.finished(result);
        }
        c.refresh();
        assert!(c.writing.is_none());
        assert_eq!(c.work.len(), 1);
        c.route.ask(Ask::Genre(Channel(true)));
        c.refresh();
        assert_eq!(c.writing.as_ref().unwrap().tune, 58500);
    }

    #[test]
    fn a_burst_during_scoring_drops_the_stale_lowering_and_writes_only_the_last_request() {
        let (scored, wait) = mpsc::channel();
        let (resume, gate) = mpsc::channel();
        let (lowered, writes) = mpsc::channel();
        let mut c = Conductor::new(
            wired(),
            Channel(false),
            58000,
            move |tune| {
                scored.send(tune).unwrap();
                gate.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(tune)
            },
            move |tune, _| {
                lowered.send(*tune).unwrap();
                Ok(Step::Written(test_song(0.25)))
            },
        )
        .unwrap();
        c.refresh();
        assert_eq!(wait.recv_timeout(Duration::from_secs(5)).unwrap(), 58000);
        for _ in 0..300 {
            c.route.ask(Ask::Next);
            c.refresh();
        }
        resume.send(()).unwrap();
        let done = c.done.recv_timeout(Duration::from_secs(5)).unwrap();
        c.finished(done);
        assert!(c.work.is_empty());
        c.refresh();
        assert_eq!(wait.recv_timeout(Duration::from_secs(5)).unwrap(), 58300);
        resume.send(()).unwrap();
        let done = c.done.recv_timeout(Duration::from_secs(5)).unwrap();
        c.finished(done);
        assert_eq!(writes.try_iter().collect::<Vec<_>>(), [58300]);
    }
}
