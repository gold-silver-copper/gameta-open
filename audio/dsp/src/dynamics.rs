//! Dynamics: a compressor that can listen to a sidechain, and a look-ahead
//! true-peak limiter.

use crate::filter::TINY;
use crate::part::{Part, Table};
use crate::ring::Ring;
use crate::smooth::{coef, glide};
use crate::truepeak::{REACH, SHORT, TruePeak};

/// Decibels to a linear gain.
fn gain_of(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A stereo compressor whose two sides share one gain (the image stays put).
/// It follows the level of its key, the louder side's magnitude (rising at
/// `ATTACK`, falling at `RELEASE`), and presses what is over `THRESHOLD` to
/// `RATIO`:1, along the quadratic soft knee of Giannoulis, Massberg and Reiss
/// (JAES 2012) over `KNEE` dB about the threshold; `MAKEUP` gives the level
/// back, gliding to a new value over some 50 ms so a turned knob never
/// clicks. Its key is what it compresses, unless a sidechain gives another
/// (the bass pumped by the kick).
#[derive(Clone, Debug)]
pub struct Compressor {
    rate: f32,
    env: f32,
    attack: f32,
    release: f32,
    threshold_db: f32,
    below_knee: f32,
    slope: f32,
    knee: f32,
    /// The make-up gain now, where it glides to, and how fast.
    makeup: f32,
    target: f32,
    glide: f32,
    /// Whether the last frame it pressed was silence.
    silent: bool,
}

/// Seconds a new make-up gain takes to arrive (most of the way).
const MAKEUP_GLIDE: f32 = 0.05;

crate::params!(Compressor {
    THRESHOLD: Db = Block(-60.0, 0.0, -18.0),
    RATIO: Ratio = Block(1.0, 30.0, 4.0),
    ATTACK: Seconds = Block(0.000_1, 0.5, 0.01),
    RELEASE: Seconds = Block(0.005, 3.0, 0.15),
    KNEE: Db = Block(0.0, 24.0, 6.0),
    MAKEUP: Db = Audio(-24.0, 24.0, 0.0),
});

impl Compressor {
    pub fn new(rate: f32) -> Compressor {
        let mut c = Compressor {
            rate: crate::rate(rate),
            env: 0.0,
            attack: 0.0,
            release: 0.0,
            threshold_db: 0.0,
            below_knee: 0.0,
            slope: 0.0,
            knee: 0.0,
            makeup: 1.0,
            target: 1.0,
            glide: 0.0,
            silent: true,
        };
        c.glide = coef(c.rate, MAKEUP_GLIDE);
        let d = Compressor::TABLE.defaults();
        c.set(&d);
        c
    }

    fn makeup(&mut self, db: f32) {
        self.target = gain_of(db);
        // (With no level followed and nothing coming through, nothing is
        // heard of a glide: it has arrived. A sound coming through with its
        // key silent hears the glide.)
        if self.env == 0.0 && self.silent {
            self.makeup = self.target;
        }
    }

    /// The gain its curve gives a level that is `over` dB over the threshold.
    pub fn curve(&self, over: f32) -> f32 {
        let w = self.knee;
        let db = if w <= 0.0 {
            if over <= 0.0 { return 1.0; }
            self.slope * over
        } else if over <= -0.5 * w {
            return 1.0;
        } else if over < 0.5 * w {
            let into = over + 0.5 * w;
            self.slope * into * into / (2.0 * w)
        } else {
            self.slope * over
        };
        gain_of(db)
    }

    /// The level it follows now.
    pub fn level(&self) -> f32 {
        self.env
    }
}

impl Part for Compressor {
    type Frame = [f32; 2];
    const PARAMS: Table = Compressor::TABLE;
    const KEYED: bool = true;

    fn set(&mut self, p: &[f32]) {
        if let [threshold, ratio, attack, release, knee, makeup, ..] = *p {
            self.threshold_db = threshold;
            self.below_knee = gain_of(threshold - 0.5 * knee.max(0.0));
            self.slope = 1.0 / ratio.max(1.0) - 1.0;
            self.attack = coef(self.rate, attack);
            self.release = coef(self.rate, release);
            self.knee = knee;
            self.makeup(makeup);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let Some(makeup) = p.get(5) {
            self.makeup(*makeup);
        }
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.run_keyed(x, x)
    }

    fn run_keyed(&mut self, [l, r]: [f32; 2], [kl, kr]: [f32; 2]) -> [f32; 2] {
        self.silent = l == 0.0 && r == 0.0;
        let level = kl.abs().max(kr.abs());
        let c = if level > self.env {
            self.attack
        } else {
            self.release
        };
        self.env += c * (level - self.env);
        if self.env < TINY {
            self.env = 0.0;
        }
        glide(&mut self.makeup, self.target, self.glide);
        let g = if self.slope == 0.0 || self.env <= self.below_knee {
            self.makeup
        } else {
            let over = 20.0 * self.env.log10() - self.threshold_db;
            self.curve(over) * self.makeup
        };
        [l * g, r * g]
    }

    fn reset(&mut self) {
        self.env = 0.0;
        self.makeup = self.target;
        self.silent = true;
    }

    /// (Quiet only when nothing came through its last frame either: a sound
    /// coming through with its key silent is pressed by nothing, but it is
    /// heard, and a new make-up must glide over it.)
    fn quiet(&self) -> bool {
        self.env == 0.0 && self.makeup == self.target && self.silent
    }
}

/// Frames of look-ahead: the gain falls over this long before a peak arrives.
const AHEAD: usize = 128;

/// A look-ahead true-peak limiter for a master bus: the gain falls smoothly
/// before a peak arrives (over [`AHEAD`] frames) instead of clipping it, and
/// recovers over `RELEASE` seconds. Both sides share one gain. Its latency is
/// the look-ahead and what reading between samples takes.
///
/// What it holds: no sample leaves over `CEILING`, whatever comes in. Between
/// samples (the true peak, read by [`TruePeak`]), sound up to 0.45 of the rate
/// leaves at or under the ceiling too: a point between samples is taken to be
/// [`SHORT`] of what it reads.
#[derive(Clone, Debug)]
pub struct Limiter {
    rate: f32,
    /// The signal, delayed by the latency.
    delay: Ring<[f32; 2]>,
    peaks: [TruePeak; 2],
    /// The running minimum of the gain recent frames need: a ring of
    /// (frame number, need) whose needs rise from front to back, so the
    /// front is the window's minimum.
    queue: Vec<(u64, f32)>,
    front: usize,
    len: usize,
    count: u64,
    /// The running minimum's recent values, for the running average, and how
    /// many of them are under 1 (none: the sum is exact again).
    held: Ring<f32>,
    under: usize,
    sum: f64,
    gain: f32,
    release: f32,
    ceiling: f32,
}

crate::params!(Limiter {
    CEILING: Db = Block(-24.0, 0.0, -1.0),
    RELEASE: Seconds = Block(0.01, 2.0, 0.12),
});

impl Limiter {
    /// The window a need is the minimum over: one longer than the look-ahead,
    /// and REACH longer either side, so the gain has stopped moving over the
    /// samples a peak between two is made of.
    const WINDOW: usize = AHEAD + 1 + 2 * REACH;
    /// The frames the moving average runs over.
    const AVERAGE: usize = AHEAD + 1;

    pub fn new(rate: f32) -> Limiter {
        let mut held = Ring::new(Self::AVERAGE);
        for _ in 0..Self::AVERAGE {
            held.push(1.0);
        }
        let mut l = Limiter {
            rate: crate::rate(rate),
            delay: Ring::new(Self::LATENCY + 1),
            peaks: [TruePeak::default(), TruePeak::default()],
            queue: vec![(0, 1.0); Self::WINDOW],
            front: 0,
            len: 0,
            count: 0,
            held,
            under: 0,
            sum: Self::AVERAGE as f64,
            gain: 1.0,
            release: 0.0,
            ceiling: 1.0,
        };
        let d = Limiter::TABLE.defaults();
        l.set(&d);
        l
    }
}

impl Part for Limiter {
    type Frame = [f32; 2];
    const PARAMS: Table = Limiter::TABLE;
    /// A frame's need is known REACH frames after it (a point between two
    /// samples is made of that many either side) and is held REACH frames
    /// either side of it.
    const LATENCY: usize = AHEAD + 2 * REACH;

    fn set(&mut self, p: &[f32]) {
        if let [ceiling, release, ..] = *p {
            self.ceiling = gain_of(ceiling);
            self.release = coef(self.rate, release);
        }
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let [l, r] = x;
        let ceiling = self.ceiling;
        self.delay.push(x);
        let [pl, pr] = &mut self.peaks;
        let between = pl.read(l).max(pr.read(r));
        let [ol, or] = self.delay.back(REACH);
        let peak = ol.abs().max(or.abs()).max(between / SHORT);
        let need = if peak > ceiling { ceiling / peak } else { 1.0 };
        // The least gain any frame in the window needs, then averaged over the
        // window: every average that touches a peak's frame is at most that
        // peak's need, so the peak leaves at or under the ceiling.
        let cap = self.queue.len();
        while self.len > 0
            && self
                .queue
                .get(self.front)
                .is_some_and(|(t, _)| t + (cap as u64) <= self.count)
        {
            self.front = (self.front + 1) % cap;
            self.len -= 1;
        }
        while self.len > 0 {
            let back = (self.front + self.len - 1) % cap;
            if self.queue.get(back).is_some_and(|(_, g)| *g >= need) {
                self.len -= 1;
            } else {
                break;
            }
        }
        if let Some(slot) = self.queue.get_mut((self.front + self.len) % cap) {
            *slot = (self.count, need);
            self.len += 1;
        }
        self.count += 1;
        let min = self.queue.get(self.front).map_or(1.0, |(_, g)| *g);
        let old = self.held.back(Self::AVERAGE - 1);
        self.held.push(min);
        self.under = self.under + usize::from(min < 1.0) - usize::from(old < 1.0);
        self.sum = if self.under == 0 {
            Self::AVERAGE as f64
        } else {
            self.sum + f64::from(min) - f64::from(old)
        };
        let smooth = (self.sum / Self::AVERAGE as f64) as f32;
        // Falls at once (the average already ramps), rises at the release.
        if smooth < self.gain {
            self.gain = smooth;
        } else {
            glide(&mut self.gain, smooth, self.release);
        }
        let [dl, dr] = self.delay.back(Self::LATENCY);
        let g = self.gain;
        // Rounding in the running sum must never let a peak through.
        let clamp = |x: f32| (x * g).max(-ceiling).min(ceiling);
        [clamp(dl), clamp(dr)]
    }

    fn reset(&mut self) {
        self.delay.clear();
        self.peaks.iter_mut().for_each(TruePeak::clear);
        self.queue.fill((0, 1.0));
        (self.front, self.len, self.count) = (0, 0, 0);
        self.held.clear();
        for _ in 0..Self::AVERAGE {
            self.held.push(1.0);
        }
        self.under = 0;
        self.sum = Self::AVERAGE as f64;
        self.gain = 1.0;
    }

    fn quiet(&self) -> bool {
        self.gain == 1.0
            && self.under == 0
            && self.delay.silent()
            && self.peaks.iter().all(TruePeak::silent)
    }
}
crate::restore_fields!(Compressor {
    rate,
    env,
    attack,
    release,
    threshold_db,
    below_knee,
    slope,
    knee,
    makeup,
    target,
    glide,
    silent
});
