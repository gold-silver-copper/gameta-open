//! One output per process: every deck of music, every sound effect and every
//! game synth goes out through one [`Out`].
//!
//! Two threads do the work, and the rule between them is what keeps the
//! sound from dropping out:
//! - **The audio callback** (cpal's real-time thread) owns a mixer: the music
//!   frames, read from a lock-free ring; up to [`VOICES`] effect voices
//!   ([`Clip`] + [`Hear`]); up to [`SOURCES`] game synths ([`Source`]); the
//!   master volume. It takes no lock, allocates nothing and frees nothing.
//!   Sounds and synths reach it through a bounded queue, at most [`DRAIN`]
//!   a callback (one that finds the queue full is refused, and its sender
//!   told); the volumes are numbers it reads, so one set is never lost;
//!   what it lets go of (a finished clip, a removed synth) goes back
//!   through a bounded ring and is dropped on the music thread.
//! - **The music thread** renders every attached deck ([`Render`]) ahead
//!   into that ring. fusion's player allocates as notes start and frees the
//!   song it swaps out, so music is never rendered on the callback. The
//!   music thread is also the one clock: while the device plays, the ring's
//!   room paces it; while there is no device (muted, none, lost and being
//!   opened again, or failed for good) it runs the decks at real time in
//!   silence, so music-driven games never freeze.
//!   It is an ordinary thread that sleeps between chunks, so the system
//!   may run it late or on a slow processor: how it kept time is counted,
//!   device or none ([`Out::late`]).
//!
//! A game holds its music as a [`Music`] (the deck behind a lock shared with
//! the music thread only) and reaches it with [`Music::with`]. Dropping the
//! `Music` detaches its deck. [`Out::manual`] has no threads at all: each
//! [`Out::advance`] renders every deck and runs the callback's own mixer
//! over them (effects, synths, volumes, the curve), for tests and headless
//! runs: what it gives is what the device would have been given.

use crate::play::SR;
use crate::play::device::{Output, State};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;
use web_time::Instant;

/// Effect voices sounding at once; a sound past them takes the quietest one's place.
pub const VOICES: usize = 48;
/// Game synths running at once; one past them is dropped.
pub const SOURCES: usize = 16;
/// Frames of effects mixed at a time on their own bus: what a callback asks
/// for beyond it is mixed a piece at a time.
const EFFECTS: usize = 1024;
/// How loud the effects are (their peak, either ear) where the music has
/// gone all the way down its duck ([`Out::duck`]): half of full scale.
const DUCKED_AT: f32 = 0.5;
/// How fast the music goes down under effects that start (about 5 ms) and
/// comes back after them (about 250 ms), as a share per frame.
const DUCK_IN: f32 = 1.0 / (0.005 * SR);
const DUCK_OUT: f32 = 1.0 / (0.25 * SR);
/// Commands taken in per audio callback, at most.
pub const DRAIN: usize = 64;
/// Commands waiting at most; past that a command is refused.
const QUEUE: usize = 256;
/// Things let go of by the callback, waiting to be dropped: room for every
/// voice and synth, and every command one callback takes in.
const TRASH: usize = VOICES + SOURCES + DRAIN;
/// Music frames rendered ahead of the device (46 ms): fusion's player now
/// and then takes 10-16 ms to render a chunk of 6 ms (a song swapped in, a
/// burst of notes starting), and the lead rides that out.
const LEAD: usize = 2048;
/// Music frames rendered at a time.
const CHUNK: usize = 256;
/// Music frames the ring has room for: more than a device asks for at
/// once (the resampler's most is `1 << 15` source frames), so that a
/// device with a long buffer is not given a gap in every one. It is
/// filled only as far as [`lead`] says.
const RING: usize = (1 << 15) + 2 * CHUNK;

/// Music frames rendered ahead of a device whose callbacks have asked for
/// as many as `wanted` at once: [`LEAD`] where they ask for no more than
/// `LEAD - CHUNK` (1,792: the 512 and 1,024 frames most devices take),
/// and a chunk more than it asks for where that is more (the ring is
/// filled in whole chunks, so a chunk less than this is sure to be
/// there): 2,304 for a device that takes 2,048, 6 ms more than before.
fn lead(wanted: usize) -> usize {
    let whole = (wanted.min(RING) + CHUNK).next_multiple_of(CHUNK);
    whole.clamp(LEAD, RING)
}
/// How often the music thread looks at the ring.
const NAP: Duration = Duration::from_millis(2);
/// How far behind the time a chunk of music may be and still be in time
/// ([`Late`]): half the lead, 23 ms. It is one fixed deadline, not what
/// any one device would have heard: a device is given the music [`LEAD`]
/// frames ahead, so one that takes 512 frames at once runs short only
/// when the music is 35 ms behind, and one that takes 2,048 already at 6.
const SLACK: f64 = (LEAD / 2) as f64 / SR as f64;
/// The most the real-time clock catches up in one go, after a stall.
const CATCH_UP: f64 = 0.25;

/// Something the music thread plays: fills interleaved stereo at [`SR`].
pub trait Render: Send {
    fn render(&mut self, out: &mut [f32]);
}

/// An engine shared between what plays it and a window that edits it: a
/// window keeps one handle, the deck (or a mixer that renders several
/// engines on one deck) the other, and each renders under the lock.
impl<T: Render> Render for Arc<Mutex<T>> {
    fn render(&mut self, out: &mut [f32]) {
        if let Ok(mut t) = self.lock() {
            t.render(out);
        }
    }
}

/// A game's own synth, run on the audio callback: it adds its sound
/// (interleaved stereo at [`SR`]) to `out`. It must not lock, allocate or
/// free; it takes its settings from [`Knob`]s.
pub trait Source: Send {
    fn add(&mut self, out: &mut [f32]);
}

/// A number the game sets and a [`Source`] reads, without waiting. It is
/// always a number: what is not one (NaN, an infinity) is not taken, and the
/// last number said holds, so a synth gliding toward it never turns to NaN.
///
/// For events the game [`Knob::add`]s (blows that add up) or
/// [`Knob::raise`]s (an impact heard as its hardest) and the synth
/// [`Knob::take`]s: an event given while the synth takes is never lost.
#[derive(Clone, Debug, Default)]
pub struct Knob(Arc<AtomicU32>);

impl Knob {
    /// A knob at `value`, or at 0 when `value` is not a number.
    pub fn new(value: f32) -> Knob {
        let value = if value.is_finite() { value } else { 0.0 };
        Knob(Arc::new(AtomicU32::new(value.to_bits())))
    }

    pub fn set(&self, value: f32) {
        if value.is_finite() {
            self.0.store(value.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    /// Adds `event` (a number above zero; anything else is not taken) to
    /// what the synth has yet to take. The game's side: it may retry, never
    /// the synth's.
    pub fn add(&self, event: f32) {
        if !(event.is_finite() && event > 0.0) {
            return;
        }
        let _ = self
            .0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
                let sum = f32::from_bits(bits) + event;
                sum.is_finite().then(|| sum.to_bits())
            });
    }

    /// Raises what the synth has yet to take to `impact` (a number above
    /// zero; anything else is not taken) when that is more: for an impact
    /// speed felt over several steps, heard as its hardest, not their sum.
    pub fn raise(&self, impact: f32) {
        if !(impact.is_finite() && impact > 0.0) {
            return;
        }
        let _ = self
            .0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
                (impact > f32::from_bits(bits)).then(|| impact.to_bits())
            });
    }

    /// What has been added (or raised to) since the last take, leaving 0,
    /// in one step.
    pub fn take(&self) -> f32 {
        f32::from_bits(self.0.swap(0, Ordering::Relaxed))
    }
}

/// A sound to play as an effect: mono samples at [`SR`], shared.
#[derive(Clone, Debug)]
pub struct Clip(Arc<[f32]>);

impl Clip {
    pub fn new(samples: Vec<f32>) -> Clip {
        Clip(samples.into())
    }

    /// `seconds` of `f(t)`, `t` in seconds.
    pub fn render(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Clip {
        let n = (seconds.max(0.0) * SR) as usize;
        Clip::new((0..n).map(|i| f(i as f32 / SR)).collect())
    }

    pub fn seconds(&self) -> f32 {
        self.0.len() as f32 / SR
    }
}

/// How an effect is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hear {
    /// Loudness, 1 as rendered.
    pub gain: f32,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Playback rate: 2 an octave up.
    pub pitch: f32,
    /// Seconds before it starts.
    pub delay: f32,
}

impl Default for Hear {
    fn default() -> Hear {
        Hear {
            gain: 1.0,
            pan: 0.0,
            pitch: 1.0,
            delay: 0.0,
        }
    }
}

enum Command {
    Play(Clip, Hear),
    /// A synth, the flag its [`Sound`] raises to take it off, and whether
    /// it is heard as part of the music ([`Out::add_music`]).
    Add(Box<dyn Source>, Arc<AtomicBool>, bool),
}

/// What the callback lets go of, dropped on the music thread.
#[expect(dead_code, reason = "held only to be dropped off the callback")]
enum Trash {
    Clip(Clip),
    Source(Box<dyn Source>, Arc<AtomicBool>),
}

struct Voice {
    clip: Clip,
    /// Where in the clip (in samples), and how far a frame moves it.
    at: f64,
    step: f64,
    /// Frames still to wait before it starts.
    wait: usize,
    left: f32,
    right: f32,
}

impl Voice {
    fn new(clip: Clip, hear: Hear) -> Voice {
        let (gl, gr) = dsp::equal_power(hear.pan);
        Voice {
            clip,
            at: 0.0,
            step: f64::from(hear.pitch.max(0.0)),
            wait: (hear.delay.max(0.0) * SR) as usize,
            left: hear.gain * gl,
            right: hear.gain * gr,
        }
    }

    /// Adds its sound to `out`; false once it has played to the end.
    fn add(&mut self, out: &mut [f32]) -> bool {
        let samples = &self.clip.0;
        for [l, r] in out.as_chunks_mut::<2>().0 {
            if self.wait > 0 {
                self.wait -= 1;
                continue;
            }
            let i = self.at as usize;
            let Some(&a) = samples.get(i) else {
                return false;
            };
            let b = samples.get(i + 1).copied().unwrap_or(0.0);
            let s = a + (b - a) * (self.at - i as f64) as f32;
            *l += s * self.left;
            *r += s * self.right;
            self.at += self.step;
        }
        self.step > 0.0 || self.wait > 0
    }
}

/// The output's curve, applied to every sample of the mix on its way to
/// the device: `x` kept under full scale, gently past 0.7, so several loud
/// sounds at once (a volley of gunshots) press into the top instead of
/// clipping. A mix made offline is as the device plays it once it has
/// been through this.
pub fn soft(x: f32) -> f32 {
    const KNEE: f32 = 0.7;
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        x.signum() * (KNEE + (1.0 - KNEE) * (1.0 - (-(a - KNEE) / (1.0 - KNEE)).exp()))
    }
}

/// Applies the device's stateless full-volume output transfer to one sample:
/// [`soft`] followed by replacing any non-finite sample with `0.0`.
#[inline]
fn soften_sample(x: f32) -> f32 {
    let y = soft(x);
    if y.is_finite() { y } else { 0.0 }
}

/// Applies the device's stateless full-volume output transfer in place:
/// [`soft`] followed by replacing any non-finite sample with `0.0` (matching
/// the audio callback's output stage).
pub fn soften(samples: &mut [f32]) {
    for s in samples {
        *s = soften_sample(*s);
    }
}

/// Counts the callback publishes.
#[derive(Default)]
struct Stats {
    voices: AtomicUsize,
    sources: AtomicUsize,
    /// Callbacks that found less music in the ring than they needed, once
    /// the music thread had started.
    underruns: AtomicUsize,
    primed: AtomicBool,
    /// The most music frames a callback of this stream has asked for at
    /// once ([`Most`]): what the music thread keeps ready ([`lead`]).
    wanted: AtomicUsize,
    /// Music frames played in the one logical frame domain (monotonic across
    /// normal playback, silence and reopen); when the last callback ran
    /// (nanoseconds from `epoch`) and how many frames it took. The three
    /// change together: `seq` is odd while the callback writes them, and a
    /// reader that saw it change reads them again.
    played: AtomicU64,
    called: AtomicU64,
    asked: AtomicU64,
    seq: AtomicU64,
    /// Ring frames pushed before a silent/reopening gap: the callback discards
    /// any ring frames under this count on resume so stale audio is not played.
    stale_ring: AtomicU64,
    /// Highest logical frame rendered during silence: keeps `played` and
    /// `Clock::now()` monotonic and `Music::lag()` bounded across reopen.
    silent_at: AtomicU64,
    epoch: Option<Instant>,
}

/// What [`Late`] is made of, all of one moment: the audio callback never
/// touches it, so it is kept under a lock ([`Inner::acct`]) that its one
/// writer (the music thread; on a manual output whoever advances it) and
/// its readers ([`Out::late`]) hold for a few numbers at a time, and each
/// reads the time it judges by while holding it ([`Inner::account`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Acct {
    /// Chunks finished late with no device.
    late: u64,
    /// The silent clock, if it runs: when it began (seconds), frames
    /// finished by it.
    clock: Option<(f64, u64)>,
    /// The longest time behind, wake delay and render, in nanoseconds.
    behind: u64,
    wake: u64,
    render: u64,
}

impl Acct {
    /// The silent clock begins at `at`, nothing finished by it.
    fn begin(&mut self, at: f64) {
        self.clock = Some((at, 0));
    }

    /// A chunk of music begun at `from` is finished at `end`: how long it
    /// took and, with no device playing, how far behind its time that is,
    /// and whether late.
    fn chunk(&mut self, end: f64, from: f64) {
        self.render = self.render.max(nanos(end - from));
        if let Some((since, done)) = self.clock {
            self.behind = self.behind(Some(end));
            let late = is_late(end, deadline_of(since, done));
            self.late = self.late.saturating_add(u64::from(late));
            self.clock = Some((since, done.saturating_add(CHUNK as u64)));
        }
    }

    /// The silent clock ends at `end` (a device plays): what it still owed
    /// will not be rendered by it, and is counted as a reading at `end`
    /// counts it.
    fn retire(&mut self, end: f64) {
        let end = Some(end);
        (self.late, self.behind, self.clock) = (self.chunks(end), self.behind(end), None);
    }

    /// The late chunks at `now` (the silent clock's time; a manual output
    /// has none): those finished late, and those the silent clock has not
    /// finished that are past their deadline. The one reckoning: a reading
    /// is this, and so is what an ended clock leaves ([`Acct::retire`]).
    fn chunks(&self, now: Option<f64>) -> u64 {
        let owed = now.zip(self.clock).map_or(0, |(now, (since, done))| {
            chunks_late(now, |j| {
                deadline_of(since, done.saturating_add(j.saturating_mul(CHUNK as u64)))
            })
        });
        self.late.saturating_add(owed)
    }

    /// The furthest behind by `now`: so far, or the next chunk owed.
    fn behind(&self, now: Option<f64>) -> u64 {
        let owed = now
            .zip(self.clock)
            .map_or(0, |(now, (since, done))| nanos(now - due_of(since, done)));
        self.behind.max(owed)
    }

    fn late(&self, now: Option<f64>) -> Late {
        Late {
            chunks: self.chunks(now),
            wake: Duration::from_nanos(self.wake),
            render: Duration::from_nanos(self.render),
            behind: Duration::from_nanos(self.behind(now)),
        }
    }
}

/// How the music kept time since the output began ([`Out::late`]).
///
/// Whether `chunks` is 0 is the verdict, and `behind` is the size of it.
/// `chunks` only grows, so a run that leaves its warming up out subtracts
/// a reading taken after it; the three times are the longest so far and
/// cannot be told apart that way. The four are of one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Late {
    /// Chunks of music (256 frames, 5.8 ms) that were more than 23 ms
    /// behind the time while no device played, each counted once: those
    /// finished that late, and those owed by now and not yet finished (the
    /// music thread held in a deck, waiting for a deck's lock, or not
    /// run), counted from the moment they pass that deadline; one at its
    /// deadline is in time. Every chunk of the music thread is counted,
    /// with a deck attached or none, so an output kept from running while
    /// a game loads has a count before its music begins: subtract a
    /// reading. It is a fixed deadline, not a device's gaps: what a device
    /// ran short of, [`Out::underruns`] counts, and while one plays
    /// nothing is counted here.
    ///
    /// The music thread keeps this time, from its first pass with no
    /// device on: one that has never run has counted nothing (a run that
    /// must know checks that its music moved, too). It is also the one to
    /// say that a device went or came: held up while a device is lost,
    /// the time it was held is not counted; held up across a device's
    /// return, its chunks are counted late until it runs again.
    ///
    /// On a manual output, which has no time of its own, a chunk (as much
    /// as it was told to advance by, 256 frames at most) is late when
    /// rendering alone has put the music more than 23 ms behind the time
    /// it plays for: a deficit of rendering, blind to how late its owner
    /// called. One that keeps time itself keeps its own deadlines too.
    pub chunks: u64,
    /// The longest the music thread slept past the 2 ms it asked for,
    /// over the wakes that found a chunk due, a device playing or none
    /// (`chunks` and `behind` are of the time with none); always 0 on a
    /// manual output, which has no thread.
    pub wake: Duration,
    /// The longest one chunk took to render, every deck and the wait for
    /// each deck's lock counted, a device playing or none; a render that
    /// has not returned is not in it yet.
    pub render: Duration,
    /// The furthest behind the time the music has been while no device
    /// played: a chunk when it was finished, or the next one owed as this
    /// was read. On a manual output, the deficit of rendering.
    pub behind: Duration,
}

/// When the chunk after `frames` of a silent clock begun at `since` is due.
fn due_of(since: f64, frames: u64) -> f64 {
    since + (frames + CHUNK as u64) as f64 / f64::from(SR)
}

/// The last moment the chunk after `frames` of a silent clock begun at
/// `since` is in time: [`SLACK`] past when it is due, as one sum, so that
/// it is a moment a clock can be at.
fn deadline_of(since: f64, frames: u64) -> f64 {
    since + (frames + (CHUNK + LEAD / 2) as u64) as f64 / f64::from(SR)
}

/// Whether a chunk with that `deadline` is late at `now`: past it. One at
/// its deadline is in time.
fn is_late(now: f64, deadline: f64) -> bool {
    now > deadline
}

/// How many of the chunks owed, the `j`th of them with the deadline
/// `deadline(j)` (each a chunk's time after the one before), are late at
/// `now`: about so many by the time passed, then exactly, each by the
/// test a finished chunk is put to ([`is_late`]).
fn chunks_late(now: f64, deadline: impl Fn(u64) -> f64) -> u64 {
    let over = now - deadline(0);
    let mut late = if over > 0.0 {
        (over * f64::from(SR) / CHUNK as f64).ceil() as u64
    } else {
        0
    };
    // (Rounding puts the guess a chunk off at most.)
    for _ in 0..4 {
        if late > 0 && !is_late(now, deadline(late - 1)) {
            late -= 1;
        } else if is_late(now, deadline(late)) {
            late = late.saturating_add(1);
        } else {
            break;
        }
    }
    late
}

/// `secs` in whole nanoseconds; what is no time (negative, NaN) is none.
fn nanos(secs: f64) -> u64 {
    (secs.max(0.0) * 1e9) as u64
}

/// Tries at reading [`Stats`]' three counts as one callback left them; the
/// callback holds them for a few stores, so the first try nearly always does.
const READS: usize = 1 << 16;

impl Stats {
    fn new() -> Stats {
        Stats {
            epoch: Some(Instant::now()),
            ..Stats::default()
        }
    }

    fn nanos(&self) -> u64 {
        self.epoch.map_or(0, |e| {
            u64::try_from(e.elapsed().as_nanos()).unwrap_or(u64::MAX)
        })
    }

    /// The callback took `frames` of music, with `floor` as the minimum
    /// logical frame domain published by silent mode: what it tells the
    /// readers, all at once. Gives the logical frame played before them.
    fn took(&self, frames: u64, floor: u64) -> u64 {
        let seq = self.seq.load(Ordering::Relaxed);
        self.seq.store(seq.wrapping_add(1), Ordering::Relaxed);
        std::sync::atomic::fence(Ordering::Release);
        self.called.store(self.nanos(), Ordering::Relaxed);
        self.asked.store(frames, Ordering::Relaxed);
        let before = self.played.load(Ordering::Relaxed).max(floor);
        self.played.store(before + frames, Ordering::Release);
        self.seq.store(seq.wrapping_add(2), Ordering::Release);
        before
    }

    /// Music frames heard by now: those taken up to the last callback, and
    /// as much of what it took as has played since, floored by `silent_at`
    /// so reopening before the first callback does not report outage lag.
    /// None only if the callback was writing at every one of [`READS`] tries.
    fn heard(&self) -> Option<f64> {
        for _ in 0..READS {
            let seq = self.seq.load(Ordering::Acquire);
            let played = self.played.load(Ordering::Relaxed) as f64;
            let asked = self.asked.load(Ordering::Relaxed) as f64;
            let called = self.called.load(Ordering::Relaxed);
            std::sync::atomic::fence(Ordering::Acquire);
            if seq.is_multiple_of(2) && self.seq.load(Ordering::Relaxed) == seq {
                let since = self.nanos().saturating_sub(called) as f64 * 1e-9;
                let floor = self.silent_at.load(Ordering::Acquire) as f64;
                return Some((played - asked + (since * f64::from(SR)).min(asked)).max(floor));
            }
            std::hint::spin_loop();
        }
        None
    }
}

/// The volumes the game sets and the callback reads: the master's, the
/// music's own, and how far the music goes down under the effects.
#[derive(Clone)]
struct Levels {
    volume: Knob,
    music: Knob,
    duck: Knob,
}

impl Levels {
    fn new() -> Levels {
        Levels {
            volume: Knob::new(1.0),
            music: Knob::new(1.0),
            duck: Knob::new(0.0),
        }
    }
}

/// The callback's own state: nothing here is shared or locked.
struct Mixer {
    commands: Consumer<Command>,
    trash: Producer<Trash>,
    voices: [Option<Voice>; VOICES],
    /// The synths, each with its flag and whether it is the music's.
    sources: Vec<(Box<dyn Source>, Arc<AtomicBool>, bool)>,
    /// The master volume and the music's own, as they are, and where the
    /// game last set them.
    volume: f32,
    music: f32,
    levels: Levels,
    /// The effects' own bus, and how loud they are heard now (a follower
    /// of their peak).
    effects: Vec<f32>,
    heard: f32,
    stats: Arc<Stats>,
}

impl Mixer {
    fn new(commands: Consumer<Command>, trash: Producer<Trash>, stats: Arc<Stats>) -> Mixer {
        Mixer {
            commands,
            trash,
            voices: std::array::from_fn(|_| None),
            sources: Vec::with_capacity(SOURCES),
            volume: 1.0,
            music: 1.0,
            levels: Levels::new(),
            effects: vec![0.0; EFFECTS * 2],
            heard: 0.0,
            stats,
        }
    }

    /// Fills `out` (interleaved stereo): the music `music` writes and the
    /// synths heard as part of it, at the music's volume; then the voices
    /// and the other synths on their own bus, the music going down under
    /// them as far as the duck says; all at the master volume.
    fn fill(&mut self, out: &mut [f32], music: impl FnOnce(&mut [f32])) {
        music(out);
        self.drain();
        self.synths(out, true);
        let (target, music_target) = (self.levels.volume.get(), self.levels.music.get());
        for frame in out.as_chunks_mut::<2>().0 {
            self.music += (music_target - self.music) * (1.0 / 441.0);
            for s in frame {
                *s *= self.music;
            }
        }
        let depth = self.levels.duck.get().clamp(0.0, 1.0);
        let mut effects = std::mem::take(&mut self.effects);
        for piece in out.chunks_mut(EFFECTS * 2) {
            let bus = effects.get_mut(..piece.len()).unwrap_or_default();
            bus.fill(0.0);
            self.add_effects(bus);
            let frames = piece.as_chunks_mut::<2>().0.iter_mut();
            for (frame, fx) in frames.zip(bus.as_chunks::<2>().0) {
                // (An effect that is no number ducks nothing.)
                let level = fx[0].abs().max(fx[1].abs());
                let level = if level.is_finite() { level } else { 0.0 };
                let rate = if level > self.heard {
                    DUCK_IN
                } else {
                    DUCK_OUT
                };
                self.heard += (level - self.heard) * rate;
                let under = 1.0 - depth * (self.heard / DUCKED_AT).min(1.0);
                for (s, e) in frame.iter_mut().zip(fx) {
                    *s = *s * under + e;
                }
            }
        }
        self.effects = effects;
        for frame in out.as_chunks_mut::<2>().0 {
            // A volume change glides over about 10 ms.
            self.volume += (target - self.volume) * (1.0 / 441.0);
            for s in frame {
                // Whatever a clip, a synth or a deck handed over, the device
                // gets a number: what is not one is silence.
                *s = soften_sample(*s * self.volume);
            }
        }
        let busy = self.voices.iter().filter(|v| v.is_some()).count();
        self.stats.voices.store(busy, Ordering::Relaxed);
        self.stats
            .sources
            .store(self.sources.len(), Ordering::Relaxed);
    }

    /// The voices and the synths that are not the music's, added to `bus`;
    /// a voice that has ended is handed back, as there is room.
    fn add_effects(&mut self, bus: &mut [f32]) {
        for slot in &mut self.voices {
            if let Some(v) = slot
                && !v.add(bus)
                && self.trash.slots() > 0
                && let Some(v) = slot.take()
            {
                retire(&mut self.trash, Trash::Clip(v.clip));
            }
        }
        self.synths(bus, false);
    }

    /// Runs the synths that are the music's (`music`) or the others into
    /// `out`; those taken off are handed back, as there is room.
    fn synths(&mut self, out: &mut [f32], music: bool) {
        let mut i = 0;
        while let Some((source, gone, of_music)) = self.sources.get_mut(i) {
            if *of_music != music {
                i += 1;
            } else if !gone.load(Ordering::Relaxed) {
                source.add(out);
                i += 1;
            } else if self.trash.slots() > 0 {
                let (source, gone, _) = self.sources.swap_remove(i);
                retire(&mut self.trash, Trash::Source(source, gone));
            } else {
                i += 1;
            }
        }
    }

    /// Takes in at most [`DRAIN`] commands, and only while whatever one of
    /// them lets go of has room to go.
    fn drain(&mut self) {
        for _ in 0..DRAIN {
            if self.trash.slots() == 0 {
                return;
            }
            let Ok(command) = self.commands.pop() else {
                return;
            };
            match command {
                Command::Play(clip, hear) => {
                    let voice = Voice::new(clip, hear);
                    let slot = match self.voices.iter().position(Option::is_none) {
                        Some(free) => free,
                        None => quietest(&self.voices),
                    };
                    if let Some(slot) = self.voices.get_mut(slot)
                        && let Some(old) = slot.replace(voice)
                    {
                        retire(&mut self.trash, Trash::Clip(old.clip));
                    }
                }
                Command::Add(source, gone, music) => {
                    if self.sources.len() < SOURCES && !gone.load(Ordering::Relaxed) {
                        self.sources.push((source, gone, music));
                    } else {
                        retire(&mut self.trash, Trash::Source(source, gone));
                    }
                }
            }
        }
    }
}

/// With every voice sounding, the one a new sound takes the place of: the
/// quietest, and of those as quiet the one furthest through its clip.
fn quietest(voices: &[Option<Voice>]) -> usize {
    // (Every slot is sounding when this is asked; an empty one would go first.)
    let key = |v: &Option<Voice>| {
        v.as_ref().map_or((0.0, 1.0), |v| {
            let level = v.left.abs().max(v.right.abs());
            (level, v.at / v.clip.0.len().max(1) as f64)
        })
    };
    let quieter = |a: &Option<Voice>, b: &Option<Voice>| {
        let ((la, ta), (lb, tb)) = (key(a), key(b));
        la.total_cmp(&lb).then(tb.total_cmp(&ta))
    };
    voices
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| quieter(a, b))
        .map_or(0, |(i, _)| i)
}

/// Hands `t` to the music thread to drop. The callers check for room
/// first; were there none, it is leaked rather than freed here.
fn retire(trash: &mut Producer<Trash>, t: Trash) {
    if let Err(rtrb::PushError::Full(t)) = trash.push(t) {
        std::mem::forget(t);
    }
}

/// A deck the music thread plays, and the ring position (in frames) where
/// the last chunk it rendered ends: set under the deck's lock, so that read
/// under the same lock it matches the deck's own position.
#[derive(Clone)]
struct Track {
    id: u64,
    deck: Arc<Mutex<dyn Render>>,
    upto: Arc<AtomicU64>,
}

/// A manual output's mixer, run by [`Out::advance`] as the callback runs
/// it, and the ring it hands what it lets go of to.
struct Manual {
    mixer: Mixer,
    trash: Consumer<Trash>,
    /// Seconds the decks' rendering alone has put the music behind the
    /// time it plays for ([`Out::late`]).
    behind: f64,
}

/// What an output is, and what only that kind of output has.
enum Mode {
    /// A device was opened: its callback runs the mixer, and the music
    /// thread renders ahead of it.
    Live {
        output: Output,
        /// To the callback's mixer.
        commands: Mutex<Producer<Command>>,
        /// Tells the callback to stop, once the last handle is gone.
        stop: Arc<AtomicBool>,
        /// The time the music thread keeps while the device is away.
        now: Now,
    },
    /// Nothing to hear, so no mixer and no ring: the music thread plays
    /// the decks at the time `now` keeps.
    Silent { now: Now },
    /// No threads and no time of its own: everything advances when the
    /// owner says ([`Out::advance`]), through this mixer.
    Manual {
        commands: Mutex<Producer<Command>>,
        /// (Boxed: the mixer holds every voice, and the others have none.)
        manual: Box<Mutex<Manual>>,
        /// Frames its decks have rendered, all told.
        advanced: AtomicU64,
    },
}

struct Inner {
    mode: Mode,
    /// The decks the music thread plays.
    tracks: Mutex<Vec<Track>>,
    /// The volumes, read by the callback.
    levels: Levels,
    stats: Arc<Stats>,
    /// How the music kept time ([`Out::late`]).
    acct: Mutex<Acct>,
    next: AtomicU64,
    /// Where the device and the decks are, in music frames.
    clock: crate::play::time::Clock,
}

impl Inner {
    fn new(
        mode: Mode,
        levels: Levels,
        stats: Arc<Stats>,
        clock: crate::play::time::Clock,
    ) -> Inner {
        Inner {
            mode,
            tracks: Mutex::new(Vec::new()),
            levels,
            stats,
            acct: Mutex::default(),
            next: AtomicU64::new(0),
            clock,
        }
    }

    /// The accounting, under its lock: held for a few numbers at a time,
    /// never while a deck renders. (Whoever held it when it panicked left
    /// counts, which are read as they are.)
    fn acct(&self) -> MutexGuard<'_, Acct> {
        self.acct.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The accounting's writer changes it by `change`, judged by the time
    /// `now` gives when asked here, under the lock: no reading of what
    /// was there before has a later time than this, and none after it an
    /// earlier one. Gives that time.
    fn account(&self, now: &Now, change: impl FnOnce(&mut Acct, f64)) -> f64 {
        let mut acct = self.acct();
        let at = now();
        change(&mut acct, at);
        at
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        match &self.mode {
            Mode::Live { stop, .. } => stop.store(true, Ordering::Relaxed),
            Mode::Silent { .. } | Mode::Manual { .. } => {}
        }
        let short = self.stats.underruns.load(Ordering::Relaxed);
        if short > 0 {
            eprintln!("sound: the music fell behind the device {short} times (heard as gaps)");
        }
    }
}

/// The process's sound output, cheap to clone and hand to whoever makes
/// sound (a game that hosts others hands them its own).
#[derive(Clone)]
pub struct Out {
    inner: Arc<Inner>,
}

impl Out {
    /// The system's output, or with `GAMETA_MUTE` set or no device, decks
    /// played in silence at real time.
    pub fn start() -> Out {
        if std::env::var_os("GAMETA_MUTE").is_some() {
            return Out::silent();
        }
        Out::threaded(|source, begun| crate::play::device::stream(SR as u32, source, begun))
    }

    /// No device: decks played in silence at real time, as with no device.
    pub fn silent() -> Out {
        Out::silent_at(real_time())
    }

    /// [`Out::silent`] with the music thread keeping time by `now`.
    fn silent_at(now: Now) -> Out {
        let mode = Mode::Silent {
            now: Arc::clone(&now),
        };
        let stats = Arc::new(Stats::new());
        let inner = Inner::new(mode, Levels::new(), stats, crate::play::time::Clock::new());
        Out::run(inner, None, now)
    }

    /// No device and no threads: each [`Out::advance`] renders what the
    /// device would have played. For tests and headless runs, which drive
    /// time themselves.
    pub fn manual() -> Out {
        let (commands, taken) = RingBuffer::new(QUEUE);
        let (thrown, trash) = RingBuffer::new(TRASH);
        let stats = Arc::new(Stats::new());
        let mixer = Mixer::new(taken, thrown, Arc::clone(&stats));
        let levels = mixer.levels.clone();
        let mode = Mode::Manual {
            commands: Mutex::new(commands),
            manual: Box::new(Mutex::new(Manual {
                mixer,
                trash,
                behind: 0.0,
            })),
            advanced: AtomicU64::new(0),
        };
        let inner = Inner::new(mode, levels, stats, crate::play::time::Clock::new());
        Out {
            inner: Arc::new(inner),
        }
    }

    /// An output whose audio callback `open` starts (giving `None` when
    /// nothing will play), and the music thread behind it.
    pub(crate) fn threaded(
        open: impl FnOnce(crate::play::device::Source, Arc<AtomicBool>) -> Option<Output>,
    ) -> Out {
        Out::threaded_at(open, real_time())
    }

    /// [`Out::threaded`] with the music thread keeping time, while nothing
    /// plays, by `now` (seconds from any fixed moment, never going back).
    fn threaded_at(
        open: impl FnOnce(crate::play::device::Source, Arc<AtomicBool>) -> Option<Output>,
        now: Now,
    ) -> Out {
        let (commands, taken) = RingBuffer::new(QUEUE);
        let (thrown, trash) = RingBuffer::new(TRASH);
        let (ahead, mut ring) = RingBuffer::new(RING * 2);
        let stats = Arc::new(Stats::new());
        let stop = Arc::new(AtomicBool::new(false));
        let clock = crate::play::time::Clock::new();
        let mut mixer = Mixer::new(taken, thrown, Arc::clone(&stats));
        let levels = mixer.levels.clone();
        let (halt, counts, told) = (Arc::clone(&stop), Arc::clone(&stats), clock.clone());
        let mut popped = 0u64;
        // The most frames a callback of this stream has asked for: a
        // device whose buffers are long now and then is kept ready for
        // the long ones for as long as its stream runs, and a stream that
        // begins (the device came back, perhaps another) says anew what
        // it asks for.
        let (mut most, begun) = (0usize, Arc::new(AtomicBool::new(false)));
        let begins = Arc::clone(&begun);
        let source: crate::play::device::Source = Box::new(move |out: &mut [f32]| {
            if halt.load(Ordering::Relaxed) {
                return false;
            }
            mixer.fill(out, |music| {
                // Discard any pre-outage frames still in the ring before
                // reading post-reopen audio (zero allocation, bounded by ring).
                let stale = counts.stale_ring.load(Ordering::Acquire);
                while popped < stale {
                    let want = ((stale - popped) as usize).min(music.len() / 2) * 2;
                    let Some(buf) = music.get_mut(..want) else {
                        break;
                    };
                    let (got, _) = ring.pop_partial_slice(buf);
                    if got.is_empty() {
                        break;
                    }
                    popped += got.len() as u64 / 2;
                }
                let asked = music.len() / 2;
                let (took, short) = ring.pop_partial_slice(music);
                // (Told once it has taken what there was: the music thread
                // fills up for the next buffer, not under this one.)
                if begun.swap(false, Ordering::AcqRel) {
                    most = 0;
                }
                most = most.max(asked);
                counts.wanted.store(most, Ordering::Relaxed);
                let took = took.len() as u64 / 2;
                popped += took;
                if !short.is_empty() && counts.primed.load(Ordering::Relaxed) {
                    counts.underruns.fetch_add(1, Ordering::Relaxed);
                }
                short.fill(0.0);
                // The synths that run after the music read where it is.
                // Load `silent_at` before re-loading `stale_ring` (Acquire
                // paired with Release `stale_ring` then `silent_at` in
                // `run_music`) so pre-outage frames popped before `stale_ring`
                // became visible never get counted on top of a newer `floor`.
                let floor = counts.silent_at.load(Ordering::Acquire);
                let stale_after = counts.stale_ring.load(Ordering::Acquire);
                let (effective_took, effective_floor) = if took > 0 && popped <= stale_after {
                    (took, 0)
                } else if popped > stale_after {
                    (took.min(popped - stale_after), floor)
                } else {
                    (0, floor)
                };
                told.advance_now(counts.took(effective_took, effective_floor));
            });
            true
        });
        let Some(output) = open(source, begins) else {
            // Nothing will play: the mixer went with the source, and the
            // ring and the queues go here.
            return Out::silent_at(now);
        };
        let feed = Feed {
            output: output.clone(),
            ring: ahead,
            trash,
        };
        let mode = Mode::Live {
            output,
            commands: Mutex::new(commands),
            stop,
            now: Arc::clone(&now),
        };
        Out::run(Inner::new(mode, levels, stats, clock), Some(feed), now)
    }

    /// The output of `inner`, and the music thread behind it: into `feed`
    /// while its device plays, at the time `now` keeps otherwise.
    fn run(inner: Inner, feed: Option<Feed>, now: Now) -> Out {
        let inner = Arc::new(inner);
        let weak = Arc::downgrade(&inner);
        work::again("music", run_music(weak, feed, now));
        Out { inner }
    }

    /// Made by [`Out::manual`]: decks advance only when told.
    pub fn is_manual(&self) -> bool {
        match &self.inner.mode {
            Mode::Manual { .. } => true,
            Mode::Live { .. } | Mode::Silent { .. } => false,
        }
    }

    /// On an [`Out::manual`]: the next `frames` as the device would be
    /// given them (interleaved stereo), [`Out::advance_into`] a new buffer.
    /// On a real output, whose threads keep time, nothing.
    pub fn advance(&self, frames: usize) -> Vec<f32> {
        if !self.is_manual() {
            return Vec::new();
        }
        let mut out = vec![0.0f32; frames * 2];
        self.advance_into(&mut out);
        out
    }

    /// On an [`Out::manual`]: fills `out` (interleaved stereo) with the next
    /// frames as the device would be given them: every deck rendered a
    /// chunk at a time, as the music thread renders them, then the
    /// callback's own mixer over them (the music's volume, effects, synths,
    /// the master volume and the curve). It allocates and frees nothing
    /// that the device's path would not. On a real output, nothing is done.
    pub fn advance_into(&self, out: &mut [f32]) {
        let (manual, advanced) = match &self.inner.mode {
            Mode::Manual {
                manual, advanced, ..
            } => (manual, advanced),
            Mode::Live { .. } | Mode::Silent { .. } => return,
        };
        let (Ok(mut m), Ok(tracks)) = (manual.lock(), self.inner.tracks.lock()) else {
            return;
        };
        let (mut music, mut one) = ([0.0f32; CHUNK * 2], [0.0f32; CHUNK * 2]);
        for chunk in out.chunks_mut(CHUNK * 2) {
            let frames = chunk.len() as u64 / 2;
            let at = advanced.fetch_add(frames, Ordering::Relaxed);
            self.inner.clock.tell_rendering(at);
            self.inner.clock.tell_now(at);
            let n = chunk.len();
            let (Some(music), Some(one)) = (music.get_mut(..n), one.get_mut(..n)) else {
                continue;
            };
            let from = self.inner.stats.nanos();
            mix_decks(&tracks, at, music, one);
            // No thread sleeps here, so the music is behind only by what
            // rendering it took beyond the time it plays for.
            let took = self.inner.stats.nanos().saturating_sub(from) as f64 * 1e-9;
            m.behind = (m.behind + took - frames as f64 / f64::from(SR)).max(0.0);
            {
                let mut acct = self.inner.acct();
                acct.render = acct.render.max(nanos(took));
                acct.behind = acct.behind.max(nanos(m.behind));
                acct.late = acct.late.saturating_add(u64::from(m.behind > SLACK));
            }
            m.mixer.fill(chunk, |o| o.copy_from_slice(music));
        }
        drop(tracks);
        while m.trash.pop().is_ok() {}
    }

    /// Sound is coming out of a device right now.
    pub fn audible(&self) -> bool {
        self.state() == Some(State::Playing)
    }

    /// The device's state; None when there is none (muted, no device, manual).
    pub fn state(&self) -> Option<State> {
        self.output().map(Output::state)
    }

    fn output(&self) -> Option<&Output> {
        match &self.inner.mode {
            Mode::Live { output, .. } => Some(output),
            Mode::Silent { .. } | Mode::Manual { .. } => None,
        }
    }

    /// Plays `render` from now on, beside whatever else plays.
    pub fn music<T: Render + 'static>(&self, render: T) -> Music<T> {
        let shared = Arc::new(Mutex::new(render));
        let id = self.inner.next.fetch_add(1, Ordering::Relaxed);
        let upto = Arc::new(AtomicU64::new(0));
        let deck: Arc<Mutex<dyn Render>> = shared.clone();
        if let Ok(mut tracks) = self.inner.tracks.lock() {
            tracks.push(Track {
                id,
                deck,
                upto: Arc::clone(&upto),
            });
        }
        Music {
            shared,
            id,
            upto,
            out: self.clone(),
        }
    }

    /// Sounds `clip` once as `hear` says (on a manual output, in its next
    /// [`Out::advance`]). False, and nothing is queued, when it won't be
    /// heard: the device isn't playing (so nothing piles up to burst out
    /// when it comes back), the queue is full, or one of `hear`'s numbers
    /// is not a number.
    pub fn play(&self, clip: &Clip, hear: Hear) -> bool {
        let Hear {
            gain,
            pan,
            pitch,
            delay,
        } = hear;
        let heard = match &self.inner.mode {
            Mode::Live { output, .. } => output.state() == State::Playing,
            Mode::Silent { .. } => false,
            Mode::Manual { .. } => true,
        };
        [gain, pan, pitch, delay].iter().all(|v| v.is_finite())
            && heard
            && self.send(Command::Play(clip.clone(), hear))
    }

    /// Runs `source` on the audio callback until the handle is dropped.
    /// Dropping it always takes the source off, queue full or not.
    pub fn add(&self, source: impl Source + 'static) -> Sound {
        self.add_as(Box::new(source), false)
    }

    /// As [`Out::add`], heard as part of the music: added to the decks'
    /// music before the music's volume ([`Out::music_volume`]), so it
    /// follows that volume. Still run on the callback, so what it plays is
    /// heard in the next buffer, not behind the music rendered ahead.
    pub fn add_music(&self, source: impl Source + 'static) -> Sound {
        self.add_as(Box::new(source), true)
    }

    fn add_as(&self, source: Box<dyn Source>, music: bool) -> Sound {
        let gone = Arc::new(AtomicBool::new(false));
        let terminal = matches!(self.state(), Some(State::Failed | State::Done));
        let sounding = !terminal && self.send(Command::Add(source, Arc::clone(&gone), music));
        Sound { gone, sounding }
    }

    /// Where the device and the decks are, in music frames: what a
    /// [`Source`] reads to place a sound on a deck's beat.
    pub fn clock(&self) -> crate::play::time::Clock {
        self.inner.clock.clone()
    }

    /// How long the device takes to play a callback's sound, as it last
    /// reported; None when it hasn't said (or there is none).
    pub fn latency(&self) -> Option<f32> {
        self.output()?.latency().map(|d| d.as_secs_f32())
    }

    /// The music frame being heard now, as [`crate::play::time::Clock`] counts
    /// them (the frame the device plays, between two callbacks by the time
    /// since the last), before the device's own latency ([`Out::latency`]):
    /// what a game keeps its own time by, so that what it does lands on
    /// what is heard. On a manual output, the frames its decks have been
    /// advanced by. None when nothing is heard (no device, or it is down).
    pub fn heard(&self) -> Option<f64> {
        match &self.inner.mode {
            Mode::Live { output, .. } if output.state() == State::Playing => {
                self.inner.stats.heard()
            }
            Mode::Live { .. } | Mode::Silent { .. } => None,
            Mode::Manual { advanced, .. } => Some(advanced.load(Ordering::Relaxed) as f64),
        }
    }

    /// The master volume, 1 as rendered; glides there. Never lost: it is
    /// a number the callback reads, not a command in its queue. A volume
    /// that is not a number is not taken: the last said holds.
    pub fn volume(&self, volume: f32) {
        if volume.is_finite() {
            self.inner.levels.volume.set(volume.max(0.0));
        }
    }

    /// The music's own volume, under the master's, 1 as rendered; glides
    /// there. Voices and synths are not touched by it. As [`Out::volume`],
    /// one that is not a number is not taken.
    pub fn music_volume(&self, volume: f32) {
        if volume.is_finite() {
            self.inner.levels.music.set(volume.max(0.0));
        }
    }

    /// How far the music goes down under the effects (clip voices and the
    /// synths not added as the music's): 0, not at all (as made), to 1,
    /// silent under effects as loud as half of full scale; between, down by
    /// that share at most, as the effects' level asks. It follows them in
    /// about 5 ms and comes back over about 250 ms. As [`Out::volume`], one
    /// that is not a number is not taken.
    pub fn duck(&self, depth: f32) {
        if depth.is_finite() {
            self.inner.levels.duck.set(depth.clamp(0.0, 1.0));
        }
    }

    /// Decks attached now.
    pub fn decks(&self) -> usize {
        self.inner.tracks.lock().map_or(0, |t| t.len())
    }

    /// Effect voices and synths sounding, as the callback last saw them.
    pub fn sounding(&self) -> (usize, usize) {
        let s = &self.inner.stats;
        (
            s.voices.load(Ordering::Relaxed),
            s.sources.load(Ordering::Relaxed),
        )
    }

    /// Callbacks that ran short of music since the start (the music thread
    /// fell behind).
    pub fn underruns(&self) -> usize {
        self.inner.stats.underruns.load(Ordering::Relaxed)
    }

    /// How the music kept time since the start ([`Late`]): what a run
    /// with no sound fails on, where [`Out::underruns`] cannot count (no
    /// device, muted, the device lost). It waits for no deck's lock nor
    /// for the music thread's rendering, only out the few numbers that
    /// thread writes down under the accounting's lock, and counts what
    /// the thread owes by now from the time itself, read under that lock,
    /// so music that is stuck is late too. Its count never goes down from
    /// one reading to the next. Not for the audio callback, nor for a
    /// thread the system prefers to the music thread: it may wait for
    /// that thread to be run.
    pub fn late(&self) -> Late {
        let acct = self.inner.acct();
        let now = match &self.inner.mode {
            Mode::Live { now, .. } | Mode::Silent { now } => Some(now()),
            Mode::Manual { .. } => None,
        };
        acct.late(now)
    }

    fn send(&self, command: Command) -> bool {
        let commands = match &self.inner.mode {
            Mode::Live { commands, .. } | Mode::Manual { commands, .. } => commands,
            Mode::Silent { .. } => return false,
        };
        // The game side's lock: several game threads may share one Out.
        commands.lock().is_ok_and(|mut c| c.push(command).is_ok())
    }

    fn detach(&self, id: u64) {
        // The deck is dropped here or on the music thread, never the callback.
        let gone = self.inner.tracks.lock().ok().and_then(|mut t| {
            let i = t.iter().position(|d| d.id == id)?;
            Some(t.swap_remove(i))
        });
        drop(gone);
    }
}

/// Whole chunks the decks are owed in silence, `secs` after it began with
/// `done` frames rendered since: the time passed, at most [`CATCH_UP`]
/// seconds of it at once (the rest is owed still).
fn chunks_owed(secs: f64, done: u64) -> u64 {
    let owed = secs * f64::from(SR) - done as f64;
    owed.min(CATCH_UP * f64::from(SR)).max(0.0) as u64 / CHUNK as u64
}

/// The time the music thread keeps while nothing plays: seconds from any
/// fixed moment. [`Out::late`] asks the same time.
type Now = Arc<dyn Fn() -> f64 + Send + Sync>;

/// The machine's own time, from now.
fn real_time() -> Now {
    let epoch = Instant::now();
    Arc::new(move || epoch.elapsed().as_secs_f64())
}

/// The next chunk of every deck in `decks`, which starts at the frame
/// `at`, added up in `mix`: each rendered into `one` under its lock, and
/// told there how far it has rendered.
fn mix_decks(decks: &[Track], at: u64, mix: &mut [f32], one: &mut [f32]) {
    mix.fill(0.0);
    for Track { deck, upto, .. } in decks {
        one.fill(0.0);
        if let Ok(mut d) = deck.lock() {
            d.render(one);
            upto.store(at + one.len() as u64 / 2, Ordering::Release);
        }
        for (m, s) in mix.iter_mut().zip(one.iter()) {
            *m += s;
        }
    }
}

/// The music thread's end of a device: whether it plays, the ring its
/// callback reads the music from, and what that callback let go of.
struct Feed {
    output: Output,
    ring: Producer<f32>,
    trash: Consumer<Trash>,
}

/// One pass of the music thread, made every [`NAP`] until it answers none
/// (the output is gone): renders the decks into `feed`'s ring while its
/// device plays, at the time `now` keeps in silence otherwise (no device,
/// or it is away); drops what the callback let go.
fn run_music(
    inner: Weak<Inner>,
    mut feed: Option<Feed>,
    now: Now,
) -> impl FnMut() -> Option<Duration> + Send {
    let mut decks: Vec<Track> = Vec::new();
    // Logical frames rendered across playback, silence and reopen (monotonic),
    // and physical frames pushed into the ring.
    let mut rendered = 0u64;
    let mut ring_pushed = 0u64;
    let (mut mix, mut one) = (vec![0.0f32; CHUNK * 2], vec![0.0f32; CHUNK * 2]);
    // The clock while nothing plays: since when, frames done.
    let mut clock: Option<(f64, u64)> = None;
    // When the last nap began.
    let mut napped: Option<f64> = None;
    move || {
        let woke = now();
        let Some(inner) = inner.upgrade() else {
            return None;
        };
        let mut playing = feed.as_mut().filter(|f| f.output.state() == State::Playing);
        let due = match &playing {
            Some(feed) => {
                if clock.take().is_some() {
                    // The silent clock ends, and what it still owed will
                    // not be rendered by it: counted here.
                    inner.account(&now, Acct::retire);
                }
                let ready = RING.saturating_sub(feed.ring.slots() / 2);
                let ahead = lead(inner.stats.wanted.load(Ordering::Relaxed));
                ahead.saturating_sub(ready) / CHUNK
            }
            None => {
                // Any frames already sitting in the ring belong to before the
                // outage: tell the callback to discard them on resume, and
                // publish `silent_at` immediately (even when `due == 0` on a
                // short outage) so `Stats::played` and `Clock::now()` never
                // lag behind `rendered` after discarding pre-outage ring frames.
                inner.stats.stale_ring.store(ring_pushed, Ordering::Release);
                inner.stats.silent_at.store(rendered, Ordering::Release);
                inner.clock.advance_now(rendered);
                let (since, done) = match &mut clock {
                    Some(clock) => clock,
                    // (The silent clock begins when the accounting says, not
                    // when this pass woke: one time for both.)
                    None => clock.insert((inner.account(&now, Acct::begin), 0)),
                };
                let owed = chunks_owed(woke - *since, *done);
                *done += owed * CHUNK as u64;
                owed as usize
            }
        };
        if due > 0
            && let Ok(tracks) = inner.tracks.lock()
        {
            decks.clear();
            decks.extend(tracks.iter().cloned());
        }
        if due > 0
            && let Some(from) = napped
        {
            let over = nanos(woke - from - NAP.as_secs_f64());
            let mut acct = inner.acct();
            acct.wake = acct.wake.max(over);
        }
        for _ in 0..due {
            let from = now();
            inner.clock.tell_rendering(rendered);
            mix_decks(&decks, rendered, &mut mix, &mut one);
            // (In silence the chunk is no longer owed, and late or not by
            // the time it is finished at, in one write.)
            inner.account(&now, |acct, end| acct.chunk(end, from));
            rendered += CHUNK as u64;
            match &mut playing {
                Some(feed) => {
                    // It fits: `due` counted the ring's room.
                    let _ = feed.ring.push_partial_slice(&mix);
                    ring_pushed += CHUNK as u64;
                }
                None => {
                    // Publish `silent_at` before advancing `Clock::now()` so a
                    // resuming callback can never move `now` backwards.
                    inner.stats.silent_at.store(rendered, Ordering::Release);
                    inner.clock.advance_now(rendered);
                }
            }
        }
        inner.stats.primed.store(true, Ordering::Relaxed);
        if let Some(feed) = &mut feed {
            while feed.trash.pop().is_ok() {}
        }
        // A detached deck may end here, off the callback.
        decks.clear();
        drop(inner);
        napped = Some(now());
        Some(NAP)
    }
}

/// A deck (or anything [`Render`]) playing on an [`Out`]; dropping it takes
/// it off.
pub struct Music<T> {
    shared: Arc<Mutex<T>>,
    id: u64,
    upto: Arc<AtomicU64>,
    out: Out,
}

impl<T> Music<T> {
    /// Reads or changes the deck. The music thread renders it under the
    /// same lock, a chunk at a time, so keep the work here short.
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        self.shared.lock().ok().map(|mut d| f(&mut d))
    }

    /// Reads or changes the deck unless the music thread is rendering it
    /// right now (then None, and nothing is done): for a game's frame,
    /// which must never wait on the music.
    pub fn try_with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        self.shared.try_lock().ok().map(|mut d| f(&mut d))
    }

    /// The deck itself, under the lock [`Music::with`] takes.
    pub fn lock(&self) -> Option<std::sync::MutexGuard<'_, T>> {
        self.shared.lock().ok()
    }

    pub fn out(&self) -> &Out {
        &self.out
    }

    /// Seconds between what this deck has rendered (its position now) and
    /// what the device has played of it, not counting the device's own
    /// latency ([`Out::latency`]): the music rendered ahead, in the ring and
    /// in the callback playing now. Read it while holding [`Music::lock`]
    /// for a figure that matches the deck's position. None when nothing
    /// is heard.
    pub fn lag(&self) -> Option<f32> {
        if !self.out.audible() {
            return None;
        }
        let upto = self.upto.load(Ordering::Acquire) as f64;
        let heard = self.out.inner.stats.heard()?;
        Some(((upto - heard).max(0.0) / f64::from(SR)) as f32)
    }
}

impl<T> Drop for Music<T> {
    fn drop(&mut self) {
        self.out.detach(self.id);
    }
}

/// A [`Source`] running on an [`Out`]; dropping it takes it off.
pub struct Sound {
    /// Raised on drop; the callback takes the source off when it sees it.
    gone: Arc<AtomicBool>,
    sounding: bool,
}

impl Sound {
    /// False when the source could not be sent (nothing plays, or the
    /// queue is full). The callback also drops one past [`SOURCES`].
    pub fn sounding(&self) -> bool {
        self.sounding
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
