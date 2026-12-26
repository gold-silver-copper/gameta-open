//! Writes the successor off the playback threads for Next and natural song
//! endings. Only when that is ready may the writer prepare a station change.

use crate::route::{Ask, Reason, Route, Station, Target};
use crate::sound::Stats;
use crate::{Band, Due, Sheet, Turn, WHOLE, Written};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;
use synth::mixer::Host;
use synth::song::{EngineFrame, SongFrame};
use web_time::Instant;

/// The producer is already a ring ahead of the device. Allow the host time
/// to build its seek plan, plus the ten millisecond dip before the seek.
const MARGIN: f64 = 0.05;
/// Let a burst replace even an already prepared request before sending the
/// engine a seek it cannot take back. Writing proceeds during this wait.
const SETTLE: Duration = Duration::from_millis(70);
/// Let the last hit and room finish; do not commit the automatic change
/// until it is about to land, since an accepted engine plan can't be recalled.
const TAIL: f64 = 2.5;
/// Seconds before a song plays something it still lacks that the writer stays
/// at that, though another song is asked for; and for how long at the most:
/// whoever asks for another does not wait for this one.
const PRESSING: u64 = 3;
const PATIENCE: Duration = Duration::from_millis(500);
/// Where the output keeps sound ahead, the writer shares its thread: with this
/// much handed over it takes its turns, else it looks again this soon.
const ENOUGH: Duration = Duration::from_millis(250);
const SOON: Duration = Duration::from_millis(4);
/// A busy machine may never have that much: then nearly the most there was in
/// this time will do; and a turn it has after so long whatever there is.
const LATELY: Duration = Duration::from_secs(3);
const STARVED: Duration = Duration::from_millis(200);
/// Seconds of a song before the next one is written, unless it is asked for:
/// in a browser that holds the picture up, and not just as a song comes in.
const BREATH: u64 = if cfg!(target_family = "wasm") { 2 } else { 0 };

/// When the writer may take a turn: the sound comes first.
#[derive(Default)]
struct Turns {
    /// How much was handed over [`LATELY`], each more than all after it.
    most: VecDeque<(Instant, Duration)>,
    last: Option<Instant>,
}

impl Turns {
    /// Whether it may now, with `left` of sound handed over (none: none sounds).
    fn may(&mut self, left: Option<Duration>, now: Instant) -> bool {
        let may = left.is_none_or(|left| {
            let since = |then: Instant| now.saturating_duration_since(then);
            self.most.retain(|m| since(m.0) < LATELY && m.1 > left);
            self.most.push_back((now, left));
            let most = self.most.front().map_or(left, |m| m.1);
            // (With nothing left no moment is better than another.)
            (!left.is_zero() && left >= ENOUGH.min(most * 9 / 10))
                || self.last.is_none_or(|last| since(last) >= STARVED)
        });
        if may {
            self.last = Some(now);
        }
        may
    }
}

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

/// A song written, and what it still lacks if it came early.
type Answer<S> = (Written<S>, Option<Due>);

struct Ready<T, S> {
    tune: T,
    written: Written<S>,
}

struct Playing<T, S> {
    tune: T,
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
    done: Receiver<Result<Answer<S>, String>>,
    writing: Option<Job<B::Tune>>,
    /// The song that came early, and what it lacks still being written.
    rest: Option<(Job<B::Tune>, Due)>,
    work: Vec<Ready<B::Tune, S>>,
    missed: Option<B::Tune>,
    route: Route<B>,
    playing: Option<Playing<B::Tune, S>>,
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
        Self::staged(wired, selection, initial, Ok, move |t, _| {
            write(*t).map(Turn::Whole)
        })
    }

    pub(crate) fn staged<P: Send + 'static>(
        wired: Wired<B, S>,
        selection: B,
        initial: B::Tune,
        mut prepare: impl FnMut(B::Tune) -> Result<P, String> + Send + 'static,
        mut finish: impl FnMut(&mut P, &AtomicBool) -> Result<Turn<S>, String> + Send + 'static,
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
        let mut turns = Turns::default();
        let mut rest: Option<(Job<B::Tune>, P)> = None;
        let started = work::again("writer", move || {
            if !std::mem::replace(&mut yielded, true) {
                yields();
            }
            // The browser shares a timer thread with input and playback.
            // Give it a turn between scoring and lowering. Native writers
            // block on their own channel and never block the conductor.
            const TURN: Duration = Duration::from_millis(16);
            if !turns.may(timed.ahead.left(), Instant::now()) {
                return Some(SOON);
            }
            let (job, began, plan) = if let Some(pending) = pending.take() {
                pending
            } else {
                // (A song asked for goes before the rest of an early one: the
                // conductor asks only while that can wait.)
                let job = if cfg!(target_family = "wasm") || rest.is_some() {
                    match todo.try_recv() {
                        Ok(job) => job,
                        Err(TryRecvError::Empty) => {
                            let (job, mut plan) = match rest.take() {
                                Some(early) => early,
                                None => return Some(TURN),
                            };
                            let more = job.active.load(Ordering::Acquire)
                                && matches!(finish(&mut plan, &job.active), Ok(Turn::Pending));
                            rest = more.then_some((job, plan));
                            return Some(Duration::ZERO);
                        }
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
                    Ok(Turn::Pending) => {
                        pending = Some((job, began, Some(Ok(plan))));
                        return Some(Duration::ZERO);
                    }
                    Ok(Turn::Whole(written)) => Ok((written, None)),
                    Ok(Turn::Early(written, due)) => {
                        rest = Some((job, plan));
                        Ok((written, Some(due)))
                    }
                    Ok(Turn::Kept) => Err("nothing was written".into()),
                    Err(why) => Err(why),
                },
            };
            let ms = began.elapsed().as_millis() as u64;
            timed.writes.fetch_add(1, Ordering::Relaxed);
            timed.write_worst_ms.fetch_max(ms, Ordering::Relaxed);
            timed.write_total_ms.fetch_add(ms, Ordering::Relaxed);
            if let Ok((written, _)) = &written {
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
            rest: None,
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
                    let rest = self.rest.as_ref().map(|(job, _)| job);
                    for job in self.writing.iter().chain(rest) {
                        job.active.store(false, Ordering::Release);
                    }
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
            self.land_if_ready();
            self.refresh();
            Some(wait)
        })
    }

    fn say(&self, t: Told<B, S>) {
        let _ = self.tell.send(t);
    }

    /// A single outstanding write, even if the keys arrive faster than the
    /// writer runs. The current route *is* the queue. Cancel work that fell
    /// off it, and only dispatch again once the writer has answered.
    fn refresh(&mut self) {
        let [asked, ahead] = self.route.jobs(Instant::now());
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
        // The rest of a song that is neither played nor to be: let go of it.
        if let Some((job, due)) = &self.rest {
            let played = self.playing.as_ref().is_some_and(|p| p.tune == job.tune);
            let kept = due.load(Ordering::Acquire) == WHOLE;
            if kept || !(played || self.work.iter().any(|w| w.tune == job.tune)) {
                job.active.store(false, Ordering::Release);
                self.rest = None;
            }
        }
        if let Some(job) = &self.writing {
            if !wanted.contains(&Some(job.tune)) {
                job.active.store(false, Ordering::Release);
            }
            return;
        }
        for tune in wanted.into_iter().flatten() {
            if self.work.iter().any(|w| w.tune == tune) {
                continue;
            }
            // (What was asked for goes before the rest of the song that plays,
            // unless that is needed soon; nothing else does.)
            if let Some((_, due)) = &self.rest {
                let at = (self.playing.as_ref())
                    .map_or(0, |p| self.stats.frame().saturating_sub(p.zero));
                let waits = due.load(Ordering::Acquire) > at + PRESSING * u64::from(self.rate)
                    || self.asked_at.is_none_or(|when| when.elapsed() >= PATIENCE);
                if Some(tune) != asked || !waits {
                    break;
                }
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
            break;
        }
    }

    fn ready(&self, tune: B::Tune) {
        self.say(Told::Busy(format!(
            "ready: {} (space plays it)",
            B::said(tune)
        )));
    }

    fn finished(&mut self, result: Result<Answer<S>, String>) {
        let Some(job) = self.writing.take() else {
            return;
        };
        if !job.active.load(Ordering::Acquire) {
            return;
        }
        let tune = job.tune;
        match result {
            Ok((written, due)) => {
                self.work.push(Ready { tune, written });
                if let Some(due) = due
                    && let Some((old, _)) = self.rest.replace((job, due))
                {
                    old.active.store(false, Ordering::Release);
                }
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
            let end = p.end + (TAIL * f64::from(self.rate)) as u64;
            Some(end.saturating_sub(latency))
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
                let written = self.work.swap_remove(k).written;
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
        // Announce the dip before looking up any more styles: committing
        // the route can itself have to read the next song's book.
        self.stats.duck(at);
        if target.reason != Reason::Ending {
            self.stats.cut_to(at);
        }
        self.route.commit(target);
        let view = Arc::new(written.sheet);
        let zero = at + written.song.latency();
        let length = (view.bars() * view.frames_per_bar()).round() as u64;
        self.playing = Some(Playing {
            tune,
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

    fn conducting() -> Conductor<Channel, SlowBar> {
        let mut c = Conductor::new(wired(), Channel(false), 58000, |_| Ok(test_song(0.5))).unwrap();
        c.route.commit(c.route.wanted().unwrap());
        c.route.hear();
        c.playing = Some(Playing {
            tune: 58000,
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
            let at = c.manual_at(soon);
            assert!((soon..=soon + 48 * 50).contains(&at), "{soon} -> {at}");
        }
        assert_eq!(c.manual_at(48 * 3990), 48 * 4000);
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

    /// The old song's level is 0.5 and the new one's -0.5: what an output is
    /// given after a skip, and whether it keeps sound ahead.
    fn given_after_a_skip(keeps: bool) -> Vec<f32> {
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
        while feeder.feed() {}
        // (Partway into a block.)
        let mut old = [0.0; 2 * 1000];
        tap.fill(&mut old);
        // (The song sounds on the left alone.)
        let last = old.iter().rev().nth(1);
        assert!(last.is_some_and(|x| (x - 0.5).abs() < 0.001));
        while feeder.feed() {}
        c.route.ask(Ask::Next);
        c.work.push(Ready {
            tune: c.route.wanted().unwrap().station.tune,
            written: test_song(-0.5),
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
        let [kept, played] = [true, false].map(given_after_a_skip);
        let loudest = |out: &[f32]| out.iter().fold(0.0f32, |a, b| a.max(*b));
        assert!(loudest(&kept) < 0.01, "the old song at {}", loudest(&kept));
        assert!(kept.iter().any(|x| *x < -0.49), "the new song never came");
        assert!(
            loudest(&played) > 0.49,
            "the ring held none of the old song"
        );
    }

    /// A song that plays and still lacks something keeps the writer from a song
    /// asked for only if it needs it at once, and not for longer than
    /// [`PATIENCE`]; the next in line waits until it is whole.
    #[test]
    fn a_song_asked_for_does_not_wait_for_the_rest_of_the_one_playing() {
        let second = u64::from(RATE);
        let written = |due: u64, asked: Option<Duration>| {
            let mut c = conducting();
            let job = Job {
                tune: 58000,
                active: Arc::new(AtomicBool::new(true)),
            };
            c.rest = Some((job, Arc::new(std::sync::atomic::AtomicU64::new(due))));
            if let Some(ago) = asked {
                c.route.ask(Ask::Next);
                c.asked_at = Instant::now().checked_sub(ago);
            }
            c.refresh();
            c.writing.is_some()
        };
        let now = Some(Duration::ZERO);
        assert!(!written(60 * second, None), "the next one waits");
        assert!(written(WHOLE, None), "it is whole");
        assert!(written(60 * second, now), "its rest can wait");
        assert!(!written(second, now), "it needs it at once");
        assert!(written(second, Some(PATIENCE)), "long enough");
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

    #[test]
    fn a_missed_prediction_does_not_spin_or_disable_an_explicit_request() {
        let mut c = Conductor::new(wired(), Channel(false), 58000, |t| {
            if t == 58500 {
                Err("missing".into())
            } else {
                Ok(test_song(0.5))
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

    /// The writer shares the page's thread with the sound: however long its
    /// turns are, what is handed over never runs out through them.
    #[test]
    fn a_slow_recorder_never_empties_what_is_handed_over() {
        const TURNS: usize = 20;
        // (Seconds handed over: now, and the least there ever was.)
        let sound = Arc::new(std::sync::Mutex::new((0.35, 0.35)));
        let wired = wired();
        let ahead = wired.stats.ahead.clone();
        let tell = move |left: f64| ahead.sounds_for(Some(Duration::from_secs_f64(left.max(0.0))));
        tell(0.35);
        let (eaten, told) = (sound.clone(), tell.clone());
        let mut turns = 0;
        let mut c = Conductor::staged(wired, Channel(false), 58000, Ok, move |_, _| {
            let mut sound = eaten.lock().unwrap();
            sound.0 -= 0.1;
            sound.1 = f64::min(sound.0, sound.1);
            told(sound.0);
            turns += 1;
            Ok(if turns < TURNS {
                Turn::Pending
            } else {
                Turn::Whole(test_song(0.25))
            })
        })
        .unwrap();
        c.refresh();
        let began = Instant::now();
        while c.done.try_recv().is_err() {
            assert!(began.elapsed() < Duration::from_secs(20), "never written");
            let mut sound = sound.lock().unwrap();
            sound.0 = f64::min(sound.0 + 0.03, 0.35);
            tell(sound.0);
            drop(sound);
            std::thread::sleep(Duration::from_millis(5));
        }
        let least = sound.lock().unwrap().1;
        assert!(least > 0.1, "{least:.2} s left");
    }

    /// On a machine too busy ever to have [`ENOUGH`] handed over the writer has
    /// its turns all the same, never long after the last, and not where the
    /// sound is about to end while there is a better moment.
    #[test]
    fn a_busy_machine_writes_too_and_at_the_better_moments() {
        // (What is handed over falls from `most` to nothing in 80 ms, again and
        // again; a look each 4 ms, for ten seconds.)
        let turns = |most: u64| {
            let (mut turns, zero) = (Turns::default(), Instant::now());
            let looks = (0..2500u64).map(|k| (k * 4, most * (19 - k % 20) / 19));
            looks
                .filter(|&(at, left)| {
                    let left = Some(Duration::from_millis(left));
                    turns.may(left, zero + Duration::from_millis(at))
                })
                .collect::<Vec<_>>()
        };
        for most in [100, 0] {
            let had = turns(most);
            let longest = had.array_windows().map(|[a, b]| b.0 - a.0).max();
            assert!(longest.is_some_and(|ms| ms <= 204), "{most}: {longest:?}");
            // (The first look finds the most there is.)
            assert!(had.iter().all(|t| t.1 >= most * 8 / 10), "{had:?}");
        }
        // (With nothing at all, only as often as it must.)
        assert!(turns(0).len() <= 51, "{}", turns(0).len());
    }

    #[test]
    fn a_burst_during_scoring_drops_the_stale_lowering_and_writes_only_the_last_request() {
        let (scored, wait) = mpsc::channel();
        let (resume, gate) = mpsc::channel();
        let (lowered, writes) = mpsc::channel();
        let mut c = Conductor::staged(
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
                Ok(Turn::Whole(test_song(0.25)))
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
