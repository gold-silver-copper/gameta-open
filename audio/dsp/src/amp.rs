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
#[inline(always)]
fn triode(u: f32) -> f32 {
    // (Both ways reckoned and one taken, so that four go through it at once.)
    let u = u.clamp(-1e4, 1e4);
    let (up, down) = (u / (1.0 + u * u).sqrt(), 1.6 * soft(u / 1.6));
    if u >= 0.0 { up } else { down }
}

/// How many triode stages an amp has.
const STAGES: usize = 3;
/// Each one's gain and bias.
const MADE: [(f32, f32); STAGES] = [(1.0, -0.3), (4.0, -0.5), (2.5, -0.2)];
/// The stages are reckoned four numbers at a time, the last of them idle.
type Lanes = [f32; 4];

/// `f` in every lane.
#[inline(always)]
fn each([a, b, c, d]: Lanes, f: impl Fn(f32) -> f32) -> Lanes {
    [f(a), f(b), f(c), f(d)]
}

/// `f` of two, lane by lane.
#[inline(always)]
fn with([a, b, c, d]: Lanes, [e, g, h, i]: Lanes, f: impl Fn(f32, f32) -> f32) -> Lanes {
    [f(a, e), f(b, g), f(c, h), f(d, i)]
}

#[inline(always)]
fn settled(x: f32) -> f32 {
    if x.abs() < TINY { 0.0 } else { x }
}

/// The amp's three triode stages, the part it runs at four times the rate.
/// Its one parameter is where their coupling cuts the lows.
///
/// Each stage: the curve at its bias, the coupling capacitor and grid resistor
/// after it (a high-pass, so the low end that would smear the next stage never
/// reaches it), and the plate's Miller capacitance (a low-pass). Driven past
/// its grid, the grid draws current, charges the coupling capacitor in front
/// of it and moves its own bias down (by 0.4 at most, over some 10 ms): a loud
/// chord is clipped less evenly than a quiet one, and the bias comes back over
/// 30 ms.
///
/// They work as on a belt: all at once, each on what the one before it made of
/// the sample before. So what comes out is what one after the other would give,
/// to the bit, [`Triodes::LATENCY`](Part::LATENCY) samples of the high rate later.
#[derive(Clone, Debug)]
pub struct Triodes {
    high: f32,
    gain: Lanes,
    bias: Lanes,
    /// What each gives at rest.
    rest: Lanes,
    /// What each has made, for the next.
    made: Lanes,
    shift: Lanes,
    charge: f32,
    settle: f32,
    miller: Lanes,
    miller_by: f32,
    couple: Lanes,
    /// Where the coupling cuts, as it goes along the belt with the sound, and as
    /// it was last set.
    couple_by: Lanes,
    couple_to: f32,
}

crate::params!(Triodes {
    CORNER: Hz = Block(5.0, 400.0, 50.0),
});

impl Triodes {
    /// The stages, built for the high rate `high`.
    fn new(high: f32) -> Triodes {
        let [a, b, c] = MADE;
        let bias = [a.1, b.1, c.1, 0.0];
        let corner = OnePole::weight(high, 30.0);
        Triodes {
            high,
            gain: [a.0, b.0, c.0, 0.0],
            bias,
            rest: each(bias, triode),
            made: [0.0; 4],
            shift: [0.0; 4],
            charge: 1.0 / (0.01 * high),
            settle: (-1.0 / (0.03 * high)).exp(),
            miller: [0.0; 4],
            miller_by: OnePole::weight(high, 9000.0),
            couple: [0.0; 4],
            couple_by: [corner; 4],
            couple_to: corner,
        }
    }
}

impl Part for Triodes {
    type Frame = f32;
    const PARAMS: Table = Triodes::TABLE;
    const LATENCY: usize = STAGES - 1;

    fn set(&mut self, p: &[f32]) {
        if let [corner, ..] = *p {
            self.couple_to = OnePole::weight(self.high, corner);
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let along = |new: f32, [a, b, c, _]: Lanes| [new, a, b, c];
        let x = along(x, self.made);
        let by = along(self.couple_to, self.couple_by);
        let (charge, settle, miller_by) = (self.charge, self.settle, self.miller_by);
        let driven = with(with(self.gain, x, |g, x| g * x), self.bias, |x, b| x + b);
        let u = with(driven, self.shift, |x, s| x + s);
        let y = with(each(u, triode), self.rest, |y, rest| y - rest);
        // (Not `max`: four at a time, a browser has none that minds what is no number.)
        let draws = each(u, |u| if u > 0.0 { charge * u } else { 0.0 });
        let shift = with(self.shift, draws, |s, d| (s * settle - d).clamp(-0.4, 0.0));
        self.shift = each(shift, settled);
        // (A low-pass's step: so much of the way to its input.)
        let step = |at: Lanes, by: Lanes, to: Lanes| {
            let way = with(by, with(to, at, |to, at| to - at), |by, way| by * way);
            each(with(at, way, |at, way| at + way), settled)
        };
        self.miller = step(self.miller, [miller_by; 4], y);
        self.couple = step(self.couple, by, self.miller);
        self.couple_by = by;
        self.made = with(self.miller, self.couple, |m, c| m - c);
        let [_, _, out, _] = self.made;
        out
    }

    fn reset(&mut self) {
        let none = [0.0; 4];
        (self.made, self.shift, self.miller, self.couple) = (none, none, none, none);
        self.couple_by = [self.couple_to; 4];
    }

    fn quiet(&self) -> bool {
        let still = |l: &Lanes| l.iter().all(|x| *x == 0.0);
        still(&self.made) && still(&self.shift) && still(&self.miller) && still(&self.couple)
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

    /// What is in front of the triodes.
    fn before(&mut self, x: f32) -> f32 {
        let x = self.pre_hp.run(x);
        (x + self.lift * self.pedal.high(x)) * self.drive
    }

    /// Two amps, each its own sound, as each would alone: by turns at the high
    /// rate, where neither has to wait for itself.
    pub fn both(amps: [&mut Amp; 2], [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b] = amps;
        let into = [a.before(x), b.before(y)];
        let [x, y] = Oversampled::both([&mut a.triodes, &mut b.triodes], into);
        [a.after(x), b.after(y)]
    }

    /// What is behind them.
    fn after(&mut self, y: f32) -> f32 {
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
        let x = self.before(x);
        let y = self.triodes.run(x);
        self.after(y)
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
/// ripple a miked cab has. `SIZE` is which box it is: -1 a big old one, low
/// and hollow, its cone breaking up early; 1 a small hard one, its middle
/// forward. `FAR` is how near the mic is: 1 on the cloth, no floor in it, -1
/// a step back. `BODY` gives a riff's fretted chords back what a pickup that
/// stays where it is takes: 2 dB less at 200 Hz, 3 more about 800. Linear: it
/// runs at the rate itself.
#[derive(Clone, Debug)]
pub struct Cab {
    filters: [Biquad; 6],
    /// The riff's body, given back (`BODY`), if any is.
    body: Option<[Biquad; 2]>,
    rate: f32,
    reflect: Ring<f32>,
    reflect_at: f32,
    /// How much of it the floor gives back.
    floor: f32,
}

crate::params!(Cab {
    MIC: Ratio = Block(0.0, 1.0, 0.5),
    CONE: Ratio = Block(-1.0, 1.0, 1.0),
    LOW: Hz = Block(30.0, 200.0, 90.0),
    SIZE: Ratio = Block(-1.0, 1.0, 0.0),
    FAR: Ratio = Block(-1.0, 1.0, 0.0),
    BODY: Ratio = Block(0.0, 1.0, 0.0),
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
            body: None,
            rate,
            reflect_at: 0.0,
            floor: 0.0,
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
        if let [mic, cone, low, size, far, body, ..] = *p {
            // (Fitted so that a power chord at the third to the fifth fret has the
            // bite and the mud it had before the pickup stood still. After the
            // drive: before it, the hand limped.)
            if body > 0.0 {
                let new = [Biquad::new(Mode::Peak, self.rate); 2];
                let [low, middle] = self.body.get_or_insert(new);
                low.set(&[200.0, 1.0, -2.0 * body]);
                middle.set(&[800.0, 0.5, 3.0 * body]);
            } else {
                self.body = None;
            }
            let top = 4500.0 * 1.445f32.powf(mic) * 1.1f32.powf(size);
            self.reflect_at = self.rate * 0.000_45 * 2f32.powf(-far);
            self.floor = 0.15 * (1.0 - far);
            let targets = [
                [low * 1.45f32.powf(size), 1.0, 0.0],
                [500.0 * 2f32.powf(0.7 * size), 0.9, -2.5 + 4.5 * size],
                [
                    2400.0 * 2f32.powf(0.4 * size),
                    1.2,
                    (2.0 + 3.0 * mic) * cone - 2.0 * size,
                ],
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
        let mut y = x + self.floor * self.reflect.read(self.reflect_at);
        for f in self
            .filters
            .iter_mut()
            .chain(self.body.iter_mut().flatten())
        {
            y = f.run(y);
        }
        y
    }

    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Biquad::reset);
        self.body.iter_mut().flatten().for_each(Biquad::reset);
        self.reflect.clear();
    }

    fn quiet(&self) -> bool {
        let body = self.body.iter().flatten().all(Biquad::quiet);
        self.filters.iter().all(Biquad::quiet) && body && self.reflect.silent()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "What one after the other would give, to the bit": each stage by itself, a
    /// sample through all three before the next, on noise far over the grids, dying
    /// away to nothing, its coupling moved on the way.
    #[test]
    fn the_belt_gives_what_the_stages_give_one_after_the_other() {
        let high = 4.0 * 44_100.0;
        let mut belt = Triodes::new(high);
        let mut stages =
            MADE.map(|_| (0.0f32, OnePole::new(high, 30.0), OnePole::new(high, 9000.0)));
        let mut noise = crate::White::new(5);
        let (mut one, mut all) = (Vec::new(), Vec::new());
        for k in 0..200_000 {
            if k % 50_000 == 0 {
                let corner = 20.0 + k as f32 / 1000.0;
                belt.set(&[corner]);
                stages.iter_mut().for_each(|s| s.1.set(&[corner]));
            }
            let fades = if k < 100_000 {
                1.0
            } else {
                0.9995f32.powi(k - 100_000)
            };
            let x = 300.0 * noise.sample() * fades;
            all.push(belt.run(x));
            let through =
                |x: f32, ((gain, bias), s): ((f32, f32), &mut (f32, OnePole, OnePole))| {
                    let u = gain * x + bias + s.0;
                    let y = triode(u) - triode(bias);
                    let settle = (-1.0 / (0.03 * high)).exp();
                    s.0 =
                        settled((s.0 * settle - 1.0 / (0.01 * high) * u.max(0.0)).clamp(-0.4, 0.0));
                    let y = s.2.run(y);
                    s.1.high(y)
                };
            one.push(MADE.into_iter().zip(&mut stages).fold(x, through));
        }
        let bits = |x: &[f32]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        let late = Triodes::LATENCY;
        assert!(bits(&all[late..]) == bits(&one[..one.len() - late]));
        assert!(one.iter().any(|x| x.abs() > 1.0));
    }

    /// Two amps by turns are each what it is alone.
    #[test]
    fn two_amps_together_are_each_as_alone() {
        let new = |gain: f32| {
            let mut p = Amp::TABLE.defaults();
            p[0] = gain;
            let mut amp = Amp::new(44_100.0);
            amp.set(&p);
            amp
        };
        let (mut a, mut b) = (new(0.9), new(0.4));
        let (mut one, mut other) = (a.clone(), b.clone());
        let mut noise = crate::White::new(5);
        for _ in 0..20_000 {
            let (x, y) = (noise.sample(), noise.sample());
            let both = Amp::both([&mut a, &mut b], [x, y]);
            assert_eq!(
                both.map(f32::to_bits),
                [one.run(x), other.run(y)].map(f32::to_bits)
            );
        }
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
