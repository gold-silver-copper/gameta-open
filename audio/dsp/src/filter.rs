//! Filters, each a [`Part`]: the RBJ biquad in every mode (and the
//! K-weighting of loudness built from two), a one-pole, a state-variable
//! filter whose cutoff and resonance can move every sample, and the two
//! saturating zero-delay-feedback ladders of analog synthesisers (a
//! transistor ladder and a TB-303's diode ladder), with the 303's accent and
//! slide.
//!
//! Every filter lets its state go to exact zero once it is under
//! [`TINY`] (some -480 dB), inside `run`: a filter fed silence ends quiet.

use crate::part::{Part, Table};
use crate::unit;
use std::f32::consts::{PI, TAU};

/// State under this is let go to exact zero (far under anything heard, far
/// over a denormal).
pub(crate) const TINY: f32 = 1e-24;

/// Which response a [`Biquad`] has (fixed when it is made).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Passes everything as it is.
    Identity,
    Lowpass,
    Highpass,
    /// Unity gain at the centre.
    Bandpass,
    /// Silence at the centre, unity far from it.
    Notch,
    /// Unity everywhere; the phase turns through 180 degrees at the frequency.
    Allpass,
    /// Linkwitz-Riley second-order all-pass (`highpass - lowpass` at Q 0.5):
    /// the Q is ignored.
    Crossover,
    /// A bell: the gain about the frequency.
    Peak,
    /// The gain below the frequency, unity above.
    LowShelf,
    /// The gain above the frequency, unity below.
    HighShelf,
}

/// A second-order filter (RBJ cookbook), transposed direct form II, in
/// double precision (in single precision a cutoff far below the rate, a 28 Hz
/// high-pass, rounds into audible noise). Its response is fixed when it is
/// made ([`Mode`]); `FREQ` (clamped to 10 Hz..0.45 of the rate), `Q` and
/// `GAIN` (for a bell or a shelf) are block-rate parameters: a change costs a
/// cosine, a sine and a power, and keeps the state. A bell with these three
/// is a parametric EQ band.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    mode: Mode,
    rate: f32,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

crate::params!(Biquad {
    FREQ: Hz = Block(10.0, 24_000.0, 1_000.0),
    Q: Ratio = Block(0.05, 40.0, 0.707),
    GAIN: Db = Block(-36.0, 36.0, 0.0),
});

impl Default for Biquad {
    fn default() -> Biquad {
        Biquad::identity()
    }
}

impl Biquad {
    /// A biquad of `mode` at `rate`, at its parameters' defaults.
    pub fn new(mode: Mode, rate: f32) -> Biquad {
        let mut f = Biquad {
            mode,
            rate: crate::rate(rate),
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        let d = Biquad::TABLE;
        let [freq, q, gain] = [0, 1, 2].map(|i| d.slice().get(i).map_or(0.0, |p| p.default));
        f.tune(freq, q, gain);
        f
    }

    /// A biquad of `mode` at `rate` set to `freq`, `q` and `db`.
    pub fn with(mode: Mode, rate: f32, freq: f32, q: f32, db: f32) -> Biquad {
        let mut f = Biquad::new(mode, rate);
        f.tune(freq, q, db);
        f
    }

    pub fn identity() -> Biquad {
        Biquad::new(Mode::Identity, 44_100.0)
    }

    pub fn lowpass(rate: f32, freq: f32, q: f32) -> Biquad {
        Biquad::with(Mode::Lowpass, rate, freq, q, 0.0)
    }

    pub fn highpass(rate: f32, freq: f32, q: f32) -> Biquad {
        Biquad::with(Mode::Highpass, rate, freq, q, 0.0)
    }

    pub fn bandpass(rate: f32, freq: f32, q: f32) -> Biquad {
        Biquad::with(Mode::Bandpass, rate, freq, q, 0.0)
    }

    pub fn notch(rate: f32, freq: f32, q: f32) -> Biquad {
        Biquad::with(Mode::Notch, rate, freq, q, 0.0)
    }

    pub fn allpass(rate: f32, freq: f32, q: f32) -> Biquad {
        Biquad::with(Mode::Allpass, rate, freq, q, 0.0)
    }

    pub fn lr2_allpass(rate: f32, freq: f32) -> Biquad {
        Biquad::with(Mode::Crossover, rate, freq, 0.5, 0.0)
    }

    pub fn peak(rate: f32, freq: f32, q: f32, db: f32) -> Biquad {
        Biquad::with(Mode::Peak, rate, freq, q, db)
    }

    pub fn lowshelf(rate: f32, freq: f32, q: f32, db: f32) -> Biquad {
        Biquad::with(Mode::LowShelf, rate, freq, q, db)
    }

    pub fn highshelf(rate: f32, freq: f32, q: f32, db: f32) -> Biquad {
        Biquad::with(Mode::HighShelf, rate, freq, q, db)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Its coefficients for `freq`, `q` and `db` (keeping its state), worked
    /// out in double precision: `1 - cos w` of a corner far under the rate
    /// is lost in single.
    fn tune(&mut self, freq: f32, q: f32, db: f32) {
        // (Held to its range as the parameter is given, in single precision.)
        let freq = f64::from(freq.max(10.0).min(self.rate * 0.45));
        let q = f64::from(q.max(0.05));
        let rate = f64::from(self.rate);
        let w = std::f64::consts::TAU * freq / rate;
        let (c, a) = (w.cos(), w.sin() / (2.0 * q));
        let g = 10f64.powf(f64::from(db) / 40.0);
        let (b, den) = match self.mode {
            Mode::Identity => ([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            Mode::Lowpass => (
                [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
                [1.0 + a, -2.0 * c, 1.0 - a],
            ),
            Mode::Highpass => (
                [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
                [1.0 + a, -2.0 * c, 1.0 - a],
            ),
            Mode::Bandpass => ([a, 0.0, -a], [1.0 + a, -2.0 * c, 1.0 - a]),
            Mode::Notch => ([1.0, -2.0 * c, 1.0], [1.0 + a, -2.0 * c, 1.0 - a]),
            Mode::Allpass => ([1.0 - a, -2.0 * c, 1.0 + a], [1.0 + a, -2.0 * c, 1.0 - a]),
            Mode::Crossover => {
                let a = w.sin();
                ([c, -2.0, c], [1.0 + a, -2.0 * c, 1.0 - a])
            }
            Mode::Peak => (
                [1.0 + a * g, -2.0 * c, 1.0 - a * g],
                [1.0 + a / g, -2.0 * c, 1.0 - a / g],
            ),
            Mode::LowShelf => {
                let s = 2.0 * g.sqrt() * a;
                (
                    [
                        g * ((g + 1.0) - (g - 1.0) * c + s),
                        2.0 * g * ((g - 1.0) - (g + 1.0) * c),
                        g * ((g + 1.0) - (g - 1.0) * c - s),
                    ],
                    [
                        (g + 1.0) + (g - 1.0) * c + s,
                        -2.0 * ((g - 1.0) + (g + 1.0) * c),
                        (g + 1.0) + (g - 1.0) * c - s,
                    ],
                )
            }
            Mode::HighShelf => {
                let s = 2.0 * g.sqrt() * a;
                (
                    [
                        g * ((g + 1.0) + (g - 1.0) * c + s),
                        -2.0 * g * ((g - 1.0) + (g + 1.0) * c),
                        g * ((g + 1.0) + (g - 1.0) * c - s),
                    ],
                    [
                        (g + 1.0) - (g - 1.0) * c + s,
                        2.0 * ((g - 1.0) - (g + 1.0) * c),
                        (g + 1.0) - (g - 1.0) * c - s,
                    ],
                )
            }
        };
        let [b0, b1, b2] = b;
        let [a0, a1, a2] = den;
        (self.b0, self.b1, self.b2) = (b0 / a0, b1 / a0, b2 / a0);
        (self.a1, self.a2) = (a1 / a0, a2 / a0);
    }

    /// The filter's gain at `freq` Hz (its magnitude response), computed,
    /// not measured.
    pub fn gain_at(&self, freq: f32) -> f32 {
        let w = f64::from(TAU * freq / self.rate);
        let (c1, s1, c2, s2) = (w.cos(), -w.sin(), (2.0 * w).cos(), -(2.0 * w).sin());
        let num = (
            self.b0 + self.b1 * c1 + self.b2 * c2,
            self.b1 * s1 + self.b2 * s2,
        );
        let den = (
            1.0 + self.a1 * c1 + self.a2 * c2,
            self.a1 * s1 + self.a2 * s2,
        );
        ((num.0 * num.0 + num.1 * num.1) / (den.0 * den.0 + den.1 * den.1)).sqrt() as f32
    }

    /// ITU-R BS.1770's K-weighting at `rate`: its shelf (+4 dB above about
    /// 1.7 kHz, the head's effect) and its high-pass at 38 Hz, from the analog
    /// prototypes of the standard's 48 kHz coefficients (as libebur128 derives
    /// them), as one part with no parameters.
    pub fn k_weighting(rate: f32) -> KWeighting {
        let rate = crate::rate(rate);
        let k = |f0: f64| {
            let f = f0.min(f64::from(rate) * 0.45);
            (std::f64::consts::PI * f / f64::from(rate)).tan()
        };
        let (k1, q1) = (k(1_681.974_450_955_533), 0.707_175_236_955_419_6);
        let vh = 10f64.powf(3.999_843_853_973_347 / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let (k2, q2) = (k(38.135_470_876_024_44), 0.500_327_037_323_877_3);
        let stage = |[b0, b1, b2]: [f64; 3], [a0, a1, a2]: [f64; 3]| Biquad {
            mode: Mode::Identity,
            rate,
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        };
        KWeighting([
            stage(
                [
                    vh + vb * k1 / q1 + k1 * k1,
                    2.0 * (k1 * k1 - vh),
                    vh - vb * k1 / q1 + k1 * k1,
                ],
                [
                    1.0 + k1 / q1 + k1 * k1,
                    2.0 * (k1 * k1 - 1.0),
                    1.0 - k1 / q1 + k1 * k1,
                ],
            ),
            stage(
                [1.0, -2.0, 1.0],
                [
                    1.0 + k2 / q2 + k2 * k2,
                    2.0 * (k2 * k2 - 1.0),
                    1.0 - k2 / q2 + k2 * k2,
                ],
            ),
        ])
    }
}

impl Part for Biquad {
    type Frame = f32;
    const PARAMS: Table = Biquad::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [freq, q, db, ..] = *p {
            self.tune(freq, q, db);
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if self.z1.abs() + self.z2.abs() < f64::from(TINY) {
            (self.z1, self.z2) = (0.0, 0.0);
        }
        y as f32
    }

    fn reset(&mut self) {
        (self.z1, self.z2) = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.z1 == 0.0 && self.z2 == 0.0
    }
}

/// ITU-R BS.1770's K-weighting: two fixed biquads ([`Biquad::k_weighting`]).
#[derive(Clone, Copy, Debug)]
pub struct KWeighting([Biquad; 2]);

impl Part for KWeighting {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: f32) -> f32 {
        let [shelf, low] = &mut self.0;
        low.run(shelf.run(x))
    }

    fn reset(&mut self) {
        self.0.iter_mut().for_each(Biquad::reset);
    }

    fn quiet(&self) -> bool {
        self.0.iter().all(Biquad::quiet)
    }
}

/// A one-pole low-pass (6 dB per octave); [`OnePole::high`] is the high-pass
/// it leaves. `FREQ` is audio rate (an exponential a change).
#[derive(Clone, Copy, Debug)]
pub struct OnePole {
    rate: f32,
    a: f32,
    y: f32,
}

crate::params!(OnePole {
    FREQ: Hz = Audio(0.0, 24_000.0, 1_000.0),
});

impl Default for OnePole {
    fn default() -> OnePole {
        OnePole::new(crate::SR, 0.0)
    }
}

impl OnePole {
    pub fn new(rate: f32, freq: f32) -> OnePole {
        let mut f = OnePole {
            rate: crate::rate(rate),
            a: 0.0,
            y: 0.0,
        };
        f.set(&[freq]);
        f
    }

    /// Its coefficient: how much of the way to its input it goes a sample.
    pub(crate) fn step(&self) -> f32 {
        self.a
    }

    /// The high-pass: what the low-pass leaves of `x`.
    pub fn high(&mut self, x: f32) -> f32 {
        x - self.run(x)
    }
}

impl Part for OnePole {
    type Frame = f32;
    const PARAMS: Table = OnePole::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [freq, ..] = *p {
            let rate = self.rate;
            self.a = 1.0 - (-TAU * freq.clamp(0.0, rate * 0.45) / rate).exp();
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        if self.y.abs() < TINY {
            self.y = 0.0;
        }
        self.y
    }

    fn reset(&mut self) {
        self.y = 0.0;
    }

    fn quiet(&self) -> bool {
        self.y == 0.0
    }
}

/// Every output of a state-variable filter for one input sample.
#[derive(Clone, Copy, Debug, Default)]
pub struct SvfOut {
    pub low: f32,
    pub band: f32,
    pub high: f32,
    pub notch: f32,
    /// Low minus high: a resonant peak at the cutoff.
    pub peak: f32,
    pub all: f32,
}

/// Which output of a [`Svf`] its `run` gives (fixed when it is made).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SvfMode {
    #[default]
    Low,
    Band,
    High,
    Notch,
    Peak,
    All,
}

/// A state-variable filter (Simper's trapezoidal form): stable and in tune
/// up to near Nyquist, and its `CUTOFF` and `Q` can change every sample
/// without clicks. [`Svf::outputs`] gives every mode at once; as a part it
/// gives the one its [`SvfMode`] names.
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    rate: f32,
    mode: SvfMode,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    ic1: f32,
    ic2: f32,
}

crate::params!(Svf {
    CUTOFF: Hz = Audio(1.0, 24_000.0, 1_000.0),
    Q: Ratio = Audio(0.05, 40.0, 0.707),
});

impl Default for Svf {
    /// At the usual rate ([`crate::SR`]), open at 1 kHz.
    fn default() -> Svf {
        Svf::new(crate::SR, 1_000.0, 0.707)
    }
}

impl Svf {
    pub fn new(rate: f32, freq: f32, q: f32) -> Svf {
        let mut f = Svf {
            rate: crate::rate(rate),
            mode: SvfMode::Low,
            k: 1.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            ic1: 0.0,
            ic2: 0.0,
        };
        f.set(&[freq, q]);
        f
    }

    /// Tuned as `other` is (its cutoff and Q), its own state kept: one
    /// coefficient calculation for a cascade of sections tuned alike.
    pub fn tuned_as(&mut self, other: &Svf) {
        (self.k, self.a1, self.a2, self.a3) = (other.k, other.a1, other.a2, other.a3);
    }

    /// The same filter giving `mode` from its `run`.
    pub fn mode(mut self, mode: SvfMode) -> Svf {
        self.mode = mode;
        self
    }

    /// Sets cutoff frequency (Hz) and resonance `q` directly.
    #[inline]
    pub fn tune(&mut self, freq: f32, q: f32) {
        self.set(&[freq, q]);
    }

    /// Tunes cutoff frequency (Hz) and resonance `q`, then runs one sample
    /// and returns every mode.
    #[inline]
    pub fn tick(&mut self, freq: f32, q: f32, x: f32) -> SvfOut {
        self.set(&[freq, q]);
        self.outputs(x)
    }

    /// One sample in, every mode out.
    #[inline]
    pub fn outputs(&mut self, x: f32) -> SvfOut {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if self.ic1.abs() + self.ic2.abs() < TINY {
            (self.ic1, self.ic2) = (0.0, 0.0);
        }
        let (low, band) = (v2, v1);
        let high = x - self.k * band - low;
        SvfOut {
            low,
            band,
            high,
            notch: low + high,
            peak: low - high,
            all: low + high - self.k * band,
        }
    }
}

impl Part for Svf {
    type Frame = f32;
    const PARAMS: Table = Svf::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [freq, q, ..] = *p {
            let rate = self.rate;
            let g = (PI * freq.max(1.0).min(rate * 0.49) / rate).tan();
            self.k = 1.0 / q.max(0.05);
            self.a1 = 1.0 / (1.0 + g * (g + self.k));
            self.a2 = g * self.a1;
            self.a3 = g * self.a2;
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let o = self.outputs(x);
        match self.mode {
            SvfMode::Low => o.low,
            SvfMode::Band => o.band,
            SvfMode::High => o.high,
            SvfMode::Notch => o.notch,
            SvfMode::Peak => o.peak,
            SvfMode::All => o.all,
        }
    }

    fn reset(&mut self) {
        (self.ic1, self.ic2) = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.ic1 == 0.0 && self.ic2 == 0.0
    }
}

/// A trapezoidal integrator's gain for a corner at `freq` Hz (clamped to
/// 5 Hz..0.45 of `rate`): `tan(pi f / rate)`.
fn prewarp(rate: f32, freq: f32) -> f32 {
    let hi = 0.45 * rate;
    (PI * freq.clamp(5.0f32.min(hi), hi) / rate).tan()
}

/// The transistor ladder's feedback at a resonance of 1: a little over
/// the 4 at which it rings by itself, so it does from about 0.94 up.
const MOOG_K: f32 = 4.25;

/// A four-pole transistor ladder (Moog's): four one-pole low-passes in a
/// row, the last fed back to the first, solved with no sample's delay in
/// the loop (Zavalishin's zero-delay feedback, trapezoidal one-poles), so
/// it stays in tune and resonates at its cutoff up to near Nyquist. What
/// enters every stage saturates (a tanh), so driven hard it thickens and
/// compresses instead of clipping, and from a resonance of about 0.95 it
/// rings on by itself at its cutoff (it self-oscillates), as loud as its
/// tanh lets it. Its passband falls as the resonance rises, as the
/// circuit's does (to a fifth at full resonance). `CUTOFF` (5 Hz..0.45 of
/// the rate) and `RES` (0..1) move every sample; `DRIVE` (times, 1 clean at
/// moderate levels, 10 thick) is block rate.
#[derive(Clone, Copy, Debug)]
pub struct Ladder {
    rate: f32,
    s: [f32; 4],
    /// A stage's gain `g / (1 + g)`, the feedback and the drive.
    big: f32,
    k: f32,
    drive: f32,
}

crate::params!(Ladder {
    CUTOFF: Hz = Audio(5.0, 24_000.0, 1_000.0),
    RES: Ratio = Audio(0.0, 1.0, 0.0),
    DRIVE: Gain = Block(0.1, 20.0, 1.0),
});

impl Ladder {
    pub fn new(rate: f32, cutoff: f32, res: f32) -> Ladder {
        let mut f = Ladder {
            rate: crate::rate(rate),
            s: [0.0; 4],
            big: 0.0,
            k: 0.0,
            drive: 1.0,
        };
        f.set(&[cutoff, res, 1.0]);
        f
    }

    /// Moves the cutoff and resonance alone (what `track` does).
    pub fn tune(&mut self, cutoff: f32, res: f32) {
        let g = prewarp(self.rate, cutoff);
        self.big = g / (1.0 + g);
        self.k = MOOG_K * unit(res);
    }
}

/// Fast Padé-[7/6] approximation to `tanh(x)`: exact to `f32` precision for
/// `|x| <= 3`, strictly odd and monotonic within `1e-4` across `(-inf, +inf)`,
/// avoiding per-sample `libm::tanhf` calls inside ladder filter loops.
#[inline]
fn fast_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return x.tanh();
    }
    let x = x.clamp(-4.97, 4.97);
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + 28.0 * x2));
    num / den
}

impl Part for Ladder {
    type Frame = f32;
    const PARAMS: Table = Ladder::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [cutoff, res, drive, ..] = *p {
            self.tune(cutoff, res);
            self.drive = drive;
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [cutoff, res, ..] = *p {
            self.tune(cutoff, res);
        }
    }

    /// One sample in, the 24 dB-an-octave low-pass out.
    fn run(&mut self, x: f32) -> f32 {
        let x = x * self.drive;
        let g = self.big;
        // The last stage as a straight line of the ladder's input u:
        // G^4 u plus what the states give, then the loop solved for it.
        let [s1, s2, s3, s4] = self.s;
        let held = (1.0 - g) * (g * g * g * s1 + g * g * s2 + g * s3 + s4);
        let g4 = g * g * g * g;
        let y4 = (g4 * x + held) / (1.0 + self.k * g4);
        let mut v = x - self.k * y4;
        for s in &mut self.s {
            let w = (fast_tanh(v) - *s) * g;
            let y = w + *s;
            *s = y + w;
            v = y;
        }
        if self.s.iter().all(|s| s.abs() < TINY) {
            self.s = [0.0; 4];
        }
        v
    }

    fn reset(&mut self) {
        self.s = [0.0; 4];
    }

    fn quiet(&self) -> bool {
        self.s == [0.0; 4]
    }
}

/// How strongly each stage of the diode ladder is loaded by the next,
/// against how it is fed by the one before.
const DIODE_LOAD: f32 = 0.5;
/// The diode ladder's own numbers: its resonance lies this many times
/// over the corner of one of its stages (the coupled stages spread their
/// poles), and it rings by itself at a feedback of 8.62 (over the slope
/// of its feedback's saturation), so its feedback at a resonance of 1
/// rings from 0.95 up.
const DIODE_PEAK: f32 = 1.055_29;
const DIODE_K: f32 = 9.65;
/// Where the diode's saturation is centred: its feedback bends sooner one
/// way than the other (the even harmonics of a 303).
const DIODE_BIAS: f32 = 0.25;

/// A four-pole diode ladder (a TB-303's): four capacitors along a chain
/// of diodes, each stage loaded by the next (half as strongly as it is
/// fed, where the transistor ladder's stages are buffered), so the poles
/// spread, the slope is gentler and the resonance rubbery. Solved with no
/// delay in the loop: the trapezoidal step of the whole chain is a
/// tridiagonal system, solved exactly every sample (Thomas's sweep),
/// feedback and all. The feedback saturates asymmetrically (a tanh off its
/// centre) and so does what enters, so it squelches and never blows up. The
/// cutoff given is where it resonates. `CUTOFF` and `RES` move every sample
/// (a change is a four-row sweep), `DRIVE` is block rate.
#[derive(Clone, Copy, Debug)]
pub struct DiodeLadder {
    rate: f32,
    s: [f32; 4],
    g: f32,
    /// Thomas's sweep of `I - g M` for this `g`: each row's upper after
    /// the sweep, and its pivot's inverse.
    upper: [f32; 4],
    pivot: [f32; 4],
    /// How the states answer the input alone (the system solved for `g`
    /// at the first stage).
    answer: [f32; 4],
    k: f32,
    drive: f32,
}

crate::params!(DiodeLadder {
    CUTOFF: Hz = Audio(5.0, 24_000.0, 1_000.0),
    RES: Ratio = Audio(0.0, 1.0, 0.0),
    DRIVE: Gain = Block(0.1, 20.0, 1.0),
});

impl DiodeLadder {
    pub fn new(rate: f32, cutoff: f32, res: f32) -> DiodeLadder {
        let mut f = DiodeLadder {
            rate: crate::rate(rate),
            s: [0.0; 4],
            g: 0.0,
            upper: [0.0; 4],
            pivot: [0.0; 4],
            answer: [0.0; 4],
            k: 0.0,
            drive: 1.0,
        };
        f.set(&[cutoff, res, 1.0]);
        f
    }

    /// Moves the cutoff and resonance alone (what `track` does).
    pub fn tune(&mut self, cutoff: f32, res: f32) {
        let g = prewarp(self.rate, cutoff / DIODE_PEAK);
        self.g = g;
        // (The chain: 1 + (1 + load) g on the diagonal, 1 + g at its end,
        // -g under it and -load g over it.)
        let mut up = 0.0;
        for (k, (u, q)) in self.upper.iter_mut().zip(self.pivot.iter_mut()).enumerate() {
            let diagonal = if k == 3 {
                1.0 + g
            } else {
                1.0 + (1.0 + DIODE_LOAD) * g
            };
            let p = 1.0 / (diagonal + g * up);
            up = -DIODE_LOAD * g * p;
            (*u, *q) = (up, p);
        }
        self.answer = self.solve([g, 0.0, 0.0, 0.0]);
        self.k = DIODE_K * unit(res);
    }

    /// `(I - g M) y = d` for `y`.
    fn solve(&self, d: [f32; 4]) -> [f32; 4] {
        let g = self.g;
        let mut y = [0.0f32; 4];
        let mut before = 0.0;
        for ((y, d), p) in y.iter_mut().zip(d).zip(self.pivot) {
            *y = (d + g * before) * p;
            before = *y;
        }
        let [y0, y1, y2, y3] = y;
        let [u0, u1, u2, _] = self.upper;
        let y2 = y2 - u2 * y3;
        let y1 = y1 - u1 * y2;
        let y0 = y0 - u0 * y1;
        [y0, y1, y2, y3]
    }
}

impl Part for DiodeLadder {
    type Frame = f32;
    const PARAMS: Table = DiodeLadder::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [cutoff, res, drive, ..] = *p {
            self.tune(cutoff, res);
            self.drive = drive;
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [cutoff, res, ..] = *p {
            self.tune(cutoff, res);
        }
    }

    /// One sample in, the low-pass out.
    fn run(&mut self, x: f32) -> f32 {
        let x = x * self.drive;
        // The states with no input, then the input's own share: the last
        // stage is `free + answer u`.
        let free = self.solve(self.s);
        let (f4, a4) = (free[3], self.answer[3]);
        let k = self.k;
        let linear = (x - k * f4) / (1.0 + k * a4);
        let bend = |y: f32| (y + DIODE_BIAS).tanh() - DIODE_BIAS.tanh();
        let u = (x - k * bend(f4 + a4 * linear)).tanh();
        let mut out = 0.0;
        for ((s, f), a) in self.s.iter_mut().zip(free).zip(self.answer) {
            let y = f + a * u;
            *s = 2.0 * y - *s;
            out = y;
        }
        if self.s.iter().all(|s| s.abs() < TINY) {
            self.s = [0.0; 4];
        }
        out
    }

    fn reset(&mut self) {
        self.s = [0.0; 4];
    }

    fn quiet(&self) -> bool {
        self.s == [0.0; 4]
    }
}

/// Seconds a TB-303's filter envelope takes to fall 60 dB: as set for an
/// ordinary note, and on an accented one (the accent takes the shortest).
const ACID_DECAY: f32 = 1.2;
const ACID_ACCENT_DECAY: f32 = 0.2;
/// The accent's capacitor: seconds it takes to charge from the envelope,
/// and to leak away. Accents close together stack.
const ACID_CHARGE: f32 = 0.01;
const ACID_LEAK: f32 = 0.35;
/// Octaves the envelope lifts the cutoff at full envelope amount, the
/// accent's capacitor at full charge, and how much louder an accented
/// note is at its start (times, added).
const ACID_SWEEP: f32 = 3.0;
const ACID_LIFT: f32 = 1.4;
const ACID_PUNCH: f32 = 1.0;
/// Seconds a slide takes to get most of the way (its RC).
const ACID_SLIDE: f32 = 0.06;

/// What a TB-303's two RC circuits say for one sample: the pitch (Hz),
/// the cutoff (Hz) and the loudness (times).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcidStep {
    pub hz: f32,
    pub cutoff: f32,
    pub gain: f32,
}

/// A TB-303's accent and slide, the two RC circuits that make acid. A
/// note starts the filter's envelope; an accented one starts it with
/// its shortest fall, makes the note louder and charges the accent's
/// capacitor, whose charge lifts the cutoff further (a run of accents
/// climbs: the "wow"). A slid note does not start the envelope again:
/// its pitch glides there through an RC, the note before still sounding.
#[derive(Clone, Copy, Debug)]
pub struct Acid {
    env: f32,
    fall: f32,
    sweep: f32,
    accent: bool,
    /// The pitch now and where it slides to, in octaves (log2 Hz).
    at: f32,
    to: f32,
    decay: f32,
    accent_decay: f32,
    charge: f32,
    leak: f32,
    slide: f32,
}

impl Acid {
    pub fn new(rate: f32) -> Acid {
        let rate = crate::rate(rate);
        let fall = |seconds: f32| 0.001f32.powf(1.0 / (seconds * rate));
        let rc = |seconds: f32| 1.0 - (-1.0 / (seconds * rate)).exp();
        let decay = fall(ACID_DECAY);
        Acid {
            env: 0.0,
            fall: decay,
            sweep: 0.0,
            accent: false,
            at: 7.0,
            to: 7.0,
            decay,
            accent_decay: fall(ACID_ACCENT_DECAY),
            charge: rc(ACID_CHARGE),
            leak: rc(ACID_LEAK),
            slide: rc(ACID_SLIDE),
        }
    }

    /// A note of `hz`, accented or not, slid to from the note before or
    /// not (a pitch that is no pitch is ignored).
    pub fn note(&mut self, hz: f32, accent: bool, slide: bool) {
        if !(hz.is_finite() && hz > 0.0) {
            return;
        }
        self.to = hz.log2();
        self.accent = accent;
        if !slide {
            self.at = self.to;
            self.env = 1.0;
            self.fall = if accent {
                self.accent_decay
            } else {
                self.decay
            };
        }
    }

    /// The next sample for a filter set to `cutoff` Hz whose envelope
    /// lifts it by `amount` (0..1) of its sweep.
    pub fn next(&mut self, cutoff: f32, amount: f32) -> AcidStep {
        self.env *= self.fall;
        let charge = if self.accent {
            self.charge * (self.env - self.sweep)
        } else {
            0.0
        };
        self.sweep += charge - self.leak * self.sweep;
        self.at += self.slide * (self.to - self.at);
        let octaves = ACID_SWEEP * unit(amount) * self.env + ACID_LIFT * self.sweep.max(0.0);
        let cutoff = if cutoff.is_finite() { cutoff } else { 500.0 };
        let punch = if self.accent {
            ACID_PUNCH * self.env
        } else {
            0.0
        };
        AcidStep {
            hz: self.at.exp2(),
            cutoff: cutoff * octaves.min(8.0).exp2(),
            gain: 1.0 + punch,
        }
    }
}
const VOWELS: [[(f32, f32, f32); 3]; 5] = [
    [
        (730.0, 90.0, 1.0),
        (1090.0, 110.0, 0.5),
        (2440.0, 160.0, 0.25),
    ],
    [
        (530.0, 60.0, 1.0),
        (1840.0, 100.0, 0.5),
        (2480.0, 120.0, 0.35),
    ],
    [
        (270.0, 60.0, 1.0),
        (2290.0, 100.0, 0.3),
        (3010.0, 120.0, 0.3),
    ],
    [(570.0, 70.0, 1.0), (840.0, 80.0, 0.6), (2410.0, 150.0, 0.2)],
    [
        (300.0, 50.0, 1.0),
        (870.0, 80.0, 0.4),
        (2240.0, 150.0, 0.15),
    ],
];

/// Three parallel band-pass resonances morphed across a, e, i, o, u (0..4).
#[derive(Clone, Copy, Debug)]
pub struct Formant {
    bands: [Svf; 3],
    gains: [f32; 3],
    ks: [f32; 3],
}

impl Formant {
    pub fn new(rate: f32, vowel: f32) -> Formant {
        let rate = crate::rate(rate);
        let mut f = Formant {
            bands: [Svf::new(rate, 1000.0, 1.0); 3],
            gains: [0.0; 3],
            ks: [1.0; 3],
        };
        f.set(vowel, 1.0);
        f
    }

    /// Morphs across the five vowels (`0..4`) with formant frequencies scaled
    /// by `shift`.
    pub fn set(&mut self, vowel: f32, shift: f32) {
        let v = if vowel.is_finite() {
            vowel.clamp(0.0, 4.0)
        } else {
            0.0
        };
        let shift = if shift.is_finite() { shift } else { 1.0 };
        let i = (v as usize).min(3);
        let t = v - i as f32;
        let (Some(a), Some(b)) = (VOWELS.get(i), VOWELS.get(i + 1)) else {
            return;
        };
        for (k, ((fa, fb), band)) in a.iter().zip(b).zip(&mut self.bands).enumerate() {
            let freq = crate::smooth::lerp(fa.0, fb.0, t) * shift;
            let q = freq / crate::smooth::lerp(fa.1, fb.1, t).max(1.0);
            band.set(&[freq, q]);
            if let (Some(g), Some(kk)) = (self.gains.get_mut(k), self.ks.get_mut(k)) {
                *g = crate::smooth::lerp(fa.2, fb.2, t);
                *kk = 1.0 / q.max(0.05);
            }
        }
    }

    /// One sample through the three parallel formant bands.
    pub fn run(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for ((band, g), k) in self.bands.iter_mut().zip(self.gains).zip(self.ks) {
            out += band.outputs(x).band * k * g;
        }
        out
    }
}
crate::restore_copy!(Svf);
crate::restore_copy!(Formant);
crate::restore_copy!(Ladder);
crate::restore_copy!(Biquad);
crate::restore_copy!(OnePole);
crate::restore_copy!(Mode);
