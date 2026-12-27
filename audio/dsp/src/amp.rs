//! Guitar amplifier and speaker cabinet: triode gain stages run at four
//! times the rate, the passive tone stack between them and the power amp, a
//! power amp whose supply sags, and a speaker in its box with a mic in front
//! of it. The cabinet is linear and runs at the rate itself, after the
//! oversampled part.

use crate::combine::Oversampled;
use crate::filter::{Biquad, Mode, OnePole, TINY};
use crate::part::{Part, Table};
use crate::ring::Ring;
use crate::shape::soft;
use crate::unit;

/// The corner of an overdrive pedal's gain stage, in Hz.
const PEDAL: f32 = 720.0;
/// What the tone stack takes at 1 kHz with every knob at noon (8.2 dB),
/// given back by the stage after it.
const MAKEUP: f32 = 2.57;
/// How far the power amp's supply droops under a sustained full chord: its
/// headroom is 1 / (1 + `SAG` level).
const SAG: f32 = 0.35;
/// How far down the master volume goes (dB): at 1 the power amp is driven as
/// hard as the preamp can, half way it has 18 dB less.
const MASTER_RANGE: f32 = 36.0;
/// How many times the rate the triodes run at.
pub const OVER: usize = 4;

/// A triode's grid to plate, as a curve: past its bias a positive swing
/// drives the grid into conduction and flattens hard at 1, a negative one
/// runs into cutoff later and softer (at 1.6). Lopsided, so it adds even
/// harmonics; smooth through 0 to its third derivative. (Past 1e4 either
/// way it is flat: no square overflows.)
fn triode(u: f32) -> f32 {
    let u = u.clamp(-1e4, 1e4);
    if u >= 0.0 {
        u / (1.0 + u * u).sqrt()
    } else {
        1.6 * soft(u / 1.6)
    }
}

/// How many triode stages there are, and the lanes they are worked out in.
const STAGES: usize = 3;
const LANES: usize = 4;

/// `f` of each two of `a` and `b`.
#[inline(always)]
fn each(mut a: [f32; LANES], b: [f32; LANES], f: impl Fn(f32, f32) -> f32) -> [f32; LANES] {
    for (x, y) in a.iter_mut().zip(b) {
        *x = f(*x, y);
    }
    a
}

/// `x`, or nothing where it is next to nothing.
#[inline(always)]
fn some(x: f32) -> f32 {
    if x.abs() < TINY { 0.0 } else { x }
}

/// The amp's three triode gain stages, the part it runs at four times the
/// rate. Each: the curve at its bias, the plate's Miller capacitance (a
/// low-pass), and the coupling capacitor and grid resistor after it (a
/// high-pass, so the low end that would smear the next stage never reaches
/// it). Driven past its grid, the grid draws current, charges the coupling
/// capacitor in front of it and moves its own bias down (by 0.4 at most, over
/// some 10 ms): a loud chord is clipped less evenly than a quiet one, and the
/// bias comes back over 30 ms.
///
/// A stage needs what the one before it made of a sample, and of the samples
/// before that only what it kept itself: so while the second works on a
/// sample the first works on the next one, the three side by side (a lane
/// each, the fourth idle).
///
/// Its one parameter is where the coupling cuts the lows.
#[derive(Clone, Debug)]
pub struct Triodes {
    gain: [f32; LANES],
    bias: [f32; LANES],
    /// What the curve gives at its bias.
    rest: [f32; LANES],
    shift: [f32; LANES],
    miller: [f32; LANES],
    couple: [f32; LANES],
    charge: f32,
    settle: f32,
    /// How far the plate's low-pass and the coupling's go a sample.
    plate: f32,
    corner: OnePole,
}

crate::params!(Triodes {
    CORNER: Hz = Block(5.0, 400.0, 50.0),
});

impl Triodes {
    /// The stages, built for the high rate `high`.
    fn new(high: f32) -> Triodes {
        let bias = [-0.3, -0.5, -0.2, 0.0];
        Triodes {
            gain: [1.0, 4.0, 2.5, 0.0],
            bias,
            rest: bias.map(triode),
            shift: [0.0; LANES],
            miller: [0.0; LANES],
            couple: [0.0; LANES],
            charge: 1.0 / (0.01 * high),
            settle: (-1.0 / (0.03 * high)).exp(),
            plate: OnePole::new(high, 9000.0).step(),
            corner: OnePole::new(high, 30.0),
        }
    }

    /// One sample of each stage that is `on`, of what each is given; the others
    /// stay as they are.
    #[inline(always)]
    fn step(&mut self, x: [f32; LANES], on: [bool; LANES]) -> [f32; LANES] {
        let kept = |mut was: [f32; LANES], now: [f32; LANES]| {
            for ((was, now), on) in was.iter_mut().zip(now).zip(on) {
                *was = if on { now } else { *was };
            }
            was
        };
        let (charge, settle) = (self.charge, self.settle);
        let u = each(each(each(self.gain, x, |g, x| g * x), self.bias, |u, b| u + b), self.shift, |u, s| u + s);
        let y = each(u.map(triode), self.rest, |y, r| y - r);
        let shift = each(self.shift, u, |s, u| {
            some((s * settle - charge * u.max(0.0)).clamp(-0.4, 0.0))
        });
        let plate = self.plate;
        let miller = each(self.miller, y, |m, y| some(m + plate * (y - m)));
        let step = self.corner.step();
        let couple = each(self.couple, miller, |c, m| some(c + step * (m - c)));
        self.shift = kept(self.shift, shift);
        self.miller = kept(self.miller, miller);
        self.couple = kept(self.couple, couple);
        each(miller, couple, |m, c| m - c)
    }
}

impl Part for Triodes {
    type Frame = f32;
    const PARAMS: Table = Triodes::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [corner, ..] = *p {
            self.corner.set(&[corner]);
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let [y] = self.run_group([x]);
        y
    }

    fn run_group<const N: usize>(&mut self, xs: [f32; N]) -> [f32; N] {
        let mut ys = [0.0; N];
        let mut made = [0.0; LANES];
        // (Stage `k` is at sample `t - k`.)
        for t in 0..N + STAGES - 1 {
            let [a, b, _, _] = made;
            let given = [xs.get(t).copied().unwrap_or(0.0), a, b, 0.0];
            let on = |k: usize| t >= k && t < k + N;
            made = self.step(given, [on(0), on(1), on(2), false]);
            let [.., last, _] = made;
            if let Some(y) = (t + 1).checked_sub(STAGES).and_then(|at| ys.get_mut(at)) {
                *y = last;
            }
        }
        ys
    }

    fn reset(&mut self) {
        (self.shift, self.miller, self.couple) = ([0.0; LANES], [0.0; LANES], [0.0; LANES]);
    }

    fn quiet(&self) -> bool {
        [self.shift, self.miller, self.couple] == [[0.0; LANES]; 3]
    }
}

/// The passive tone stack of a Marshall (a Fender's, a Vox's, with other
/// parts): treble, bass and mid pots and three capacitors, each knob
/// moving what the others do, as D. Yeh and J. O. Smith worked out
/// ("Discretization of the '59 Fender Bassman Tone Stack", DAFx 2006). The
/// circuit's transfer function, a cubic over a cubic in s, re-derived by
/// nodal analysis of: the input through C1 to the treble pot's top and
/// through R4 to C2 and C3; the treble pot's wiper the output, its bottom
/// C2's other end and the bass pot's top; the bass pot (a variable
/// resistor) down to the mid pot's top; the mid pot to ground, C3 on its
/// wiper. Taken to the sample rate by the bilinear transform, run in
/// double precision (its poles are near 1).
#[derive(Clone, Copy, Debug)]
struct Stack {
    b: [f64; 4],
    a: [f64; 4],
    z: [f64; 3],
}

/// A JCM800's parts: the treble, bass and mid pots and the slope resistor
/// (ohms), and the treble, bass and mid capacitors (farads).
const R: [f64; 4] = [220e3, 1e6, 22e3, 33e3];
const C: [f64; 3] = [470e-12, 22e-9, 22e-9];

/// The polynomials of (1 - x)^k (1 + x)^(3 - k): what s^k is, times
/// (1 + z^-1)^3 / c^k, under the bilinear transform (x is z^-1).
const BILINEAR: [[f64; 4]; 4] = [
    [1.0, 3.0, 3.0, 1.0],
    [1.0, 1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0, 1.0],
    [1.0, -3.0, 3.0, -1.0],
];

impl Stack {
    fn new() -> Stack {
        Stack {
            b: [1.0, 0.0, 0.0, 0.0],
            a: [1.0, 0.0, 0.0, 0.0],
            z: [0.0; 3],
        }
    }

    /// The knobs, 0..1: `treble` and `mid` linear pots, `bass` an audio
    /// (log) one.
    fn set(&mut self, rate: f32, bass: f32, mid: f32, treble: f32) {
        let [r1, r2, r3, r4] = R;
        let [c1, c2, c3] = C;
        let t = f64::from(unit(treble));
        let m = f64::from(unit(mid));
        let l = (3.4 * (f64::from(unit(bass)) - 1.0)).exp();
        let k = c1 * c2 * c3;
        let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
        let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4)
            - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
            + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
            + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
        let b3 = l * m * k * (r1 * r2 * r3 + r2 * r3 * r4)
            - m * m * k * (r1 * r3 * r3 + r3 * r3 * r4)
            + m * k * (r1 * r3 * r3 + r3 * r3 * r4)
            + t * k * r1 * r3 * r4
            - t * m * k * r1 * r3 * r4
            + t * l * k * r1 * r2 * r4;
        let a1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4)
            + m * c3 * r3
            + l * (c1 * r2 + c2 * r2);
        let a2 = m
            * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3)
            - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
            + (c1 * c2 * r1 * r4
                + c1 * c3 * r1 * r4
                + c1 * c2 * r3 * r4
                + c1 * c2 * r1 * r3
                + c1 * c3 * r3 * r4
                + c2 * c3 * r3 * r4);
        let a3 = l * m * k * (r1 * r2 * r3 + r2 * r3 * r4)
            - m * m * k * (r1 * r3 * r3 + r3 * r3 * r4)
            + m * k * (r3 * r3 * r4 + r1 * r3 * r3 - r1 * r3 * r4)
            + l * k * r1 * r2 * r4
            + k * r1 * r3 * r4;
        let c = 2.0 * f64::from(rate);
        let analog = |s: [f64; 4]| {
            let mut z = [0.0f64; 4];
            for (k, (sk, row)) in s.iter().zip(&BILINEAR).enumerate() {
                let ck = sk * c.powi(k as i32);
                for (zj, p) in z.iter_mut().zip(row) {
                    *zj += ck * p;
                }
            }
            z
        };
        let b = analog([0.0, b1, b2, b3]);
        let a = analog([1.0, a1, a2, a3]);
        if a[0].abs() > 0.0 && a.iter().chain(&b).all(|v| v.is_finite()) {
            self.b = b.map(|v| v / a[0]);
            self.a = a.map(|v| v / a[0]);
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let [b0, b1, b2, b3] = self.b;
        let [_, a1, a2, a3] = self.a;
        let [z0, z1, z2] = self.z;
        let y = b0 * x + z0;
        self.z = [b1 * x - a1 * y + z1, b2 * x - a2 * y + z2, b3 * x - a3 * y];
        if self.z.iter().all(|z| z.abs() < f64::from(TINY)) {
            self.z = [0.0; 3];
        }
        y as f32
    }

    fn reset(&mut self) {
        self.z = [0.0; 3];
    }

    fn quiet(&self) -> bool {
        self.z == [0.0; 3]
    }
}

/// A high-gain guitar amp: a tight high-pass in front, an overdrive pedal
/// before that if there is one (`BOOST`), three triode stages run at four
/// times the rate so they don't alias, the passive tone stack, and a power
/// amp with its presence control whose supply sags under a chug. Feed it a
/// string; follow it with a [`Cab`]. Its latency is the oversampler's.
///
/// Parameters (all block rate): `GAIN` 0..1 (clean to saturated), `TIGHT`
/// 0..1 (where the low end is cut before the drive, and between the stages:
/// 25 Hz at 0, 83 Hz at 0.48, 300 Hz at 1), `BOOST` in dB (0: no pedal), the
/// tone stack's `BASS`, `MID` and `TREBLE` 0..1 (each moves what the others
/// do), `PRESENCE` 0..1 (0 to +9 dB above 3.5 kHz in the power amp), `MASTER`
/// 0..1 (how hard the power amp is driven), and `LEVEL` (output gain, the
/// most it puts out).
///
/// The preamp makes the distortion and the tone stack shapes it. With the
/// `MASTER` at 1 the power amp then clips that flat again, and a held note is
/// all but a square wave whatever the tone knobs say (its crest under 1 dB);
/// at 0.5 it keeps 5 to 8 dB, as a Marshall JVM 410H at full gain does (7 dB:
/// measured on Miklanek et al.'s recordings, zenodo 7970723).
///
/// The pedal is the overdrive every modern metal rhythm rig has in front of
/// its amp, its drive down and its level up: its gain stage amplifies only
/// what is above 720 Hz, so the pick and the upper harmonics reach the amp
/// `BOOST` dB over the string's low end, which goes through as it came.
///
/// The power amp's supply is a rectifier and a capacitor: a hard chord draws
/// it down over a few milliseconds and its headroom with it, so the pick
/// gets through at full height and the ring after it is squeezed.
#[derive(Clone, Debug)]
pub struct Amp {
    rate: f32,
    pre_hp: Biquad,
    /// The pedal: what is under its corner, and how much it adds of what is
    /// over it (0: nothing).
    pedal: OnePole,
    lift: f32,
    triodes: Oversampled<OVER, Triodes>,
    stack: Stack,
    presence: Biquad,
    /// The power supply's draw, and how fast it follows a rise and a fall.
    draw: f32,
    draw_up: f32,
    draw_down: f32,
    drive: f32,
    /// What the master volume lets through to the power amp.
    push: f32,
    level: f32,
}

crate::params!(Amp {
    GAIN: Ratio = Block(0.0, 1.0, 0.8),
    TIGHT: Ratio = Block(0.0, 1.0, 0.5),
    BOOST: Db = Block(0.0, 24.0, 0.0),
    BASS: Ratio = Block(0.0, 1.0, 0.5),
    MID: Ratio = Block(0.0, 1.0, 0.4),
    TREBLE: Ratio = Block(0.0, 1.0, 0.6),
    PRESENCE: Ratio = Block(0.0, 1.0, 0.5),
    MASTER: Ratio = Block(0.0, 1.0, 0.5),
    LEVEL: Gain = Block(0.0, 2.0, 1.2),
});

impl Amp {
    /// An amp at `rate`, at its parameters' defaults (a modern high-gain
    /// voicing: lots of gain, tight, mids a little under noon).
    pub fn new(rate: f32) -> Amp {
        let rate = crate::rate(rate);
        let mut amp = Amp {
            rate,
            pre_hp: Biquad::new(Mode::Highpass, rate),
            pedal: OnePole::new(rate, PEDAL),
            lift: 0.0,
            triodes: Oversampled::new(Triodes::new(rate * OVER as f32)),
            stack: Stack::new(),
            presence: Biquad::new(Mode::HighShelf, rate),
            draw: 0.0,
            draw_up: 1.0 - (-1.0 / (0.006 * rate)).exp(),
            draw_down: 1.0 - (-1.0 / (0.12 * rate)).exp(),
            drive: 1.0,
            push: 1.0,
            level: 1.2,
        };
        let d = Amp::TABLE.defaults();
        amp.set(&d);
        amp
    }
}

impl Part for Amp {
    type Frame = f32;
    const PARAMS: Table = Amp::TABLE;
    const LATENCY: usize = <Oversampled<OVER, Triodes> as Part>::LATENCY;

    fn set(&mut self, p: &[f32]) {
        if let [
            gain,
            tight,
            boost,
            bass,
            mid,
            treble,
            presence,
            master,
            level,
            ..,
        ] = *p
        {
            let corner = 25.0 * 12f32.powf(tight);
            self.pre_hp.set(&[corner, 0.7, 0.0]);
            self.triodes.set(&[0.6 * corner]);
            self.lift = 10f32.powf(boost / 20.0) - 1.0;
            self.drive = 0.1 + 299.9 * gain * gain;
            self.stack.set(self.rate, bass, mid, treble);
            self.presence.set(&[3500.0, 0.7, 9.0 * presence]);
            self.push = 1.5 * 10f32.powf(MASTER_RANGE / 20.0 * (master - 1.0));
            self.level = level;
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let x = self.pre_hp.run(x);
        let x = (x + self.lift * self.pedal.high(x)) * self.drive;
        let y = self.triodes.run(x);
        let y = self.presence.run(MAKEUP * self.stack.run(y)) * self.push;
        // The supply follows what the power stage draws; its headroom is
        // what is left.
        let draw = soft(y).abs();
        let follow = if draw > self.draw {
            self.draw_up
        } else {
            self.draw_down
        };
        self.draw += follow * (draw - self.draw);
        if self.draw < TINY {
            self.draw = 0.0;
        }
        let room = 1.0 / (1.0 + SAG * self.draw);
        room * soft(y / room) * self.level
    }

    fn reset(&mut self) {
        self.pre_hp.reset();
        self.pedal.reset();
        self.triodes.reset();
        self.stack.reset();
        self.presence.reset();
        self.draw = 0.0;
    }

    fn quiet(&self) -> bool {
        self.pre_hp.quiet()
            && self.pedal.quiet()
            && self.triodes.quiet()
            && self.stack.quiet()
            && self.presence.quiet()
            && self.draw == 0.0
    }
}

/// A speaker cabinet without an impulse response: a closed box, the cone in
/// it and a mic in front, built from what each does. The box is a spring of
/// air behind the cone: under its resonance (`LOW` Hz, 85 to 110 for a
/// guitar's 4x12, lower for a bass's) the speaker falls 12 dB an octave, at it
/// a little bump. The cone moves as one up to a few hundred Hz, a little
/// hollow there, then breaks up: a presence peak at 2.4 kHz (`CONE`: 1 all
/// of it, 0 none, less a dip) and a dip where its rings cancel, and above 5
/// kHz it beams, steeply down (4.5 kHz for a mic at the cone's edge, `MIC` 0,
/// to 6.5 kHz on its centre, 1). One short reflection off the floor gives the
/// ripple a miked cab has. Linear: it runs at the rate itself.
#[derive(Clone, Debug)]
pub struct Cab {
    filters: [Biquad; 6],
    reflect: Ring<f32>,
    reflect_at: f32,
}

crate::params!(Cab {
    MIC: Ratio = Block(0.0, 1.0, 0.5),
    CONE: Ratio = Block(-1.0, 1.0, 1.0),
    LOW: Hz = Block(30.0, 200.0, 90.0),
});

impl Cab {
    pub fn new(rate: f32) -> Cab {
        let rate = crate::rate(rate);
        let mut cab = Cab {
            filters: [
                Biquad::new(Mode::Highpass, rate),
                Biquad::new(Mode::Peak, rate),
                Biquad::new(Mode::Peak, rate),
                Biquad::new(Mode::Peak, rate),
                Biquad::new(Mode::Lowpass, rate),
                Biquad::new(Mode::Lowpass, rate),
            ],
            reflect: Ring::new((rate * 0.002) as usize + 8),
            reflect_at: rate * 0.000_45,
        };
        let d = Cab::TABLE.defaults();
        cab.set(&d);
        cab
    }
}

impl Part for Cab {
    type Frame = f32;
    const PARAMS: Table = Cab::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [mic, cone, low, ..] = *p {
            let top = 4500.0 * 1.445f32.powf(mic);
            let targets = [
                [low, 1.0, 0.0],
                [500.0, 0.9, -2.5],
                [2400.0, 1.2, (2.0 + 3.0 * mic) * cone],
                [0.85 * top, 3.0, -4.0],
                [top, 0.6, 0.0],
                [1.2 * top, 0.9, 0.0],
            ];
            for (f, to) in self.filters.iter_mut().zip(targets) {
                f.set(&to);
            }
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        self.reflect.push(if x.abs() < TINY { 0.0 } else { x });
        // (After this frame is written, what was written `t` frames ago is `t` back.)
        let mut y = x + 0.15 * self.reflect.read(self.reflect_at);
        for f in &mut self.filters {
            y = f.run(y);
        }
        y
    }

    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Biquad::reset);
        self.reflect.clear();
    }

    fn quiet(&self) -> bool {
        self.filters.iter().all(Biquad::quiet) && self.reflect.silent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One stage by itself, a sample at a time.
    #[derive(Clone, Copy, Debug)]
    struct Stage {
        gain: f32,
        bias: f32,
        shift: f32,
        charge: f32,
        settle: f32,
        couple: OnePole,
        miller: OnePole,
    }

    impl Stage {
        fn new(high: f32, gain: f32, bias: f32) -> Stage {
            Stage {
                gain,
                bias,
                shift: 0.0,
                charge: 1.0 / (0.01 * high),
                settle: (-1.0 / (0.03 * high)).exp(),
                couple: OnePole::new(high, 30.0),
                miller: OnePole::new(high, 9000.0),
            }
        }

        fn run(&mut self, x: f32) -> f32 {
            let u = self.gain * x + self.bias + self.shift;
            let y = triode(u) - triode(self.bias);
            self.shift = (self.shift * self.settle - self.charge * u.max(0.0)).clamp(-0.4, 0.0);
            if self.shift.abs() < TINY {
                self.shift = 0.0;
            }
            self.couple.high(self.miller.run(y))
        }
    }

    /// Three stages side by side are three one after the other, to the bit,
    /// however many samples they are given at once.
    #[test]
    fn stages_side_by_side_are_stages_in_a_row() {
        let high = 192_000.0;
        let mut noise = crate::noise::White::new(3);
        let mut t = Triodes::new(high);
        let mut one = Triodes::new(high);
        let mut row = [(1.0, -0.3), (4.0, -0.5), (2.5, -0.2)].map(|(g, b)| Stage::new(high, g, b));
        for i in 0..60_000 {
            if i % 5_000 == 0 {
                let corner = 10.0 + 0.005 * i as f32;
                t.set(&[corner]);
                one.set(&[corner]);
                row.iter_mut().for_each(|s| s.couple.set(&[corner]));
            }
            // (Faint, loud, far too loud, and silence long enough to rest.)
            let size = [1e-3, 1.0, 300.0, 1e6, 0.0, 0.0][i / 10_000];
            let xs: [f32; 4] = std::array::from_fn(|_| size * noise.sample());
            let ys = t.run_group(xs);
            for (x, y) in xs.into_iter().zip(ys) {
                let due = row.iter_mut().fold(x, |v, s| s.run(v));
                assert_eq!(y.to_bits(), due.to_bits(), "{i}: {y} {due}");
                assert_eq!(one.run(x).to_bits(), due.to_bits(), "{i} alone");
            }
        }
        // (Left alone they come to rest, all of them.)
        for _ in 0..400_000 {
            t.run_group([0.0; 4]);
        }
        assert!(t.quiet());
    }

    /// The floor's bounce comes `reflect_at` after the sound (its centroid:
    /// the reader is exact on lines), seen through a cab whose filters pass
    /// everything.
    #[test]
    fn the_floors_bounce_comes_back_when_it_says() {
        let mut cab = Cab::new(48_000.0);
        cab.filters = [Biquad::new(Mode::Identity, 48_000.0); 6];
        let y: Vec<f32> = (0..200)
            .map(|t| cab.run(if t == 0 { 1.0 } else { 0.0 }))
            .collect();
        let (m, s) = y
            .iter()
            .enumerate()
            .skip(1)
            .fold((0.0f64, 0.0f64), |(m, s), (n, v)| {
                (m + n as f64 * f64::from(*v), s + f64::from(*v))
            });
        let at = m / s;
        assert!(
            (at - f64::from(cab.reflect_at)).abs() < 1e-3,
            "the bounce came back at {at}, not {}",
            cab.reflect_at
        );
    }
}
