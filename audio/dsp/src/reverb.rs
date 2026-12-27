//! A feedback-delay-network reverb with early reflections, stereo in and out.

use crate::filter::{OnePole, TINY};
use crate::osc::sin_turns;
use crate::part::{Part, Table};
use crate::ring::{Ring, lagrange};
use crate::smooth::{coef, glide};
use std::f64::consts::PI;

/// The rate the delay lengths below are given at; other rates scale them.
const BASE: f32 = 44_100.0;

crate::restored! {
    /// A Schroeder allpass: smears a click into a burst without colouring it.
    #[derive(Clone, Debug)]
    struct Diffuser {
        ring: Ring<f32>,
        /// Its length in samples at size 1 and 44.1 kHz, and now.
        base: f32,
        len: usize,
    }
}

impl Diffuser {
    const GAIN: f32 = 0.62;

    fn run(&mut self, x: f32) -> f32 {
        let held = self.ring.back(self.len - 1);
        let w = x + Self::GAIN * held;
        self.ring.push(if w.abs() < TINY { 0.0 } else { w });
        held - Self::GAIN * w
    }
}

/// How many delay lines the tail recirculates through.
const LINES: usize = 16;
/// The tail's delay lines in samples at size 1 (23 to 66 ms, primes, so
/// their echoes never line up), and how fast each wanders (Hz).
const LENGTHS: [f32; LINES] = [
    1009.0, 1087.0, 1163.0, 1249.0, 1361.0, 1439.0, 1549.0, 1663.0, 1783.0, 1913.0, 2053.0, 2203.0,
    2371.0, 2539.0, 2729.0, 2927.0,
];
const RATES: [f32; LINES] = [
    0.37, 0.45, 0.51, 0.59, 0.64, 0.73, 0.79, 0.86, 0.95, 1.01, 1.09, 1.14, 1.23, 1.28, 1.37, 1.43,
];
/// The input diffusers at size 1 (each side has its own four).
const DIFFUSERS: [f32; 4] = [151.0, 211.0, 307.0, 419.0];
/// How far each line's length wanders (samples at size 1): slow enough to
/// stay in tune, enough to smear the modes so nothing rings.
const WANDER: f32 = 12.0;
/// How far `STIR` goes in one step of the wander: from none to all in some two
/// seconds, so that no line is heard to slide.
const STIRS: f32 = 1.0 / 6_000.0;
/// The wander moves every this many frames (by under a twentieth of a
/// sample, so the steps are inaudible), on frames that are multiples of it.
const STEP: u64 = 16;
/// The decay is how long the middle takes to fall 60 dB; one pass is this long.
const PASS: f32 = 0.044;
/// Where the lines' shelves turn (Hz): under the first the lows ring as long
/// as `BASS` says, over the second the highs as `DAMP` says.
const LOW_BAND: f64 = 250.0;
const HIGH_BAND: f64 = 3_000.0;
/// The early reflections at size 1: seconds after the pre-delay, and how
/// loud each is on the side it is nearer and the other.
const EARLY: [(f32, f32, f32); 8] = [
    (0.0053, 0.80, 0.35),
    (0.0089, 0.30, 0.74),
    (0.0127, 0.62, 0.22),
    (0.0161, 0.20, 0.58),
    (0.0208, 0.46, 0.30),
    (0.0246, 0.26, 0.44),
    (0.0293, 0.36, 0.18),
    (0.0341, 0.14, 0.30),
];
/// The longest pre-delay (s).
const MOST_PREDELAY: f32 = 0.1;
/// The smallest and largest room (times the default's lengths): the rings
/// are made for the largest.
const SMALLEST: f32 = 0.1;
const LARGEST: f32 = 2.0;
/// Seconds a new pre-delay takes to arrive (most of the way).
const GLIDE: f32 = 0.05;
/// Under this (-140 dB) for longer than a pass through it, the whole
/// network is let go to exact zero at once.
const STILL: f32 = 1e-7;
/// What a tank line is heard at against what the input is sent in at.
const EARLY_LEVEL: f32 = 0.33;
const SEND: f32 = 0.09;

/// Each line's first-order shelf, transposed direct form II in double
/// precision: its magnitude moves monotonically from its gain at 0 Hz to its
/// gain at half the rate, so it never passes more than the larger of the two.
/// (By what they hold, not by line: they run side by side.)
#[derive(Clone, Copy, Debug, Default)]
struct Shelves {
    b0: [f64; LINES],
    b1: [f64; LINES],
    a1: [f64; LINES],
    s: [f64; LINES],
}

impl Shelves {
    /// Line `line`'s, turning at `k` (`tan(pi f / rate)`) with gain `low` at 0
    /// Hz and `high` at half the rate (the bilinear transform of `(high s +
    /// low w) / (s + w)`).
    fn tune(&mut self, line: usize, k: f64, low: f64, high: f64) {
        let d = 1.0 + k;
        for (row, v) in [
            (&mut self.b0, (high + low * k) / d),
            (&mut self.b1, (low * k - high) / d),
            (&mut self.a1, (k - 1.0) / d),
        ] {
            if let Some(slot) = row.get_mut(line) {
                *slot = v;
            }
        }
    }

    #[inline]
    fn run(&mut self, x: [f64; LINES]) -> [f64; LINES] {
        let mut y = [0.0; LINES];
        for ((y, x), (b0, s)) in y.iter_mut().zip(&x).zip(self.b0.iter().zip(&self.s)) {
            *y = b0 * x + s;
        }
        let gains = self.b1.iter().zip(&self.a1);
        for ((s, (b1, a1)), (x, y)) in self.s.iter_mut().zip(gains).zip(x.iter().zip(&y)) {
            *s = b1 * x - a1 * y;
        }
        y
    }
}

/// What [`Ring::read`] gives at many places, one loop for them all: four taps
/// each, read `frac` past the second.
#[inline]
fn read_all<const N: usize>(taps: &[[f32; 4]; N], frac: &[f32; N]) -> [f32; N] {
    let mut out = [0.0; N];
    for ((out, four), frac) in out.iter_mut().zip(taps).zip(frac) {
        *out = lagrange(*four, *frac);
    }
    out
}

/// The fast Hadamard transform, unscaled: sums and differences of neighbours,
/// of pairs, of fours, of eights.
#[inline]
fn hadamard(y: [f32; LINES]) -> [f32; LINES] {
    type Four = [f32; 4];
    let sum = |[a, b, c, d]: Four, [p, q, r, s]: Four| [a + p, b + q, c + r, d + s];
    let less = |[a, b, c, d]: Four, [p, q, r, s]: Four| [a - p, b - q, c - r, d - s];
    // Two rounds, row against row.
    let rounds = |[a, b, c, d]: [Four; 4]| {
        let (p, q, r, s) = (sum(a, b), less(a, b), sum(c, d), less(c, d));
        [sum(p, r), sum(q, s), less(p, r), less(q, s)]
    };
    let turned = |[a, b, c, d]: [Four; 4]| {
        let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (a, b);
        let ([c0, c1, c2, c3], [d0, d1, d2, d3]) = (c, d);
        [
            [a0, b0, c0, d0],
            [a1, b1, c1, d1],
            [a2, b2, c2, d2],
            [a3, b3, c3, d3],
        ]
    };
    let mut rows = [[0.0; 4]; 4];
    for (row, four) in rows.iter_mut().zip(y.as_chunks().0) {
        *row = *four;
    }
    // (The first two are within the rows: done with rows and columns changed.)
    let rows = rounds(turned(rounds(turned(rows))));
    let mut out = [0.0; LINES];
    for (four, row) in out.as_chunks_mut().0.iter_mut().zip(rows) {
        *four = row;
    }
    out
}

crate::restored! {
    /// One of the tail's lines: its ring, length and wander.
    #[derive(Clone, Debug)]
    struct Line {
        ring: Ring<f32>,
        /// Its length in samples at size 1 and 44.1 kHz, and now.
        base: f32,
        len: f32,
        /// Where it is read now: its length plus the wander; and, frozen, the
        /// whole sample it was read at when the freeze began.
        delay: f32,
        held: usize,
        /// How far its wander's phase moves a step.
        rate: f32,
    }
}

/// Where line `k`'s wander starts: spread by the golden ratio, so no two
/// lines move together.
fn start(k: usize) -> f64 {
    ((k + 1) as f64 * 0.618_034).fract()
}

crate::restored! {
    /// A feedback delay network, stereo in and out: each side waits out a
    /// pre-delay, sounds as eight early reflections (the first walls, 5 to 35 ms
    /// after it, apart on either side) and, from the middle of those on, is
    /// smeared by four allpasses of its own, then recirculates through sixteen
    /// slowly wandering delay lines (the middle of the two sides feeds them all,
    /// their difference feeds them turned over every other line) mixed into each
    /// other every pass by a Hadamard matrix, which loses nothing, so the echoes
    /// multiply into a dense tail with no metallic ring.
    ///
    /// Each line loses its middle at the rate `DECAY` says (seconds to fall 60
    /// dB), its lows at `BASS` times that (under 1: a room whose lows do not muddy
    /// the band) and its highs sooner as `DAMP` rises (at 1, in an eighth of the
    /// time), through a low and a high first-order shelf at 250 Hz and 3 kHz.
    /// A first-order filter never passes more than its larger end, so no line
    /// passes more than its loudest band and the tail never grows: a change of
    /// decay is 48 exponentials, cheap enough for block rate. `FREEZE` over a half
    /// holds the tail as it is: every gain exactly 1, nothing more sent in (not
    /// even what was on its way through the pre-delay and diffusers), and each
    /// line read at the whole sample it was read at when the freeze began (a
    /// read between samples would dull the highs a little every pass). `SIZE`
    /// (0.1 to 2) scales every length, the room's size; a new size takes hold on
    /// the next frame (every line read anew at its new length: in a tail this
    /// dense that is heard as no click, where a glide in length is heard as a
    /// slide in pitch). `STIR` is how much of the wander there is: with less, a held
    /// note swells and fades less, and is louder where it falls on a resonance. The wander
    /// is a function of the absolute frame (engine time: it runs on through a
    /// seek or a loop, as a hardware unit's would), so two reverbs given the same
    /// frames wander alike whatever each was fed. Once its lines are all under
    /// -140 dB for longer than a pass through it (checked on frames that are
    /// multiples of 16), it empties at once and is quiet.
    #[derive(Clone, Debug)]
    pub struct Reverb {
        rate: f32,
        /// The tail hears little below `LOW_CUT`, so it never muddies the lows.
        floor: [OnePole; 2],
        /// Each side as it was, for the pre-delay and the reflections; the
        /// reflections' lengths (samples) and loudness.
        early_rings: [Ring<f32>; 2],
        early_at: [(f32, f32, f32); 8],
        diffusers: [[Diffuser; 4]; 2],
        lines: [Line; LINES],
        /// Where each line's ring is read now ([`Ring::place`] of its delay).
        whole: [usize; LINES],
        frac: [f32; LINES],
        /// What each line gave last pass (for knowing when all is still), its
        /// middle gain a pass and its two shelves.
        store: [f32; LINES],
        mid: [f64; LINES],
        lows: Shelves,
        highs: Shelves,
        wander: f32,
        /// How much of the wander there is now, and how much there is to be.
        stirred: f32,
        stir: f32,
        /// The sample rate over 44.1 kHz, and the size.
        scale: f32,
        size: f32,
        /// The shelves' turning points, `tan(pi f / rate)`.
        k: (f64, f64),
        /// The pre-delay now (samples) and where it glides to.
        wait: f32,
        target: f32,
        glide: f32,
        early: f32,
        frozen: bool,
        /// The frame the next sample is at, and the wander's step it was set for.
        now: u64,
        epoch: Option<u64>,
        /// Frames the whole network has been under `STILL`; past `settle` it is
        /// emptied and stops moving. Whether it is empty: set only by an actual
        /// clear, unset by any sound coming in; it is what quiet means.
        idle: u64,
        settle: u64,
        empty: bool,
    }
}

crate::params!(Reverb {
    DECAY: Seconds = Block(0.1, 30.0, 2.0),
    DAMP: Ratio = Block(0.0, 1.0, 0.3),
    BASS: Ratio = Block(0.2, 2.0, 0.8),
    PREDELAY: Seconds = Block(0.0, 0.1, 0.0),
    EARLY: Ratio = Audio(0.0, 1.0, 0.5),
    LOW_CUT: Hz = Block(20.0, 1_000.0, 200.0),
    FREEZE: Ratio = Block(0.0, 1.0, 0.0),
    SIZE: Ratio = Block(0.1, 2.0, 1.0),
    STIR: Ratio = Block(0.0, 1.0, 1.0),
});

impl Reverb {
    /// A room at `rate` Hz, its rings made for the largest size.
    pub fn new(rate: f32) -> Reverb {
        let rate = crate::rate(rate);
        // The lengths are samples at 44.1 kHz: the same room at any rate.
        let scale = rate / BASE;
        let most = LARGEST * scale;
        let ring =
            |n: f32| Ring::new((n * most) as usize + (WANDER * most.max(1.0)).ceil() as usize + 4);
        let late = EARLY.iter().map(|e| e.0).fold(0.0, f32::max) * LARGEST;
        let ahead = ((MOST_PREDELAY + late) * rate) as usize + 8;
        let lines = std::array::from_fn(|k| {
            let base = LENGTHS.get(k).copied().unwrap_or(1009.0);
            let speed = RATES.get(k).copied().unwrap_or(1.0);
            Line {
                ring: ring(base),
                base,
                len: base,
                delay: base,
                held: base as usize,
                rate: speed * STEP as f32 / rate,
            }
        });
        let tan = |f: f64| (PI * f.min(0.45 * f64::from(rate)) / f64::from(rate)).tan();
        let mut r = Reverb {
            rate,
            floor: [OnePole::new(rate, 200.0); 2],
            early_rings: [Ring::new(ahead), Ring::new(ahead)],
            early_at: EARLY,
            diffusers: [0, 1].map(|_| {
                DIFFUSERS.map(|n| Diffuser {
                    ring: ring(n),
                    base: n,
                    len: 2,
                })
            }),
            lines,
            whole: [1; LINES],
            frac: [0.0; LINES],
            store: [0.0; LINES],
            mid: [0.0; LINES],
            lows: Shelves::default(),
            highs: Shelves::default(),
            wander: WANDER,
            stirred: 1.0,
            stir: 1.0,
            scale,
            size: 1.0,
            k: (tan(LOW_BAND), tan(HIGH_BAND)),
            wait: 0.0,
            target: 0.0,
            glide: coef(rate, GLIDE),
            early: 0.5,
            frozen: false,
            now: 0,
            epoch: None,
            idle: 0,
            settle: 0,
            empty: true,
        };
        r.shape();
        let d = Reverb::TABLE.defaults();
        r.set(&d);
        r
    }

    /// A room at `rate` Hz with the given `decay` (seconds) and `size`
    /// (0.1..2.0), leaving every other parameter at its default.
    pub fn with_room(rate: f32, decay: f32, size: f32) -> Reverb {
        let mut r = Reverb::new(rate);
        let mut d = Reverb::TABLE.defaults();
        if let Some(slot) = d.get_mut(usize::from(Reverb::DECAY.index())) {
            *slot = decay;
        }
        if let Some(slot) = d.get_mut(usize::from(Reverb::SIZE.index())) {
            *slot = size;
        }
        r.set(&d);
        r
    }

    /// One mono sample fed to both sides, stereo out.
    #[inline]
    pub fn run_mono(&mut self, x: f32) -> (f32, f32) {
        let [l, r] = Part::run(self, [x, x]);
        (l, r)
    }

    /// Every length for the size now: the lines', the diffusers', the
    /// reflections' and the wander's (the wander is worked out again on the
    /// next frame).
    fn shape(&mut self) {
        let size = self.size * self.scale;
        for line in &mut self.lines {
            line.len = line.base * size;
        }
        for d in self.diffusers.iter_mut().flatten() {
            d.len = ((d.base * size) as usize).max(2);
        }
        self.early_at = EARLY.map(|(t, l, r)| (t * size * BASE, l, r));
        self.wander = WANDER * size;
        self.epoch = None;
        // A pass through the whole network at its size, and through the
        // longest pre-delay and reflections.
        let most = self.size * self.scale;
        let late = EARLY.iter().map(|e| e.0).fold(0.0, f32::max) * most / self.scale;
        let ahead = ((MOST_PREDELAY + late) * self.rate) as u64 + 8;
        self.settle =
            (LENGTHS.iter().chain(DIFFUSERS.iter()).sum::<f32>() * most) as u64 + ahead + 64;
    }

    /// Each line's middle gain and shelves for a tail that falls 60 dB in
    /// `decay` seconds in the middle, `bass` times that in the lows, and
    /// sooner in the highs as `damp` rises.
    fn losses(&mut self, decay: f32, damp: f32, bass: f32) {
        let feedback = f64::from(10f32.powf(-3.0 * PASS / decay));
        let pass = f64::from(PASS) * f64::from(self.rate);
        let size = f64::from(self.size * self.scale);
        let high = 1.0 - 0.875 * f64::from(damp);
        let bass = f64::from(bass);
        let (kl, kh) = self.k;
        let frozen = self.frozen;
        for (k, (line, gain)) in self.lines.iter().zip(&mut self.mid).enumerate() {
            let (mid, low, top) = if frozen {
                (1.0, 1.0, 1.0)
            } else {
                // Passes of `PASS` its length is.
                let passes = f64::from(line.base) * size / pass;
                let ln = feedback.ln() * passes;
                // Each band's gain against the middle's.
                ((ln).exp(), (ln / bass - ln).exp(), (ln / high - ln).exp())
            };
            *gain = mid;
            self.lows.tune(k, kl, low, 1.0);
            self.highs.tune(k, kh, 1.0, top);
        }
    }

    /// Empties every line: what was left was under `TINY`.
    fn rest(&mut self) {
        for line in &mut self.lines {
            line.ring.clear();
        }
        self.store = [0.0; LINES];
        self.lows.s = [0.0; LINES];
        self.highs.s = [0.0; LINES];
        for r in &mut self.early_rings {
            r.clear();
        }
        for d in self.diffusers.iter_mut().flatten() {
            d.ring.clear();
        }
        self.floor.iter_mut().for_each(OnePole::reset);
        self.wait = self.target;
        self.idle = 0;
        self.empty = true;
    }

    /// The wander for frame `now`: a function of the frame alone.
    fn wander(&mut self, now: u64) {
        let epoch = now / STEP;
        if self.epoch != Some(epoch) {
            if self.stirred != self.stir {
                let by = (self.stir - self.stirred).clamp(-STIRS, STIRS);
                self.stirred += by;
            }
            let wander = self.wander * self.stirred;
            let places = self.whole.iter_mut().zip(&mut self.frac);
            for (k, (line, (whole, frac))) in self.lines.iter_mut().zip(places).enumerate() {
                let phase = (start(k) + epoch as f64 * f64::from(line.rate)).fract() as f32;
                let t = 2. * phase - 1.;
                line.delay = line.len + wander * 4. * t * (1. - t.abs());
                (*whole, *frac) = line.ring.place(line.delay);
            }
            self.epoch = Some(epoch);
        }
    }
}

impl Part for Reverb {
    type Frame = [f32; 2];
    const PARAMS: Table = Reverb::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [
            decay,
            damp,
            bass,
            predelay,
            early,
            low_cut,
            freeze,
            size,
            ..,
        ] = *p
        {
            let frozen = freeze >= 0.5;
            if frozen && !self.frozen {
                for line in &mut self.lines {
                    line.held = (line.delay.round() as usize).max(1);
                }
            }
            self.frozen = frozen;
            // (A size that is no number is the smallest.)
            let size = if size.is_nan() {
                SMALLEST
            } else {
                size.clamp(SMALLEST, LARGEST)
            };
            if size != self.size {
                self.size = size;
                self.shape();
                // (Its stillness is counted anew: the lines are read at other
                // places now, and the span to wait has changed.)
                self.idle = 0;
            }
            self.losses(decay, damp, bass);
            for f in &mut self.floor {
                f.set(&[low_cut]);
            }
            self.target = predelay.min(MOST_PREDELAY) * self.rate;
            self.early = early;
            self.stir = p
                .get(usize::from(Reverb::STIR.index()))
                .copied()
                .unwrap_or(1.0);
            if self.quiet() {
                self.wait = self.target;
                self.stirred = self.stir;
            }
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let Some(early) = p.get(4) {
            self.early = *early;
        }
    }

    fn clock(&mut self, frame: u64) {
        self.now = frame;
    }

    fn run(&mut self, [xl, xr]: [f32; 2]) -> [f32; 2] {
        let now = self.now;
        self.now = now.wrapping_add(1);
        self.wander(now);
        // (Frozen, what comes in is shut out before anything else: an empty
        // frozen room fed sound stays empty.)
        let (xl, xr) = if self.frozen { (0.0, 0.0) } else { (xl, xr) };
        let silent_in = xl == 0.0 && xr == 0.0;
        if silent_in && self.empty {
            return [0.0, 0.0];
        }
        if !silent_in {
            self.idle = 0;
            self.empty = false;
        }
        glide(&mut self.wait, self.target, self.glide);
        let wait = self.wait;
        let early = self.early * EARLY_LEVEL * SEND;
        let feed = self.early_at[3].0;
        let mut sent = [0.0f32; 2];
        let mut heard = [0.0f32; 2];
        for (side, x) in [xl, xr].into_iter().enumerate() {
            let (Some(floor), Some(ring), Some(diffusers)) = (
                self.floor.get_mut(side),
                self.early_rings.get_mut(side),
                self.diffusers.get_mut(side),
            ) else {
                continue;
            };
            let low_cut = x - floor.run(x);
            ring.push(if low_cut.abs() < TINY { 0.0 } else { low_cut });
            if early > 0.0 {
                let places = self.early_at.map(|(at, ..)| ring.place(wait + at));
                let taps = places.map(|(whole, _)| ring.taps(whole));
                let all = read_all(&taps, &places.map(|(_, frac)| frac));
                for ((_, near, far), h) in self.early_at.into_iter().zip(all) {
                    let (a, b) = if side == 0 { (near, far) } else { (far, near) };
                    heard[0] += a * h;
                    heard[1] += b * h;
                }
            }
            // (The tail hears the room from the middle of its reflections on.)
            let mut input = ring.read(wait + feed) * SEND;
            for d in diffusers.iter_mut() {
                input = d.run(input);
            }
            if let Some(s) = sent.get_mut(side) {
                *s = input;
            }
        }
        if now.is_multiple_of(STEP) {
            // Under -140 dB everywhere for longer than a pass through the
            // network: what is left is nothing.
            let still = silent_in && self.store.iter().all(|s| s.abs() < STILL);
            self.idle = if still {
                self.idle.saturating_add(STEP)
            } else {
                0
            };
            if self.idle >= self.settle {
                self.rest();
                return [0.0, 0.0];
            }
        }
        let tapped = if self.frozen {
            self.lines.each_ref().map(|line| line.ring.back(line.held))
        } else {
            let mut taps = [[0.0; 4]; LINES];
            for ((four, line), whole) in taps.iter_mut().zip(&self.lines).zip(self.whole) {
                *four = line.ring.taps(whole);
            }
            read_all(&taps, &self.frac)
        };
        let shaped = self.highs.run(self.lows.run(tapped.map(f64::from)));
        for ((store, x), mid) in self.store.iter_mut().zip(shaped).zip(self.mid) {
            *store = (x * mid) as f32;
        }
        // (Scaled below to lose nothing.)
        let y = hadamard(self.store);
        // Two other rows of the same transform are the outputs: orthogonal
        // mixes of every line, so the sides are unrelated and each is dense.
        // (Each side's reflections reach both outputs, mirrored: halved, a
        // source in the middle is as loud in them as one side's alone.)
        let l = y[LINES / 2] + 0.5 * early * heard[0];
        let r = y[1] + 0.5 * early * heard[1];
        let scale = (LINES as f32).sqrt().recip();
        let [sl, sr] = sent;
        let (mid, side) = (0.5 * (sl + sr), 0.5 * (sl - sr));
        // (Frozen, nothing more is sent in: not even what was already on its
        // way through the pre-delay and the diffusers.)
        let (mid, side) = if self.frozen { (0.0, 0.0) } else { (mid, side) };
        let mut back = [0.0f32; LINES];
        for (two, y) in back.as_chunks_mut().0.iter_mut().zip(y.as_chunks().0) {
            let ([even, odd], [a, b]) = (two, *y);
            *even = a * scale + (mid + side);
            *odd = b * scale + (mid - side);
        }
        for w in &mut back {
            *w = if w.abs() < TINY { 0.0 } else { *w };
        }
        for (line, w) in self.lines.iter_mut().zip(back) {
            line.ring.push(w);
        }
        [l, r]
    }

    fn reset(&mut self) {
        self.rest();
        self.epoch = None;
    }

    /// Whether it has been emptied (and nothing has come in since).
    fn quiet(&self) -> bool {
        self.empty
    }
}
const DATTORRO: f32 = 29_761.0;

/// A fractional-delay Schroeder allpass for [`Plate`]'s reverberation tank.
#[derive(Clone, Debug)]
struct PlateAllpass {
    ring: Ring<f32>,
    delay: f32,
    gain: f32,
}

impl PlateAllpass {
    fn new(max: usize, delay: f32, gain: f32) -> PlateAllpass {
        PlateAllpass {
            ring: Ring::new(max + 4),
            delay,
            gain,
        }
    }

    fn tap(&self, ago: f32) -> f32 {
        self.ring.read(ago)
    }

    fn run(&mut self, x: f32) -> f32 {
        let held = self.ring.read(self.delay);
        let w = x + self.gain * held;
        self.ring.push(if w.abs() < TINY { 0.0 } else { w });
        held - self.gain * w
    }
}

/// Dattorro figure-of-eight plate reverb tank (mono in, stereo out).
#[derive(Clone, Debug)]
pub struct Plate {
    scale: f32,
    pre: Ring<f32>,
    band: f32,
    diffusers: [PlateAllpass; 4],
    ap1: [PlateAllpass; 2],
    d1: [Ring<f32>; 2],
    lp: [f32; 2],
    ap2: [PlateAllpass; 2],
    d2: [Ring<f32>; 2],
    lfo: f32,
    lfo_step: f32,
    pub decay: f32,
    pub damp: f32,
    pub predelay: f32,
}

impl Plate {
    pub fn new(rate: f32) -> Plate {
        let rate = crate::rate(rate);
        let k = rate / DATTORRO;
        let ap = |len: f32, g: f32| {
            PlateAllpass::new((len * k) as usize + (16.0 * k) as usize + 8, len * k, g)
        };
        let line = |len: f32| Ring::new((len * k) as usize + 8);
        Plate {
            scale: k,
            pre: Ring::new((rate * 0.2) as usize + 4),
            band: 0.0,
            diffusers: [
                ap(142.0, 0.75),
                ap(107.0, 0.75),
                ap(379.0, 0.625),
                ap(277.0, 0.625),
            ],
            ap1: [ap(672.0, -0.7), ap(908.0, -0.7)],
            d1: [line(4453.0), line(4217.0)],
            lp: [0.0; 2],
            ap2: [ap(1800.0, 0.5), ap(2656.0, 0.5)],
            d2: [line(3720.0), line(3163.0)],
            lfo: 0.0,
            lfo_step: 1.0 / rate,
            decay: 0.7,
            damp: 0.3,
            predelay: 0.0,
        }
    }

    /// One mono sample in, stereo plate taps out.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let k = self.scale;
        let x = if x.is_finite() { x } else { 0.0 };
        let predelay = if self.predelay.is_finite() {
            self.predelay.max(0.0)
        } else {
            0.0
        };
        self.pre.push(if x.abs() < TINY { 0.0 } else { x });
        let x = self.pre.read(1.0 + predelay);
        self.band += 0.9995 * (x - self.band);
        if self.band.abs() < TINY {
            self.band = 0.0;
        }
        let mut d = self.band * 0.5;
        for ap in &mut self.diffusers {
            d = ap.run(d);
        }
        let decay = if self.decay.is_finite() {
            self.decay.clamp(0.0, 0.99)
        } else {
            0.0
        };
        let damp = if self.damp.is_finite() {
            self.damp.clamp(0.0, 0.99)
        } else {
            0.0
        };
        let [d2l, d2r] = &self.d2;
        let fed = [
            d + decay * d2r.read(3163.0 * k),
            d + decay * d2l.read(3720.0 * k),
        ];
        self.lfo = (self.lfo + self.lfo_step).fract();
        let wobble = [sin_turns(self.lfo), sin_turns(self.lfo + 0.25)];
        let base = [672.0 * k, 908.0 * k];
        for side in 0..2 {
            let (Some(ap1), Some(d1), Some(lp), Some(ap2), Some(d2)) = (
                self.ap1.get_mut(side),
                self.d1.get_mut(side),
                self.lp.get_mut(side),
                self.ap2.get_mut(side),
                self.d2.get_mut(side),
            ) else {
                continue;
            };
            ap1.delay = base.get(side).copied().unwrap_or(672.0)
                + 16.0 * k * wobble.get(side).copied().unwrap_or(0.0);
            let w1 = ap1.run(fed.get(side).copied().unwrap_or(0.0));
            d1.push(if w1.abs() < TINY { 0.0 } else { w1 });
            let len = if side == 0 { 4453.0 } else { 4217.0 };
            let held = d1.read(len * k);
            *lp = held + (*lp - held) * damp;
            if lp.abs() < TINY {
                *lp = 0.0;
            }
            let w2 = ap2.run(*lp * decay);
            d2.push(if w2.abs() < TINY { 0.0 } else { w2 });
        }
        let [d1l, d1r] = &self.d1;
        let [ap2l, ap2r] = &self.ap2;
        let [d2l, d2r] = &self.d2;
        let t = |line: &Ring<f32>, n: f32| line.read(n * k);
        let a = |ap: &PlateAllpass, n: f32| ap.tap(n * k);
        let l = t(d1r, 266.0) + t(d1r, 2974.0) - a(ap2r, 1913.0) + t(d2r, 1996.0)
            - t(d1l, 1990.0)
            - a(ap2l, 187.0)
            - t(d2l, 1066.0);
        let r = t(d1l, 353.0) + t(d1l, 3627.0) - a(ap2l, 1228.0) + t(d2l, 2673.0)
            - t(d1r, 2111.0)
            - a(ap2r, 335.0)
            - t(d2r, 121.0);
        (0.6 * l, 0.6 * r)
    }
}
crate::restore_copy!(Shelves);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::White;

    /// The rounds done row against row are the plain transform, and many
    /// places read by one loop are each read as [`Ring::read`] reads it, to
    /// the bit.
    #[test]
    fn side_by_side_is_the_same_to_the_bit() {
        let mut noise = White::new(3);
        let mut ring = Ring::new(100);
        for _ in 0..200 {
            let y: [f32; LINES] = std::array::from_fn(|_| noise.sample());
            let mut plain = y;
            let mut h = 1;
            while h < LINES {
                for pair in plain.chunks_exact_mut(2 * h) {
                    let (a, b) = pair.split_at_mut(h);
                    for (p, q) in a.iter_mut().zip(b) {
                        (*p, *q) = (*p + *q, *p - *q);
                    }
                }
                h *= 2;
            }
            assert_eq!(hadamard(y).map(f32::to_bits), plain.map(f32::to_bits));

            ring.push(noise.sample());
            // (Before its beginning and past its end too.)
            let at: [f32; 8] = std::array::from_fn(|_| 50.0 + 60.0 * noise.sample());
            let places = at.map(|ago| ring.place(ago));
            let all = read_all(&places.map(|p| ring.taps(p.0)), &places.map(|p| p.1));
            assert_eq!(
                all.map(f32::to_bits),
                at.map(|ago| ring.read(ago).to_bits())
            );
        }
    }
}
