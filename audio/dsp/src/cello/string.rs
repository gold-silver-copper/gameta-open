//! One string of the cello (or of another of its family): the waves on it, and what touches it.
//!
//! The string is two lines of velocity waves, one running from the bridge
//! to the nut and one back, each a sample of travel a place. Whatever
//! touches the string (the bow's hair, a finger) is a point somewhere along
//! it that reads how fast the string moves there and pushes on it: a push of
//! force F sends F / 2Z out both ways, Z the string's wave impedance. A
//! point between two places reads both and pushes on both, in the same
//! shares, so no point makes or loses energy by where it stands; and a
//! point may move (a finger rocking, a hand shifting) or come and go (a
//! finger landing, lifting) while the string sounds.
//!
//! A finger is a damper to the fingerboard: pressed hard it holds the
//! string still and the string ends there, its far side dead; laid on
//! lightly it stills only the partials that move where it lies (a
//! harmonic). The bow is friction ([`super::friction`]). The string also
//! twists under the bow: the twist runs off both ways much faster than the
//! string's own waves and comes back from the bridge and the finger, most
//! of it lost on the way.
//!
//! At the bridge the string meets the body: what arrives there has first
//! lost what a string loses going its length and back (more of its high
//! partials than its low), and been spread by the string's stiffness; the
//! bridge then moves as the body lets it, and the wave goes back the other
//! way up, less that motion.

use super::friction::friction;
use crate::noise::White;
use crate::rest::{fallen, kept};
use std::f32::consts::TAU;

/// The most allpasses a string is made stiff with ([`Strung::bends`]).
const STIFF: usize = 4;
/// How many lengths, evenly from the bridge to the nut, its stiffness is
/// worked out for.
const BENDS: usize = 65;
/// Fingers a string may have on it at once (one landing as one lifts).
pub const STOPS: usize = 2;
/// What a nut gives back of a wave.
const NUT: f32 = 0.998;
/// A finger pressed as hard as a finger presses: its damping over twice
/// the string's impedance. (A wave comes back from it 97 parts in 100.)
const FIRM: f32 = 32.0;
/// How wide a fingertip is, in samples of travel at the model's rate, and
/// what the far side of it damps (over twice the impedance: 1 takes the
/// most a damper takes).
const PAD: f32 = 2.0;
const PAD_DAMP: f32 = 1.0;
/// Where a fingertip pushes on a string it pulls aside: across its width,
/// in samples of travel.
const TIP: [f32; 4] = [-1.5, -0.5, 0.5, 1.5];
/// The twist (its wave impedance at the string's surface is
/// [`Strung::twist`] times the string's own): how many times faster it
/// runs than the string's waves. What comes back of it
/// from an end is all of a steady twist (a string held twisted pulls back
/// as a spring does, for as long as it is held: it does not creep round
/// under the hair) and less the faster it turns: a low-pass whose corner
/// is this share of the twist's own first mode on the open string. (A
/// twist is lost quickly: little of it rings.)
const TWIST_FAST: f32 = 5.0;
const TWIST_DAMP: f32 = 0.3;
/// The most places across the hair's width that are taken one by one: the
/// ribbon of hair is a centimetre wide, and the string under its two edges
/// does not move alike.
pub const HAIRS: usize = 3;

/// A line of waves: the last values pushed, each a sample further on.
#[derive(Clone, Debug)]
struct Line {
    buf: Vec<f32>,
    mask: usize,
    at: usize,
}

impl Line {
    fn new(len: usize) -> Line {
        let n = len.max(8).next_power_of_two();
        Line {
            buf: vec![0.0; n],
            mask: n - 1,
            at: 0,
        }
    }

    fn push(&mut self, x: f32) {
        self.at = (self.at + 1) & self.mask;
        if let Some(s) = self.buf.get_mut(self.at) {
            *s = if x.is_finite() { kept(x) } else { 0.0 };
        }
    }

    fn get(&self, ago: usize) -> f32 {
        let i = self.at.wrapping_sub(ago) & self.mask;
        self.buf.get(i).copied().unwrap_or(0.0)
    }

    fn add(&mut self, ago: usize, x: f32) {
        let i = self.at.wrapping_sub(ago) & self.mask;
        if let Some(s) = self.buf.get_mut(i) {
            *s += x;
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    /// `by` times what is on `other`, a line as long, on top of what is here.
    fn joined(&mut self, other: &Line, by: f32) {
        for ago in 0..=self.mask {
            self.add(ago, by * other.get(ago));
        }
    }
}

/// A place on a line between two of its samples: the nearer one, and the
/// share of the further.
#[derive(Clone, Copy, Debug)]
struct Tap {
    ago: usize,
    w: f32,
}

impl Tap {
    fn at(ago: f32) -> Tap {
        let a = ago.max(0.0);
        let k = a.floor();
        Tap {
            ago: k as usize,
            w: a - k,
        }
    }

    fn read(self, line: &Line) -> f32 {
        (1.0 - self.w) * line.get(self.ago) + self.w * line.get(self.ago + 1)
    }

    fn spread(self, line: &mut Line, x: f32) {
        line.add(self.ago, (1.0 - self.w) * x);
        line.add(self.ago + 1, self.w * x);
    }

    fn norm(self) -> f32 {
        (1.0 - self.w) * (1.0 - self.w) + self.w * self.w
    }
}

/// A point on the string: its place on each line, and how much of a push
/// there the point itself feels at once (the rest reaches it a sample
/// later): what keeps a point from making energy.
#[derive(Clone, Copy, Debug)]
struct Point {
    plus: Tap,
    minus: Tap,
    own: f32,
}

/// A finger on a string: where (the sounding length it leaves, in samples
/// of travel from the bridge) and how hard it presses, 0 (off the string)
/// to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub at: f32,
    pub firm: f32,
}

impl Stop {
    pub const OFF: Stop = Stop { at: 0.0, firm: 0.0 };
}

/// What the bow does to one string this sample: the hair's speed (m/s),
/// how hard it presses this string (N), where its middle is and how wide
/// the ribbon lies on the string (samples of travel from the bridge), and
/// how stiff the hair is along itself (N/m: stiffest near the frog and
/// the tip, softest mid-bow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hair {
    pub speed: f32,
    pub force: f32,
    pub at: f32,
    pub wide: f32,
    pub grit: f32,
    pub spring: f32,
}

/// What a string is: its open pitch (Hz), its wave impedance (kg/s), how
/// long it rings open at its own pitch and at 2 kHz (seconds to -60 dB,
/// its own losses alone, the body's apart), its stiffness (the B of its
/// partials, open), and its top: above this (Hz) it loses its partials
/// fast, what its windings and its core rub away. (Without that a string
/// that starts badly goes on letting go of the hair twice a period for as
/// long as it is bowed; with it the second slip dies in a few periods, as
/// on a cello.) And its twist: how many times the string's own wave
/// impedance the impedance of its twisting is, at its surface (the more,
/// the less it rolls under the hair).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strung {
    pub hz: f32,
    pub z: f32,
    pub ring: (f32, f32),
    pub stiff: f32,
    pub top: f32,
    pub twist: f32,
    /// How many allpasses make it stiff, 1 to 4. (The more, the truer the
    /// partials of a long string; but each holds the whole wave back by a
    /// sample at least, all of it at the bridge, so that to the string the
    /// bow is that much further from there than it is put. High on a violin,
    /// where a period is some sixty samples, four had it let go of the hair
    /// twice a period on 64 notes of 900 up its top string, and one on 18.)
    pub bends: usize,
}

#[derive(Clone, Debug)]
pub struct Str {
    plus: Line,
    minus: Line,
    rate: f32,
    made: Strung,
    /// Samples of travel from the bridge to the nut.
    nut: f32,
    /// Its losses at the bridge end: a gain and a low-pass (its
    /// coefficient, its state).
    gain: f32,
    a: f32,
    lp: f32,
    /// Its top ([`Strung::top`]), how old it is, and how much longer the wave
    /// is held up there for that than on the string as made, one way
    /// (samples of travel, taken off its length wherever it is stopped).
    top: Corner,
    aged: f32,
    late: f32,
    /// Its stiffness: the allpasses' coefficient now and their state, and
    /// the coefficient for each length that may be left sounding
    /// ([`Str::stiffness`]).
    ap: f32,
    bends: [f32; BENDS],
    /// How fast the coefficient follows a finger, a sample.
    ap_a: f32,
    turned: [(f32, f32); STIFF],
    /// The twist's two sides (to the bridge and back, to the finger and
    /// back).
    twist_bridge: Line,
    twist_far: Line,
    /// The low-pass on what comes back of the twist from each end: its
    /// coefficient and its two states.
    twist_a: f32,
    twist_lp: (f32, f32),
    /// Across the hair's width: whether each place holds the string, and
    /// what it pulled with a sample ago (N). The rosin's grit.
    stuck: [bool; HAIRS],
    held: [f32; HAIRS],
    grit: White,
    /// What the nut sends back this sample, held between the two halves
    /// of a step.
    from_nut: f32,
    arrived: f32,
    /// The bow's last force on it (N) and how fast the string slid under
    /// the hair (m/s): for whoever measures.
    pub pull: f32,
    pub slip: f32,
    /// A follower of how much it moves.
    follow: f32,
}

/// The phase delay, in samples, of a one-pole low-pass of coefficient `a`
/// at `w` radians a sample.
fn lowpass_delay(a: f32, w: f32) -> f32 {
    let b = 1.0 - a;
    (b * w.sin()).atan2(1.0 - b * w.cos()) / w.max(1e-6)
}

fn lowpass_gain(a: f32, w: f32) -> f32 {
    let b = 1.0 - a;
    a / (1.0 + b * b - 2.0 * b * w.cos()).max(1e-12).sqrt()
}

/// The phase delay, in samples, of a first-order allpass of coefficient
/// `c` at `w` radians a sample.
fn allpass_delay(c: f32, w: f32) -> f32 {
    // (None is run for a string that is not stiff.)
    if c == 0.0 {
        return 0.0;
    }
    let w = w.max(1e-6);
    let (s, co) = w.sin_cos();
    let turned = (-s).atan2(c + co) - (-c * s).atan2(1.0 + c * co);
    -turned / w
}

impl Str {
    pub fn new(rate: f32, made: Strung, seed: u32) -> Str {
        let hz = made.hz.clamp(20.0, 0.1 * rate);
        let period = rate / hz;
        let len = period as usize + 16;
        let w0 = TAU * hz / rate;
        // Its losses: what is left of a wave after once round the open
        // string, at its own pitch and at 2 kHz, as a gain and a low-pass.
        let left = |t60: f32| 0.001f32.powf(1.0 / (t60.max(0.05) * hz));
        let (low, high) = (left(made.ring.0), left(made.ring.1));
        let w1 = TAU * 2000.0 / rate;
        let (mut lo, mut hi) = (1e-4f32, 1.0f32);
        for _ in 0..40 {
            let a = 0.5 * (lo + hi);
            if lowpass_gain(a, w1) / lowpass_gain(a, w0) < high / low {
                lo = a;
            } else {
                hi = a;
            }
        }
        let a = 0.5 * (lo + hi);
        let gain = (low / lowpass_gain(a, w0)).min(1.0);
        // Its stiffness: the allpasses that let a partial near 2 kHz round
        // sooner than the note by as much as the string's B stretches it.
        // (A string stopped at a share u of its length is as stiff for 1/u
        // times the note: B goes as 1 / length squared. One coefficient for
        // every length made a stopped string's partials up to four times as
        // sharp as a string's are, and it let go of the hair twice a period.)
        let bends = std::array::from_fn(|k| {
            let u = shares(k);
            stiffen(made.stiff / (u * u), w0 / u, rate, made.bends)
        });
        let mut s = Str {
            plus: Line::new(len),
            minus: Line::new(len),
            rate,
            made: Strung {
                hz,
                bends: made.bends.clamp(1, STIFF),
                ..made
            },
            nut: 0.5 * period,
            gain,
            a,
            lp: 0.0,
            top: Corner::new(made.top, rate),
            aged: 0.0,
            late: 0.0,
            ap: bends.last().copied().unwrap_or(0.0),
            bends,
            ap_a: 1.0 - (-1.0 / (0.003 * rate)).exp(),
            turned: [(0.0, 0.0); STIFF],
            twist_bridge: Line::new(len),
            twist_far: Line::new(len),
            twist_a: 1.0 - (-TAU * TWIST_DAMP * TWIST_FAST * hz / rate).exp(),
            twist_lp: (0.0, 0.0),
            stuck: [true; HAIRS],
            held: [0.0; HAIRS],
            grit: White::new(seed),
            from_nut: 0.0,
            arrived: 0.0,
            pull: 0.0,
            slip: 0.0,
            follow: 0.0,
        };
        s.nut = s.length(hz);
        s
    }

    /// The sounding length, in samples of travel from the bridge, at which
    /// this string sounds `hz`: its whole length at its open pitch. (What
    /// its losses and its stiffness hold a wave back by is taken off.)
    pub fn length(&self, hz: f32) -> f32 {
        let hz = hz.clamp(20.0, 0.2 * self.rate);
        let w = TAU * hz / self.rate;
        let losses = lowpass_delay(self.a, w) + self.top.delay(w);
        // (The stiffness is the length's own, which it shortens: a few turns
        // of the one into the other.)
        let mut at = 0.5 * self.rate / hz;
        for _ in 0..6 {
            let held = losses + self.made.bends as f32 * allpass_delay(self.stiffness(at), w);
            at = (0.5 * (self.rate / hz - held)).max(4.0);
        }
        at
    }

    /// The allpasses' coefficient for a string that sounds `at` samples of
    /// travel of its length.
    fn stiffness(&self, at: f32) -> f32 {
        let u = (at / self.nut.max(1.0)).clamp(0.0, 1.0);
        let x = u * (BENDS - 1) as f32;
        let k = (x.floor() as usize).min(BENDS - 2);
        let near = self.bends.get(k).copied().unwrap_or(0.0);
        let next = self.bends.get(k + 1).copied().unwrap_or(near);
        near + (next - near) * (x - k as f32)
    }

    /// See [`super::Cello::age`].
    pub fn age(&mut self, age: f32) {
        let age = if age.is_finite() {
            age.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if age == self.aged {
            return;
        }
        let w = TAU * self.made.hz / self.rate;
        let made = Corner::new(self.made.top, self.rate);
        let top = Corner::new(self.made.top * 2f32.powf(-1.5 * age), self.rate);
        let late = 0.5 * (top.delay(w) - made.delay(w));
        self.nut += self.late - late;
        (self.aged, self.late) = (age, late);
        self.top = Corner {
            z: self.top.z,
            ..top
        };
    }

    /// How old it is ([`Str::age`]).
    pub(super) fn aged(&self) -> f32 {
        self.aged
    }

    /// How far from `k` times its note (`hz`) the string's own partial `k`
    /// lies (a ratio), when it is stopped to sound `hz`: what its stiffness
    /// does, by the delays of the loop as it runs.
    pub fn stretched(&self, hz: f32, k: f32) -> f32 {
        let ap = self.stiffness(self.length(hz));
        let held = |f: f32| self.made.bends as f32 * allpass_delay(ap, TAU * f / self.rate);
        let rest = self.rate / hz - held(hz);
        let mut f = k * hz;
        for _ in 0..100 {
            f = 0.5 * f + 0.5 * k * self.rate / (rest + held(f));
        }
        f / (k * hz)
    }

    /// How far from the bridge partial `k` has its first node when the string
    /// is stopped to sound `hz` (samples of travel): nearer than a `k`th of its
    /// length by what is held back at the bridge of a wave as quick as that.
    pub fn node(&self, hz: f32, k: f32) -> f32 {
        let ap = self.stiffness(self.length(hz));
        let bends = |f: f32| self.made.bends as f32 * allpass_delay(ap, TAU * f / self.rate);
        // (Where the partial lies, stretched: near enough in one step, and a
        // song asks it of every note.)
        let f = k * self.rate / (self.rate / hz - bends(hz) + bends(k * hz));
        let w = TAU * f / self.rate;
        0.5 * (self.rate / f - lowpass_delay(self.a, w) - self.top.delay(w) - bends(f))
    }

    /// The string tuned (at its peg) so that it would sound `hz` open by
    /// [`Str::length`]'s reckoning.
    pub fn tune(&mut self, hz: f32) {
        self.nut = self.length(hz).min((self.plus.buf.len() / 2) as f32 - 4.0);
    }

    /// The open string's length in samples of travel.
    pub fn open(&self) -> f32 {
        self.nut
    }

    pub fn z(&self) -> f32 {
        self.made.z
    }

    fn point(&self, at: f32) -> Point {
        let at = at.clamp(2.0, self.nut - 2.0);
        let plus = Tap::at(at - 1.0);
        let minus = Tap::at(self.nut - at - 1.0);
        Point {
            plus,
            minus,
            own: 0.5 * (plus.norm() + minus.norm()),
        }
    }

    fn speed(&self, p: Point) -> f32 {
        p.plus.read(&self.plus) + p.minus.read(&self.minus)
    }

    fn push(&mut self, p: Point, wave: f32) {
        p.plus.spread(&mut self.plus, wave);
        p.minus.spread(&mut self.minus, wave);
    }

    /// A damper at `at`, of `damp` over twice the string's impedance.
    fn damp(&mut self, at: f32, damp: f32) {
        if damp <= 0.0 {
            return;
        }
        let p = self.point(at);
        // (F = -R v, v = v_h + own F / 2Z: the wave it sends, F / 2Z.)
        let v = self.speed(p);
        let wave = -damp * v / (1.0 + p.own * damp);
        self.push(p, wave);
    }

    /// The string set going as it goes under a well-drawn bow that has been
    /// on it for a while (Helmholtz's motion): stopped `at` samples of
    /// travel from the bridge, the hair at `share` of that length moving at
    /// `speed` (m/s). Its velocity waves are then two sawteeth, one each
    /// way; for a player who comes in in the middle of a note.
    pub fn sing(&mut self, at: f32, speed: f32, share: f32) {
        self.still();
        let period = 2.0 * at.clamp(4.0, self.nut);
        let slope = speed / (share.clamp(0.02, 0.5) * period);
        // (A quarter of the way round: the corner far from bow and finger.)
        let saw = |u: f32| {
            let turn = u / period + 0.25;
            -slope * period * (turn - (turn + 0.5).floor())
        };
        let last = (0.5 * period) as usize;
        for k in 1..last {
            let back = self.nut - k as f32 - 1.0;
            if back < 0.0 {
                break;
            }
            self.plus.add(k - 1, saw(-(k as f32)));
            Tap::at(back).spread(&mut self.minus, -saw(k as f32));
        }
        let arriving = -saw(0.0);
        self.lp = arriving;
        self.top.settle(arriving);
        self.follow = arriving.abs().max(1e-3);
    }

    /// A push of `force` (N) at `at`, by something as wide as a fingertip:
    /// before the first half of a sample.
    pub fn pull_aside(&mut self, at: f32, force: f32) {
        let wave = force / (2.0 * TIP.len() as f32 * self.made.z);
        for off in TIP {
            let p = self.point(at + off);
            self.push(p, wave);
        }
    }

    /// The first half of a sample: the fingers and the bow act, and the
    /// wave that reaches the bridge is given (m/s). `stops` are its
    /// fingers; `hair` the bow, where it is on this string.
    pub fn arrive(&mut self, stops: &[Stop; STOPS], hair: Option<Hair>) -> f32 {
        let end = Tap::at(self.nut - 1.0);
        let back = end.read(&self.minus);
        self.from_nut = -NUT * end.read(&self.plus);
        // Where the string ends for the twist: its nearest firm finger.
        let mut far = self.nut;
        for s in stops {
            if s.firm > 0.0 && s.at.is_finite() {
                let firm = s.firm.min(1.0);
                let at = s.at - self.late;
                // (A finger pressing harder holds much more: its damping
                // by the square.)
                self.damp(at, FIRM * firm * firm);
                self.damp(at + PAD, PAD_DAMP * firm);
                if firm > 0.5 {
                    far = far.min(at);
                }
            }
        }
        self.ap = kept(self.ap + self.ap_a * (self.stiffness(far) - self.ap));
        match hair {
            Some(h) if h.force > 1e-5 => self.bow(h, far),
            _ => {
                // (No hair holds it twisted: it has turned back.)
                self.twist_bridge.push(0.0);
                self.twist_far.push(0.0);
                self.twist_lp = (0.0, 0.0);
                self.stuck = [true; HAIRS];
                self.held = [0.0; HAIRS];
                (self.pull, self.slip) = (0.0, 0.0);
            }
        }
        // What a string loses going its length and back, then its stiffness.
        self.lp = kept(self.lp + self.a * (back - self.lp));
        let mut x = self.gain * self.top.run(self.lp);
        if self.ap != 0.0 {
            let c = self.ap;
            for (x1, y1) in self.turned.iter_mut().take(self.made.bends) {
                let y = c * x + *x1 - c * *y1;
                (*x1, *y1) = (x, kept(y));
                x = y;
            }
        }
        if !x.is_finite() {
            x = 0.0;
            self.lp = 0.0;
            self.top.settle(0.0);
            self.turned = [(0.0, 0.0); STIFF];
        }
        self.arrived = x;
        self.follow = x.abs().max(fallen(self.follow, 0.9998));
        x
    }

    /// The bow on the string at `h.at`, the string ending at `far`.
    fn bow(&mut self, h: Hair, far: f32) {
        let z = self.made.z;
        // The places across the hair: as many as lie two samples apart.
        let n = ((h.wide / 2.0) as usize + 1).clamp(1, HAIRS);
        let apart = if n > 1 { h.wide / (n - 1) as f32 } else { 0.0 };
        let middle = h.at.min(far - 3.0 - 0.5 * h.wide).max(3.0 + 0.5 * h.wide);
        let mut points = [self.point(middle); HAIRS];
        for (j, p) in points.iter_mut().enumerate().take(n) {
            *p = self.point(middle + (j as f32 - 0.5 * (n - 1) as f32) * apart);
        }
        // The twist coming back to the bow from both sides.
        let to_bridge = (2.0 * h.at / TWIST_FAST - 1.0).max(1.0);
        let to_far = (2.0 * (far - h.at).max(2.0) / TWIST_FAST - 1.0).max(1.0);
        let (near, far_end) = (
            Tap::at(to_bridge).read(&self.twist_bridge),
            Tap::at(to_far).read(&self.twist_far),
        );
        self.twist_lp.0 = kept(self.twist_lp.0 + self.twist_a * (near - self.twist_lp.0));
        self.twist_lp.1 = kept(self.twist_lp.1 + self.twist_a * (far_end - self.twist_lp.1));
        let (from_bridge, from_far) = (-self.twist_lp.0, -self.twist_lp.1);
        // Each place has its share of the weight and of the hair; the hair
        // stretches (a spring from the stick to the place), and the string
        // twists under all of them together.
        let share = h.force / n as f32;
        let stretch = self.rate / (h.spring.max(1.0) / n as f32);
        let twist = 1.0 / (2.0 * self.made.twist * z);
        let mut gaps = [0.0f32; HAIRS];
        let mut grits = [0.0f32; HAIRS];
        for ((gap, grit), (p, held)) in (gaps.iter_mut().zip(&mut grits))
            .zip(points.iter().zip(&self.held))
            .take(n)
        {
            let surface = self.speed(*p) + from_bridge + from_far;
            *gap = h.speed - surface + held * stretch;
            *grit = h.grit * self.grit.sample();
        }
        let mut force = self.held;
        let mut slips = [0.0f32; HAIRS];
        let was = self.stuck;
        for _ in 0..2 {
            let all: f32 = force.iter().take(n).sum();
            for j in 0..n {
                let (Some(f), Some(p)) = (force.get(j).copied(), points.get(j)) else {
                    continue;
                };
                let gap = gaps.get(j).copied().unwrap_or(0.0) - twist * (all - f);
                let give = p.own / (2.0 * z) + stretch + twist;
                let stuck = was.get(j).copied().unwrap_or(true);
                let grit = grits.get(j).copied().unwrap_or(0.0);
                let (f, holds, slip) = friction(gap, give, share, stuck, grit);
                if let (Some(a), Some(b), Some(c)) =
                    (force.get_mut(j), self.stuck.get_mut(j), slips.get_mut(j))
                {
                    (*a, *b, *c) = (f, holds, slip);
                }
            }
        }
        let all: f32 = force.iter().take(n).sum();
        for (p, f) in points.iter().zip(&force).take(n) {
            self.push(*p, f / (2.0 * z));
        }
        self.held = force;
        self.pull = all;
        // (How fast it slides: where it slides least. The string has let
        // go of the hair when every place across it has.)
        let least = |m: f32, s: &f32| if s.abs() < m.abs() { *s } else { m };
        self.slip = slips.iter().take(n).fold(f32::INFINITY, least);
        self.twist_bridge.push(from_far + twist * all);
        self.twist_far.push(from_bridge + twist * all);
    }

    /// The second half: the bridge moves at `bridge` (m/s), and the waves
    /// go on a sample.
    pub fn depart(&mut self, bridge: f32) {
        self.plus.push(bridge - self.arrived);
        self.minus.push(self.from_nut);
    }

    /// The force it puts on a bridge moving at `bridge` (N).
    pub fn force(&self, bridge: f32) -> f32 {
        self.made.z * (2.0 * self.arrived - bridge)
    }

    /// Whether it goes as an open string that nobody has touched does.
    pub(super) fn free(&self) -> bool {
        (self.ap - self.stiffness(self.nut)).abs() < 1e-5
    }

    /// What goes round on `other`, the same string on another cello and as free as this
    /// one, goes on here on top of what does, `by` times as much; there it is over. (A
    /// string nobody touches is linear, so the two are one from here on.)
    pub(super) fn takes(&mut self, other: &mut Str, by: f32) {
        self.plus.joined(&other.plus, by);
        self.minus.joined(&other.minus, by);
        self.lp += by * other.lp;
        self.top.z.0 += by * other.top.z.0;
        self.top.z.1 += by * other.top.z.1;
        for (a, b) in self.turned.iter_mut().zip(&other.turned) {
            (a.0, a.1) = (a.0 + by * b.0, a.1 + by * b.1);
        }
        self.follow += by * other.follow;
        other.still();
    }

    /// Whether anything of it is left to hear.
    pub fn sounds(&self) -> bool {
        self.follow > 1e-7
    }

    pub fn still(&mut self) {
        self.plus.clear();
        self.minus.clear();
        self.twist_bridge.clear();
        self.twist_far.clear();
        self.turned = [(0.0, 0.0); STIFF];
        self.twist_lp = (0.0, 0.0);
        (self.lp, self.from_nut, self.arrived, self.follow) = (0.0, 0.0, 0.0, 0.0);
        self.top.settle(0.0);
        (self.pull, self.slip) = (0.0, 0.0);
        (self.stuck, self.held) = ([true; HAIRS], [0.0; HAIRS]);
    }
}

/// What a string rubs away of its top each time round: a low-pass of two poles
/// together (Butterworth's), so that what is lost grows as the fourth power
/// of the frequency and not as its square. A string's own losses come of its
/// bending, and grow as the third (Valette's model; for a cello's D string
/// measured, 0.56 s to -60 dB at 2 kHz, 0.053 at 5: this gives 0.51 and 0.049).
/// It matters to the bow: what a stiff string's top partials, sharp of their
/// places, do to the corner that runs round it, their losses undo.
#[derive(Clone, Copy, Debug)]
struct Corner {
    b: f32,
    a1: f32,
    a2: f32,
    z: (f32, f32),
}

impl Corner {
    fn new(hz: f32, rate: f32) -> Corner {
        let w = TAU * hz.min(0.45 * rate) / rate;
        let alpha = w.sin() * std::f32::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        // (1 - cos w, without the loss of a small difference.)
        let half = (0.5 * w).sin();
        Corner {
            b: half * half / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha) / a0,
            z: (0.0, 0.0),
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b * x + self.z.0;
        self.z = (
            kept(2.0 * self.b * x - self.a1 * y + self.z.1),
            kept(self.b * x - self.a2 * y),
        );
        y
    }

    /// As it is after `x` has been put in for a long time.
    fn settle(&mut self, x: f32) {
        self.z = ((1.0 - self.b) * x, (self.b - self.a2) * x);
    }

    /// Its phase delay at `w` radians a sample, in samples.
    fn delay(&self, w: f32) -> f32 {
        let w = w.max(1e-6);
        // (1 + z^-1)^2 holds everything back a sample.
        let (s, c) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let (re, im) = (
            1.0 + self.a1 * c + self.a2 * c2,
            -self.a1 * s - self.a2 * s2,
        );
        1.0 + im.atan2(re) / w
    }
}

/// The share of the whole length that entry `k` of a string's `bends` is for.
fn shares(k: usize) -> f32 {
    (k as f32 / (BENDS - 1) as f32).max(0.02)
}

/// The coefficient of `bends` allpasses that make a string of stiffness
/// `b` (its partial n at n f sqrt(1 + B n²)) at `w` radians a sample: a
/// partial near 2 kHz goes round sooner than the note by as much as that
/// stretches it. None for a string with no stiffness.
fn stiffen(b: f32, w: f32, rate: f32, bends: usize) -> f32 {
    if b.is_nan() || b <= 0.0 || b.is_infinite() || w.is_nan() || w <= 0.0 {
        return 0.0;
    }
    let k = (2000.0 * TAU / (w * rate)).clamp(3.0, 24.0);
    let stretch = (1.0 + b * k * k).sqrt();
    let high = w * k * stretch;
    if high > 0.8 * std::f32::consts::PI {
        return 0.0;
    }
    let want = TAU / w * (1.0 - 1.0 / stretch) / bends as f32;
    let spread = |c: f32| allpass_delay(c, w) - allpass_delay(c, high);
    let (mut near, mut far) = (0.0f32, -0.985f32);
    if spread(far) < want {
        return far;
    }
    for _ in 0..30 {
        let mid = 0.5 * (near + far);
        if spread(mid) < want {
            near = mid;
        } else {
            far = mid;
        }
    }
    0.5 * (near + far)
}

crate::restore_fields!(Line { buf, mask, at });
crate::restore_copy!(Strung);
crate::restore_copy!(Corner);
crate::restore_copy!(Stop);
crate::restore_fields!(Str {
    plus,
    minus,
    rate,
    made,
    nut,
    gain,
    a,
    lp,
    top,
    aged,
    late,
    ap,
    bends,
    ap_a,
    turned,
    twist_bridge,
    twist_far,
    twist_a,
    twist_lp,
    stuck,
    held,
    grit,
    from_nut,
    arrived,
    pull,
    slip,
    follow
});
