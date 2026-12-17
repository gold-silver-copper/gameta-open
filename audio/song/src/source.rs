//! What can drive a port, as the writer states it, and the oscillator
//! compiled to a function of song frames.
//!
//! Each source lives on one clock. A curve and an oscillator live on the song
//! clock: they are functions of the song frame, so they jump with the
//! transport (a seek, a loop turn) and need no saved state. A live word lives
//! on the engine clock: it is read once a quantum, whatever the song does.
//!
//! Sources compose: `a + b` (both in the port's unit) and `a * r` (a source
//! scaled by a `Ratio` source), each part on its own clock. A range is stated
//! one way: a curve is written in the port's unit; every other source has a
//! native range (an oscillator `-1..=1`, a live word `0..=1`) that a [`Map`]
//! places in the unit.

use crate::node::PortSpec;
use crate::time::{Beat, Tempo, TempoMap, TimeError};
use crate::typed::{Ratio, Unit};
use std::marker::PhantomData;
use std::ops::{Add, Mul};

/// Curve points in beats.
pub(crate) type Beats = Vec<(Beat, f32)>;

/// A curve in unit `U`: (beat, value) points, linear in frames between them,
/// held before the first and after the last. Bound to a port its beats are
/// song positions; on a note they are offsets from the note's start.
pub struct Curve<U> {
    pub(crate) line: Line,
    _unit: PhantomData<fn() -> U>,
}

impl<U> Clone for Curve<U> {
    fn clone(&self) -> Curve<U> {
        Curve {
            line: self.line.clone(),
            _unit: PhantomData,
        }
    }
}

impl<U> PartialEq for Curve<U> {
    fn eq(&self, other: &Curve<U>) -> bool {
        self.line == other.line
    }
}

impl<U: Unit> std::fmt::Debug for Curve<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Curve<{}>({:?})", U::NAME, self.line)
    }
}

/// A curve's points, its steps, or one value for all time (which needs no
/// position).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Line {
    Constant(f32),
    Points(Beats),
    /// Values held from their beats, each change ramped over `edge`: kept as
    /// written until the curve is laid on frames, so an edge never
    /// collapses into its beat's frame.
    Steps {
        edge: Edge,
        steps: Beats,
    },
    /// A curve whose writing ran past what a beat can hold (a grid's beats
    /// overflowing): refused at `build` for its time, none of it dropped.
    Overflowed(TimeError),
}

/// Where a step's ramp lies against its beat: starting on it (the new value
/// there `edge` on), or ending on it (the new value there exactly).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    After(Beat),
    Before(Beat),
}

impl<U: Unit> Curve<U> {
    pub fn new(points: impl IntoIterator<Item = (Beat, f32)>) -> Curve<U> {
        Curve {
            line: Line::Points(points.into_iter().collect()),
            _unit: PhantomData,
        }
    }

    pub fn constant(value: f32) -> Curve<U> {
        Curve {
            line: Line::Constant(value),
            _unit: PhantomData,
        }
    }

    /// A curve that holds each value from its beat to the next one's, and
    /// steps between them over `edge` (a ramp that short: a step with no
    /// click), starting on the beat or ending on it ([`Edge`]): a send thrown
    /// open on a beat, a gate shut on a half sixteenth. A step to the value
    /// it holds is no step. A ramp is at least a frame however short its
    /// edge, and never starts before its beat ([`Edge::After`]) or ends
    /// after it ([`Edge::Before`]). Two values at one beat, steps out of
    /// order or closer than their edge, an edge of nothing, and a step past
    /// what a beat can hold are refused at `build`.
    pub fn steps(edge: Edge, steps: impl IntoIterator<Item = (Beat, f32)>) -> Curve<U> {
        Curve {
            line: Line::Steps {
                edge,
                steps: steps.into_iter().collect(),
            },
            _unit: PhantomData,
        }
    }

    /// Steps on a grid: `states` one a `step` from beat 0 (a gate's state a
    /// 32nd at a time), as [`Curve::steps`] holds and ramps them. A state
    /// whose beat is past what a beat can hold is refused at `build` for its
    /// time, as a step there is: none is dropped.
    pub fn grid(step: Beat, edge: Edge, states: impl IntoIterator<Item = f32>) -> Curve<U> {
        let mut at = Ok(Beat::ZERO);
        let mut steps = Vec::new();
        for v in states {
            match at {
                Ok(here) => {
                    steps.push((here, v));
                    at = here.checked_add(step);
                }
                Err(e) => {
                    return Curve {
                        line: Line::Overflowed(e),
                        _unit: PhantomData,
                    };
                }
            }
        }
        Curve::steps(edge, steps)
    }
}

/// The shape of one oscillator cycle, from phase 0 to 1, in `-1..=1`. Sine,
/// triangle and saw start at 0 rising; a square is high for the first half.
/// (A wave started elsewhere in its cycle: [`Lfo::phase`].)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
}

impl Wave {
    fn at(self, phase: f64) -> f64 {
        match self {
            Wave::Sine => (phase * std::f64::consts::TAU).sin(),
            Wave::Triangle => 4.0 * ((phase + 0.75).rem_euclid(1.0) - 0.5).abs() - 1.0,
            Wave::Saw => 2.0 * (phase + 0.5).rem_euclid(1.0) - 1.0,
            Wave::Square if phase < 0.5 => 1.0,
            Wave::Square => -1.0,
        }
    }
}

/// A beat-synchronous oscillator in `-1..=1`. Its period (in beats) changes
/// at stated beats; its phase at beat `b` is the integral of its rate (one
/// cycle per period) from beat 0 to `b`, the first period holding before the
/// first change, plus its offset ([`Lfo::phase`]). So the phase is a function
/// of the beat alone: a seek or a loop turn needs no saved state. A rate
/// change never jumps it, unless it restarts ([`Lfo::restart`]): then its
/// phase at a change is its offset, and from there the integral of the new
/// rate, still a function of the beat alone (a wub on the beat whatever the
/// spans before it held). Place it in a port's unit with [`Source::lfo`].
#[derive(Debug, Clone, PartialEq)]
pub struct Lfo {
    pub(crate) wave: Wave,
    /// (from beat, period in beats), strictly increasing beats.
    pub(crate) periods: Vec<(Beat, Beat)>,
    /// Cycles added to its phase (`0..1`), and whether a rate change starts
    /// it again from there.
    pub(crate) offset: f64,
    pub(crate) restart: bool,
}

impl Lfo {
    pub fn new(wave: Wave, periods: impl IntoIterator<Item = (Beat, Beat)>) -> Lfo {
        Lfo {
            wave,
            periods: periods.into_iter().collect(),
            offset: 0.0,
            restart: false,
        }
    }

    /// The same oscillator `cycles` further on in its cycle (a whole cycle is
    /// 1: a sine 0.75 on starts at its low, so a wub mapped low-shut is shut
    /// on the beat). One that is no number is refused at `build`.
    pub fn phase(self, cycles: f64) -> Lfo {
        let offset = if cycles.is_finite() {
            cycles.rem_euclid(1.0)
        } else {
            cycles
        };
        Lfo { offset, ..self }
    }

    /// The same oscillator started again, at its offset, at every change of
    /// its rate: where its period differs from the one before it (a period
    /// stated again as it was is no change, and goes on).
    pub fn restart(self) -> Lfo {
        Lfo {
            restart: true,
            ..self
        }
    }
}

/// Where a source's native range lands in unit `U`: linearly onto `lo..=hi`.
/// A port clamps what arrives to its range.
pub struct Map<U> {
    pub(crate) lo: f32,
    pub(crate) hi: f32,
    _unit: PhantomData<fn() -> U>,
}

impl<U: Unit> Map<U> {
    pub fn onto(lo: f32, hi: f32) -> Map<U> {
        Map {
            lo,
            hi,
            _unit: PhantomData,
        }
    }
}

/// How deep sums and products may nest (a lone source is depth 0). A source
/// composed deeper is refused at `build`, and is cut down to a refused leaf as
/// it is composed: nothing deeper is ever kept, walked or dropped.
pub const SOURCE_DEPTH: u32 = 32;

/// What drives a node-scope port, apart from another node (which is an edge:
/// `SongBuilder::modulate`): a curve, an oscillator, a live word, or a sum or
/// product of them, at most [`SOURCE_DEPTH`] deep.
pub struct Source<U> {
    pub(crate) src: Src,
    depth: u32,
    _unit: PhantomData<fn() -> U>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Src {
    Line(Line),
    Lfo {
        lfo: Lfo,
        lo: f32,
        hi: f32,
    },
    Live {
        word: u16,
        lo: f32,
        hi: f32,
    },
    Sum(Box<Src>, Box<Src>),
    Product(Box<Src>, Box<Src>),
    /// A composition past [`SOURCE_DEPTH`], its parts dropped: refused at build.
    Deep,
}

impl<U: Unit> Source<U> {
    fn of(src: Src) -> Source<U> {
        Source {
            src,
            depth: 0,
            _unit: PhantomData,
        }
    }

    /// `a` and `b` joined by `join`, one deeper than the deeper of them; past
    /// [`SOURCE_DEPTH`], a refused leaf (the parts, each at most that deep, dropped).
    fn join(a: Source<U>, b: Src, b_depth: u32, join: fn(Box<Src>, Box<Src>) -> Src) -> Source<U> {
        let depth = a.depth.max(b_depth).saturating_add(1);
        let src = if depth > SOURCE_DEPTH {
            Src::Deep
        } else {
            join(Box::new(a.src), Box::new(b))
        };
        Source {
            src,
            depth: depth.min(SOURCE_DEPTH + 1),
            _unit: PhantomData,
        }
    }

    /// An oscillator (song clock), its `-1..=1` mapped.
    pub fn lfo(lfo: Lfo, map: Map<U>) -> Source<U> {
        Source::of(Src::Lfo {
            lfo,
            lo: map.lo,
            hi: map.hi,
        })
    }

    /// Live word `word` (engine clock, read once a quantum), its `0..=1` mapped.
    pub fn live(word: u16, map: Map<U>) -> Source<U> {
        Source::of(Src::Live {
            word,
            lo: map.lo,
            hi: map.hi,
        })
    }
}

impl<U: Unit> From<Curve<U>> for Source<U> {
    fn from(c: Curve<U>) -> Source<U> {
        Source::of(Src::Line(c.line))
    }
}

impl<U: Unit> Add for Source<U> {
    type Output = Source<U>;

    /// Both parts, each on its own clock, summed.
    fn add(self, o: Source<U>) -> Source<U> {
        Source::join(self, o.src, o.depth, Src::Sum)
    }
}

impl<U: Unit> Mul<Source<Ratio>> for Source<U> {
    type Output = Source<U>;

    /// This source scaled by a proportion (wobble depth riding a curve).
    fn mul(self, o: Source<Ratio>) -> Source<U> {
        Source::join(self, o.src, o.depth, Src::Product)
    }
}

/// `lo..=hi` is finite and lies in the port's range.
pub(crate) fn within(spec: &PortSpec, lo: f64, hi: f64) -> bool {
    lo.is_finite()
        && hi.is_finite()
        && lo.min(hi) >= f64::from(spec.lo)
        && lo.max(hi) <= f64::from(spec.hi)
}

/// How the phase advances inside one piece.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Law {
    /// A held tempo: `num / den` cycles a frame, exactly, so a long delta is
    /// reduced modulo one cycle in integers before it becomes a float.
    Hold { num: i128, den: i128 },
    /// A tempo ramp: the beat offset into the ramp after `d` frames from its
    /// start is `t0 / k * expm1(k d / sr60)` (`d t0 / sr60` when `k` is 0),
    /// the inverse of the tempo map's one closed form.
    Ramp {
        ramp_from: (u64, f64),
        t0: f64,
        k: f64,
        sr60: f64,
        rate: f64,
        /// The beat offset into the ramp where this piece starts.
        x0: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    /// The song frame where the piece starts, not rounded: a whole frame and a fraction.
    from: (u64, f64),
    /// The phase there, in cycles, in `0..1`.
    phase: f64,
    law: Law,
}

/// Frames from `(whole, frac)` to frame `f` (zero before it), taken in
/// integers first, so a frame far from frame 0 loses nothing.
fn since(f: u64, (whole, frac): (u64, f64)) -> f64 {
    ((i128::from(f) - i128::from(whole)) as f64 - frac).max(0.0)
}

/// Whether frame `f` is at or after `(whole, frac)`.
fn reached(f: u64, (whole, frac): (u64, f64)) -> bool {
    f > whole || (f == whole && frac == 0.0)
}

/// An oscillator compiled to a function of song frames: pieces split at every
/// tempo segment and every period change, each with its phase at its start.
#[derive(Debug, Clone, PartialEq)]
pub struct Osc {
    wave: Wave,
    pieces: Vec<Piece>,
}

impl Osc {
    /// The value at song frame `f`, in `-1..=1`. A frame before the map's
    /// origin has no beat: it takes the origin's value.
    pub fn at(&self, f: u64) -> f64 {
        let i = self
            .pieces
            .partition_point(|p| reached(f, p.from))
            .saturating_sub(1);
        let Some(p) = self.pieces.get(i) else {
            return 0.0;
        };
        let phase = p.phase
            + match p.law {
                Law::Hold { num, den } => held(f, p.from, num, den),
                Law::Ramp {
                    ramp_from,
                    t0,
                    k,
                    sr60,
                    rate,
                    x0,
                } => {
                    let dr = since(f, ramp_from);
                    let x = if k == 0.0 {
                        dr * t0 / sr60
                    } else {
                        t0 / k * (k * dr / sr60).exp_m1()
                    };
                    rate * (x - x0)
                }
            };
        self.wave.at(phase.rem_euclid(1.0))
    }
}

/// The cycles from `(whole, frac)` to frame `f` (none before it) at `num /
/// den` cycles a frame: the whole frames' cycles reduced modulo one in `i128`
/// (a delta below the horizon times `num` fits), the fraction's in `f64`.
fn held(f: u64, (whole, frac): (u64, f64), num: i128, den: i128) -> f64 {
    let d = i128::from(f) - i128::from(whole);
    if d < 0 || (d == 0 && frac > 0.0) || den <= 0 {
        return 0.0;
    }
    let rate = num as f64 / den as f64;
    match d.checked_mul(num) {
        Some(c) => c.rem_euclid(den) as f64 / den as f64 - frac * rate,
        None => (d as f64 - frac) * rate,
    }
}

/// The fraction (in `0..1`) of the cycles from beat 0 to beat `at` at one
/// cycle per `period` beats, exactly: in `i128`, so nothing overflows and
/// nothing goes back through `Beat`.
fn cycles(at: Beat, period: Beat) -> f64 {
    let num = i128::from(at.num()) * i128::from(period.den());
    let den = i128::from(at.den()) * i128::from(period.num());
    if den <= 0 {
        return 0.0;
    }
    num.rem_euclid(den) as f64 / den as f64
}

/// The phase of `lfo` at beat `b`, in `0..1`: its offset, plus the integral
/// of its rate from where it last started (beat 0, or the change of rate
/// before `b` where it restarts) to `b`.
fn lfo_phase(lfo: &Lfo, b: Beat) -> f64 {
    let periods = &lfo.periods;
    let i = periods.partition_point(|p| p.0 <= b).saturating_sub(1);
    // (Where its rate last changed: the first of the spans before `b` that
    // state the same period as the one in force.)
    let since = periods.get(..=i).map_or(0, |run| {
        let period = run.last().map(|p| p.1);
        let same = run.iter().rev().take_while(|p| Some(p.1) == period).count();
        run.len() - same
    });
    let spun = match (lfo.restart, periods.get(since)) {
        // (From the change: its cycles there, as a difference of exact
        // fractions, so a negative span counts back.)
        (true, Some(&(at, period))) if since > 0 => cycles(b, period) - cycles(at, period),
        _ => phase_at(periods, b),
    };
    (spun + lfo.offset).rem_euclid(1.0)
}

/// The phase at beat `b`, in `0..1`: the integral of the rate over `[0, b]`
/// (negated for a negative `b`), walked span by span, each span's cycles
/// taken modulo 1 exactly. A period from long before beat 0 never enters it.
fn phase_at(periods: &[(Beat, Beat)], b: Beat) -> f64 {
    let (lo, hi) = if b < Beat::ZERO {
        (b, Beat::ZERO)
    } else {
        (Beat::ZERO, b)
    };
    let mut sum = 0.0f64;
    for (i, &(at, period)) in periods.iter().enumerate() {
        // Span i covers [at, next); the first reaches back for ever.
        let from = if i == 0 { lo } else { at.max(lo) };
        let to = match periods.get(i + 1) {
            Some(&(next, _)) => next.min(hi),
            None => hi,
        };
        if to <= from {
            continue;
        }
        // The span's cycles as a difference of two exact fractions: no span
        // is skipped and no length is formed in `Beat`.
        sum += cycles(to, period) - cycles(from, period);
    }
    let p = sum.rem_euclid(1.0);
    if b < Beat::ZERO {
        (1.0 - p).rem_euclid(1.0)
    } else {
        p
    }
}

/// The period in force at beat `b`.
fn period_at(periods: &[(Beat, Beat)], b: Beat) -> Option<Beat> {
    let i = periods.partition_point(|p| p.0 <= b).saturating_sub(1);
    periods.get(i).map(|p| p.1)
}

/// Compile an oscillator against the tempo map. `Err(None)`: the periods are
/// empty, not strictly increasing, or not positive. A period change whose
/// frame is at or past the horizon is a refused time.
pub(crate) fn compile_osc(map: &TempoMap, lfo: &Lfo) -> Result<Osc, Option<TimeError>> {
    let periods = &lfo.periods;
    let increasing = periods.windows(2).all(|w| match w {
        [a, b] => a.0 < b.0,
        _ => true,
    });
    let bad = periods.iter().any(|p| p.1 <= Beat::ZERO) || !lfo.offset.is_finite();
    if periods.is_empty() || !increasing || bad {
        return Err(None);
    }
    let origin = map.origin_beat();
    let segs = map.segments().map_err(Some)?;
    // Every place the law changes: tempo segments and period changes, from the origin on.
    let mut starts: Vec<Beat> = segs.iter().map(|s| s.at).collect();
    starts.extend(periods.iter().map(|p| p.0).filter(|&b| b > origin));
    starts.sort();
    starts.dedup();
    let sr60 = f64::from(map.rate()) * 60_000.0;
    let mut pieces = Vec::with_capacity(starts.len());
    for b in starts {
        let i = segs.partition_point(|s| s.at <= b).saturating_sub(1);
        let (Some(seg), Some(period)) = (segs.get(i), period_at(periods, b)) else {
            continue;
        };
        let rate = 1.0 / period.to_f64();
        let law = match seg.tempo {
            // Cycles a frame: mbpm / (period * rate * 60,000), period = num / den beats.
            Tempo::Hold { mbpm } => Law::Hold {
                num: i128::from(mbpm.get()) * i128::from(period.den()),
                den: i128::from(period.num()) * i128::from(map.rate()) * 60_000,
            },
            Tempo::Ramp { from, to } => {
                let len = seg.len.ok_or(None)?.to_f64();
                let t0 = f64::from(from.get());
                Law::Ramp {
                    ramp_from: seg.from,
                    t0,
                    k: (f64::from(to.get()) - t0) / len,
                    sr60,
                    rate,
                    x0: b.checked_sub(seg.at).map_err(Some)?.to_f64(),
                }
            }
        };
        pieces.push(Piece {
            from: map.exact_frame(b).map_err(Some)?,
            phase: lfo_phase(lfo, b),
            law,
        });
    }
    Ok(Osc {
        wave: lfo.wave,
        pieces,
    })
}
