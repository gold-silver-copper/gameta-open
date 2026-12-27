//! The part: the one shape every filter, shaper, delay, dynamics stage and
//! reverb has, and the one way to drive one over a slice of samples.
//!
//! A part states its sample type ([`Frame`]: mono `f32`, or a coupled stereo
//! `[f32; 2]` for a stage whose channels share state), its parameters (a
//! [`Table`]: name, unit, range, default and [`Rate`] each), its latency in
//! whole frames, and four things it does: take new parameter values
//! ([`Part::set`], and [`Part::track`] for audio-rate ones alone), step one
//! frame ([`Part::run`]), clear its state in place ([`Part::reset`]) and say
//! whether it has gone quiet ([`Part::quiet`]). It is monomorphised: nothing
//! is boxed, and it allocates only when it is built.
//!
//! [`Driven`] drives a part over a slice of 1 to any number of frames, each
//! parameter a constant or one value a frame ([`Control`]), with the onsets
//! that fall in it. It owns the whole contract, on one path into each frame:
//! the clock, then that frame's values (made finite and held to their ranges,
//! so every caller gets what a song's node gets), then that frame's onsets,
//! then the frame. A constant costs a comparison a call: the part is updated
//! only when a value changed, and only where it changed (each part of a
//! combined part hears of its own parameters alone), and the frames then run
//! in a bare loop, bit-identical to the same maths written by hand.
//!
//! The rules a part keeps, so that every way of cutting time into slices
//! reads the same samples:
//! - values arrive finite and in range (the driver cleans them); a part
//!   checks nothing in its loop;
//! - a clock that runs free (a reverb's wander, a chorus's sweep) is a function
//!   of the absolute frame [`Part::clock`] gives it, never of how often it ran;
//! - state is let go to exact zero on a rule of its own values or of absolute
//!   frames, inside `run`, never at a slice's edge; [`Part::quiet`] is then
//!   whether every bit of state is zero, and a quiet part fed silence gives
//!   silence;
//! - a part whose state is all zero snaps every smoother to its target when
//!   it is set, so a quiet part set while asleep wakes exactly as one set
//!   while running.

use std::marker::PhantomData;

/// How often a parameter's value may change, which says what changing it costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// Every frame: the part reads a value a frame, cheaply.
    Audio,
    /// At most once a call: its cost of change is paid once.
    Block,
}

/// The unit a parameter is in: one of the marker types in [`unit`].
pub trait Unit: 'static {
    const NAME: &'static str;
}

/// The units parameters are stated in: marker types, never made, only named
/// in a [`Key`]'s type.
pub mod unit {
    use super::Unit;

    /// Cycles per second.
    pub enum Hz {}
    /// Hundredths of a semitone.
    pub enum Cents {}
    /// A linear amplitude factor.
    pub enum Gain {}
    /// A plain proportion, usually 0 to 1.
    pub enum Ratio {}
    /// Decibels.
    pub enum Db {}
    /// Seconds.
    pub enum Seconds {}

    impl Unit for Hz {
        const NAME: &'static str = "Hz";
    }
    impl Unit for Cents {
        const NAME: &'static str = "Cents";
    }
    impl Unit for Gain {
        const NAME: &'static str = "Gain";
    }
    impl Unit for Ratio {
        const NAME: &'static str = "Ratio";
    }
    impl Unit for Db {
        const NAME: &'static str = "Db";
    }
    impl Unit for Seconds {
        const NAME: &'static str = "Seconds";
    }
}

/// One parameter: its name, unit (a [`Unit`]'s name), legal range, default
/// and rate class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    pub name: &'static str,
    pub unit: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub default: f32,
    pub rate: Rate,
}

/// The most parameters a part (a whole chain of combined parts) has.
pub const MOST: usize = 32;

const UNUSED: Param = Param {
    name: "",
    unit: "",
    lo: 0.0,
    hi: 0.0,
    default: 0.0,
    rate: Rate::Block,
};

/// A part's parameters, in key order. Made in a constant, so a combinator's
/// table is its parts' tables joined at compile time. One past [`MOST`] is not
/// kept: [`Table::whole`] says whether it was, and every combinator, the
/// driver and an effect node refuse a table that is not whole when their type
/// is formed (it does not compile):
///
/// ```compile_fail,E0080
/// use dsp::{Driven, Series, Utility, master};
/// // 16 + 16 + 3 parameters: more than a part may have.
/// let chain = Series(master(48_000.0), Series(master(48_000.0), Utility::default()));
/// let _ = Driven::new(chain);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Table {
    items: [Param; MOST],
    len: usize,
    whole: bool,
}

impl Table {
    pub const EMPTY: Table = Table {
        items: [UNUSED; MOST],
        len: 0,
        whole: true,
    };

    pub const fn new(params: &[Param]) -> Table {
        let mut t = Table::EMPTY;
        let mut rest = params;
        while let [first, tail @ ..] = rest {
            t = t.with(*first);
            rest = tail;
        }
        t
    }

    /// `a`'s parameters, then `b`'s.
    pub const fn join(a: &Table, b: &Table) -> Table {
        let mut t = *a;
        let mut rest = b.slice();
        while let [first, tail @ ..] = rest {
            t = t.with(*first);
            rest = tail;
        }
        t.whole = t.whole && b.whole;
        t
    }

    const fn with(mut self, p: Param) -> Table {
        let (_, free) = self.items.split_at_mut(self.len);
        if let [slot, ..] = free {
            *slot = p;
            self.len += 1;
        } else {
            self.whole = false;
        }
        self
    }

    pub const fn slice(&self) -> &[Param] {
        self.items.split_at(self.len).0
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether every parameter given was kept (none past [`MOST`]).
    pub const fn whole(&self) -> bool {
        self.whole
    }

    /// One bit a parameter (bit `i` for parameter `i`), set for the
    /// block-rate ones.
    pub const fn block_mask(&self) -> u32 {
        let mut mask = 0u32;
        let mut rest = self.slice();
        let mut i = 0u32;
        while let [first, tail @ ..] = rest {
            if matches!(first.rate, Rate::Block) && i < 32 {
                mask |= 1 << i;
            }
            i += 1;
            rest = tail;
        }
        mask
    }

    /// The defaults, as a part's values array.
    pub const fn defaults(&self) -> [f32; MOST] {
        let mut v = [0.0; MOST];
        let mut rest = self.slice();
        let mut i = 0;
        while let [first, tail @ ..] = rest {
            let (_, free) = v.split_at_mut(i);
            if let [slot, ..] = free {
                *slot = first.default;
            }
            i += 1;
            rest = tail;
        }
        v
    }
}

/// Which of a part's parameters changed since it was last told: all of them
/// (it was never set, or it was reset), or those whose bit is set (bit `i`
/// for parameter `i`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
    All,
    Bits(u32),
}

impl Changed {
    /// The changes of a combined part's first `at` parameters, and of the rest
    /// (numbered from 0 again).
    pub const fn split(self, at: usize) -> (Changed, Changed) {
        match self {
            Changed::All => (Changed::All, Changed::All),
            Changed::Bits(m) => {
                let low = if at >= 32 { u32::MAX } else { (1u32 << at) - 1 };
                let high = if at >= 32 { 0 } else { m >> at };
                (Changed::Bits(m & low), Changed::Bits(high))
            }
        }
    }

    /// Whether parameter `i` changed.
    pub const fn has(self, i: usize) -> bool {
        match self {
            Changed::All => true,
            Changed::Bits(m) => i < 32 && m & (1 << i) != 0,
        }
    }
}

/// Parameter `index` of part `P`, in unit `U`: what a caller names a
/// parameter by (a song turns it into a typed port key). Made by
/// [`params!`](crate::params) for a part, and by a combinator for the parts
/// inside it.
pub struct Key<P, U> {
    index: u16,
    _of: PhantomData<fn() -> (P, U)>,
}

impl<P, U> Clone for Key<P, U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, U> Copy for Key<P, U> {}

impl<P, U> std::fmt::Debug for Key<P, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Key({})", self.index)
    }
}

impl<P, U> Key<P, U> {
    #[doc(hidden)]
    pub const fn new(index: u16) -> Key<P, U> {
        Key {
            index,
            _of: PhantomData,
        }
    }

    pub const fn index(self) -> u16 {
        self.index
    }

    /// The same parameter, `by` places further along in a table that holds
    /// this part's after others' (a combinator's).
    pub const fn moved<Q>(self, by: usize) -> Key<Q, U> {
        Key::new(self.index + by as u16)
    }
}

/// One frame of samples: mono `f32`, or a coupled stereo pair.
pub trait Frame: Copy + Default + PartialEq + std::fmt::Debug + Send + Sync + 'static {
    const CHANNELS: usize;
    /// Channel `c` (0 for anything past the last).
    fn channel(self, c: usize) -> f32;
    /// A frame whose channel `c` is `f(c)`.
    fn from_fn(f: impl FnMut(usize) -> f32) -> Self;
    /// Every channel exactly zero.
    fn silent(self) -> bool;
    /// Each channel through `f`.
    fn map(self, f: impl FnMut(f32) -> f32) -> Self;
}

impl Frame for f32 {
    const CHANNELS: usize = 1;
    fn channel(self, c: usize) -> f32 {
        if c == 0 { self } else { 0.0 }
    }
    fn from_fn(mut f: impl FnMut(usize) -> f32) -> f32 {
        f(0)
    }
    fn silent(self) -> bool {
        self == 0.0
    }
    fn map(self, mut f: impl FnMut(f32) -> f32) -> f32 {
        f(self)
    }
}

impl Frame for [f32; 2] {
    const CHANNELS: usize = 2;
    fn channel(self, c: usize) -> f32 {
        match (c, self) {
            (0, [l, _]) => l,
            (1, [_, r]) => r,
            _ => 0.0,
        }
    }
    fn from_fn(f: impl FnMut(usize) -> f32) -> [f32; 2] {
        std::array::from_fn(f)
    }
    fn silent(self) -> bool {
        self == [0.0; 2]
    }
    fn map(self, f: impl FnMut(f32) -> f32) -> [f32; 2] {
        self.map(f)
    }
}

/// The one shape of DSP. See the module's documentation for the rules a part keeps.
pub trait Part: Send {
    /// What one frame is: `f32`, or `[f32; 2]` for coupled stereo.
    type Frame: Frame;
    /// The parameters, in key order.
    const PARAMS: Table;
    /// Whole frames from input to output, true by measurement.
    const LATENCY: usize = 0;
    /// Whether it listens to a key (a sidechain) apart from what it processes.
    const KEYED: bool = false;
    /// The range of the control signal it makes ([`Part::signal`]), if it makes one.
    const SIGNAL: Option<(f32, f32)> = None;
    /// Whether its state is a history of its frames that silence does not
    /// stop and its clock cannot give back (a crusher's holds, advanced by
    /// each frame's rate): such a part is never [`Part::quiet`], and runs
    /// through silence.
    const HISTORY: bool = false;

    /// New values for every parameter (in key order, finite and in range):
    /// set everything that depends on them.
    fn set(&mut self, p: &[f32]);

    /// New values where only audio-rate parameters changed since the last
    /// `set` or `track`. The default sets everything.
    fn track(&mut self, p: &[f32]) {
        self.set(p);
    }

    /// New values, `changed` saying which moved. A part is set when it is
    /// told all moved or a block-rate one did, tracked when only audio-rate
    /// ones did, and left alone when none of its own did. A combined part
    /// tells each part inside it of that part's own changes alone.
    fn update(&mut self, p: &[f32], changed: Changed) {
        match changed {
            Changed::All => self.set(p),
            Changed::Bits(m) if m & Self::PARAMS.block_mask() != 0 => self.set(p),
            Changed::Bits(0) => {}
            Changed::Bits(_) => self.track(p),
        }
    }

    /// The absolute frame the next `run` is at (given at the start of every
    /// call; a free-running clock is a function of it).
    fn clock(&mut self, _frame: u64) {}

    /// One frame in, one out, with no key given: a keyed part listens to
    /// what it is given here (its own input).
    fn run(&mut self, x: Self::Frame) -> Self::Frame;

    /// N frames, one after the other: what [`Part::run`] gives for each, to the
    /// bit. A part that can work on several at once says how.
    fn run_group<const N: usize>(&mut self, xs: [Self::Frame; N]) -> [Self::Frame; N] {
        xs.map(|x| self.run(x))
    }

    /// One frame in, one out, `key` given from outside (a sidechain): a keyed
    /// part listens to it, any other ignores it.
    fn run_keyed(&mut self, x: Self::Frame, _key: Self::Frame) -> Self::Frame {
        self.run(x)
    }

    /// Clears every bit of state in place: then it runs as a fresh part.
    fn reset(&mut self);

    /// Whether every bit of its state is zero (fed silence, it gives silence),
    /// so the engine may skip it while it stays so and wake it later with
    /// its clock moved on. A part with a [`Part::HISTORY`] is never quiet:
    /// it runs through the silence. A phase that is a function of the clock
    /// (a chorus's sweep) needs nothing of the kind.
    fn quiet(&self) -> bool;

    /// The control signal after the last `run`, in [`Part::SIGNAL`]'s range.
    fn signal(&self) -> f32 {
        0.0
    }

    /// Another sound started at the next `run` (an onset), this loud (0..1).
    fn onset(&mut self, _velocity: f32) {}
}

/// What drives one parameter over a slice: one value, or one a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Control<'a> {
    Constant(f32),
    /// A value a frame (an audio-rate parameter); a block-rate parameter
    /// takes its first. A signal shorter than the slice holds its last value.
    Signal(&'a [f32]),
}

impl<'a> Control<'a> {
    /// Its value at frame `i` of the slice (`default` for an empty signal).
    fn at(&self, i: usize, default: f32) -> f32 {
        match self {
            Control::Constant(v) => *v,
            Control::Signal(s) => s.get(i).or(s.last()).copied().unwrap_or(default),
        }
    }

    /// The same control from frame `a` of the slice on.
    fn from(self, a: usize) -> Control<'a> {
        match self {
            Control::Constant(v) => Control::Constant(v),
            Control::Signal(s) => match s.get(a..) {
                Some(rest) if !rest.is_empty() => Control::Signal(rest),
                _ => Control::Signal(s.get(s.len().saturating_sub(1)..).unwrap_or(&[])),
            },
        }
    }
}

/// A value as a part may be given it: finite and within its parameter's
/// range (a value that is no number is the default).
fn clean(p: &Param, v: f32) -> f32 {
    if v.is_finite() {
        v.max(p.lo).min(p.hi)
    } else {
        p.default
    }
}

/// Another sound starting on frame `at` of a slice, this loud (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Onset {
    pub at: usize,
    pub velocity: f32,
}

/// What a slice gives and takes besides the controls: the frames processed in
/// place; a key a frame for a keyed part, given from outside (none: each part
/// listens to its own input); where its control signal goes, if anywhere;
/// and the onsets in it, in order of their frames, each one delivered (two on
/// one frame are two calls, in their order; read as they come, so nothing
/// holds them and none is merged or dropped).
pub struct Io<'a, F, O = std::iter::Empty<Onset>> {
    pub frames: &'a mut [F],
    pub key: Option<&'a [F]>,
    pub signal: Option<&'a mut [f32]>,
    pub onsets: O,
}

impl<'a, F> Io<'a, F> {
    pub fn new(frames: &'a mut [F]) -> Io<'a, F> {
        Io {
            frames,
            key: None,
            signal: None,
            onsets: std::iter::empty(),
        }
    }
}

/// A part with the values it was last given, driven a slice at a time: the
/// one way into a part (see the module's documentation).
pub struct Driven<P: Part> {
    part: P,
    /// The values it was last given, cleaned; and as they came, before
    /// cleaning (a value that comes as it came last is not cleaned again).
    last: [f32; MOST],
    raw: [f32; MOST],
    tuned: bool,
}

impl<P: Part> Driven<P> {
    /// Refused where the type is formed: a part with more parameters than it
    /// may have (some would never be heard of).
    const WHOLE: () = assert!(P::PARAMS.whole(), "a part has more than MOST parameters");

    pub fn new(part: P) -> Driven<P> {
        let () = Self::WHOLE;
        Driven {
            part,
            last: P::PARAMS.defaults(),
            raw: P::PARAMS.defaults(),
            tuned: false,
        }
    }

    pub fn part(&self) -> &P {
        &self.part
    }

    /// Back to a fresh part, in place.
    pub fn reset(&mut self) {
        self.part.reset();
        self.last = P::PARAMS.defaults();
        self.raw = P::PARAMS.defaults();
        self.tuned = false;
    }

    /// Whether the part is quiet.
    pub fn quiet(&self) -> bool {
        self.part.quiet()
    }

    /// Runs the part over `io.frames`, the first at absolute frame `frame`,
    /// parameter `i` driven by `controls[i]` (its default if there is none).
    /// Every frame is entered the same way: the clock, that frame's values,
    /// that frame's onsets, then the frame. Each value is cleaned and compared
    /// with what the part was last given, in place; the part is told of the
    /// ones that changed ([`Part::update`]) and of no others. An onset belongs
    /// to a frame of the slice it comes in: one at or past its end is not
    /// heard. An onset is no control boundary: a block-rate value is the one
    /// its control gives on the call's first frame, for the whole call; the
    /// frames after an onset read audio-rate values on their own frames.
    pub fn process<O: IntoIterator<Item = Onset>>(
        &mut self,
        frame: u64,
        io: Io<'_, P::Frame, O>,
        controls: &[Control<'_>],
    ) {
        let Io {
            frames,
            key,
            mut signal,
            onsets,
        } = io;
        let mut onsets = onsets.into_iter().peekable();
        let n = frames.len();
        let mut a = 0;
        while a < n {
            // Frame `a` entered: its clock and values, then its onsets; then
            // the frames up to the next onset's.
            let moving = self.tune(frame + a as u64, controls, a);
            while let Some(o) = onsets.next_if(|o| o.at <= a) {
                self.part.onset(o.velocity);
            }
            let b = onsets.peek().map_or(n, |o| o.at.min(n));
            let Some(part_frames) = frames.get_mut(a..b) else {
                return;
            };
            let key_part = key.map(|k| k.get(a..).unwrap_or(&[]));
            let signal_part = signal.as_deref_mut().map(|s| match s.get_mut(a..) {
                Some(s) => s,
                None => &mut [],
            });
            if moving {
                self.moving(part_frames, key_part, signal_part, controls, a);
            } else {
                pass(
                    &mut self.part,
                    part_frames,
                    key_part,
                    signal_part.unwrap_or(&mut []),
                );
            }
            a = b;
        }
    }

    /// The part at absolute frame `frame`, given the values of frame `a` of
    /// the controls (the audio-rate ones; a block-rate one is its first
    /// frame's, for the whole call), told of those that changed. Whether an
    /// audio-rate value moves from here on.
    fn tune(&mut self, frame: u64, controls: &[Control<'_>], a: usize) -> bool {
        let table = P::PARAMS;
        let params = table.slice();
        self.part.clock(frame);
        let mut changed = 0u32;
        let mut moving = false;
        for (i, ((p, slot), raw)) in params
            .iter()
            .zip(self.last.iter_mut())
            .zip(self.raw.iter_mut())
            .enumerate()
        {
            let c = controls.get(i).map(|c| match p.rate {
                Rate::Audio => c.from(a),
                Rate::Block => *c,
            });
            let given = c.map_or(p.default, |c| c.at(0, p.default));
            moving |= p.rate == Rate::Audio && matches!(c, Some(Control::Signal(s)) if s.len() > 1);
            if given.to_bits() != raw.to_bits() {
                *raw = given;
                let v = clean(p, given);
                if v.to_bits() != slot.to_bits() {
                    changed |= 1 << (i as u32 & 31);
                    *slot = v;
                }
            }
        }
        let tell = if self.tuned {
            Changed::Bits(changed)
        } else {
            Changed::All
        };
        let (values, _) = self.last.split_at(params.len().min(MOST));
        self.part.update(values, tell);
        self.tuned = true;
        moving
    }

    /// The slice with an audio-rate parameter moving: each frame's values,
    /// then the frame.
    fn moving(
        &mut self,
        frames: &mut [P::Frame],
        key: Option<&[P::Frame]>,
        signal: Option<&mut [f32]>,
        controls: &[Control<'_>],
        a: usize,
    ) {
        let table = P::PARAMS;
        let params = table.slice();
        let mut key = key.map(|k| k.iter());
        let mut signal = signal.map(|s| s.iter_mut());
        for (i, x) in frames.iter_mut().enumerate() {
            if i > 0 {
                let mut changed = 0u32;
                for (k, ((p, c), slot)) in params
                    .iter()
                    .zip(controls)
                    .zip(self.last.iter_mut())
                    .enumerate()
                {
                    if let (Rate::Audio, Control::Signal(_)) = (p.rate, c) {
                        let given = c.at(a + i, p.default);
                        if let Some(raw) = self.raw.get_mut(k) {
                            *raw = given;
                        }
                        let at = clean(p, given);
                        if at.to_bits() != slot.to_bits() {
                            changed |= 1 << (k as u32 & 31);
                            *slot = at;
                        }
                    }
                }
                if changed != 0 {
                    let (values, _) = self.last.split_at(params.len().min(MOST));
                    self.part.update(values, Changed::Bits(changed));
                }
            }
            let k = key.as_mut().and_then(|k| k.next()).copied();
            *x = match k {
                Some(k) if P::KEYED => self.part.run_keyed(*x, k),
                _ => self.part.run(*x),
            };
            if let Some(s) = signal.as_mut().and_then(|s| s.next()) {
                *s = self.part.signal();
            }
        }
    }
}

/// The constant path's loop, called once a slice: the frames with a given key
/// run keyed by it, the rest each on its own input; each `run` has one place
/// it is called from, so it is inlined there as in a bare loop. The frames
/// with a place in `signal` (all of them, for a part that has one and is given
/// a buffer as long) are run zipped with it, the signal kept.
#[inline(never)]
fn pass<P: Part>(
    part: &mut P,
    frames: &mut [P::Frame],
    key: Option<&[P::Frame]>,
    signal: &mut [f32],
) {
    let keyed = match key {
        Some(k) if P::KEYED => k.len().min(frames.len()),
        _ => 0,
    };
    let (first, rest) = frames.split_at_mut(keyed);
    let (sig_first, sig_rest) = signal.split_at_mut(keyed.min(signal.len()));
    if keyed > 0 {
        let k = key.unwrap_or(&[]);
        keyed_lane(part, first, k, sig_first);
    }
    lane(part, rest, sig_rest);
}

#[inline(always)]
fn lane<P: Part>(part: &mut P, frames: &mut [P::Frame], signal: &mut [f32]) {
    let kept = if P::SIGNAL.is_some() {
        signal.len().min(frames.len())
    } else {
        0
    };
    let (head, tail) = frames.split_at_mut(kept);
    for (x, s) in head.iter_mut().zip(signal.iter_mut()) {
        *x = part.run(*x);
        *s = part.signal();
    }
    for x in tail.iter_mut() {
        *x = part.run(*x);
    }
}

#[inline(always)]
fn keyed_lane<P: Part>(
    part: &mut P,
    frames: &mut [P::Frame],
    key: &[P::Frame],
    signal: &mut [f32],
) {
    let mut signal = signal.iter_mut();
    for (x, k) in frames.iter_mut().zip(key) {
        *x = part.run_keyed(*x, *k);
        if P::SIGNAL.is_some()
            && let Some(s) = signal.next()
        {
            *s = part.signal();
        }
    }
}

/// Declares a part's parameters once: one typed [`Key`] each, numbered in
/// order, and the [`Table`] as `TABLE` (which the part's `PARAMS` names).
///
/// ```
/// # use dsp::part::*;
/// struct Level;
/// dsp::params!(Level {
///     GAIN: Gain = Audio(0.0, 4.0, 1.0),
///     TILT: Db = Block(-6.0, 6.0, 0.0),
/// });
/// assert_eq!(Level::TILT.index(), 1);
/// assert_eq!(Level::TABLE.slice()[0].unit, "Gain");
/// ```
#[macro_export]
macro_rules! params {
    ($part:ty { $($name:ident : $unit:ident = $rate:ident($lo:expr, $hi:expr, $default:expr)),* $(,)? }) => {
        impl $part {
            $crate::params!(@keys $part; 0u16; $($name: $unit),*);
            pub const TABLE: $crate::part::Table = $crate::part::Table::new(&[$(
                $crate::part::Param {
                    name: stringify!($name),
                    unit: <$crate::part::unit::$unit as $crate::part::Unit>::NAME,
                    lo: $lo,
                    hi: $hi,
                    default: $default,
                    rate: $crate::part::Rate::$rate,
                }
            ),*]);
        }
    };
    (@keys $part:ty; $i:expr; ) => {};
    (@keys $part:ty; $i:expr; $name:ident: $unit:ident $(, $rest:ident: $ru:ident)*) => {
        pub const $name: $crate::part::Key<$part, $crate::part::unit::$unit> = $crate::part::Key::new($i);
        $crate::params!(@keys $part; $i + 1; $($rest: $ru),*);
    };
}
