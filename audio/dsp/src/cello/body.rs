//! The cello's body as the bridge finds it, and as a microphone does (and
//! a violin's, a viola's, a double bass's: what a body is made of is its
//! [`Wood`]).
//!
//! The body is its modes: each a mass on a spring that the strings' pull on
//! the bridge sets moving, and that moves the bridge back. So the bridge is
//! not a wall: it gives a little, most where the body resonates, and what a
//! string sends there comes back changed (a string near a strong mode
//! fights it: the wolf), and whatever one string does to the bridge the
//! other three feel (they ring with it). The lowest modes are the ones a
//! cello is known by: the air in the box, the body bending, the two that
//! carry its low register. Above them the plates have a mode every few
//! hertz, no two cellos' the same: they are drawn from the seed, as many a
//! hertz as plates of that size and thickness have, falling away above the
//! bridge's own resonance.
//!
//! Each mode also moves air. Low modes breathe the same way all round;
//! high ones send sound out in lobes, so two microphones a little apart
//! hear them differently: the instrument's width in a recording.

use super::size::{Size, Wood};
use crate::noise::White;
use crate::rest::{Rests, fallen, kept};
use std::f64::consts::{PI, TAU};
use std::iter::Sum;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// The strings on the bridge.
pub const STRINGS: usize = 4;
/// Microphones.
pub const EARS: usize = 2;

/// Bridge lever arm per string: `pull[k][s] = 1.0 + rock[k] * ARM[s]`.
const ARM: [f64; STRINGS] = [-1.5, -0.5, 0.5, 1.5];

/// Below this (Hz) a mode is held in double precision, above it in single,
/// where its pitch and its ring are exact to under a hundredth of a cent and a
/// hundredth of a dB. (Lower, the nearness of its poles to one another asks
/// for more.)
const FINE: f64 = 800.0;

/// `N` resonant plate/air modes side by side, for SIMD auto-vectorization
/// with zero `unsafe`. Because every mode's bridge coupling is rank-2
/// (`1 + rock * ARM[s]`), both string-force projection and held-state
/// readback reduce to two scalars (`sum` and `tilt`) in one fused pass.
#[derive(Clone, Copy, Debug)]
#[repr(C, align(32))]
struct Modes<T, const N: usize> {
    b: [T; N],
    br: [T; N],
    a1: [T; N],
    a2: [T; N],
    rock: [T; N],
    air0: [T; N],
    air1: [T; N],
    s1: [T; N],
    s2: [T; N],
}

/// What a mode is counted in: `f32` or `f64`.
trait Real:
    Rests
    + Default
    + Sum
    + Neg<Output = Self>
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
{
}
impl Real for f32 {}
impl Real for f64 {}

impl<T: Real, const N: usize> Modes<T, N> {
    fn rest() -> Modes<T, N> {
        let none = [T::default(); N];
        Modes {
            b: none,
            br: none,
            a1: none,
            a2: none,
            rock: none,
            air0: none,
            air1: none,
            s1: none,
            s2: none,
        }
    }

    /// Mode `lane` made: its drive, its rock times that, its two poles, its
    /// rock, and how each ear hears it.
    fn make(&mut self, lane: usize, made: [T; 7]) {
        let to = [
            &mut self.b,
            &mut self.br,
            &mut self.a1,
            &mut self.a2,
            &mut self.rock,
            &mut self.air0,
            &mut self.air1,
        ];
        for (dst, x) in to.into_iter().filter_map(|t| t.get_mut(lane)).zip(made) {
            *dst = x;
        }
    }

    /// Mode `lane`'s drive, its two poles, its rock, and how each ear hears it.
    fn made(&self, lane: usize) -> [T; 6] {
        [
            &self.b, &self.a1, &self.a2, &self.rock, &self.air0, &self.air1,
        ]
        .map(|x| x.get(lane).copied().unwrap_or_default())
    }

    /// One sample of all of `banks` under the strings' `sum` and `tilt`: what
    /// the two ears hear, and what is held of the sum and of the tilt.
    fn run(banks: &mut [Modes<T, N>], sum: T, tilt: T) -> [T; 4] {
        let none = [T::default(); N];
        let (mut ear0, mut ear1, mut held, mut rocked) = (none, none, none, none);
        for g in banks {
            let y = g.moves(sum, tilt);
            ear0 = each(ear0, each(g.air0, y, |e, y| e * y), |a, x| a + x);
            ear1 = each(ear1, each(g.air1, y, |e, y| e * y), |a, x| a + x);
            held = each(held, g.s1, |a, x| a + x);
            rocked = each(rocked, each(g.rock, g.s1, |r, n| r * n), |a, x| a + x);
        }
        [total(&ear0), total(&ear1), total(&held), total(&rocked)]
    }

    /// The same of a body nobody listens to: only what is held.
    fn hold(banks: &mut [Modes<T, N>], sum: T, tilt: T) -> [T; 2] {
        let none = [T::default(); N];
        let (mut held, mut rocked) = (none, none);
        for g in banks {
            g.moves(sum, tilt);
            held = each(held, g.s1, |a, x| a + x);
            rocked = each(rocked, each(g.rock, g.s1, |r, n| r * n), |a, x| a + x);
        }
        [total(&held), total(&rocked)]
    }

    /// One sample of these modes: how far each goes.
    #[inline(always)]
    fn moves(&mut self, sum: T, tilt: T) -> [T; N] {
        let bx = each(self.b, self.br, |b, br| b * sum + br * tilt);
        let y = each(bx, self.s1, |x, p| x + p);
        self.s1 = each(self.s2, each(self.a1, y, |a, y| a * y), |p, x| p - x);
        self.s2 = each(bx, each(self.a2, y, |a, y| a * y), |x, z| -x - z);
        y
    }

    fn still(&mut self) {
        (self.s1, self.s2) = ([T::default(); N], [T::default(); N]);
    }

    /// What has died away in them is nothing ([`crate::rest`]). (Beside
    /// [`Modes::run`], not in it: its lanes stay as they are.)
    fn rests(&mut self) {
        (self.s1, self.s2) = (self.s1.map(kept), self.s2.map(kept));
    }
}

/// `f` of each two of `a` and `b`.
#[inline(always)]
fn each<T: Real, const N: usize>(mut a: [T; N], b: [T; N], f: impl Fn(T, T) -> T) -> [T; N] {
    for (x, y) in a.iter_mut().zip(&b) {
        *x = f(*x, *y);
    }
    a
}

/// The sum of `lanes`. (Never inlined: beside the loop that fills them, the
/// compiler lays the four sums of a lane side by side to add them up at
/// once, gathers every one of them by itself in the loop for it, and a bank
/// takes two and a half times as long.)
#[inline(never)]
fn total<T: Real, const N: usize>(lanes: &[T; N]) -> T {
    lanes.iter().copied().sum()
}

/// Up to here (Hz) a string whose body somebody else sounds ([`Body::light`]) feels
/// every mode by itself, over it only what they come to on the mean.
const FELT: f64 = 400.0;
/// And up to here there is anything to feel (Hz).
const FEELS: f64 = 16_000.0;
/// That mean, as so many very broad modes: how far apart, and how sharp.
const LUMPS: usize = 4;
const BROAD: f64 = 0.8;

/// A mode's drive and its two poles.
type Poles = [f64; 3];

/// How much `modes` give way at `w` (radians a sample): the real part of their answer.
fn give(modes: &[Poles], w: f64) -> f64 {
    let (one, two) = (
        Turn(w.cos(), -w.sin()),
        Turn((2.0 * w).cos(), -(2.0 * w).sin()),
    );
    let real = |x: f64| Turn(x, 0.0);
    let of = |&[b, a1, a2]: &Poles| {
        real(b) * (real(1.0) - two) / (real(1.0) + real(a1) * one + real(a2) * two)
    };
    modes.iter().map(|m| of(m).0).sum()
}

/// Broad modes over `from` and up to `to` (radians a sample) that give way as `left` do on the mean
/// of a third of an octave. (None below nothing: the bridge never pushes the string.)
fn lumped(left: &[Poles], from: f64, to: f64) -> Vec<Poles> {
    const GRID: usize = 32;
    const ACROSS: usize = 8;
    let span = (to / from).ln();
    let grid: Vec<f64> = (0..GRID)
        .map(|j| 0.6 * from * ((span + 0.5) * j as f64 / (GRID - 1) as f64).exp())
        .collect();
    let mean = |w: &f64| {
        let near =
            (0..ACROSS).map(|i| w * ((i as f64 + 0.5) / ACROSS as f64 / 3.0 - 1.0 / 6.0).exp2());
        near.map(|w| give(left, w)).sum::<f64>() / ACROSS as f64
    };
    let want: Vec<f64> = grid.iter().map(mean).collect();
    let made: Vec<Poles> = (0..LUMPS)
        .map(|i| {
            let w = 1.3 * from * (0.75 * span * i as f64 / (LUMPS - 1) as f64).exp();
            let alpha = w.sin() / (2.0 * BROAD);
            let a0 = 1.0 + alpha;
            [alpha / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0]
        })
        .collect();
    let each: Vec<Vec<f64>> = made
        .iter()
        .map(|m| grid.iter().map(|w| give(&[*m], *w)).collect())
        .collect();
    let most = want.iter().copied().fold(1e-30, f64::max);
    let mut much = [most; LUMPS];
    for _ in 0..400 {
        let now: Vec<f64> = (0..GRID)
            .map(|j| {
                much.iter()
                    .zip(&each)
                    .filter_map(|(m, e)| Some(m * e.get(j)?))
                    .sum()
            })
            .collect();
        for (m, e) in much.iter_mut().zip(&each) {
            let (mut up, mut down) = (0.0, 1e-30);
            for ((e, want), now) in e.iter().zip(&want).zip(&now) {
                let by = 1.0 / (want + 0.03 * most).powi(2);
                up += by * e * want.max(0.0);
                down += by * e * now;
            }
            *m *= up / down;
        }
    }
    (made.iter().zip(much))
        .map(|([b, a1, a2], m)| [b * m, *a1, *a2])
        .collect()
}

/// Samples between two looks through the modes ([`Body::run`]).
const LOOKS: u32 = 128;
/// The partials of a note its loudness is reckoned by ([`Body::loud`]).
const PARTIALS: u32 = 48;

/// A wave's size and turn (a complex number).
#[derive(Clone, Copy)]
struct Turn(f64, f64);

impl Turn {
    fn power(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
}

impl Add for Turn {
    type Output = Turn;
    fn add(self, o: Turn) -> Turn {
        Turn(self.0 + o.0, self.1 + o.1)
    }
}

impl Sub for Turn {
    type Output = Turn;
    fn sub(self, o: Turn) -> Turn {
        Turn(self.0 - o.0, self.1 - o.1)
    }
}

impl Mul for Turn {
    type Output = Turn;
    fn mul(self, o: Turn) -> Turn {
        Turn(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}

impl Div for Turn {
    type Output = Turn;
    fn div(self, o: Turn) -> Turn {
        let Turn(re, im) = self * Turn(o.0, -o.1);
        Turn(re / o.power(), im / o.power())
    }
}

/// The body: its modes, driven at the bridge by four strings.
#[derive(Clone, Debug)]
pub struct Body {
    /// The first `low` of its modes, and the rest ([`FINE`]).
    groups: Vec<Modes<f64, 4>>,
    upper: Vec<Modes<f32, 8>>,
    low: usize,
    count: usize,
    /// Cached `sum_k s1[k]` and `sum_k rock[k] * s1[k]` from the previous
    /// sample, giving `held[s] = h_sum + ARM[s] * h_tilt` in O(1).
    h_sum: f64,
    h_tilt: f64,
    /// `(1 + G Z)^-1` and `G Z`: instantaneous bridge admittance solve.
    solve: [[f64; STRINGS]; STRINGS],
    gz: [[f64; STRINGS]; STRINGS],
    z: [f64; STRINGS],
    /// Air radiation high-pass and bridge-hill low-pass per microphone.
    last: [f64; EARS],
    air_state: [f64; EARS],
    air_a: f64,
    hill: [[f64; 2]; EARS],
    hill_c: [f64; 5],
    bounce: [f64; EARS],
    bounce_a: f64,
    /// What the bridge is without a mute (its resonance as a share of the
    /// rate, how sharp, what it passes as one piece, its bounce as a share
    /// of the rate), and the mute on it now.
    bare: [f64; 4],
    muted: f64,
    scale: f64,
    /// How many times as much air it was made to move.
    made: f64,
    follow: f64,
    /// Samples until its modes are looked through for what has died away.
    looks: u32,
}

impl Body {
    /// A cello's body at `rate`, its strings' wave impedances `z` (kg/s,
    /// lowest string first), its plate modes drawn from `seed`.
    pub fn new(rate: f32, z: [f32; STRINGS], seed: u32) -> Body {
        Body::of(&Size::CELLO.body, rate, z, seed)
    }

    /// The body `wood` describes, as [`Body::new`] makes a cello's.
    pub fn of(wood: &Wood, rate: f32, z: [f32; STRINGS], seed: u32) -> Body {
        let rate = f64::from(rate);
        let (from, to, bridge) = (wood.from, wood.to, wood.bridge);
        let mut draw = White::new(seed ^ 0x9e37_79b9);
        let mut one = move || f64::from(draw.sample());
        let mut raw: Vec<(f64, f64, f64, f64)> = wood.signature.to_vec();
        let mut hz = from;
        while hz < to.min(0.45 * rate) {
            // (How far to the next: never quite regular, never touching.)
            let through = ((hz - from) / (to - from)).clamp(0.0, 1.0);
            let q = wood.sharp.0 + (wood.sharp.1 - wood.sharp.0) * through;
            let wide = (hz / wood.many).max(1.0);
            let ready = wide * wood.ready * (1.0 + 0.6 * one()).max(0.1)
                / (1.0 + (hz / bridge).powi(4)).min(1.0 / 0.05);
            raw.push((hz, q, ready, wide.sqrt()));
            hz += wide * wood.apart * (1.0 + 0.7 * one()).max(0.25);
        }
        let n = raw.len();
        let low = raw
            .iter()
            .filter(|m| m.0 < FINE)
            .count()
            .next_multiple_of(4)
            .min(n);
        let mut body = Body {
            groups: vec![Modes::rest(); low.div_ceil(4)],
            upper: vec![Modes::rest(); (n - low).div_ceil(8)],
            low,
            count: n,
            h_sum: 0.0,
            h_tilt: 0.0,
            solve: [[0.0; STRINGS]; STRINGS],
            gz: [[0.0; STRINGS]; STRINGS],
            z: z.map(f64::from),
            last: [0.0; EARS],
            air_state: [0.0; EARS],
            air_a: 1.0 / (1.0 + TAU * wood.large / rate),
            hill: [[0.0; 2]; EARS],
            hill_c: passes(bridge / rate, wood.hill, wood.solid),
            bounce: [0.0; EARS],
            bounce_a: 1.0 - (-TAU * wood.bounce / rate).exp(),
            bare: [bridge / rate, wood.hill, wood.solid, wood.bounce / rate],
            muted: 0.0,
            scale: 1.0,
            made: 1.0,
            follow: 0.0,
            looks: LOOKS,
        };
        let mut g = [[0.0; STRINGS]; STRINGS];
        for (k, (hz, q, ready, breath)) in raw.into_iter().enumerate() {
            let w = TAU * hz / rate;
            let alpha = w.sin() / (2.0 * q);
            let top = ready * q / (TAU * hz);
            let b = top * alpha / (1.0 + alpha);
            let a1 = -2.0 * w.cos() / (1.0 + alpha);
            let a2 = (1.0 - alpha) / (1.0 + alpha);
            let rock = if k < wood.signature.len() { 0.15 } else { 0.6 } * one();
            let lobed = (hz / wood.lobed).powi(2) / (1.0 + (hz / wood.lobed).powi(2));
            let passed = (1.0 + (hz / bridge).powi(4)).min(1.0 / 0.05);
            let drawn = if k < wood.signature.len() {
                1.0
            } else {
                wood.plates
            };
            let level = drawn * breath * passed / (ready * passed).sqrt();
            let mut air = [0.0; EARS];
            let (same, sign) = (one(), if one() < 0.0 { -1.0 } else { 1.0 });
            for a in &mut air {
                let own = one();
                let lobe = sign * (0.4 + 0.6 * (0.6 * same + 0.8 * own).abs());
                *a = level * ((1.0 - lobed) + lobed * lobe * if own < -0.5 { -1.0 } else { 1.0 });
            }
            let made = [b, b * rock, a1, a2, rock, air[0], air[1]];
            if let Some(k) = k.checked_sub(low) {
                if let Some(m) = body.upper.get_mut(k / 8) {
                    m.make(k % 8, made.map(|x| x as f32));
                }
            } else if let Some(m) = body.groups.get_mut(k / 4) {
                m.make(k % 4, made);
            }
            let pull = [
                1.0 + rock * ARM[0],
                1.0 + rock * ARM[1],
                1.0 + rock * ARM[2],
                1.0 + rock * ARM[3],
            ];
            for (row, ps) in g.iter_mut().zip(&pull) {
                for (cell, pt) in row.iter_mut().zip(&pull) {
                    *cell += ps * pt * b;
                }
            }
        }
        let mut m = [[0.0; STRINGS]; STRINGS];
        for (s, (row, grow)) in m.iter_mut().zip(&g).enumerate() {
            for (t, ((cell, gst), zt)) in row.iter_mut().zip(grow).zip(&body.z).enumerate() {
                if let Some(c) = body.gz.get_mut(s).and_then(|r| r.get_mut(t)) {
                    *c = gst * zt;
                }
                *cell = gst * zt + if s == t { 1.0 } else { 0.0 };
            }
        }
        body.solve = inverse(m);
        body.scale = 1.0;
        body
    }

    /// A mute on the bridge, `on` of a heavy one (0 none, 1 about 5 g on a
    /// violin's): weight there, so its resonances fall and it passes less on
    /// above them (Woodhouse's bridge with a mass added: a heavy one takes
    /// up to 12 dB off the top).
    pub fn mute(&mut self, on: f32) {
        let on = f64::from(crate::unit(on));
        if on == self.muted {
            return;
        }
        self.muted = on;
        let [bridge, hill, solid, bounce] = self.bare;
        let heavier = 1.0 + 2.5 * on;
        let slower = heavier.sqrt();
        self.hill_c = passes(bridge / slower, hill, solid / heavier);
        self.bounce_a = 1.0 - (-TAU * bounce / slower).exp();
    }

    /// One sample: the strings bring `arriving` (the wave each has at the
    /// bridge, m/s). How the bridge moves under each string (m/s), and
    /// what the microphones hear.
    pub fn run(&mut self, arriving: [f32; STRINGS]) -> ([f32; STRINGS], [f32; EARS]) {
        let (bridge, [sum, tilt]) = self.meets(arriving);
        (bridge, self.sounded(sum, tilt))
    }

    /// The same of a body somebody else sounds: what the strings do to it, to be
    /// handed on ([`Body::shared`]), as loud as this one is.
    pub(super) fn drives(&mut self, arriving: [f32; STRINGS]) -> ([f32; STRINGS], [f64; 2]) {
        let (bridge, [sum, tilt]) = self.meets(arriving);
        let [held, rocked] = Modes::hold(&mut self.groups, sum, tilt);
        (self.h_sum, self.h_tilt) = (held, rocked);
        self.follow = held
            .abs()
            .max(rocked.abs())
            .max(fallen(self.follow, 0.9998));
        self.looks -= 1;
        if self.looks == 0 {
            self.looks = LOOKS;
            self.groups.iter_mut().for_each(Modes::rests);
        }
        if !held.is_finite() || !rocked.is_finite() {
            self.still();
            return ([0.0; STRINGS], [0.0; 2]);
        }
        (bridge, [sum * self.scale, tilt * self.scale])
    }

    /// What the strings bring meets the bridge: how it moves under each (m/s), and
    /// the push and the tilt on it.
    fn meets(&mut self, arriving: [f32; STRINGS]) -> ([f32; STRINGS], [f64; 2]) {
        // Fast path when body and all arriving waves are completely at rest.
        if self.follow == 0.0
            && arriving == [0.0; STRINGS]
            && self.last == [0.0; EARS]
            && self.air_state == [0.0; EARS]
        {
            return ([0.0; STRINGS], [0.0; 2]);
        }
        // Reconstruct `held[s] = h_sum + ARM[s] * h_tilt` in O(1).
        let mut right = [
            self.h_sum + ARM[0] * self.h_tilt,
            self.h_sum + ARM[1] * self.h_tilt,
            self.h_sum + ARM[2] * self.h_tilt,
            self.h_sum + ARM[3] * self.h_tilt,
        ];
        // (1 + G Z) v = held + 2 G Z u.
        let [u0, u1, u2, u3] = [
            f64::from(arriving[0]),
            f64::from(arriving[1]),
            f64::from(arriving[2]),
            f64::from(arriving[3]),
        ];
        for (r, &[g0, g1, g2, g3]) in right.iter_mut().zip(&self.gz) {
            *r += 2.0 * (g0 * u0 + g1 * u1 + g2 * u2 + g3 * u3);
        }
        let [r0, r1, r2, r3] = right;
        let mut bridge = [0.0f64; STRINGS];
        for (v, &[s0, s1, s2, s3]) in bridge.iter_mut().zip(&self.solve) {
            *v = s0 * r0 + s1 * r1 + s2 * r2 + s3 * r3;
        }
        let f0 = self.z[0] * (2.0 * u0 - bridge[0]);
        let f1 = self.z[1] * (2.0 * u1 - bridge[1]);
        let f2 = self.z[2] * (2.0 * u2 - bridge[2]);
        let f3 = self.z[3] * (2.0 * u3 - bridge[3]);
        // Project 4 string forces onto the rank-2 bridge coupling basis.
        let f_sum = f0 + f1 + f2 + f3;
        let f_tilt = ARM[0] * f0 + ARM[1] * f1 + ARM[2] * f2 + ARM[3] * f3;
        (bridge.map(|v| v as f32), [f_sum, f_tilt])
    }

    /// What the microphones hear of it under this push and this tilt: of one cello's
    /// strings, or of several's together.
    fn sounded(&mut self, f_sum: f64, f_tilt: f64) -> [f32; EARS] {
        if self.follow == 0.0
            && (f_sum, f_tilt) == (0.0, 0.0)
            && self.last == [0.0; EARS]
            && self.air_state == [0.0; EARS]
        {
            return [0.0; EARS];
        }
        let [low0, low1, held, rocked] = Modes::run(&mut self.groups, f_sum, f_tilt);
        let upper = Modes::run(&mut self.upper, f_sum as f32, f_tilt as f32);
        let [up0, up1, held_up, rocked_up] = upper.map(f64::from);
        let (s0, s1) = (low0 + up0, low1 + up1);
        self.h_sum = held + held_up;
        self.h_tilt = rocked + rocked_up;
        let peak = s0
            .abs()
            .max(s1.abs())
            .max(self.h_sum.abs())
            .max(self.h_tilt.abs());
        self.follow = peak.max(fallen(self.follow, 0.9998));
        // (The quickest modes die away in milliseconds, long before the body
        // is still: looked through now and then, which is as good as always
        // and costs next to nothing.)
        self.looks -= 1;
        if self.looks == 0 {
            self.looks = LOOKS;
            self.groups.iter_mut().for_each(Modes::rests);
            self.upper.iter_mut().for_each(Modes::rests);
        }
        let sums = [s0, s1];
        let mut heard = [0.0f32; EARS];
        let filters = (self.last.iter_mut().zip(&mut self.air_state))
            .zip(self.hill.iter_mut().zip(&mut self.bounce));
        for ((h, sum), ((last, air), (hill, bounce))) in heard.iter_mut().zip(&sums).zip(filters) {
            *air = kept(self.air_a * (*air + sum - *last));
            *last = *sum;
            let [b0, b1, b2, a1, a2] = self.hill_c;
            let y = b0 * *air + hill[0];
            hill[0] = kept(b1 * *air - a1 * y + hill[1]);
            hill[1] = kept(b2 * *air - a2 * y);
            *bounce = kept(*bounce + self.bounce_a * (y - *bounce));
            *h = (self.scale * *bounce) as f32;
        }
        if !s0.is_finite() || !s1.is_finite() {
            self.still();
            return [0.0; EARS];
        }
        heard
    }

    /// This body as strings feel it whose sound somebody else makes of what they do:
    /// its modes up to [`FELT`], and the mean of the rest. (Of each of a chord's
    /// cellos, all the same one: they move one body, but each is held by its own, or
    /// what two notes have in common settles between them, and a note goes missing.
    /// Heard blind, 28 December: no difference to a whole body each.)
    pub(super) fn light(&self, rate: f32) -> Body {
        let from = TAU * FELT / f64::from(rate);
        let to = TAU * (FEELS / f64::from(rate)).min(0.42);
        let all = (0..self.count).filter_map(|k| self.mode(k));
        let turns = |m: &[f64; 6]| {
            (-m[1] / (2.0 * m[2].max(1e-12).sqrt()))
                .clamp(-1.0, 1.0)
                .acos()
        };
        let (felt, left): (Vec<_>, Vec<_>) = all.partition(|m| turns(m) < from);
        let left: Vec<Poles> = left.iter().map(|m| [m[0], m[1], m[2]]).collect();
        let mut own: Vec<[f64; 4]> = felt.iter().map(|m| [m[0], m[1], m[2], m[3]]).collect();
        // (A plate mode rocks the bridge by 0.6 at most, either way: 0.35 on the mean.)
        let lumps = lumped(&left, from, to)
            .into_iter()
            .zip([0.35, -0.35].into_iter().cycle());
        own.extend(lumps.map(|([b, a1, a2], rock)| [b, a1, a2, rock]));
        let mut light = self.clone();
        light.still();
        light.groups = vec![Modes::rest(); own.len().div_ceil(4)];
        light.upper.clear();
        (light.low, light.count) = (light.groups.len() * 4, own.len());
        let mut m = [[0.0; STRINGS]; STRINGS];
        for (k, [b, a1, a2, rock]) in own.into_iter().enumerate() {
            if let Some(g) = light.groups.get_mut(k / 4) {
                g.make(k % 4, [b, b * rock, a1, a2, rock, 0.0, 0.0]);
            }
            for (row, s) in m.iter_mut().zip(ARM) {
                for (cell, t) in row.iter_mut().zip(ARM) {
                    *cell += (1.0 + rock * s) * (1.0 + rock * t) * b;
                }
            }
        }
        for (s, (row, gz)) in m.iter_mut().zip(&mut light.gz).enumerate() {
            for (t, ((cell, c), z)) in row.iter_mut().zip(gz).zip(&self.z).enumerate() {
                *c = *cell * z;
                *cell = *c + if s == t { 1.0 } else { 0.0 };
            }
        }
        light.solve = inverse(m);
        light
    }

    /// How much the bridge gives way at once to a push and to a tilt: the sums over all
    /// modes of what drives them, of that times their rock, and times it again.
    pub(super) fn at_once(&self) -> [f64; 3] {
        let all = (0..self.count).filter_map(|k| self.mode(k));
        all.fold([0.0; 3], |[a, b, c], m| {
            let (drive, rock) = (m[0], m[3]);
            [a + drive, b + drive * rock, c + drive * rock * rock]
        })
    }

    /// One sample of a body that several cellos move together, with the open strings they
    /// have in common on it. `arriving` is what those bring; `theirs` how the cellos' own
    /// bridges move, all together, and `does` what they do to it; `gives` is
    /// [`Body::at_once`]. How the bridge moves under each string, and what is heard. (Its
    /// bridge moves as all of theirs do, and as the open strings make it on top: only for
    /// that much do they hold it.)
    pub(super) fn shared(
        &mut self,
        arriving: [f32; STRINGS],
        theirs: [f64; STRINGS],
        does: [f64; 2],
        gives: [f64; 3],
    ) -> ([f64; STRINGS], [f32; EARS]) {
        let [push, tilt] = does;
        let mut brings = [0.0; STRINGS];
        for (b, (a, v)) in brings.iter_mut().zip(arriving.iter().zip(&theirs)) {
            *b = 2.0 * f64::from(*a) + v;
        }
        let dot = |a: &[f64; STRINGS], b: &[f64; STRINGS]| -> f64 {
            a.iter().zip(b).map(|(a, b)| a * b).sum()
        };
        let [one, rock, both] = gives;
        let mut right = [0.0; STRINGS];
        for ((r, gz), arm) in right.iter_mut().zip(&self.gz).zip(ARM) {
            let at_once = one * push + rock * (arm * push + tilt) + both * arm * tilt;
            *r = self.h_sum + arm * self.h_tilt + at_once + dot(gz, &brings);
        }
        let mut bridge = [0.0; STRINGS];
        for (v, solve) in bridge.iter_mut().zip(&self.solve) {
            *v = dot(solve, &right);
        }
        let (mut push, mut tilt) = (push, tilt);
        for (((b, v), z), arm) in brings.iter().zip(&bridge).zip(&self.z).zip(ARM) {
            let force = z * (b - v);
            push += force;
            tilt += arm * force;
        }
        (bridge, self.sounded(push, tilt))
    }

    /// How loud it was made ([`Body::louder`]), and how far it is muted.
    pub(super) fn is(&self) -> (f64, f32) {
        (self.made, self.muted as f32)
    }

    /// How much of what is done to it it hands on ([`Body::hands_on`]).
    pub(super) fn hands(&self) -> f64 {
        self.scale
    }

    /// As loud as that, by what it hands on.
    pub(super) fn hands_on(&mut self, much: f64) {
        self.scale = much;
    }

    /// How readily the bridge moves at `hz` under string `string`, as the
    /// modes are set (m/s a newton, the size of it): for whoever measures.
    pub fn ready(&self, rate: f32, hz: f32, string: usize) -> f32 {
        let w = TAU * f64::from(hz) / f64::from(rate);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let (c1, s1) = (w.cos(), -w.sin());
        let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let arm = ARM.get(string).copied();
        for k in 0..self.count {
            let Some([b, a1, a2, rock, ..]) = self.mode(k) else {
                continue;
            };
            let p = arm.map_or(0.0, |a| 1.0 + rock * a);
            // b (1 - z^-2) / (1 + a1 z^-1 + a2 z^-2).
            let (nr, ni) = (b * (1.0 - c2), -b * s2);
            let (dr, di) = (1.0 + a1 * c1 + a2 * c2, a1 * s1 + a2 * s2);
            let d = dr * dr + di * di;
            re += p * p * (nr * dr + ni * di) / d;
            im += p * p * (ni * dr - nr * di) / d;
        }
        (re * re + im * im).sqrt() as f32
    }

    /// How much is heard of it (a power) under `notes` as a bow pulls them, each
    /// a string, a pitch (Hz) and how long it is held in all: reckoned partial by
    /// partial. (Played, a whole part's notes took a browser half a second, in
    /// which it gave no sound; played at once, their partials meet.)
    pub fn loud(&self, rate: f32, notes: &[(usize, f32, f64)]) -> f64 {
        let of = |&(string, hz, held): &(usize, f32, f64)| {
            let w = TAU * f64::from(hz / rate);
            let partials = (1..=PARTIALS)
                .map(f64::from)
                .take_while(|k| k * w < 0.9 * PI);
            held * partials
                .map(|k| self.heard(k * w, string) / (k * k))
                .sum::<f64>()
        };
        notes.iter().map(of).sum()
    }

    /// The power both ears hear of a wave as large as one that `string` brings at
    /// `w` (radians a sample): what [`Body::run`] comes to once it has gathered,
    /// all four strings holding on to the bridge.
    fn heard(&self, w: f64, string: usize) -> f64 {
        let (one, two) = (
            Turn(w.cos(), -w.sin()),
            Turn((2.0 * w).cos(), -(2.0 * w).sin()),
        );
        let real = |x: f64| Turn(x, 0.0);
        // All its modes: how the bridge moves and rocks, and either ear.
        let mut all = [Turn(0.0, 0.0); 7];
        for [b, a1, a2, rock, air0, air1] in (0..self.count).filter_map(|k| self.mode(k)) {
            let y = real(b) * (real(1.0) - two) / (real(1.0) + real(a1) * one + real(a2) * two);
            let ways = [1.0, rock, rock * rock, air0, air0 * rock, air1, air1 * rock];
            for (sum, way) in all.iter_mut().zip(ways) {
                *sum = *sum + real(way) * y;
            }
        }
        let [y0, y1, y2, l0, l1, r0, r1] = all;
        let hold = |n: i32| real(self.z.iter().zip(ARM).map(|(z, arm)| z * arm.powi(n)).sum());
        let (z0, z1, z2) = (hold(0), hold(1), hold(2));
        // The push and the tilt on it, less what the strings hold back.
        let (a, b) = (real(1.0) + z0 * y0 + z1 * y1, z0 * y1 + z1 * y2);
        let (c, d) = (z1 * y0 + z2 * y1, real(1.0) + z1 * y1 + z2 * y2);
        let brings = self.z.get(string).zip(ARM.get(string));
        let (push, tilt) = brings.map_or((0.0, 0.0), |(z, arm)| (2.0 * z, 2.0 * z * arm));
        let whole = a * d - b * c;
        let sum = (real(push) * d - real(tilt) * b) / whole;
        let tilt = (real(tilt) * a - real(push) * c) / whole;
        // And on through the air, the bridge's hill and its bounce.
        let air = real(self.air_a) * (real(1.0) - one) / (real(1.0) - real(self.air_a) * one);
        let [b0, b1, b2, a1, a2] = self.hill_c.map(real);
        let hill = (b0 + b1 * one + b2 * two) / (real(1.0) + a1 * one + a2 * two);
        let bounce = real(self.bounce_a) / (real(1.0) - real(1.0 - self.bounce_a) * one);
        let ears = (sum * l0 + tilt * l1).power() + (sum * r0 + tilt * r1).power();
        ears * (air * hill * bounce).power() * self.scale * self.scale
    }

    /// Mode `k`'s drive, its two poles, its rock and how each ear hears it.
    fn mode(&self, k: usize) -> Option<[f64; 6]> {
        match k.checked_sub(self.low) {
            Some(k) => self.upper.get(k / 8).map(|m| m.made(k % 8).map(f64::from)),
            None => self.groups.get(k / 4).map(|m| m.made(k % 4)),
        }
    }

    /// It moves `by` times as much air.
    pub fn louder(&mut self, by: f64) {
        self.made *= by;
        for g in &mut self.groups {
            (g.air0, g.air1) = (g.air0.map(|x| x * by), g.air1.map(|x| x * by));
        }
        for g in &mut self.upper {
            (g.air0, g.air1) = (g.air0.map(|x| x * by as f32), g.air1.map(|x| x * by as f32));
        }
    }

    /// Whether anything of it still moves.
    pub fn sounds(&self) -> bool {
        self.follow > 1e-10
    }

    pub fn still(&mut self) {
        for g in &mut self.groups {
            g.still();
        }
        for g in &mut self.upper {
            g.still();
        }
        self.h_sum = 0.0;
        self.h_tilt = 0.0;
        self.last = [0.0; EARS];
        self.air_state = [0.0; EARS];
        self.hill = [[0.0; 2]; EARS];
        self.bounce = [0.0; EARS];
        self.follow = 0.0;
    }
}

/// The inverse of a matrix near one (Gauss and Jordan's way; what cannot
/// be turned stays one).
fn inverse(mut m: [[f64; STRINGS]; STRINGS]) -> [[f64; STRINGS]; STRINGS] {
    let mut inv = [[0.0; STRINGS]; STRINGS];
    for (i, row) in inv.iter_mut().enumerate() {
        if let Some(c) = row.get_mut(i) {
            *c = 1.0;
        }
    }
    for i in 0..STRINGS {
        let pivot = m.get(i).and_then(|r| r.get(i)).copied().unwrap_or(1.0);
        if pivot.abs() < 1e-12 {
            continue;
        }
        if let (Some(mr), Some(ir)) = (m.get_mut(i), inv.get_mut(i)) {
            for c in mr.iter_mut().chain(ir.iter_mut()) {
                *c /= pivot;
            }
        }
        let (mi, ii) = (
            m.get(i).copied().unwrap_or([0.0; STRINGS]),
            inv.get(i).copied().unwrap_or([0.0; STRINGS]),
        );
        for k in (0..STRINGS).filter(|k| *k != i) {
            let by = m.get(k).and_then(|r| r.get(i)).copied().unwrap_or(0.0);
            if let (Some(mr), Some(ir)) = (m.get_mut(k), inv.get_mut(k)) {
                for (c, x) in mr.iter_mut().zip(&mi) {
                    *c -= by * x;
                }
                for (c, x) in ir.iter_mut().zip(&ii) {
                    *c -= by * x;
                }
            }
        }
    }
    inv
}

/// What a bridge passes on to the body, its resonance at `f` (as a share of
/// the rate) of sharpness `q`: all of what is slower than it; of what is
/// much faster, which it takes the other way round, `solid`. b0, b1, b2, a1,
/// a2.
fn passes(f: f64, q: f64, solid: f64) -> [f64; 5] {
    let w = TAU * f.min(0.45);
    let alpha = w.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let (low, high) = ((1.0 - w.cos()) / 2.0, solid * (1.0 + w.cos()) / 2.0);
    [
        (low - high) / a0,
        2.0 * (low + high) / a0,
        (low - high) / a0,
        -2.0 * w.cos() / a0,
        (1.0 - alpha) / a0,
    ]
}

impl crate::Restore for Body {
    fn restore(&mut self, made: &Body) {
        for (dst, src) in self.groups.iter_mut().zip(&made.groups) {
            dst.s1 = src.s1;
            dst.s2 = src.s2;
        }
        for (dst, src) in self.upper.iter_mut().zip(&made.upper) {
            (dst.s1, dst.s2) = (src.s1, src.s2);
        }
        self.h_sum = made.h_sum;
        self.h_tilt = made.h_tilt;
        self.last = made.last;
        self.air_state = made.air_state;
        self.hill = made.hill;
        self.bounce = made.bounce;
        (self.hill_c, self.bounce_a, self.muted) = (made.hill_c, made.bounce_a, made.muted);
        self.follow = made.follow;
        self.looks = made.looks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mode falls on from the floor until it is next looked at, and what it
    /// is then goes through its smallest coefficient: that too is a whole
    /// number to a float, and not next to nothing.
    #[test]
    fn no_mode_falls_next_to_nothing_between_two_looks() {
        let mut least = (f64::INFINITY, String::new());
        for size in Size::ALL.iter().chain([&Size::LOW]) {
            for rate in [44_100.0, 88_200.0, 96_000.0] {
                let body = Body::of(&size.body, rate, size.strings.map(|s| s.z), 1);
                for g in &body.upper {
                    let small = [g.b, g.br, g.rock, g.air0, g.air1];
                    for lane in 0..8 {
                        let small = (small.iter().filter_map(|c| c.get(lane)))
                            .filter(|c| **c != 0.0)
                            .fold(1.0f32, |a, c| a.min(c.abs()));
                        let Some(a2) = g.a2.get(lane).filter(|a| **a != 0.0) else {
                            continue;
                        };
                        let falls = f64::from(a2.abs()).sqrt().powi(LOOKS as i32);
                        let left = crate::rest::SOUND * falls * f64::from(small);
                        if left < least.0 {
                            let of = size.name;
                            let what = format!("{of} at {rate}: falls {falls:e}, times {small:e}");
                            least = (left, what);
                        }
                    }
                }
            }
        }
        println!("least: {least:?}");
        assert!(least.0 > 100.0 * f64::from(f32::MIN_POSITIVE), "{least:?}");
    }
}
