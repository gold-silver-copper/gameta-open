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
use std::f32::consts::TAU;

/// The allpasses that make the string stiff.
const STIFF: usize = 4;
/// Fingers a string may have on it at once (one landing as one lifts).
pub const STOPS: usize = 2;
/// What a nut gives back of a wave.
const NUT: f32 = 0.998;
/// A finger pressed as hard as a finger presses: its damping over twice
/// the string's impedance. (A wave comes back from it 97 parts in 100.)
pub(super) const FIRM: f32 = 32.0;
/// How wide a fingertip is, in samples of travel at the model's rate, and
/// what the far side of it damps (over twice the impedance: 1 takes the
/// most a damper takes).
const PAD: f32 = 2.0;
const PAD_DAMP: f32 = 1.0;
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
/// How uneven the rosin is: sliding friction wanders by this share.
const GRIT: f32 = 0.02;
/// The most places across the hair's width that are taken one by one: the
/// ribbon of hair is a centimetre wide, and the string under its two edges
/// does not move alike.
pub const HAIRS: usize = 3;

/// A line of waves: the last values pushed, each a sample further on.
#[derive(Clone)]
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
            *s = if x.is_finite() { x } else { 0.0 };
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
}

/// A place on a line between two of its samples: the nearer one, and the
/// share of the further.
#[derive(Clone, Copy)]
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
#[derive(Clone, Copy)]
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
    pub spring: f32,
}

/// A finger of the other hand drawing the string aside, to pluck it: where
/// it is (samples of travel from the bridge), how fast it moves across the
/// string (m/s), and how firmly it holds it, 0 (off the string) to 1. It
/// is the damper a stopping finger is ([`Stop`]), to the finger's own
/// speed where that one is to the fingerboard's stillness: held firmly,
/// the string goes where the finger goes, and pulls back the harder the
/// further it is drawn; as the hold lets go the string slides out from
/// under it, and is on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub at: f32,
    pub speed: f32,
    pub firm: f32,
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
}

#[derive(Clone)]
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
    /// Its top ([`Strung::top`]): two more low-passes, their coefficient and states.
    a2: f32,
    lp2: (f32, f32),
    /// Its stiffness: the allpasses' coefficient and state.
    ap: f32,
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
    /// The bow's last force on it, or a plucking finger's (N), and how
    /// fast the string slid under the hair (m/s): for whoever measures.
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
        let ap = stiffen(made.stiff, w0, rate);
        let mut s = Str {
            plus: Line::new(len),
            minus: Line::new(len),
            rate,
            made: Strung { hz, ..made },
            nut: 0.5 * period,
            gain,
            a,
            lp: 0.0,
            a2: 1.0 - (-TAU * made.top.min(0.45 * rate) / rate).exp(),
            lp2: (0.0, 0.0),
            ap,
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
        let held = lowpass_delay(self.a, w) + 2.0 * lowpass_delay(self.a2, w) + STIFF as f32 * allpass_delay(self.ap, w);
        (0.5 * (self.rate / hz - held)).max(4.0)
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

    /// Where a point `share` of the open string's length from the bridge
    /// is, in samples of travel from the bridge. (The string's losses and
    /// its stiffness hold a wave back at the bridge: the string is that
    /// much longer than its samples, all of it at that end. A finger a
    /// fifth of the way along lies on the fifth partial's node only if
    /// that is counted.)
    pub fn along(&self, share: f32) -> f32 {
        let whole = 0.5 * self.rate / self.made.hz;
        share * whole - (whole - self.nut)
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

    /// A finger drawing the string aside ([`Pull`]): [`Str::damp`]'s
    /// damper, to the finger's speed.
    fn draw(&mut self, pull: Pull) {
        let firm = pull.firm.min(1.0);
        let damp = FIRM * firm * firm;
        let p = self.point(pull.at);
        // (F = R (u - v), v = v_h + own F / 2Z: the wave it sends, F / 2Z.)
        let wave = damp * (pull.speed - self.speed(p)) / (1.0 + p.own * damp);
        self.push(p, wave);
        self.pull += 2.0 * self.made.z * wave;
    }

    /// The first half of a sample: the fingers and the bow act, and the
    /// wave that reaches the bridge is given (m/s). `stops` are its
    /// fingers; `hair` the bow, where it is on this string; `pull` a
    /// finger plucking it.
    pub fn arrive(&mut self, stops: &[Stop; STOPS], hair: Option<Hair>, pull: Option<Pull>) -> f32 {
        let end = Tap::at(self.nut - 1.0);
        let back = end.read(&self.minus);
        self.from_nut = -NUT * end.read(&self.plus);
        // Where the string ends for the twist: its nearest firm finger.
        let mut far = self.nut;
        for s in stops {
            if s.firm > 0.0 && s.at.is_finite() {
                let firm = s.firm.min(1.0);
                // (A finger pressing harder holds much more: its damping
                // by the square.)
                self.damp(s.at, FIRM * firm * firm);
                self.damp(s.at + PAD, PAD_DAMP * firm);
                if firm > 0.5 {
                    far = far.min(s.at);
                }
            }
        }
        match hair {
            Some(h) if h.force > 1e-5 => self.bow(h, far),
            _ => {
                self.twist_lp = (0.0, 0.0);
                self.stuck = [true; HAIRS];
                self.held = [0.0; HAIRS];
                (self.pull, self.slip) = (0.0, 0.0);
            }
        }
        if let Some(pull) = pull {
            self.draw(pull);
        }
        // What a string loses going its length and back, then its stiffness.
        self.lp += self.a * (back - self.lp);
        self.lp2.0 += self.a2 * (self.lp - self.lp2.0);
        self.lp2.1 += self.a2 * (self.lp2.0 - self.lp2.1);
        let mut x = self.gain * self.lp2.1;
        if self.ap != 0.0 {
            let c = self.ap;
            for (x1, y1) in &mut self.turned {
                let y = c * x + *x1 - c * *y1;
                (*x1, *y1) = (x, y);
                x = y;
            }
        }
        if !x.is_finite() {
            x = 0.0;
            self.lp = 0.0;
            self.lp2 = (0.0, 0.0);
            self.turned = [(0.0, 0.0); STIFF];
        }
        self.arrived = x;
        self.follow = x.abs().max(self.follow * 0.9998);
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
        self.twist_lp.0 += self.twist_a * (near - self.twist_lp.0);
        self.twist_lp.1 += self.twist_a * (far_end - self.twist_lp.1);
        let (from_bridge, from_far) = (-self.twist_lp.0, -self.twist_lp.1);
        // Each place has its share of the weight and of the hair; the hair
        // stretches (a spring from the stick to the place), and the string
        // twists under all of them together.
        let share = h.force / n as f32;
        let stretch = self.rate / (h.spring.max(1.0) / n as f32);
        let twist = 1.0 / (2.0 * self.made.twist * z);
        let mut gaps = [0.0f32; HAIRS];
        let mut grits = [0.0f32; HAIRS];
        for ((gap, grit), (p, held)) in (gaps.iter_mut().zip(&mut grits)).zip(points.iter().zip(&self.held)).take(n) {
            let surface = self.speed(*p) + from_bridge + from_far;
            *gap = h.speed - surface + held * stretch;
            *grit = GRIT * self.grit.sample();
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
                if let (Some(a), Some(b), Some(c)) = (force.get_mut(j), self.stuck.get_mut(j), slips.get_mut(j)) {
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
        self.lp2 = (0.0, 0.0);
        (self.pull, self.slip) = (0.0, 0.0);
        (self.stuck, self.held) = ([true; HAIRS], [0.0; HAIRS]);
    }
}

/// The coefficient of [`STIFF`] allpasses that make a string of stiffness
/// `b` (its partial n at n f sqrt(1 + B n²)) at `w` radians a sample: a
/// partial near 2 kHz goes round sooner than the note by as much as that
/// stretches it. None for a string with no stiffness.
fn stiffen(b: f32, w: f32, rate: f32) -> f32 {
    if b.is_nan() || b <= 0.0 || b.is_infinite() || w.is_nan() || w <= 0.0 {
        return 0.0;
    }
    let k = (2000.0 * TAU / (w * rate)).round().clamp(3.0, 24.0);
    let stretch = (1.0 + b * k * k).sqrt();
    let high = w * k * stretch;
    if high > 0.8 * std::f32::consts::PI {
        return 0.0;
    }
    let want = TAU / w * (1.0 - 1.0 / stretch) / STIFF as f32;
    let spread = |c: f32| allpass_delay(c, w) - allpass_delay(c, high);
    let (mut near, mut far) = (0.0f32, -0.9f32);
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
    a2,
    lp2,
    ap,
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
