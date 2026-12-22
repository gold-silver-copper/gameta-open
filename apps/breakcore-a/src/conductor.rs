//! Writes songs off the playback threads and schedules them at bar boundaries.
//! The successor is written ahead, for both Next and natural song endings.

use crate::genre::{Selection, Sheet, Tune, Written};
use crate::sound::Stats;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use synth::mixer::{Host, Refusal};
use synth::song::{EngineFrame, SongFrame};

/// How far ahead of the engine a song may land: the device's buffer and the
/// readout's lag, with room.
const MARGIN: f64 = 0.15;
/// How long before a song ends its successor is landed.
const AHEAD: f64 = 2.0;
/// How long a song's ending rings on, after its last bar, before the next
/// song begins (its rooms, its end hit's tail): an ending is never cut.
const TAIL: f64 = 2.5;

/// What the window asks of the conductor.
pub enum Ask {
    Genre(Selection),
    Next,
}

/// What the conductor tells the window.
pub enum Told {
    /// A song starts at engine frame `at`, with its audio heard from `zero`.
    Landing {
        view: Arc<Sheet>,
        at: u64,
        zero: i64,
        asked_at: Option<Instant>,
    },
    Busy(String),
    Said(String),
}

/// Why a song is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    Asked,
    /// The successor of the song playing.
    Next,
}

struct Job {
    rev: u64,
    purpose: Purpose,
    tune: Tune,
}

struct Done {
    rev: u64,
    purpose: Purpose,
    tune: Tune,
    written: Result<Written, String>,
}

/// The song in force: when its bar 0 was, its length.
struct Playing {
    view: Arc<Sheet>,
    /// Engine frame at song frame 0.
    origin: i64,
    /// Engine frame where its last bar is heard to end.
    end: i64,
    /// The end passed with no successor ready (said once).
    starved: bool,
}

/// The revisions the writer is to write: the latest ask's, and the latest
/// successor's. A job of another is skipped.
#[derive(Default)]
struct Wanted {
    asked: AtomicU64,
    next: AtomicU64,
}

pub struct Conductor {
    host: Host,
    stats: Arc<Stats>,
    rate: u32,
    asks: Receiver<Ask>,
    tell: Sender<Told>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    rev: u64,
    revs: Arc<Wanted>,
    wanted: Option<(u64, Tune)>,
    asked_at: Option<(Tune, Instant)>,
    next: Option<(Tune, Written)>,
    writing_next: Option<(u64, Tune)>,
    playing: Option<Playing>,
    pending: Option<(Tune, Written)>,
    last_at: u64,
    current: Tune,
    selection: Selection,
}

impl Conductor {
    pub fn new(
        host: Host,
        stats: Arc<Stats>,
        rate: u32,
        asks: Receiver<Ask>,
        tell: Sender<Told>,
        selection: Selection,
        current: Tune,
    ) -> Result<Conductor, String> {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel::<Done>();
        let timed = stats.clone();
        let revs = Arc::new(Wanted::default());
        let wanted = revs.clone();
        std::thread::Builder::new()
            .name("writer".into())
            .spawn(move || {
                yields();
                // Reuse tape captures across songs when their performances match.
                let mut tapes = compose::pattern::lower::Tapes::default();
                while let Ok(job) = todo.recv() {
                    // (Replaced before it began: nobody wants it.)
                    let latest = match job.purpose {
                        Purpose::Asked => &wanted.asked,
                        Purpose::Next => &wanted.next,
                    };
                    if latest.load(Ordering::Acquire) != job.rev {
                        continue;
                    }
                    let began = std::time::Instant::now();
                    let written = job.tune.write(true, &mut tapes);
                    let ms = began.elapsed().as_millis() as u64;
                    timed.writes.fetch_add(1, Ordering::Relaxed);
                    timed.write_worst_ms.fetch_max(ms, Ordering::Relaxed);
                    timed.write_total_ms.fetch_add(ms, Ordering::Relaxed);
                    if let Ok(w) = &written {
                        for (sum, t) in timed.write_phase_ms.iter().zip(w.took) {
                            sum.fetch_add(t, Ordering::Relaxed);
                        }
                    }
                    let d = Done {
                        rev: job.rev,
                        purpose: job.purpose,
                        tune: job.tune,
                        written,
                    };
                    if finished.send(d).is_err() {
                        return;
                    }
                }
            })
            .map_err(|e| format!("the writer's thread: {e}"))?;
        Ok(Conductor {
            host,
            stats,
            rate,
            asks,
            tell,
            jobs,
            done,
            rev: 0,
            revs,
            wanted: None,
            asked_at: None,
            next: None,
            current,
            selection,
            writing_next: None,
            playing: None,
            pending: None,
            last_at: 0,
        })
    }

    /// Runs until the window is gone (its end of the channel dropped), and
    /// then stops the producer.
    pub fn run(mut self) {
        self.request(self.current);
        loop {
            match self.asks.recv_timeout(Duration::from_millis(20)) {
                Ok(ask) => self.ask(ask),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.stats.stop.store(true, Ordering::Relaxed);
                    return;
                }
            }
            while let Ok(d) = self.done.try_recv() {
                self.finished(d);
            }
            self.host.drain();
            if !self.paused()
                && let Some((t, w)) = self.pending.take()
            {
                let at = self.next_bar();
                self.land(t, w, at);
            }
            self.keep_going();
        }
    }

    fn paused(&self) -> bool {
        self.stats.paused.load(Ordering::Relaxed)
    }

    fn say(&self, t: Told) {
        let _ = self.tell.send(t);
    }

    fn write(&mut self, purpose: Purpose, tune: Tune) -> u64 {
        self.rev += 1;
        let rev = self.rev;
        match purpose {
            Purpose::Asked => {
                self.revs.asked.store(rev, Ordering::Release);
                self.say(Told::Busy(format!(
                    "writing {} {}",
                    tune.genre.name(),
                    tune.seed
                )));
            }
            Purpose::Next => self.revs.next.store(rev, Ordering::Release),
        }
        if self.jobs.send(Job { rev, purpose, tune }).is_err() {
            self.say(Told::Said("the writer has stopped".into()));
        }
        rev
    }

    /// The engine frame now and a margin, never before the last landing:
    /// the soonest a song may land.
    fn soon(&self) -> u64 {
        let now = self
            .stats
            .frame()
            .max(self.host.read().map_or(0, |r| r.frame));
        (now + (MARGIN * f64::from(self.rate)) as u64).max(self.last_at)
    }

    /// The next bar of the song playing, from the soonest frame on (that
    /// frame, with none playing).
    fn next_bar(&self) -> u64 {
        let soon = self.soon();
        match &self.playing {
            Some(p) => {
                let bar = p.view.frames_per_bar().max(1.0);
                let into = (soon as i64 - p.origin).max(0) as f64;
                let at = p.origin + ((into / bar).ceil() * bar).round() as i64;
                at.max(soon as i64) as u64
            }
            None => soon,
        }
    }

    fn ask(&mut self, ask: Ask) {
        let seed = match ask {
            Ask::Genre(selection) => {
                self.selection = selection;
                let next = selection.tune(self.current.seed.wrapping_add(1));
                if self.next.as_ref().is_some_and(|(t, _)| *t != next) {
                    self.next = None;
                }
                if self.writing_next.is_some_and(|(_, t)| t != next) {
                    self.revs.next.store(0, Ordering::Release);
                    self.writing_next = None;
                }
                self.current.seed
            }
            Ask::Next => self.current.seed.wrapping_add(1),
        };
        let tune = self.selection.tune(seed);
        if self.playing.is_some() && tune == self.current {
            self.asked_at = None;
            self.wanted = None;
            self.pending = None;
            self.revs.asked.store(0, Ordering::Release);
            self.say(Told::Said(String::new()));
            self.prefetch();
            return;
        }
        if self.asked_at.is_none_or(|(asked, _)| asked != tune) {
            self.asked_at = Some((tune, Instant::now()));
        }
        self.request(tune);
    }

    fn request(&mut self, tune: Tune) {
        if self.wanted.is_some_and(|(_, t)| t == tune)
            || self.pending.as_ref().is_some_and(|(t, _)| *t == tune)
        {
            return;
        }
        self.pending = None;
        self.revs.asked.store(0, Ordering::Release);
        if let Some((t, written)) = self.next.take_if(|(t, _)| *t == tune) {
            self.wanted = None;
            self.land(t, written, self.next_bar());
        } else if let Some((rev, _)) = self.writing_next.filter(|(_, t)| *t == tune) {
            self.wanted = Some((rev, tune));
        } else {
            self.wanted = Some((self.write(Purpose::Asked, tune), tune));
        }
    }

    fn prefetch(&mut self) {
        let next = self.selection.tune(self.current.seed.wrapping_add(1));
        if self.next.as_ref().is_some_and(|(t, _)| *t == next)
            || self.writing_next.is_some_and(|(_, t)| t == next)
        {
            return;
        }
        self.next = None;
        let rev = self.write(Purpose::Next, next);
        self.writing_next = Some((rev, next));
    }

    /// `song` handed to the engine to start at `at`,
    /// waiting out the engine's backpressure a while.
    fn send(&mut self, song: &synth::song::Song, at: u64) -> Result<(), Refusal> {
        let mut sent = Err(Refusal::Backpressure);
        for _ in 0..50 {
            sent = self.host.seek_at(song, EngineFrame(at), SongFrame(0));
            if sent != Err(Refusal::Backpressure) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            self.host.drain();
        }
        sent
    }

    fn finished(&mut self, d: Done) {
        let asked = self.wanted == Some((d.rev, d.tune));
        let ahead = d.purpose == Purpose::Next && self.writing_next == Some((d.rev, d.tune));
        if !asked && !ahead {
            return;
        }
        if asked {
            self.wanted = None;
        }
        if ahead {
            self.writing_next = None;
        }
        match d.written {
            Ok(written) if asked => self.land(d.tune, written, self.next_bar()),
            Ok(written) => self.next = Some((d.tune, written)),
            Err(e) => {
                self.asked_at.take_if(|(tune, _)| *tune == d.tune);
                self.say(Told::Said(format!(
                    "{} {}: {e}",
                    d.tune.genre.name(),
                    d.tune.seed
                )));
            }
        }
    }

    /// Start the song, with a dip to avoid a discontinuity at the swap.
    /// While paused, hold it for resume.
    fn land(&mut self, tune: Tune, written: Written, at: u64) {
        if self.playing.is_some() && self.paused() {
            self.say(Told::Busy(format!(
                "ready: {} {} (space plays it)",
                tune.genre.name(),
                tune.seed
            )));
            self.pending = Some((tune, written));
            return;
        }
        let at = at.max(self.soon());
        if let Err(why) = self.send(&written.song, at) {
            self.say(Told::Said(format!("the engine refused the song: {why:?}")));
            return;
        }
        self.last_at = at;
        self.stats.duck(at);
        let view = Arc::new(written.sheet);
        let origin = at as i64;
        let zero = origin + written.song.latency() as i64;
        let length = (view.bars * view.frames_per_bar()).round() as i64;
        self.current = tune;
        self.playing = Some(Playing {
            view: view.clone(),
            origin,
            end: zero + length,
            starved: false,
        });
        let asked_at = self
            .asked_at
            .take_if(|(t, _)| *t == tune)
            .map(|(_, when)| when);
        self.say(Told::Landing {
            view,
            at,
            zero,
            asked_at,
        });
        self.prefetch();
    }

    /// At the song's end, its successor: landed so its bar 0 is heard
    /// [`TAIL`] after the last bar of this one ends, its ending rung out.
    fn keep_going(&mut self) {
        let Some(p) = &self.playing else { return };
        let now = self.stats.frame() as i64;
        let ahead = (AHEAD * f64::from(self.rate)) as i64;
        if self.paused() || now + ahead < p.end || self.wanted.is_some() || self.pending.is_some() {
            return;
        }
        let end = p.end + (TAIL * f64::from(self.rate)) as i64;
        match self.next.take() {
            // (Its own lookahead taken off.)
            Some((t, w)) => {
                let at = (end - w.song.latency() as i64).max(0) as u64;
                self.land(t, w, at);
            }
            None => {
                if now > end
                    && let Some(p) = &mut self.playing
                    && !p.starved
                {
                    p.starved = true;
                    self.say(Told::Said("the next song was not ready at the end".into()));
                }
            }
        }
    }
}

/// The calling thread gives way to the others: niceness 10 (on Linux a
/// thread's own), so writing a song on a busy machine slows the writing,
/// never the producer that keeps the sound card fed.
fn yields() {
    let _ = rustix::process::nice(10);
}
