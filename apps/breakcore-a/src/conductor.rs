//! The conductor: the one thread that owns the engine's [`Host`]. Songs are
//! written (the generator and its lowering) by a writer thread of their
//! own, so the conductor only lands what is ready, drains what the engine
//! hands back, and keeps the music going.
//!
//! - **One intent a revision:** every song asked for carries a number and
//!   whether it starts from its beginning. A later ask replaces an earlier
//!   one that has not landed; a change asked while a new song is still on
//!   its way starts that song (it is not a jump into the middle of it). The
//!   writer skips a job a later ask has replaced before it begins it.
//! - **The next song is made ahead:** once a song lands, its successor (the
//!   next seed, the same genre and settings) is written and kept ready. "Next"
//!   lands it at the next bar with no wait; at the song's end it lands so
//!   its first bar is heard where the last one ends.
//! - **Where a song lands:** a redraw or a setting changes the song playing
//!   at the next bar: at the same tempo it continues (what still belongs to
//!   it keeps sounding); at another tempo it waits for the old song's next
//!   section if one begins within [`SECTION_WAIT`] bars and is sought to the
//!   new song's section of that place, the old fading out and the new
//!   section's downbeat whole; else it is sought to the bar it would be at,
//!   the sound dipping, or started afresh where the new song has no such
//!   bar. Another seed or genre is sought to its start at the next bar,
//!   the sound dipping to nothing over 10 ms either side.
//! - **While paused** the engine takes no plans: the song asked for last is
//!   written and held, and lands when play resumes.
//!
//! Muting a part rebuilds nothing: it is a level the producer moves on the
//! running song ([`crate::sound::Stats::level`]).

use crate::genre::{Sheet, Tune, Written};
use crate::sound::Stats;
use synth::mixer::{Host, Refusal};
use synth::song::{EngineFrame, SongFrame};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// How far ahead of the engine a song may land: the device's buffer and the
/// readout's lag, with room.
const MARGIN: f64 = 0.15;
/// How long before a song ends its successor is landed.
const AHEAD: f64 = 2.0;
/// How many bars a change at another tempo waits for the next section to
/// begin, so it lands there (into the new song's section of that place,
/// its downbeat whole) rather than at the next bar with a dip.
const SECTION_WAIT: f64 = 4.0;
/// How long a song's ending rings on, after its last bar, before the next
/// song begins (its rooms, its end hit's tail): an ending is never cut.
const TAIL: f64 = 2.5;

/// What the window asks of the conductor.
pub enum Ask {
    /// This song, changed from the one playing (a redraw, a setting).
    Change(Box<dyn Tune>),
    /// This song, from its start (another seed, another genre).
    Start(Box<dyn Tune>),
    /// This song rendered whole to a WAV file at full level, with the parts
    /// named left out.
    Export(Box<dyn Tune>, Vec<&'static str>, PathBuf),
    /// The song playing, from this bar, at its next bar (a section's start:
    /// `,` `.` or a click on the section strip).
    Jump(f64),
    /// The next song as dealt (N): the one made ahead.
    Next,
    /// The next song dealt again (a lean from K or X, the deal turned on or
    /// off): made ahead again if it is another.
    Redeal,
}

/// What the conductor tells the window.
pub enum Told {
    /// A song lands at engine frame `at`; its bar 0 is heard at engine frame
    /// `zero` (bar `b` at `zero + b * view.frames_per_bar()`; `zero` may be
    /// before `at`, for a song sought into its middle).
    Landing {
        tune: Box<dyn Tune>,
        view: Arc<Sheet>,
        at: u64,
        zero: i64,
    },
    Busy(String),
    Said(String),
}

/// Why a song is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    /// Asked for: `fresh` if it starts from its beginning.
    Asked { fresh: bool },
    /// The successor of the song playing.
    Next,
}

struct Job {
    rev: u64,
    purpose: Purpose,
    tune: Box<dyn Tune>,
}

struct Done {
    rev: u64,
    purpose: Purpose,
    tune: Box<dyn Tune>,
    written: Result<Written, String>,
}

/// The song in force: when its bar 0 was, its length.
struct Playing {
    view: Arc<Sheet>,
    /// Engine frame at song frame 0 (before the engine began, for a song
    /// sought into its middle).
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

/// A song kept whole after it landed: what it is, its song, its view.
type Kept = (Box<dyn Tune>, synth::song::Song, Arc<Sheet>);

/// How a song lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landing {
    /// Continuing the song playing, its song frame where that one's is.
    Continue,
    /// Sought to this song frame.
    Seek(u64),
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
    /// The latest ask, while its song is being written: its revision and
    /// whether it starts from its beginning.
    wanted: Option<(u64, bool)>,
    /// The successor, written; and the one being written (its revision and
    /// what it is).
    next: Option<(Box<dyn Tune>, Written)>,
    /// The song landed last, and the one before it (another song, not a
    /// redraw of it): kept whole, so going back to it is as quick as going
    /// on (P).
    current: Option<Kept>,
    prev: Option<Kept>,
    writing_next: Option<(u64, crate::genre::Identity)>,
    playing: Option<Playing>,
    /// The song asked for while paused, written: landed when play resumes,
    /// and whether it starts from its beginning.
    pending: Option<(Box<dyn Tune>, Written, bool)>,
    /// The engine frame the last song landed on: none lands before it.
    last_at: u64,
    /// An export is being written.
    exporting: Arc<AtomicBool>,
    /// The ears log: the seeds marked bad, skipped by the next song.
    ears: Arc<crate::ears::Ears>,
    /// What comes next, and the song it dealt to follow the one playing.
    deal: Arc<std::sync::Mutex<crate::deal::Dealer>>,
    dealt: Option<Box<dyn Tune>>,
}

impl Conductor {
    pub fn new(
        host: Host,
        stats: Arc<Stats>,
        rate: u32,
        asks: Receiver<Ask>,
        tell: Sender<Told>,
        ears: Arc<crate::ears::Ears>,
        deal: Arc<std::sync::Mutex<crate::deal::Dealer>>,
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
                // (Takes captured for songs written before: a redraw that
                // keeps a take records nothing again.)
                let mut tapes = compose::pattern::lower::Tapes::default();
                while let Ok(job) = todo.recv() {
                    // (Replaced before it began: nobody wants it.)
                    let latest = match job.purpose {
                        Purpose::Asked { .. } => &wanted.asked,
                        Purpose::Next => &wanted.next,
                    };
                    if latest.load(Ordering::Acquire) != job.rev {
                        continue;
                    }
                    let began = std::time::Instant::now();
                    let written = job.tune.write(&[], true, &mut tapes);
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
            next: None,
            current: None,
            prev: None,
            writing_next: None,
            playing: None,
            pending: None,
            last_at: 0,
            exporting: Arc::new(AtomicBool::new(false)),
            ears,
            deal,
            dealt: None,
        })
    }

    /// Runs until the window is gone (its end of the channel dropped), and
    /// then stops the producer.
    pub fn run(mut self) {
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
                && let Some((t, w, fresh)) = self.pending.take()
            {
                let at = self.next_bar();
                self.land(t, w, fresh, at);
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

    fn write(&mut self, purpose: Purpose, tune: Box<dyn Tune>) -> u64 {
        self.rev += 1;
        let rev = self.rev;
        match purpose {
            Purpose::Asked { .. } => {
                self.revs.asked.store(rev, Ordering::Release);
                self.say(Told::Busy(format!(
                    "writing {} {}",
                    tune.genre().name(),
                    tune.seed()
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

    /// A new ask: whatever was asked before and is not playing yet gives way
    /// to it, and if that was to start a song, this starts it too.
    fn ask(&mut self, ask: Ask) {
        let (tune, fresh) = match ask {
            Ask::Change(tune) => (tune, false),
            Ask::Start(tune) => (tune, true),
            Ask::Export(tune, muted, path) => return self.export(tune, muted, path),
            Ask::Jump(bar) => return self.jump(bar),
            Ask::Next => {
                let Some(t) = self.dealt.as_ref().map(|t| t.copy()).or_else(|| {
                    let (now, _, _) = self.current.as_ref()?;
                    Some(self.deal_after(now.as_ref()))
                }) else {
                    return;
                };
                self.dealt = Some(t.copy());
                (t, true)
            }
            Ask::Redeal => return self.redeal(),
        };
        let before = self.wanted.is_some_and(|w| w.1) || self.pending.as_ref().is_some_and(|p| p.2);
        let fresh = fresh || before;
        self.pending = None;
        let ready =
            fresh && (self.next.as_ref()).is_some_and(|(t, _)| t.identity() == tune.identity());
        // (Being made ahead, not yet ready: it lands as soon as it is.)
        let coming = (self.writing_next.as_ref())
            .filter(|(_, id)| fresh && *id == tune.identity())
            .map(|(rev, _)| *rev);
        // (The song before, kept whole: it lands at once.)
        if fresh
            && let Some((t, song, view)) = self
                .prev
                .take_if(|(t, _, _)| t.identity() == tune.identity())
        {
            self.wanted = None;
            self.revs.asked.store(0, Ordering::Release);
            let at = self.next_bar();
            let w = Written {
                song,
                sheet: (*view).clone(),
                took: [0; 3],
            };
            return self.land(t, w, true, at);
        }
        match self.next.take().filter(|_| ready) {
            // (Made ahead: it lands at once.)
            Some((t, w)) => {
                self.wanted = None;
                self.revs.asked.store(0, Ordering::Release);
                let at = self.next_bar();
                self.land(t, w, true, at);
            }
            None if coming.is_some() => {
                self.revs.asked.store(0, Ordering::Release);
                self.wanted = coming.map(|rev| (rev, true));
            }
            None => {
                let rev = self.write(Purpose::Asked { fresh }, tune);
                self.wanted = Some((rev, fresh));
            }
        }
    }

    /// The song to follow `tune`, as the dealer deals it.
    fn deal_after(&self, tune: &dyn Tune) -> Box<dyn Tune> {
        match self.deal.lock() {
            Ok(d) => d.next(tune, &self.ears),
            Err(_) => tune.reseeded(self.ears.next_seed(tune.genre(), tune.seed())),
        }
    }

    /// The successor dealt again; if it is another song, it is made ahead
    /// in place of the one that was.
    fn redeal(&mut self) {
        let Some(now) = self.current.as_ref().map(|c| c.0.copy()) else {
            return;
        };
        let next = self.deal_after(now.as_ref());
        if self
            .dealt
            .as_ref()
            .is_some_and(|d| d.identity() == next.identity())
        {
            return;
        }
        self.next = None;
        self.dealt = Some(next.copy());
        let id = next.identity();
        let rev = self.write(Purpose::Next, next);
        self.writing_next = Some((rev, id));
    }

    /// The song playing sought to `bar` at its next bar, the sound dipping
    /// over 10 ms either side; the song is the one kept whole, so nothing is
    /// written.
    fn jump(&mut self, bar: f64) {
        if self.paused() || self.wanted.is_some() || self.pending.is_some() {
            self.say(Told::Said(
                "a jump waits for the song to play (and for what was asked to land)".into(),
            ));
            return;
        }
        let Some((tune, song, view)) = self.current.take() else {
            return;
        };
        let fpb = view.frames_per_bar().max(1.0);
        let to = (bar.clamp(0.0, view.bars.floor()) * fpb).round() as u64;
        let at = self.next_bar();
        let sent = self.send(&song, at, Landing::Seek(to));
        let (latency, length) = (song.latency() as i64, (view.bars * fpb).round() as i64);
        let told = tune.copy();
        self.current = Some((tune, song, view.clone()));
        if let Err(why) = sent {
            self.say(Told::Said(format!("the engine refused the jump: {why:?}")));
            return;
        }
        self.last_at = at;
        self.stats.duck(at, false);
        let origin = at as i64 - to as i64;
        self.playing = Some(Playing {
            view: view.clone(),
            origin,
            end: origin + latency + length,
            starved: false,
        });
        self.say(Told::Landing {
            tune: told,
            view,
            at,
            zero: origin + latency,
        });
    }

    /// `song` handed to the engine to land at `at`, continued or sought,
    /// waiting out the engine's backpressure a while.
    fn send(&mut self, song: &synth::song::Song, at: u64, into: Landing) -> Result<(), Refusal> {
        let mut sent = Err(Refusal::Backpressure);
        for _ in 0..50 {
            sent = match into {
                Landing::Continue => self.host.continue_at(song, EngineFrame(at)),
                Landing::Seek(to) => self.host.seek_at(song, EngineFrame(at), SongFrame(to)),
            };
            if sent != Err(Refusal::Backpressure) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            self.host.drain();
        }
        sent
    }

    /// One export at a time, to a name nothing has yet.
    fn export(&mut self, tune: Box<dyn Tune>, muted: Vec<&'static str>, path: PathBuf) {
        if self.exporting.swap(true, Ordering::AcqRel) {
            self.say(Told::Said(
                "an export is being written: one at a time".into(),
            ));
            return;
        }
        let (tell, busy) = (self.tell.clone(), self.exporting.clone());
        let spawned = std::thread::Builder::new()
            .name("export".into())
            .spawn(move || {
                yields();
                let said = export(tune.as_ref(), &muted, &path)
                    .unwrap_or_else(|e| format!("export failed: {e}"));
                busy.store(false, Ordering::Release);
                let _ = tell.send(Told::Said(said));
            });
        if spawned.is_err() {
            self.exporting.store(false, Ordering::Release);
            self.say(Told::Said("export: no thread to render on".into()));
        }
    }

    /// A song written: landed if it is still wanted, kept if it is the
    /// successor still wanted, else dropped.
    fn finished(&mut self, d: Done) {
        let written = match d.written {
            Ok(w) => w,
            Err(e) => {
                let what = format!("{} {}", d.tune.genre().name(), d.tune.seed());
                self.say(Told::Said(format!("{what}: {e}")));
                if self.wanted.is_some_and(|w| w.0 == d.rev) {
                    self.wanted = None;
                }
                return;
            }
        };
        match d.purpose {
            // (The successor, asked for while it was being written.)
            Purpose::Next if self.wanted == Some((d.rev, true)) => {
                self.wanted = None;
                self.writing_next = None;
                let at = self.next_bar();
                self.land(d.tune, written, true, at);
            }
            Purpose::Next if self.revs.next.load(Ordering::Acquire) == d.rev => {
                self.writing_next = None;
                self.next = Some((d.tune, written));
            }
            Purpose::Asked { fresh } if self.wanted.is_some_and(|w| w.0 == d.rev) => {
                self.wanted = None;
                let at = self.next_bar();
                self.land(d.tune, written, fresh, at);
            }
            // (A later ask replaced it.)
            _ => {}
        }
    }

    /// `written` landed at engine frame `at` (or the soonest after): from its
    /// start (`fresh`), or as the song playing changed; then its successor
    /// written. Paused, it is held until play.
    fn land(&mut self, tune: Box<dyn Tune>, written: Written, fresh: bool, at: u64) {
        if self.playing.is_some() && self.paused() {
            self.say(Told::Busy(format!(
                "ready: {} {} (space plays it)",
                tune.genre().name(),
                tune.seed()
            )));
            self.pending = Some((tune, written, fresh));
            return;
        }
        let mut at = at.max(self.soon());
        let view = Arc::new(written.sheet);
        let latency = written.song.latency() as i64;
        let fpb = view.frames_per_bar().max(1.0);
        let length = (view.bars * fpb).round() as i64;
        // How it lands: from its start, continued, or sought: at another
        // tempo, to the new song's section where the old one's next section
        // begins, if that is near (its downbeat whole), else to its bar.
        let mut whole = false;
        let into = match (&self.playing, fresh) {
            (Some(p), false) => {
                let same = (p.view.bpm - view.bpm).abs() < 1e-9;
                let old = p.view.frames_per_bar().max(1.0);
                let bar = ((at as i64 - p.origin) as f64 / old).round().max(0.0);
                let section = (p.view.sections.iter().enumerate())
                    .find(|(_, s)| s.from >= bar && s.from - bar <= SECTION_WAIT)
                    .and_then(|(k, s)| Some((s.from, view.sections.get(k)?)));
                if same {
                    Landing::Continue
                } else if let Some((from, to)) = section {
                    at = (p.origin + (from * old).round() as i64).max(at as i64) as u64;
                    whole = true;
                    self.say(Told::Said(format!(
                        "at {:.0} bpm from the {} (bar {:.0})",
                        view.bpm,
                        to.name,
                        to.from + 1.0
                    )));
                    Landing::Seek((to.from * fpb).round() as u64)
                } else if bar < view.bars.floor() {
                    Landing::Seek((bar * fpb).round() as u64)
                } else {
                    Landing::Seek(0)
                }
            }
            _ => Landing::Seek(0),
        };
        if let Err(why) = self.send(&written.song, at, into) {
            self.say(Told::Said(format!("the engine refused the song: {why:?}")));
            return;
        }
        self.last_at = at;
        let origin = match (&self.playing, into) {
            (Some(p), Landing::Continue) => p.origin,
            (_, Landing::Seek(to)) => at as i64 - to as i64,
            (None, Landing::Continue) => at as i64,
        };
        if let Landing::Seek(_) = into {
            self.stats.duck(at, whole);
        }
        // (Heard: remembered by the dealer, as dealt or as asked for.)
        if fresh && let Ok(mut d) = self.deal.lock() {
            let dealt = (self.dealt.as_ref()).is_some_and(|t| t.identity() == tune.identity());
            d.heard(
                crate::deal::Drawn::of(tune.genre(), tune.seed(), view.bpm, &view.drawn),
                dealt,
            );
        }
        let next = self.deal_after(tune.as_ref());
        self.dealt = Some(next.copy());
        // (Kept: the song now, and the other song it replaced.)
        let old = self
            .current
            .replace((tune.copy(), written.song, view.clone()));
        if let (Landing::Seek(_), Some(o)) = (into, old)
            && o.0.identity() != tune.identity()
        {
            self.prev = Some(o);
        }
        self.playing = Some(Playing {
            view: view.clone(),
            origin,
            end: origin + latency + length,
            starved: false,
        });
        self.say(Told::Landing {
            tune,
            view,
            at,
            zero: origin + latency,
        });
        // Its successor, made ahead (one: any other being made is dropped).
        self.next = None;
        let id = next.identity();
        let rev = self.write(Purpose::Next, next);
        self.writing_next = Some((rev, id));
    }

    /// At the song's end, its successor: landed so its bar 0 is heard
    /// [`TAIL`] after the last bar of this one ends, its ending rung out.
    fn keep_going(&mut self) {
        let Some(p) = &self.playing else { return };
        let now = self.stats.frame() as i64;
        let ahead = (AHEAD * f64::from(self.rate)) as i64;
        if now + ahead < p.end || self.wanted.is_some() || self.pending.is_some() {
            return;
        }
        let end = p.end + (TAIL * f64::from(self.rate)) as i64;
        match self.next.take() {
            // (Its own lookahead taken off.)
            Some((t, w)) => {
                let at = (end - w.song.latency() as i64).max(0) as u64;
                self.land(t, w, true, at);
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

/// `tune` rendered whole (and two seconds after, for its tails) at full
/// level, the parts named in `muted` left out, to a WAV file at `path` (or,
/// if that is taken, the first `-2`, `-3`... beside it that is not):
/// written to a `.part` file first and named when whole, so an export cut
/// short leaves no file under the name. The song's value (the flags that
/// play it again) is written beside it, under its name with `.txt`.
fn export(tune: &dyn Tune, muted: &[&'static str], path: &Path) -> Result<String, String> {
    let w = tune.write(muted, false, &mut compose::pattern::lower::Tapes::default())?;
    let rate = w.song.rate();
    let late = w.song.latency() as usize;
    let frames = (w.sheet.bars * w.sheet.frames_per_bar()).round() as usize + 2 * rate as usize;
    let all = synth::mixer::render(&w.song, frames + late, 2).map_err(|e| format!("{e:?}"))?;
    let audio = all.get(2 * late..).unwrap_or(&[]);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let stem = path.with_extension("");
    let free = (1..1000)
        .map(|k| match k {
            1 => path.to_path_buf(),
            k => PathBuf::from(format!("{}-{k}.wav", stem.display())),
        })
        .find(|p| !p.exists())
        .ok_or("no free name for the export")?;
    let part = free.with_extension("wav.part");
    let wrote = synth::play::wav::Writer::create(&part).and_then(|mut out| {
        out.push(audio)?;
        out.finish()
    });
    if let Err(e) = wrote.and_then(|()| window::data::rename(&part, &free)) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{}: {e}", free.display()));
    }
    let value = free.with_extension("txt");
    let line = format!("{}\n", tune.identity());
    window::data::write_whole(&value, line.as_bytes())
        .map_err(|e| format!("{}: {e}", value.display()))?;
    let note = if muted.is_empty() {
        String::new()
    } else {
        format!(", without {}", muted.join(", "))
    };
    Ok(format!(
        "exported {} (the whole song at full level{note})",
        free.display()
    ))
}
