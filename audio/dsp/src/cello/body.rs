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
use std::f64::consts::TAU;

/// The strings on the bridge.
pub const STRINGS: usize = 4;
/// Microphones.
pub const EARS: usize = 2;

/// Bridge lever arm per string: `pull[k][s] = 1.0 + rock[k] * ARM[s]`.
const ARM: [f64; STRINGS] = [-1.5, -0.5, 0.5, 1.5];

/// Four resonant plate/air modes packed in AoSoA-4 layout for SIMD
/// auto-vectorization with zero `unsafe`. Because every mode's bridge
/// coupling is rank-2 (`1 + rock * ARM[s]`), both string-force projection
/// and held-state readback reduce to two scalars (`sum` and `tilt`) in
/// one fused pass.
#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Mode4 {
    b: [f64; 4],
    br: [f64; 4],
    a1: [f64; 4],
    a2: [f64; 4],
    rock: [f64; 4],
    air0: [f64; 4],
    air1: [f64; 4],
    s1: [f64; 4],
    s2: [f64; 4],
}

impl Mode4 {
    const ZERO: Mode4 = Mode4 {
        b: [0.0; 4],
        br: [0.0; 4],
        a1: [0.0; 4],
        a2: [0.0; 4],
        rock: [0.0; 4],
        air0: [0.0; 4],
        air1: [0.0; 4],
        s1: [0.0; 4],
        s2: [0.0; 4],
    };
}

/// Above this (Hz) a mode is held in single precision, eight at a time: its
/// pitch and its ring are exact to under a hundredth of a cent and a
/// hundredth of a dB there. (Lower, the nearness of its poles to one another
/// asks for more.)
const FINE: f64 = 800.0;

/// Eight of the upper modes, as [`Mode4`] has four of the lower.
#[derive(Clone, Copy)]
#[repr(C, align(32))]
struct Mode8 {
    b: [f32; 8],
    br: [f32; 8],
    a1: [f32; 8],
    a2: [f32; 8],
    rock: [f32; 8],
    air0: [f32; 8],
    air1: [f32; 8],
    s1: [f32; 8],
    s2: [f32; 8],
}

impl Mode8 {
    const ZERO: Mode8 = Mode8 {
        b: [0.0; 8],
        br: [0.0; 8],
        a1: [0.0; 8],
        a2: [0.0; 8],
        rock: [0.0; 8],
        air0: [0.0; 8],
        air1: [0.0; 8],
        s1: [0.0; 8],
        s2: [0.0; 8],
    };

    /// One sample under the strings' `sum` and `tilt`, what it gives put on
    /// `to`: the two ears, and what is held of the sum and of the tilt.
    #[inline(always)]
    fn run(&mut self, sum: f32, tilt: f32, to: &mut [[f32; 8]; 4]) {
        let bx = each(self.b, self.br, |b, br| b * sum + br * tilt);
        let y = each(bx, self.s1, |x, p| x + p);
        self.s1 = each(self.s2, each(self.a1, y, |a, y| a * y), |p, x| p - x);
        self.s2 = each(bx, each(self.a2, y, |a, y| a * y), |x, z| -x - z);
        let [ear0, ear1, held, rocked] = to;
        *ear0 = each(*ear0, each(self.air0, y, |e, y| e * y), |a, x| a + x);
        *ear1 = each(*ear1, each(self.air1, y, |e, y| e * y), |a, x| a + x);
        *held = each(*held, self.s1, |a, x| a + x);
        *rocked = each(*rocked, each(self.rock, self.s1, |r, n| r * n), |a, x| a + x);
    }
}

/// `f` of each two of `a` and `b`.
#[inline(always)]
fn each(mut a: [f32; 8], b: [f32; 8], f: impl Fn(f32, f32) -> f32) -> [f32; 8] {
    for (x, y) in a.iter_mut().zip(&b) {
        *x = f(*x, *y);
    }
    a
}

/// The body: its modes, driven at the bridge by four strings.
#[derive(Clone)]
pub struct Body {
    /// The first `low` of its modes, and the rest ([`FINE`]).
    groups: Vec<Mode4>,
    upper: Vec<Mode8>,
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
    follow: f64,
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
        let low = raw.iter().filter(|m| m.0 < FINE).count().next_multiple_of(4).min(n);
        let mut body = Body {
            groups: vec![Mode4::ZERO; low.div_ceil(4)],
            upper: vec![Mode8::ZERO; (n - low).div_ceil(8)],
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
            follow: 0.0,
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
            let drawn = if k < wood.signature.len() { 1.0 } else { wood.plates };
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
                    let to = [&mut m.b, &mut m.br, &mut m.a1, &mut m.a2, &mut m.rock, &mut m.air0, &mut m.air1];
                    for (dst, x) in to.into_iter().filter_map(|t| t.get_mut(k % 8)).zip(made) {
                        *dst = x as f32;
                    }
                }
            } else if let Some(m) = body.groups.get_mut(k / 4) {
                let to = [&mut m.b, &mut m.br, &mut m.a1, &mut m.a2, &mut m.rock, &mut m.air0, &mut m.air1];
                for (dst, x) in to.into_iter().filter_map(|t| t.get_mut(k % 4)).zip(made) {
                    *dst = x;
                }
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
        // Fast path when body and all arriving waves are completely at rest.
        if self.follow == 0.0
            && arriving == [0.0; STRINGS]
            && self.last == [0.0; EARS]
            && self.air_state == [0.0; EARS]
        {
            return ([0.0; STRINGS], [0.0; EARS]);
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

        let (mut sum0_0, mut sum0_1, mut sum0_2, mut sum0_3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut sum1_0, mut sum1_1, mut sum1_2, mut sum1_3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut hs0, mut hs1, mut hs2, mut hs3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut ht0, mut ht1, mut ht2, mut ht3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for g in &mut self.groups {
            let [b0, b1, b2, b3] = g.b;
            let [br0, br1, br2, br3] = g.br;
            let [a10, a11, a12, a13] = g.a1;
            let [a20, a21, a22, a23] = g.a2;
            let [r0, r1, r2, r3] = g.rock;
            let [e00, e01, e02, e03] = g.air0;
            let [e10, e11, e12, e13] = g.air1;
            let [p10, p11, p12, p13] = g.s1;
            let [p20, p21, p22, p23] = g.s2;

            let bx0 = b0 * f_sum + br0 * f_tilt;
            let bx1 = b1 * f_sum + br1 * f_tilt;
            let bx2 = b2 * f_sum + br2 * f_tilt;
            let bx3 = b3 * f_sum + br3 * f_tilt;

            let y0 = bx0 + p10;
            let y1 = bx1 + p11;
            let y2 = bx2 + p12;
            let y3 = bx3 + p13;

            let n10 = p20 - a10 * y0;
            let n11 = p21 - a11 * y1;
            let n12 = p22 - a12 * y2;
            let n13 = p23 - a13 * y3;

            g.s1 = [n10, n11, n12, n13];
            g.s2 = [
                -bx0 - a20 * y0,
                -bx1 - a21 * y1,
                -bx2 - a22 * y2,
                -bx3 - a23 * y3,
            ];

            sum0_0 += e00 * y0;
            sum0_1 += e01 * y1;
            sum0_2 += e02 * y2;
            sum0_3 += e03 * y3;
            sum1_0 += e10 * y0;
            sum1_1 += e11 * y1;
            sum1_2 += e12 * y2;
            sum1_3 += e13 * y3;
            hs0 += n10;
            hs1 += n11;
            hs2 += n12;
            hs3 += n13;
            ht0 += r0 * n10;
            ht1 += r1 * n11;
            ht2 += r2 * n12;
            ht3 += r3 * n13;
        }
        let mut upper = [[0.0f32; 8]; 4];
        for g in &mut self.upper {
            g.run(f_sum as f32, f_tilt as f32, &mut upper);
        }
        let [u0, u1, held, rocked] = upper.map(|v| f64::from(v.iter().sum::<f32>()));
        let s0 = (sum0_0 + sum0_1) + (sum0_2 + sum0_3) + u0;
        let s1 = (sum1_0 + sum1_1) + (sum1_2 + sum1_3) + u1;
        self.h_sum = (hs0 + hs1) + (hs2 + hs3) + held;
        self.h_tilt = (ht0 + ht1) + (ht2 + ht3) + rocked;
        let peak = s0.abs().max(s1.abs()).max(self.h_sum.abs()).max(self.h_tilt.abs());
        self.follow = peak.max(self.follow * 0.9998);
        let sums = [s0, s1];
        let mut heard = [0.0f32; EARS];
        let filters = (self.last.iter_mut().zip(&mut self.air_state))
            .zip(self.hill.iter_mut().zip(&mut self.bounce));
        for ((h, sum), ((last, air), (hill, bounce))) in heard.iter_mut().zip(&sums).zip(filters) {
            *air = self.air_a * (*air + sum - *last);
            *last = *sum;
            let [b0, b1, b2, a1, a2] = self.hill_c;
            let y = b0 * *air + hill[0];
            hill[0] = b1 * *air - a1 * y + hill[1];
            hill[1] = b2 * *air - a2 * y;
            *bounce += self.bounce_a * (y - *bounce);
            *h = (self.scale * *bounce) as f32;
        }
        if !s0.is_finite() || !s1.is_finite() {
            self.still();
            return ([0.0; STRINGS], [0.0; EARS]);
        }
        (bridge.map(|v| v as f32), heard)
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
            let made = match k.checked_sub(self.low) {
                Some(k) => self.upper.get(k / 8).map(|m| {
                    [&m.b, &m.a1, &m.a2, &m.rock].map(|x| x.get(k % 8).map_or(0.0, |x| f64::from(*x)))
                }),
                None => self.groups.get(k / 4).map(|m| {
                    [&m.b, &m.a1, &m.a2, &m.rock].map(|x| x.get(k % 4).copied().unwrap_or(0.0))
                }),
            };
            let Some([b, a1, a2, rock]) = made else {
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

    /// Whether anything of it still moves.
    pub fn sounds(&self) -> bool {
        self.follow > 1e-10
    }

    pub fn still(&mut self) {
        for g in &mut self.groups {
            g.s1 = [0.0; 4];
            g.s2 = [0.0; 4];
        }
        for g in &mut self.upper {
            (g.s1, g.s2) = ([0.0; 8], [0.0; 8]);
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
    }
}
