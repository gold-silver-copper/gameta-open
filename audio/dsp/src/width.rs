//! Stereo width, crushing, and a utility gain, balance and mono sum.

use crate::anew::Anew;
use crate::combine::Dry;
use crate::filter::{Biquad, Mode};
use crate::part::{Part, Table};
use std::f32::consts::FRAC_1_SQRT_2;

/// Stereo width over a crossover. The side (half the difference of the two
/// sides) is split at `CROSSOVER` by a Linkwitz-Riley pair (a fourth-order
/// low-pass and high-pass, in phase at every frequency, summing to an
/// all-pass), and its high band is scaled by `WIDTH` (0: mono up there, 1:
/// as it was, 2: twice as wide); its low band is kept as it came, so the lows
/// stay as mono-compatible as they were. The middle goes through the pair's
/// all-pass, so it meets the side in phase: at `WIDTH` 1 each side is its
/// input through that all-pass (every tone at its level, the image as it
/// was), and a tone panned to one side never crosses to the other. `WIDEN`
/// adds a side made from the middle's high band through a chain of all-passes
/// (a mono source made wide; summed to mono it cancels). At `WIDTH` 0 the side
/// over twice the crossover is some 24 dB down and falling 24 dB an octave.
///
/// A path beside it that is to sum with it must turn as it does: its dry twin,
/// [`WidthDry`], is the input through the same split and all-pass, and a width
/// of 1 with no widening is that twin bit for bit.
#[derive(Clone, Debug)]
pub struct Width {
    rate: f32,
    sides: Sides,
    mid_high: [Biquad; 2],
    turn: [Biquad; 3],
    width: f32,
    widen: f32,
    low: f32,
}

/// Width's split: the side into a Linkwitz-Riley pair, and the middle through
/// the pair's all-pass.
#[derive(Clone, Debug)]
struct Sides {
    side_low: [Biquad; 2],
    side_high: [Biquad; 2],
    mid_pass: Biquad,
}

impl Sides {
    fn new(rate: f32) -> Sides {
        Sides {
            side_low: [Biquad::new(Mode::Lowpass, rate); 2],
            side_high: [Biquad::new(Mode::Highpass, rate); 2],
            mid_pass: Biquad::new(Mode::Allpass, rate),
        }
    }

    fn tune(&mut self, crossover: f32) {
        for f in self
            .side_low
            .iter_mut()
            .chain(&mut self.side_high)
            .chain(std::iter::once(&mut self.mid_pass))
        {
            f.set(&[crossover, FRAC_1_SQRT_2, 0.0]);
        }
    }

    /// The middle as it came and through the all-pass, and the side's two
    /// bands, of `[l, r]`.
    #[inline]
    fn split(&mut self, [l, r]: [f32; 2]) -> (f32, f32, f32, f32) {
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        let [a, b] = &mut self.side_low;
        let low = b.run(a.run(side));
        let [c, d] = &mut self.side_high;
        let high = d.run(c.run(side));
        let passed = self.mid_pass.run(mid);
        (mid, passed, low, high)
    }

    fn reset(&mut self) {
        self.side_low
            .iter_mut()
            .chain(&mut self.side_high)
            .chain(std::iter::once(&mut self.mid_pass))
            .for_each(Biquad::reset);
    }

    fn quiet(&self) -> bool {
        self.side_low
            .iter()
            .chain(&self.side_high)
            .chain(std::iter::once(&self.mid_pass))
            .all(Biquad::quiet)
    }
}

crate::params!(Width {
    WIDTH: Ratio = Audio(0.0, 2.0, 1.0),
    CROSSOVER: Hz = Block(30.0, 1_000.0, 150.0),
    WIDEN: Ratio = Audio(0.0, 1.0, 0.0),
    LOW: Ratio = Audio(0.0, 1.0, 1.0),
});

impl Width {
    pub fn new(rate: f32) -> Width {
        let rate = crate::rate(rate);
        let mut w = Width {
            rate,
            sides: Sides::new(rate),
            mid_high: [Biquad::new(Mode::Highpass, rate); 2],
            turn: [
                Biquad::allpass(rate, 420.0, 0.6),
                Biquad::allpass(rate, 1_870.0, 0.6),
                Biquad::allpass(rate, 6_300.0, 0.6),
            ],
            width: 1.0,
            widen: 0.0,
            low: 1.0,
        };
        let v = Width::TABLE.defaults();
        w.set(&v);
        w
    }
}

impl Part for Width {
    type Frame = [f32; 2];
    const PARAMS: Table = Width::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [width, crossover, widen, low, ..] = *p {
            self.low = low;
            self.sides.tune(crossover);
            for f in &mut self.mid_high {
                f.set(&[crossover, FRAC_1_SQRT_2, 0.0]);
            }
            (self.width, self.widen) = (width, widen);
        }
    }

    fn track(&mut self, p: &[f32]) {
        if let [width, _, widen, low, ..] = *p {
            (self.width, self.widen, self.low) = (width, widen, low);
        }
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let (mid, passed, low, high) = self.sides.split(x);
        let [e, f] = &mut self.mid_high;
        let made = self
            .turn
            .iter_mut()
            .fold(f.run(e.run(mid)), |x, t| t.run(x));
        let s = self.low * low + self.width * high + self.widen * made;
        [passed + s, passed - s]
    }

    fn reset(&mut self) {
        self.sides.reset();
        self.mid_high
            .iter_mut()
            .chain(&mut self.turn)
            .for_each(Biquad::reset);
    }

    fn quiet(&self) -> bool {
        self.sides.quiet() && self.mid_high.iter().chain(&self.turn).all(Biquad::quiet)
    }
}

impl Dry for Width {
    type Twin = WidthDry;

    fn twin(&self) -> WidthDry {
        WidthDry::new(self.rate)
    }
}

/// Width's dry twin: the input through width's split and all-pass with
/// nothing widened or narrowed, set by width's own table (it hears
/// `CROSSOVER` and nothing else). A width of 1 with no widening is this, bit
/// for bit.
#[derive(Clone, Debug)]
pub struct WidthDry {
    rate: f32,
    sides: Sides,
}

impl WidthDry {
    pub fn new(rate: f32) -> WidthDry {
        let rate = crate::rate(rate);
        let mut w = WidthDry {
            rate,
            sides: Sides::new(rate),
        };
        let v = Width::TABLE.defaults();
        w.set(&v);
        w
    }
}

impl Part for WidthDry {
    type Frame = [f32; 2];
    const PARAMS: Table = Width::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [_, crossover, ..] = *p {
            self.sides.tune(crossover);
        }
    }

    /// (Width's audio-rate values are its width and widening: it hears neither.)
    fn track(&mut self, _: &[f32]) {}

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let (_, passed, low, high) = self.sides.split(x);
        let s = low + high;
        [passed + s, passed - s]
    }

    fn reset(&mut self) {
        self.sides.reset();
    }

    fn quiet(&self) -> bool {
        self.sides.quiet()
    }
}

impl Dry for WidthDry {
    type Twin = WidthDry;

    fn twin(&self) -> WidthDry {
        WidthDry::new(self.rate)
    }
}

/// A crusher: the rate held down to `RATE` Hz (each held sample is the input
/// on the first frame of its hold) and the depth to `BITS` (any number of
/// them, a fraction too: the step is `2^(1 - bits)` of full scale). Mono.
/// Where the holds fall is a phase advanced each frame by that frame's rate
/// (so a moving rate moves the holds with it, never stalls them), laid on
/// absolute frames wherever the clock jumps (a seek, the first frame): at a
/// held rate, a hold starts on each frame where `frame * RATE / rate` passes
/// a whole number. The phase is the rate's history ([`Part::HISTORY`]): the
/// crusher is never quiet, runs through silence with its holds where they
/// would be, and only a real jump (a seek, a reset) lays them afresh.
#[derive(Clone, Debug)]
pub struct Crush {
    rate: f32,
    ratio: f64,
    step: f32,
    /// The frame the next `run` is at, and the phase there before it
    /// advances (`0..1`); none until a clock lays it.
    now: Option<u64>,
    phase: f64,
    /// The next frame starts a hold whatever the phase (a first frame).
    fresh: bool,
    /// The frame the clock jumped to, for the next `run` to lay the phase.
    seed: Option<u64>,
    held: f32,
}

crate::params!(Crush {
    RATE: Hz = Audio(50.0, 48_000.0, 8_000.0),
    BITS: Ratio = Audio(1.0, 24.0, 8.0),
});

impl Crush {
    pub fn new(rate: f32) -> Crush {
        let mut c = Crush {
            rate: crate::rate(rate),
            ratio: 1.0,
            step: 0.0,
            now: None,
            phase: 0.0,
            fresh: true,
            seed: None,
            held: 0.0,
        };
        let v = Crush::TABLE.defaults();
        c.set(&v);
        c
    }
}

impl Part for Crush {
    type Frame = f32;
    const PARAMS: Table = Crush::TABLE;
    const HISTORY: bool = true;

    fn set(&mut self, p: &[f32]) {
        if let [rate, bits, ..] = *p {
            self.ratio = f64::from(rate.min(self.rate)) / f64::from(self.rate);
            self.step = 2f32.powf(1.0 - bits);
        }
    }

    fn clock(&mut self, frame: u64) {
        // (Where the clock goes on as it went, the phase goes on; where it
        // jumps, the phase is laid where the rate puts the frame before,
        // and the frame starts a hold of its own.)
        if self.now != Some(frame) {
            self.seed = Some(frame);
            self.now = Some(frame);
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        self.now = self.now.map(|t| t.wrapping_add(1));
        // (Laid at the first frame after a jump, at that frame's rate.)
        if let Some(frame) = self.seed.take() {
            self.phase = ((frame as f64 - 1.0) * self.ratio).rem_euclid(1.0);
            self.fresh = true;
        }
        // A new hold starts on a frame where the phase passes a whole count
        // (to within what adding loses: a count landed on exactly is passed).
        self.phase += self.ratio;
        let passed = self.phase >= 1.0 - 1e-9;
        if passed {
            self.phase -= 1.0;
        }
        if passed || self.fresh {
            self.fresh = false;
            self.held = (x / self.step).round() * self.step;
        }
        self.held
    }

    fn reset(&mut self) {
        self.held = 0.0;
        self.now = None;
        self.phase = 0.0;
        self.fresh = true;
        self.seed = None;
    }

    fn quiet(&self) -> bool {
        false
    }
}

/// A send: a [`Utility`] whose path is all effect (into a room, an echo),
/// so its dry twin is silence ([`Mute`](crate::combine::Mute)): left out of a
/// dry song, it sends nothing, and the return it feeds is silent.
#[derive(Clone, Debug, Default)]
pub struct Send(pub Utility);

impl Part for Send {
    type Frame = [f32; 2];
    const PARAMS: Table = Utility::TABLE;

    fn set(&mut self, p: &[f32]) {
        self.0.set(p);
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.0.run(x)
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}

impl crate::combine::Dry for Send {
    type Twin = crate::combine::Mute<Send>;

    fn twin(&self) -> crate::combine::Mute<Send> {
        crate::combine::Mute::default()
    }
}

/// A utility for a stereo bus: `MONO` blends the sides toward their sum (1:
/// both carry the middle), `BALANCE` turns one side down (-1: the right
/// silent, 1: the left), and `GAIN` (dB) sets the level. At its defaults it
/// passes the sound as it is.
#[derive(Clone, Debug)]
pub struct Utility {
    gain: f32,
    /// What `GAIN` comes to.
    level: Anew,
    balance: f32,
    mono: f32,
}

crate::params!(Utility {
    GAIN: Db = Audio(-96.0, 24.0, 0.0),
    BALANCE: Ratio = Audio(-1.0, 1.0, 0.0),
    MONO: Ratio = Audio(0.0, 1.0, 0.0),
});

impl Default for Utility {
    fn default() -> Utility {
        let mut u = Utility {
            gain: 1.0,
            level: Anew::default(),
            balance: 0.0,
            mono: 0.0,
        };
        let v = Utility::TABLE.defaults();
        u.set(&v);
        u
    }
}

impl Part for Utility {
    type Frame = [f32; 2];
    const PARAMS: Table = Utility::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [gain, balance, mono, ..] = *p {
            self.gain = self.level.of(gain, |db| 10f32.powf(db / 20.0));
            self.balance = balance;
            self.mono = mono;
        }
    }

    #[inline]
    fn run(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        let m = self.mono;
        let mid = 0.5 * (l + r);
        let (l, r) = (l + m * (mid - l), r + m * (mid - r));
        let b = self.balance;
        let g = self.gain;
        [l * (1.0 - b).min(1.0) * g, r * (1.0 + b).min(1.0) * g]
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}
