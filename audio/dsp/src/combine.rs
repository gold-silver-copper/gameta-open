//! Combinators: parts made of parts. Each one's parameter table is its
//! parts' tables joined, its latency theirs added, and a key to a part inside
//! it is moved to its place by the combinator ([`Series::second`] and so on).
//! Each tells a part inside it of that part's own changed values alone, and
//! with no key given from outside each part listens to its own input.
//! What cannot be true is refused where the type is formed: a joined table
//! past [`MOST`](crate::part::MOST) parameters, an oversampled part whose
//! latency is not a whole number of low-rate frames, a keyed part inside the
//! oversampler.

use crate::part::{Changed, Frame, Key, Param, Part, Rate, Table, unit};
use crate::resample::{DELAY, Resampler};
use crate::ring::Ring;

/// The values of a combined part split at `at`: the first part's, the rest.
fn split(p: &[f32], at: usize) -> (&[f32], &[f32]) {
    p.split_at_checked(at).unwrap_or((p, &[]))
}

/// A mono part on each of two channels, one table for both.
#[derive(Clone, Debug)]
pub struct Stereo<P>(pub P, pub P);

impl<P: Part<Frame = f32>> Stereo<P> {
    pub fn new(make: impl Fn() -> P) -> Stereo<P> {
        Stereo(make(), make())
    }

    /// Parameter `k` of the part, on both channels.
    pub const fn both<U>(k: Key<P, U>) -> Key<Stereo<P>, U> {
        k.moved(0)
    }
}

impl<P: Part<Frame = f32>> Part for Stereo<P> {
    type Frame = [f32; 2];
    const HISTORY: bool = P::HISTORY;
    const PARAMS: Table = P::PARAMS;
    const LATENCY: usize = P::LATENCY;
    const KEYED: bool = P::KEYED;
    const SIGNAL: Option<(f32, f32)> = P::SIGNAL;

    fn set(&mut self, p: &[f32]) {
        self.0.set(p);
        self.1.set(p);
    }

    fn update(&mut self, p: &[f32], changed: Changed) {
        self.0.update(p, changed);
        self.1.update(p, changed);
    }

    fn clock(&mut self, frame: u64) {
        self.0.clock(frame);
        self.1.clock(frame);
    }

    fn run(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        [self.0.run(l), self.1.run(r)]
    }

    fn run_keyed(&mut self, [l, r]: [f32; 2], [kl, kr]: [f32; 2]) -> [f32; 2] {
        [self.0.run_keyed(l, kl), self.1.run_keyed(r, kr)]
    }

    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }

    fn quiet(&self) -> bool {
        self.0.quiet() && self.1.quiet()
    }

    /// The larger of the two channels' signals.
    fn signal(&self) -> f32 {
        self.0.signal().max(self.1.signal())
    }

    fn onset(&mut self, velocity: f32) {
        self.0.onset(velocity);
        self.1.onset(velocity);
    }
}

/// `A`, then `B`.
#[derive(Clone, Debug)]
pub struct Series<A, B>(pub A, pub B);

impl<A: Part, B: Part<Frame = A::Frame>> Series<A, B> {
    /// Parameter `k` of the first part.
    pub const fn first<U>(k: Key<A, U>) -> Key<Series<A, B>, U> {
        k.moved(0)
    }

    /// Parameter `k` of the second part.
    pub const fn second<U>(k: Key<B, U>) -> Key<Series<A, B>, U> {
        k.moved(A::PARAMS.len())
    }
}

impl<A: Part, B: Part<Frame = A::Frame>> Part for Series<A, B> {
    type Frame = A::Frame;
    const HISTORY: bool = A::HISTORY || B::HISTORY;
    const PARAMS: Table = {
        let t = Table::join(&A::PARAMS, &B::PARAMS);
        assert!(t.whole(), "a series has more than MOST parameters");
        t
    };
    const LATENCY: usize = A::LATENCY + B::LATENCY;
    const KEYED: bool = A::KEYED || B::KEYED;
    const SIGNAL: Option<(f32, f32)> = match A::SIGNAL {
        Some(s) => Some(s),
        None => B::SIGNAL,
    };

    fn set(&mut self, p: &[f32]) {
        let (a, b) = split(p, A::PARAMS.len());
        self.0.set(a);
        self.1.set(b);
    }

    fn update(&mut self, p: &[f32], changed: Changed) {
        let at = A::PARAMS.len();
        let (a, b) = split(p, at);
        let (ca, cb) = changed.split(at);
        self.0.update(a, ca);
        self.1.update(b, cb);
    }

    fn clock(&mut self, frame: u64) {
        self.0.clock(frame);
        self.1.clock(frame);
    }

    fn run(&mut self, x: A::Frame) -> A::Frame {
        let y = self.0.run(x);
        self.1.run(y)
    }

    /// The key given to every part (each part without one hears its input).
    fn run_keyed(&mut self, x: A::Frame, k: A::Frame) -> A::Frame {
        let y = self.0.run_keyed(x, k);
        self.1.run_keyed(y, k)
    }

    fn reset(&mut self) {
        self.0.reset();
        self.1.reset();
    }

    fn quiet(&self) -> bool {
        self.0.quiet() && self.1.quiet()
    }

    fn signal(&self) -> f32 {
        if A::SIGNAL.is_some() {
            self.0.signal()
        } else {
            self.1.signal()
        }
    }

    fn onset(&mut self, velocity: f32) {
        self.0.onset(velocity);
        self.1.onset(velocity);
    }
}

/// What a part does to what passes it at its neutral setting, and nothing
/// else: its dry twin. A path beside the part that is to sum with it goes
/// through the twin, so the two meet in time and in phase. For most parts
/// the twin is the input late by the part's latency ([`Delayed`]); for a part
/// that turns the phase even when neutral (the drive's and width's
/// crossovers, an all-pass) it is that turn too ([`DriveDry`](crate::DriveDry),
/// [`WidthDry`](crate::WidthDry)). A twin has the part's table (it hears what it
/// needs of it) and its latency.
pub trait Dry: Part {
    type Twin: Part<Frame = Self::Frame>;

    /// A fresh twin, for the rate the part was made for.
    fn twin(&self) -> Self::Twin;
}

/// The dry twin of a part that turns no phase: the input, late by the part's
/// latency; it hears nothing of the part's table.
pub struct Delayed<P: Part> {
    ring: Ring<P::Frame>,
    _of: std::marker::PhantomData<fn() -> P>,
}

impl<P: Part> Clone for Delayed<P> {
    fn clone(&self) -> Self {
        Delayed {
            ring: self.ring.clone(),
            _of: std::marker::PhantomData,
        }
    }
}

impl<P: Part> std::fmt::Debug for Delayed<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Delayed({})", P::LATENCY)
    }
}

impl<P: Part> Default for Delayed<P> {
    fn default() -> Delayed<P> {
        Delayed {
            ring: Ring::new(P::LATENCY + 1),
            _of: std::marker::PhantomData,
        }
    }
}

impl<P: Part> Part for Delayed<P> {
    type Frame = P::Frame;
    const HISTORY: bool = P::HISTORY;
    const PARAMS: Table = P::PARAMS;
    const LATENCY: usize = P::LATENCY;

    fn set(&mut self, _: &[f32]) {}

    fn track(&mut self, _: &[f32]) {}

    fn run(&mut self, x: P::Frame) -> P::Frame {
        self.ring.push(x);
        self.ring.back(P::LATENCY)
    }

    fn reset(&mut self) {
        self.ring.clear();
    }

    fn quiet(&self) -> bool {
        self.ring.silent()
    }
}

impl<P: Part> Dry for Delayed<P> {
    type Twin = Delayed<P>;

    fn twin(&self) -> Delayed<P> {
        Delayed::default()
    }
}

/// The dry twin of a part whose path is all effect (a send into a room):
/// nothing, as late as the part, hearing nothing of its table.
pub struct Mute<P: Part>(std::marker::PhantomData<fn() -> P>);

impl<P: Part> Clone for Mute<P> {
    fn clone(&self) -> Self {
        Mute::default()
    }
}

impl<P: Part> std::fmt::Debug for Mute<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mute")
    }
}

impl<P: Part> Default for Mute<P> {
    fn default() -> Mute<P> {
        Mute(std::marker::PhantomData)
    }
}

impl<P: Part> Part for Mute<P> {
    type Frame = P::Frame;
    const PARAMS: Table = P::PARAMS;
    const LATENCY: usize = P::LATENCY;

    fn set(&mut self, _: &[f32]) {}

    fn track(&mut self, _: &[f32]) {}

    fn run(&mut self, _: P::Frame) -> P::Frame {
        P::Frame::default()
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}

impl<P: Part> Dry for Mute<P> {
    type Twin = Mute<P>;

    fn twin(&self) -> Mute<P> {
        Mute::default()
    }
}

/// The parts that turn no phase at their neutral setting: each one's dry
/// twin is its input, delayed.
macro_rules! delayed_twin {
    ($($part:ty),* $(,)?) => {$(
        impl Dry for $part {
            type Twin = Delayed<$part>;

            fn twin(&self) -> Delayed<$part> {
                Delayed::default()
            }
        }
    )*};
}

delayed_twin!(
    crate::filter::Biquad,
    crate::filter::KWeighting,
    crate::filter::OnePole,
    crate::filter::Svf,
    crate::filter::Ladder,
    crate::filter::DiodeLadder,
    crate::shape::AdaaTanh,
    crate::shape::AdaaSoftClip,
    crate::delay::Echo,
    crate::reverb::Reverb,
    crate::dynamics::Compressor,
    crate::dynamics::Limiter,
    crate::tape::Tape,
    crate::dust::Dust,
    crate::amp::Triodes,
    crate::amp::Amp,
    crate::amp::Cab,
    crate::gate::Gate,
    crate::gate::Follower,
    crate::gate::Ducker,
    crate::width::Crush,
    crate::width::Utility,
    crate::chorus::Ensemble,
    crate::chorus::Chorus,
    crate::chorus::Phaser,
    crate::master::Clip,
    crate::master::Glue,
);

impl<P: Dry<Frame = f32>> Dry for Stereo<P> {
    type Twin = Stereo<P::Twin>;

    fn twin(&self) -> Stereo<P::Twin> {
        Stereo(self.0.twin(), self.1.twin())
    }
}

impl<A: Dry, B: Dry<Frame = A::Frame>> Dry for Series<A, B> {
    type Twin = Series<A::Twin, B::Twin>;

    fn twin(&self) -> Series<A::Twin, B::Twin> {
        Series(self.0.twin(), self.1.twin())
    }
}

impl<const N: usize, P: Dry<Frame = f32>> Dry for Oversampled<N, P> {
    type Twin = Oversampled<N, P::Twin>;

    fn twin(&self) -> Oversampled<N, P::Twin> {
        Oversampled::new(self.part.twin())
    }
}

impl<P: Dry> Dry for WetDry<P>
where
    P::Twin: Dry,
{
    type Twin = WetDry<P::Twin>;

    fn twin(&self) -> WetDry<P::Twin> {
        WetDry::new(self.wet.twin())
    }
}

impl<F: Frame> Dry for Identity<F> {
    type Twin = Identity<F>;

    fn twin(&self) -> Identity<F> {
        Identity::default()
    }
}

impl<const D: usize> Dry for Late<D> {
    type Twin = Late<D>;

    fn twin(&self) -> Late<D> {
        Late::default()
    }
}

/// A part mixed with its input through the part's dry twin ([`Dry`]): the
/// two meet in time and, where the part turns the phase even when neutral,
/// in phase, so at `MIX` a half a neutral part is its twin (no comb, no
/// notch at a crossover). Its table is the part's, then `MIX`; the twin is
/// given the part's values.
#[derive(Clone, Debug)]
pub struct WetDry<P: Dry> {
    wet: P,
    dry: P::Twin,
    mix: f32,
}

const MIX: Param = Param {
    name: "MIX",
    unit: "Ratio",
    lo: 0.0,
    hi: 1.0,
    default: 1.0,
    rate: Rate::Audio,
};

impl<P: Dry> WetDry<P> {
    /// How much of the part is heard, 0 (its dry twin) to 1 (the part).
    pub const MIX: Key<WetDry<P>, unit::Ratio> = Key::new(P::PARAMS.len() as u16);

    /// Refused where the type is formed: a twin that is not as late as the
    /// part, or does not take its table.
    const TWINNED: () = assert!(
        <P::Twin as Part>::LATENCY == P::LATENCY
            && <P::Twin as Part>::PARAMS.len() == P::PARAMS.len(),
        "a dry twin is not as late as its part or takes another table"
    );

    pub fn new(wet: P) -> WetDry<P> {
        let () = Self::TWINNED;
        let dry = wet.twin();
        WetDry {
            wet,
            dry,
            mix: MIX.default,
        }
    }

    /// Parameter `k` of the part inside.
    pub const fn inner<U>(k: Key<P, U>) -> Key<WetDry<P>, U> {
        k.moved(0)
    }

    /// The part inside, to read.
    pub fn wet(&self) -> &P {
        &self.wet
    }

    /// `x` through the dry twin, mixed with `w`: at the ends exactly the path
    /// chosen (however quiet the other is), between them a weighted sum that
    /// never leaves the two.
    fn blend(&mut self, x: P::Frame, w: P::Frame) -> P::Frame {
        let d = self.dry.run(x);
        let m = self.mix;
        if m >= 1.0 {
            w
        } else if m <= 0.0 {
            d
        } else {
            P::Frame::from_fn(|c| d.channel(c) * (1.0 - m) + w.channel(c) * m)
        }
    }
}

impl<P: Dry> Part for WetDry<P> {
    type Frame = P::Frame;
    const HISTORY: bool = P::HISTORY;
    const PARAMS: Table = {
        let t = Table::join(&P::PARAMS, &Table::new(&[MIX]));
        assert!(t.whole(), "a wet/dry part has more than MOST parameters");
        t
    };
    const LATENCY: usize = P::LATENCY;
    const KEYED: bool = P::KEYED;
    const SIGNAL: Option<(f32, f32)> = P::SIGNAL;

    fn set(&mut self, p: &[f32]) {
        let (inner, rest) = split(p, P::PARAMS.len());
        self.wet.set(inner);
        self.dry.set(inner);
        self.mix = rest.first().copied().unwrap_or(MIX.default);
    }

    fn update(&mut self, p: &[f32], changed: Changed) {
        let at = P::PARAMS.len();
        let (inner, rest) = split(p, at);
        let (ci, cm) = changed.split(at);
        self.wet.update(inner, ci);
        self.dry.update(inner, ci);
        if cm.has(0) {
            self.mix = rest.first().copied().unwrap_or(MIX.default);
        }
    }

    fn clock(&mut self, frame: u64) {
        self.wet.clock(frame);
        self.dry.clock(frame);
    }

    fn run(&mut self, x: P::Frame) -> P::Frame {
        let w = self.wet.run(x);
        self.blend(x, w)
    }

    fn run_keyed(&mut self, x: P::Frame, k: P::Frame) -> P::Frame {
        let w = self.wet.run_keyed(x, k);
        self.blend(x, w)
    }

    fn reset(&mut self) {
        self.wet.reset();
        self.dry.reset();
    }

    fn quiet(&self) -> bool {
        self.wet.quiet() && self.dry.quiet()
    }

    fn signal(&self) -> f32 {
        self.wet.signal()
    }

    fn onset(&mut self, velocity: f32) {
        self.wet.onset(velocity);
    }
}

/// A mono part run at N times the rate, through the one [`Resampler`]. Its
/// latency is the resampler's 48 frames ([`DELAY`]) plus the part's own over
/// N. The decimation phase is 0. The part's clock runs at the high rate
/// (frame `t` is high-rate frame `N t`). Refused where the type is formed: N
/// of 0 or over 4, a part whose latency is not a multiple of N (it would be a fraction
/// of a low-rate frame late, and nothing could be aligned with it), and a
/// keyed part (its key would come on another timebase than its input):
///
/// ```compile_fail,E0080
/// use dsp::{Late, Oversampled};
/// // A quarter of a frame late: no whole-frame latency is true.
/// let _ = Oversampled::<4, Late<1>>::new(Late::default());
/// ```
///
/// ```compile_fail,E0080
/// use dsp::{AdaaTanh, Oversampled};
/// // Eight times the rate: a frame under the song's horizon would not fit.
/// let _ = Oversampled::<8, AdaaTanh>::new(AdaaTanh::default());
/// ```
///
/// ```compile_fail,E0080
/// use dsp::{Oversampled, Part, Table};
/// // A keyed part inside: its key would arrive on another timebase.
/// struct Ducks;
/// impl Part for Ducks {
///     type Frame = f32;
///     const PARAMS: Table = Table::EMPTY;
///     const KEYED: bool = true;
///     fn set(&mut self, _: &[f32]) {}
///     fn run(&mut self, x: f32) -> f32 { x }
///     fn run_keyed(&mut self, x: f32, k: f32) -> f32 { x * (1.0 - k.abs()) }
///     fn reset(&mut self) {}
///     fn quiet(&self) -> bool { true }
/// }
/// let _ = Oversampled::<2, Ducks>::new(Ducks);
/// ```
#[derive(Clone, Debug)]
pub struct Oversampled<const N: usize, P> {
    part: P,
    resampler: Resampler<N>,
}

impl<const N: usize, P: Part<Frame = f32>> Oversampled<N, P> {
    const SOUND: () = {
        assert!(N > 0, "an oversampler of 0 times the rate");
        // (Its part's clock is frame `t` times N: past four times, a frame
        // under the song's horizon of 2^62 would not fit in 64 bits.)
        assert!(N <= 4, "an oversampler of more than four times the rate");
        assert!(
            P::LATENCY.is_multiple_of(N),
            "an oversampled part's latency is not a whole number of frames"
        );
        assert!(!P::KEYED, "a keyed part inside an oversampler");
    };

    /// `part` built for N times the rate.
    pub fn new(part: P) -> Oversampled<N, P> {
        let () = Self::SOUND;
        Oversampled {
            part,
            resampler: Resampler::new(),
        }
    }

    /// Parameter `k` of the part inside.
    pub const fn inner<U>(k: Key<P, U>) -> Key<Oversampled<N, P>, U> {
        k.moved(0)
    }

    pub fn part(&self) -> &P {
        &self.part
    }
}

impl<const N: usize, P: Part<Frame = f32>> Part for Oversampled<N, P> {
    type Frame = f32;
    const HISTORY: bool = P::HISTORY;
    const PARAMS: Table = P::PARAMS;
    const LATENCY: usize = {
        let () = Self::SOUND;
        DELAY + P::LATENCY / N
    };
    const SIGNAL: Option<(f32, f32)> = P::SIGNAL;

    fn set(&mut self, p: &[f32]) {
        self.part.set(p);
    }

    fn update(&mut self, p: &[f32], changed: Changed) {
        self.part.update(p, changed);
    }

    /// (The part's frame is `N` times this one; N is at most four, so any
    /// frame under the song's horizon of 2^62 has one and nothing saturates.)
    fn clock(&mut self, frame: u64) {
        self.part.clock(frame.saturating_mul(N as u64));
    }

    fn run(&mut self, x: f32) -> f32 {
        let up = self.resampler.up(x);
        let mut out = 0.0;
        for (phase, u) in up.into_iter().enumerate() {
            let y = self.part.run(u);
            self.resampler.push(y);
            if phase == 0 {
                out = self.resampler.down();
            }
        }
        out
    }

    fn reset(&mut self) {
        self.part.reset();
        self.resampler.clear();
    }

    fn quiet(&self) -> bool {
        self.part.quiet() && self.resampler.silent()
    }

    fn signal(&self) -> f32 {
        self.part.signal()
    }

    fn onset(&mut self, velocity: f32) {
        self.part.onset(velocity);
    }
}

/// A part that passes its input as it is: what the combinator laws measure
/// against (and a placeholder in a chain).
#[derive(Debug, Clone, Copy, Default)]
pub struct Identity<F>(std::marker::PhantomData<F>);

impl<F: Frame> Part for Identity<F> {
    type Frame = F;
    const PARAMS: Table = Table::EMPTY;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: F) -> F {
        x
    }

    fn reset(&mut self) {}

    fn quiet(&self) -> bool {
        true
    }
}

/// A part that delays its input by `D` whole frames, and says so.
#[derive(Debug, Clone)]
pub struct Late<const D: usize> {
    ring: Ring<f32>,
}

impl<const D: usize> Default for Late<D> {
    fn default() -> Late<D> {
        Late {
            ring: Ring::new(D + 1),
        }
    }
}

impl<const D: usize> Part for Late<D> {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;
    const LATENCY: usize = D;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: f32) -> f32 {
        self.ring.push(x);
        self.ring.back(D)
    }

    fn reset(&mut self) {
        self.ring.clear();
    }

    fn quiet(&self) -> bool {
        self.ring.silent()
    }
}

impl<P: Part> std::fmt::Debug for Delayed<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Delayed")
    }
}
impl<P: Part> std::fmt::Debug for Mute<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mute")
    }
}
