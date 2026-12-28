//! The audio side, two deadlines on two threads.
//!
//! - **The producer** ([`Deck`], on the thread [`start`] makes) owns the
//!   engine. It renders it a quantum at a time, fades for pause, dips
//!   around a song swap, and writes
//!   what it rendered into a bounded lock-free ring, each quantum tagged with
//!   its engine frame (or as pause padding) and what it says of itself in a
//!   second one. It keeps the
//!   ring at [`RING`] frames (about 128 ms), or twice the device's largest
//!   period, and sleeps when it is there.
//! - **The callback** ([`Tap`], run by the sound card's thread, or the null
//!   device's at the same pace through the same code) copies what the ring
//!   holds into the device's buffer, a new song's opening lifted
//!   ([`crate::lift`]). If the ring runs short it plays what
//!   there is, fades the rest to silence and counts it: an underrun. It
//!   takes no lock, allocates and frees nothing, and does a bounded copy.
//!
//! All they share with each other and the window is the ring and [`Stats`]:
//! numbers read and written whole.

use crate::lift::{self, Block, Lift, Lifted};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;
use synth::mixer::{Engine, Render};
use synth::play::Ahead;
use web_time::Instant;

/// How long pause and a swapped-in song take to fade: 10 ms.
pub const FADE_SECS: f64 = 0.010;
/// The ring between producer and callback, in frames.
pub const RING: usize = 6144;
/// The histograms' buckets: 10 µs each, up to 20 ms.
pub const BUCKET_NS: u64 = 10_000;
pub const BUCKETS: usize = 2_000;
/// No dip asked for.
pub const NO_DUCK: u64 = u64::MAX;
/// What the two threads tell the rest of the program, and are told.
pub struct Stats {
    /// Engine frames rendered (the engine's clock: it stands still while
    /// paused).
    pub frames: AtomicU64,
    /// The engine frame of the last frame the device was given that was
    /// the engine's (pause padding is not): what has been played.
    pub heard: AtomicU64,
    /// The estimated number of frames queued by the device after its callback.
    pub output_lag: AtomicU64,
    pub callbacks: AtomicU64,
    /// Callbacks that found the ring short: the device was given silence.
    pub underruns: AtomicU64,
    /// Callbacks that came more than two buffers' time after the one before
    /// (the thread that runs them woke late).
    pub gaps: AtomicU64,
    /// The fewest frames the ring held as a callback began, after the first
    /// second (its reserve), and the most frames a callback has asked for.
    pub reserve: AtomicU64,
    pub period: AtomicU64,
    /// The longest time one engine quantum took to render (ns), and how many
    /// quanta took each [`BUCKET_NS`] of time.
    pub worst_ns: AtomicU64,
    pub spread: [AtomicU64; BUCKETS],
    /// How many callbacks took each [`BUCKET_NS`] of time, and the longest
    /// (ns); the buffer's time of the last one (its deadline, ns).
    pub calls: [AtomicU64; BUCKETS],
    pub call_worst_ns: AtomicU64,
    pub deadline_ns: AtomicU64,
    /// The producer's load: its rendering time over the time it rendered
    /// (f32 bits, over its last second).
    pub load: AtomicU32,
    /// Engine frames seeks land on (the latest [`DUCKS`]): the sound dips to
    /// nothing at each and comes back, over [`FADE_SECS`] each way.
    pub ducks: [AtomicU64; DUCKS],
    pub duck_next: AtomicU64,
    /// The lift of the song that lands last ([`Stats::lift`]).
    lift_from: AtomicU64,
    lift_until: AtomicU64,
    lift_db: AtomicU32,
    /// The engine frame the last bar of the song that landed last ends at, and
    /// the last one heard over [`QUIET`].
    pub end: AtomicU64,
    pub loud: AtomicU64,
    pub paused: AtomicBool,
    /// Output gain (f32 bits).
    pub gain: AtomicU32,
    /// What an output that keeps sound ahead is asked: it pauses, and is as
    /// loud as asked, by itself, so that both are heard at once.
    pub ahead: Arc<Ahead>,
    /// The engine frame before which nothing is to be played any more.
    pub cut: AtomicU64,
    /// The engine frame nothing is rendered past yet: what the song needs there is
    /// still being recorded ([`synth::tape::Needs`]). What is heard falls silent
    /// there and goes on from there. (`u64::MAX`: no such frame.)
    pub until: AtomicU64,
    /// Somebody waits for a song that is not written yet.
    pub asked: AtomicBool,
    /// Set to stop the producer.
    pub stop: AtomicBool,
    /// Songs the writer wrote, and the longest and total time it took
    /// (ms): how long after a song lands its successor is ready.
    pub writes: AtomicU64,
    pub write_worst_ms: AtomicU64,
    pub write_total_ms: AtomicU64,
    /// The writer's time in its phases (ms, summed): writing the score,
    /// lowering it (recording and capturing its takes), the view.
    pub write_phase_ms: [AtomicU64; 3],
    /// The producer's whole rendering, summed since it began: wall time and
    /// its thread's own processor time (ns), and the frames rendered. Wall
    /// over audio time is the render load; processor time over it is the
    /// work alone (the rest: the thread waiting to run).
    pub busy_ns: AtomicU64,
    pub cpu_ns: AtomicU64,
    pub rendered: AtomicU64,
    /// How many quanta took each [`BUCKET_NS`] of the producer thread's own
    /// processor time, and the most.
    pub cpu_spread: [AtomicU64; BUCKETS],
    pub cpu_worst_ns: AtomicU64,
}

/// The level at engine frame `n` under the scheduled dips.
pub fn dip(n: u64, ducks: &[u64], fade: f32) -> f32 {
    ducks
        .iter()
        .copied()
        .filter(|at| *at != NO_DUCK)
        .map(|at| (n.abs_diff(at) as f32 / fade.max(1.0)).min(1.0))
        .fold(1.0f32, f32::min)
}

/// Under this (-60 dB) a song is not heard ringing any more.
pub const QUIET: f32 = 0.001;
/// Seconds after its last bar a song makes way: at least, and at the most.
const REST: f64 = 1.5;
const RINGS: f64 = 6.0;

/// The frame a song makes way at whose last bar ends at `end`: half a second
/// after it was last heard ([`QUIET`]; so far: at `loud`), within [`REST`] and
/// [`RINGS`].
pub fn makes_way(end: u64, loud: u64, rate: f64) -> u64 {
    let after = |from: u64, secs: f64| from.saturating_add((secs * rate) as u64);
    after(loud, 0.5).clamp(after(end, REST), after(end, RINGS))
}

/// The level at frame `n` of a song that ends at `end`: one still ringing goes
/// down over its last second before [`RINGS`].
pub fn ringing(n: u64, end: u64, rate: f64) -> f32 {
    let past = n.saturating_sub(end) as f64 / rate;
    (RINGS - past).clamp(0.0, 1.0) as f32
}

/// Swaps whose dips are kept at once.
pub const DUCKS: usize = 4;

impl Stats {
    pub fn new(gain: f32) -> Arc<Stats> {
        Arc::new(Stats {
            frames: AtomicU64::new(0),
            heard: AtomicU64::new(0),
            output_lag: AtomicU64::new(0),
            callbacks: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
            gaps: AtomicU64::new(0),
            reserve: AtomicU64::new(u64::MAX),
            period: AtomicU64::new(0),
            worst_ns: AtomicU64::new(0),
            spread: std::array::from_fn(|_| AtomicU64::new(0)),
            calls: std::array::from_fn(|_| AtomicU64::new(0)),
            call_worst_ns: AtomicU64::new(0),
            deadline_ns: AtomicU64::new(0),
            load: AtomicU32::new(0),
            ducks: std::array::from_fn(|_| AtomicU64::new(NO_DUCK)),
            duck_next: AtomicU64::new(0),
            lift_from: AtomicU64::new(0),
            lift_until: AtomicU64::new(0),
            lift_db: AtomicU32::new(0),
            end: AtomicU64::new(u64::MAX),
            loud: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            gain: AtomicU32::new(gain.to_bits()),
            ahead: Arc::new(Ahead {
                gain: AtomicU32::new(gain.to_bits()),
                ..Ahead::default()
            }),
            cut: AtomicU64::new(0),
            until: AtomicU64::new(u64::MAX),
            asked: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            writes: AtomicU64::new(0),
            write_worst_ms: AtomicU64::new(0),
            write_total_ms: AtomicU64::new(0),
            write_phase_ms: std::array::from_fn(|_| AtomicU64::new(0)),
            busy_ns: AtomicU64::new(0),
            cpu_ns: AtomicU64::new(0),
            rendered: AtomicU64::new(0),
            cpu_spread: std::array::from_fn(|_| AtomicU64::new(0)),
            cpu_worst_ns: AtomicU64::new(0),
        })
    }

    /// Engine frames rendered: what a song may land after.
    pub fn frame(&self) -> u64 {
        self.frames.load(Ordering::Acquire)
    }

    /// The engine frame last handed to the device: where the playhead is
    /// (less the device's latency, which the window takes off).
    pub fn heard(&self) -> u64 {
        self.heard.load(Ordering::Acquire)
    }

    pub fn audible(&self) -> u64 {
        self.heard()
            .saturating_sub(self.output_lag.load(Ordering::Relaxed))
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.load.load(Ordering::Relaxed))
    }

    /// The time a quantum took to render at quantile `q` (ns), and how many
    /// were counted.
    pub fn quantum_ns(&self, q: f64) -> (u64, u64) {
        let all: u64 = self.spread.iter().map(|c| c.load(Ordering::Relaxed)).sum();
        (quantile(&self.spread, q), all)
    }

    /// The callbacks' time at quantile `q` (ns), and how many there were.
    pub fn cpu_ns_at(&self, q: f64) -> u64 {
        quantile(&self.cpu_spread, q)
    }

    /// The render load over the whole run: wall time, and the thread's own
    /// processor time, over the audio time rendered.
    pub fn mean_load(&self, rate: u32) -> (f64, f64) {
        let audio = self.rendered.load(Ordering::Relaxed) as f64 / f64::from(rate.max(1)) * 1e9;
        let n = |a: &AtomicU64| a.load(Ordering::Relaxed) as f64 / audio.max(1.0);
        (n(&self.busy_ns), n(&self.cpu_ns))
    }

    pub fn call_ns(&self, q: f64) -> (u64, u64) {
        let all: u64 = self.calls.iter().map(|c| c.load(Ordering::Relaxed)).sum();
        (quantile(&self.calls, q), all)
    }

    pub fn pause(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        self.ahead.held.store(paused, Ordering::Relaxed);
    }

    pub fn set_gain(&self, gain: f32) {
        self.gain.store(gain.to_bits(), Ordering::Relaxed);
        self.ahead.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    /// Where the output keeps sound ahead: none of what comes before engine
    /// frame `at` is to be heard any more, whoever holds it by now.
    pub fn cut_to(&self, at: u64) {
        if self.ahead.keeps.load(Ordering::Acquire) {
            self.cut.store(at, Ordering::Release);
            self.ahead.cut.store(true, Ordering::Release);
        }
    }

    /// The lift of the song that lands last.
    pub fn lift(&self) -> Lift {
        let from = self.lift_from.load(Ordering::Acquire);
        Lift {
            from,
            until: self.lift_until.load(Ordering::Relaxed),
            db: f32::from_bits(self.lift_db.load(Ordering::Relaxed)),
        }
    }

    /// The song that lands at `lift.from` begins lifted so. (Said well before that
    /// frame is heard, which is when it is asked.)
    pub fn lifts(&self, lift: Lift) {
        self.lift_until.store(lift.until, Ordering::Relaxed);
        self.lift_db.store(lift.db.to_bits(), Ordering::Relaxed);
        self.lift_from.store(lift.from, Ordering::Release);
    }

    /// Dip the sound around a song swap; the oldest scheduled dip gives way.
    pub fn duck(&self, at: u64) {
        let k = self.duck_next.fetch_add(1, Ordering::Relaxed) as usize % DUCKS;
        if let Some(d) = self.ducks.get(k) {
            d.store(at, Ordering::Release);
        }
    }
}

/// The time (ns, a bucket's middle) under which `q` of the counts fall.
fn quantile(counts: &[AtomicU64], q: f64) -> u64 {
    let all: u64 = counts.iter().map(|c| c.load(Ordering::Relaxed)).sum();
    let want = ((q * all as f64).ceil() as u64).max(1);
    let mut seen = 0;
    for (k, c) in counts.iter().enumerate() {
        seen += c.load(Ordering::Relaxed);
        if seen >= want && all > 0 {
            return k as u64 * BUCKET_NS + BUCKET_NS / 2;
        }
    }
    0
}

fn count(hist: &[AtomicU64], ns: u64) {
    let k = ((ns / BUCKET_NS) as usize).min(BUCKETS - 1);
    if let Some(c) = hist.get(k) {
        c.fetch_add(1, Ordering::Relaxed);
    }
}

/// The calling thread's own processor time (ns): a clock read, no
/// allocation.
#[cfg(not(target_family = "wasm"))]
fn thread_cpu() -> u64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    (t.tv_sec as u64)
        .wrapping_mul(1_000_000_000)
        .wrapping_add(t.tv_nsec as u64)
}

/// A page's one thread has no time of its own to tell: the time passed.
#[cfg(target_family = "wasm")]
fn thread_cpu() -> u64 {
    static SINCE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    SINCE.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// Who hears what the producer rendered, frame by frame, before the ring:
/// a meter, written with atomics only (no lock, no allocation).
pub type Ear = fn(&[[f32; 2]]);

/// The producer's own state: the engine, its partial quantum and fade.
pub struct Deck {
    render: Render,
    stats: Arc<Stats>,
    ear: Ear,
    rate: f64,
    /// The gain now, moving to its target a sample at a time: all the way in
    /// at most [`FADE_SECS`], whatever the step.
    level: f32,
    step: f32,
    fade: u64,
    /// Where the song that sounds ends.
    end: u64,
    /// Rendering time and frames rendered since the load was last said.
    busy: f64,
    done: f64,
}

impl Deck {
    pub fn new(engine: Engine, stats: Arc<Stats>, rate: u32, ear: Ear) -> Deck {
        let fade = (FADE_SECS * f64::from(rate)).max(1.0);
        Deck {
            render: Render::new(engine),
            stats,
            ear,
            rate: f64::from(rate.max(1)),
            level: 0.0,
            step: (1.0 / fade) as f32,
            fade: fade as u64,
            end: u64::MAX,
            busy: 0.0,
            done: 0.0,
        }
    }

    /// `out` (interleaved stereo) rendered: the engine's next frames, faded
    /// for pause and dipped around a seek, and the engine frame they start
    /// at; or, paused and faded out, silence with the engine standing still
    /// (no frame: pause padding).
    pub fn fill(&mut self, out: &mut [f32]) -> Option<u64> {
        let began = Instant::now();
        let cpu0 = thread_cpu();
        let frames = out.len() / 2;
        let s = &self.stats;
        // (An output that keeps sound ahead does both itself.)
        let own = !s.ahead.keeps.load(Ordering::Acquire);
        let paused = own && s.paused.load(Ordering::Relaxed);
        let gain = match own {
            true => f32::from_bits(s.gain.load(Ordering::Relaxed)),
            false => 1.0,
        };
        let target = if paused { 0.0 } else { gain.clamp(0.0, 1.0) };
        if paused && self.level == 0.0 {
            out.fill(0.0);
            return None;
        }
        let start = s.frames.load(Ordering::Relaxed);
        self.render.pull(out, 2);
        // (The end said is that of the last to land, whose dip was said before.)
        let end = s.end.load(Ordering::Acquire);
        let ducks: [u64; DUCKS] = std::array::from_fn(|k| {
            s.ducks
                .get(k)
                .map_or(NO_DUCK, |d| d.load(Ordering::Acquire))
        });
        for (k, f) in out.chunks_mut(2).enumerate() {
            self.level = if self.level < target {
                (self.level + self.step).min(target)
            } else {
                (self.level - self.step).max(target)
            };
            let n = start + k as u64;
            if ducks.iter().all(|at| *at == NO_DUCK || *at <= n) {
                self.end = end;
            }
            if f.iter().any(|x| x.abs() > QUIET) {
                s.loud.store(n, Ordering::Relaxed);
            }
            let dip = dip(n, &ducks, self.fade as f32) * ringing(n, self.end, self.rate);
            for x in f.iter_mut() {
                // (Bounded before the device: nothing past full scale, nothing
                // not a number.)
                let y = *x * self.level * dip;
                *x = if y.is_finite() {
                    y.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
            }
        }
        (self.ear)(out.as_chunks::<2>().0);
        s.frames.store(start + frames as u64, Ordering::Release);
        let took = began.elapsed().as_nanos() as f64;
        let cpu = thread_cpu().saturating_sub(cpu0);
        let quanta = (frames as f64 / synth::song::Q as f64).max(1.0);
        let per = (took / quanta) as u64;
        s.worst_ns.fetch_max(per, Ordering::Relaxed);
        count(&s.spread, per);
        let per_cpu = (cpu as f64 / quanta) as u64;
        s.cpu_worst_ns.fetch_max(per_cpu, Ordering::Relaxed);
        count(&s.cpu_spread, per_cpu);
        s.busy_ns.fetch_add(took as u64, Ordering::Relaxed);
        s.cpu_ns.fetch_add(cpu, Ordering::Relaxed);
        s.rendered.fetch_add(frames as u64, Ordering::Relaxed);
        self.busy += took;
        self.done += frames as f64 / self.rate * 1e9;
        if self.done >= 1e9 {
            s.load.store(
                ((self.busy / self.done) as f32).to_bits(),
                Ordering::Relaxed,
            );
            (self.busy, self.done) = (0.0, 0.0);
        }
        Some(start)
    }
}

/// A block's tag that says it is pause padding, not the engine's.
const PADDING: u64 = u64::MAX;

/// The callback's own state: the ring's reading end and its blocks' tags,
/// where it is in the block it reads, and how the last call ended.
pub struct Tap {
    ring: Consumer<f32>,
    tags: Consumer<(u64, Block)>,
    /// The block being read: its tag, what it says of itself, and its frames left.
    tag: u64,
    block: Block,
    left: usize,
    stats: Arc<Stats>,
    rate: f64,
    /// Told each time a stream of the device begins (opened, or opened
    /// again): what follows comes in from silence.
    begun: Arc<AtomicBool>,
    /// The last sample given out of the ring, each side, and how much of it
    /// still sounds (fading to silence after a short read); how far in the
    /// ring's sound is (coming back in after one).
    last: [f32; 2],
    tail: f32,
    level: f32,
    step: f32,
    lifted: Lifted,
    /// When the last callback began, and how long its buffer lasted (ns).
    prev: Option<(Instant, f64)>,
    began: Instant,
}

impl Tap {
    /// Lets go of the blocks that end before [`Stats::cut`]; what follows comes
    /// in from silence.
    fn let_go(&mut self) {
        let cut = self.stats.cut.load(Ordering::Acquire);
        let past = |tag: u64| tag != PADDING && tag + synth::song::Q as u64 <= cut;
        loop {
            if self.left == 0 {
                let Ok(&(tag, _)) = self.tags.peek() else {
                    break;
                };
                if !past(tag) || self.tags.pop().is_err() {
                    break;
                }
                (self.tag, self.left) = (tag, synth::song::Q);
            } else if !past(self.tag) {
                break;
            }
            let Ok(chunk) = self.ring.read_chunk(2 * self.left) else {
                break;
            };
            chunk.commit_all();
            (self.left, self.level, self.tail) = (0, 0.0, 0.0);
        }
    }

    /// One callback: `out` (interleaved stereo) filled from the ring. Always
    /// true: it plays until the program ends. Asked for nothing, it only says
    /// what it has ([`Ahead::stock`]).
    pub fn fill(&mut self, out: &mut [f32]) -> bool {
        let began = Instant::now();
        self.let_go();
        let stock = (self.ring.slots() / 2) as u64;
        self.stats.ahead.stock.store(stock, Ordering::Relaxed);
        if out.is_empty() {
            return true;
        }
        let s = &self.stats;
        if self.begun.swap(false, Ordering::AcqRel) {
            // (A stream begins: the ring's sound comes in from silence.)
            (self.level, self.tail) = (0.0, 0.0);
        }
        let want = out.len() & !1;
        s.period.fetch_max((want / 2) as u64, Ordering::Relaxed);
        let have = self.ring.slots() & !1;
        if began.duration_since(self.began) > Duration::from_secs(1) {
            s.reserve.fetch_min((have / 2) as u64, Ordering::Relaxed);
        }
        let n = want.min(have);
        let (head, tail) = out.split_at_mut(n);
        if let Ok(chunk) = self.ring.read_chunk(n) {
            let (a, b) = chunk.as_slices();
            let (ha, hb) = head.split_at_mut(a.len().min(n));
            ha.copy_from_slice(a.get(..ha.len()).unwrap_or(&[]));
            hb.copy_from_slice(b.get(..hb.len()).unwrap_or(&[]));
            chunk.commit_all();
        }
        // The ring's sound, coming back in where it had stopped, the last
        // short read's tail fading under it.
        for f in head.chunks_mut(2) {
            self.level = (self.level + self.step).min(1.0);
            self.tail = (self.tail - self.step).max(0.0);
            for (x, last) in f.iter_mut().zip(self.last) {
                *x = *x * self.level + last * self.tail;
            }
        }
        // Where in the engine the frames given end: past the blocks read.
        let mut frames = n / 2;
        let mut at = None;
        while frames > 0 {
            if self.left == 0 {
                let Ok((tag, block)) = self.tags.pop() else {
                    break;
                };
                self.block = block;
                (self.tag, self.left) = (tag, synth::song::Q);
            }
            let k = frames.min(self.left);
            let from = head.len() / 2 - frames;
            if self.tag != PADDING {
                let at = self.tag + (synth::song::Q - self.left) as u64;
                let in_hand = (stock as f64 - from as f64) / self.rate;
                self.lifted.hears(s.lift(), at, in_hand);
                self.lifted.heard(self.block.power, k as f64 / self.rate);
                if self.lifted.left > 0.0
                    && let Ok(next) = self.tags.read_chunk(self.tags.slots())
                {
                    let (a, b) = next.as_slices();
                    let hand = (a.iter().chain(b).copied()).filter(|t| t.0 != PADDING);
                    let hand = std::iter::once((at, self.block)).chain(hand);
                    let (now, then) = self.lifted.over(at, k as u64, hand);
                    let (now, then) = (lift::gain(now), lift::gain(then));
                    let step = (then - now) / k as f32;
                    let sound = head.get_mut(2 * from..2 * (from + k)).unwrap_or_default();
                    for (i, f) in sound.chunks_mut(2).enumerate() {
                        for x in f {
                            *x *= now + step * i as f32;
                        }
                    }
                }
            }
            (frames, self.left) = (frames - k, self.left - k);
            if self.tag != PADDING {
                at = Some(self.tag + (synth::song::Q - self.left) as u64);
            }
        }
        if let Some(at) = at {
            s.heard.store(at, Ordering::Release);
        }
        if let [.., l, r] = head {
            self.last = [*l, *r];
            self.tail = 0.0;
        }
        if !tail.is_empty() {
            // (Short: from the last sample given down to silence over the
            // fade, then silence; the fade goes on into the next call; what
            // comes after comes in from silence. Counted.)
            if self.level > 0.0 {
                self.tail = 1.0;
            }
            for f in tail.chunks_mut(2) {
                self.tail = (self.tail - self.step).max(0.0);
                for (x, last) in f.iter_mut().zip(self.last) {
                    *x = last * self.tail;
                }
            }
            self.level = 0.0;
            s.underruns.fetch_add(1, Ordering::Relaxed);
        }
        let took = began.elapsed().as_nanos() as f64;
        let lasts = (out.len() / 2) as f64 / self.rate * 1e9;
        if let Some((then, was)) = self.prev
            && began.duration_since(then).as_nanos() as f64 > 2.0 * was
        {
            s.gaps.fetch_add(1, Ordering::Relaxed);
        }
        self.prev = Some((began, lasts));
        s.callbacks.fetch_add(1, Ordering::Relaxed);
        s.call_worst_ns.fetch_max(took as u64, Ordering::Relaxed);
        s.deadline_ns.store(lasts as u64, Ordering::Relaxed);
        count(&s.calls, took as u64);
        true
    }
}

/// The two ends: the producer's (a deck and the rings' writing ends) and the
/// callback's, told by `begun` when a stream begins.
pub fn split(deck: Deck, stats: Arc<Stats>, rate: u32, begun: Arc<AtomicBool>) -> (Feeder, Tap) {
    let (put, ring) = RingBuffer::new(2 * MOST);
    let (tag, tags) = RingBuffer::new(MOST / synth::song::Q + 1);
    let fade = (FADE_SECS * f64::from(rate)).max(1.0);
    let tap = Tap {
        ring,
        tags,
        tag: PADDING,
        block: Block::default(),
        left: 0,
        stats: stats.clone(),
        rate: f64::from(rate.max(1)),
        begun,
        last: [0.0; 2],
        tail: 0.0,
        level: 0.0,
        step: (1.0 / fade) as f32,
        lifted: Lifted::default(),
        prev: None,
        began: Instant::now(),
    };
    let feeder = Feeder {
        deck,
        ring: put,
        tags: tag,
        stats,
    };
    (feeder, tap)
}

/// The most frames the ring holds (about 340 ms): what a device's period
/// may ask for at most and still be met from a full ring.
pub const MOST: usize = 16_384;

/// The producer: a deck and the rings it keeps full.
pub struct Feeder {
    deck: Deck,
    ring: Producer<f32>,
    tags: Producer<(u64, Block)>,
    stats: Arc<Stats>,
}

impl Feeder {
    /// How many frames the ring is kept at: [`RING`], or twice the largest
    /// period the device has asked for, within [`MOST`].
    fn target(&self) -> usize {
        let period = self.stats.period.load(Ordering::Relaxed) as usize;
        RING.max(2 * period).min(MOST)
    }

    /// A quantum rendered into the ring if it is under its target and has
    /// room for one; whether it had.
    pub fn feed(&mut self) -> bool {
        let next = self.stats.frame() + synth::song::Q as u64;
        if next > self.stats.until.load(Ordering::Acquire) {
            return false;
        }
        let n = 2 * synth::song::Q;
        let held = 2 * MOST - self.ring.slots();
        if held / 2 + synth::song::Q > self.target() || self.tags.slots() == 0 {
            return false;
        }
        let Ok(mut chunk) = self.ring.write_chunk(n) else {
            return false;
        };
        let (a, b) = chunk.as_mut_slices();
        let (tag, said) = if b.is_empty() {
            (self.deck.fill(a), Block::of(a))
        } else {
            let mut block = [0.0f32; 2 * synth::song::Q];
            let tag = self.deck.fill(&mut block);
            let (x, y) = block.split_at(a.len().min(n));
            a.copy_from_slice(x);
            b.copy_from_slice(y.get(..b.len()).unwrap_or(&[]));
            (tag, Block::of(&block))
        };
        chunk.commit_all();
        // (Room was checked above: the tag goes in with its block.)
        let _ = self.tags.push((tag.unwrap_or(PADDING), said));
        true
    }

    /// Keeps the ring at its target until told to stop, on a thread of its
    /// own: renders while there is room, sleeps a millisecond when there is
    /// none. Whether it started.
    pub fn run(mut self) -> bool {
        work::again("producer", move || {
            while !self.stats.stop.load(Ordering::Relaxed) {
                if !self.feed() {
                    return Some(Duration::from_millis(1));
                }
            }
            None
        })
    }
}

/// The engine's sizes: room for a whole song's nodes to retire at once (a
/// seek to another song hands every one back), and a few plans in flight.
pub fn engine_config(rate: u32) -> synth::mixer::Config {
    synth::mixer::Config {
        rate,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..synth::mixer::Config::default()
    }
}

/// Where the sound goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Device {
    /// The system's default output.
    Default,
    /// The output whose name holds this.
    Named(String),
    /// None: the whole engine at a sound card's pace, heard by no one, its
    /// sound handed over as a card at this rate would take it (none: the
    /// engine's own rate, as it is).
    Null(Option<u32>),
}

/// The deck started: its producer on a thread of its own, the ring full
/// before the device opens on `device` at `rate`. The output, to ask how it
/// is doing, or why there is none.
pub fn start(
    device: &Device,
    rate: u32,
    deck: Deck,
    stats: Arc<Stats>,
) -> Result<synth::play::Output, String> {
    let begun = Arc::new(AtomicBool::new(false));
    let (mut feeder, mut tap) = split(deck, stats.clone(), rate, begun.clone());
    while feeder.feed() {}
    if !feeder.run() {
        return Err("the producer's thread did not start".into());
    }
    let ahead = stats.ahead.clone();
    let source = move |out: &mut [f32]| tap.fill(out);
    let opened = match device {
        Device::Null(to) => synth::play::null(rate, 512, *to, begun, source)
            .ok_or("the null device did not start".to_owned()),
        Device::Default => synth::play::stream_to(None, rate, begun, ahead, source)
            .ok_or("no output device would play (GAMETA_MUTE set, or none)".to_owned()),
        Device::Named(name) => synth::play::stream_to(Some(name), rate, begun, ahead, source)
            .ok_or(format!(
                "no output device named {name:?} would play; there are: {}",
                synth::play::devices().join(", ")
            )),
    };
    if opened.is_err() {
        stats.stop.store(true, Ordering::Relaxed);
    }
    opened
}
