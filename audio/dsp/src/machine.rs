//! The drum machines: Roland's TR-808 and TR-909, each voice the circuit
//! that made it and not a recording of it. An 808 drum is a filter on the
//! edge of ringing (a bridged T) kicked by a short pulse; its hats, cymbal
//! and cowbell are six square waves that share no pitch, and no noise at
//! all. A 909 drum is an oscillator swept down onto its note; its snare is
//! dry (the room of the records is the mixer's to add). Each is hit, then
//! run until done, like the drums of [`crate::drum`]; the knobs are read at
//! each hit.
//!
//! The 808's bass drum (and its toms, and the bass played on it,
//! [`crate::bass808`]) is its circuit, part by part, after K. J. Werner,
//! J. S. Abel and J. O. Smith, "A physically-informed, circuit-bendable,
//! digital model of the Roland TR-808 bass drum circuit", DAFx-14 ([`Bridged`]).
//!
//! The 808's snare and metal and the 909's metal are after the drum models
//! of Mutable Instruments' Plaits (`plaits/dsp/drums/analog_snare_drum.h`
//! and `hi_hat.h`), rewritten here for any sample rate and with their times
//! in seconds:
//!
//! Copyright 2016 Emilie Gillet.
//!
//! Permission is hereby granted, free of charge, to any person obtaining a
//! copy of this software and associated documentation files (the
//! "Software"), to deal in the Software without restriction, including
//! without limitation the rights to use, copy, modify, merge, publish,
//! distribute, sublicense, and/or sell copies of the Software, and to
//! permit persons to whom the Software is furnished to do so, subject to
//! the following conditions:
//!
//! The above copyright notice and this permission notice shall be included
//! in all copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//! OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//! MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
//! IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
//! CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
//! TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
//! SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use crate::drum::{LONGEST, fall, sane, within};
use crate::filter::{OnePole, Svf};
use crate::noise::White;
use crate::osc::{blep, saw, triangle};
use crate::part::Part as _;
use crate::rest::fallen;
use crate::shape::soft;
use crate::unit;

/// How high the pulse that kicks a circuit stands for a stroke, in the
/// circuit's volts, and what the voice is turned by afterwards so that
/// it is as loud as the stroke: an accent drives the circuit harder, so
/// it bends further, not only louder.
fn accent(vel: f32) -> (f32, f32) {
    let height = 3.0 + 7.0 * vel;
    (height, 10.0 * vel / height)
}

/// The resonance at which a filter at `hz` rings for `seconds` (to -60
/// dB) once kicked.
fn rings(hz: f32, seconds: f32) -> f32 {
    (std::f32::consts::PI * hz * within(seconds, 0.0, LONGEST) / 6.9).max(0.5)
}

/// The 808's voltage-controlled amplifier, which swings one way far more
/// than the other.
fn swing(x: f32, gain: f32) -> f32 {
    let x = x * if x > 0.0 { 4.0 } else { 0.1 };
    (x / (1.0 + x.abs()) + 0.1) * gain
}

/// A one-pole low-pass, and the high-pass it leaves, that comes to rest
/// at nothing: one left to fall on its own stops at a number next to
/// nothing, and is slow from then on.
#[derive(Clone, Copy, Debug)]
struct Lag {
    a: f32,
    y: f32,
}

impl Lag {
    fn new(rate: f32, hz: f32) -> Lag {
        let turn = std::f32::consts::TAU * hz.min(0.45 * rate) / rate;
        Lag {
            a: 1.0 - (-turn).exp(),
            y: 0.0,
        }
    }

    fn lp(&mut self, x: f32) -> f32 {
        self.y = fallen(self.y + self.a * (x - self.y), 1.0);
        self.y
    }

    fn hp(&mut self, x: f32) -> f32 {
        x - self.lp(x)
    }
}

/// A phase a step of `dt` (under a turn) on, kept in 0..1.
fn turned(phase: f32, dt: f32) -> f32 {
    let phase = phase + dt;
    if phase >= 1.0 { phase - 1.0 } else { phase }
}

/// A band-limited square, as [`crate::osc::square`] is, for a phase kept
/// in 0..1.
fn square(t: f32, dt: f32) -> f32 {
    let (naive, half) = if t < 0.5 {
        (1.0, t + 0.5)
    } else {
        (-1.0, t - 0.5)
    };
    naive + blep(t, dt) - blep(half, dt)
}

/// Under this a voice has rung out.
const QUIET: f32 = 3e-5;

/// Whether a voice still sounds: what it last put out, falling.
#[derive(Clone, Copy, Debug)]
struct Life {
    heard: f32,
    fall: f32,
}

impl Life {
    fn new(rate: f32) -> Life {
        Life {
            heard: 0.0,
            fall: fall(rate, 0.02),
        }
    }

    fn start(&mut self) {
        self.heard = 1.0;
    }

    fn done(&self) -> bool {
        self.heard < QUIET
    }

    /// Hears `y` and passes it on (what is no number as silence).
    fn hears(&mut self, y: f32) -> f32 {
        let y = if y.is_finite() { y } else { 0.0 };
        self.heard = (self.heard * self.fall).max(y.abs());
        y
    }
}

/// The trigger: a millisecond at a stroke's height, then let go.
#[derive(Clone, Copy, Debug)]
struct Pulse {
    long: u32,
    left: u32,
    height: f32,
    level: f32,
    fall: f32,
}

impl Pulse {
    /// One that takes `seconds` to let go.
    fn new(rate: f32, seconds: f32) -> Pulse {
        Pulse {
            long: ((0.001 * rate) as u32).max(1),
            left: 0,
            height: 0.0,
            level: 0.0,
            fall: fall(rate, seconds),
        }
    }

    fn fire(&mut self, height: f32) {
        self.left = self.long;
        self.height = height;
    }

    fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.level = if self.left > 0 {
                self.height
            } else {
                self.height - 1.0
            };
        } else {
            self.level = fallen(self.level, self.fall);
        }
        self.level
    }
}

/// The bridged T at rest, from the values on the schematic: C41 and C42 are
/// 15 nF, R167 1 M, R165 47 k, R166 6.8 k, R170 470 k, R161 1 M. What each
/// conductance to the T's middle does to its charge in a second is that
/// conductance over 15 nF: all of them with the transistor off, and with it
/// on (R165 shorted: the attack), and the bridge's and the trigger's (R167,
/// R161: the same value).
const SLACK: f32 = 1447.7;
const TIGHT: f32 = 10_012.0;
const BRIDGE: f32 = 66.6667;
/// The note that makes, Hz: the root of `BRIDGE * SLACK` over a turn.
const HOME: f32 = 49.443;
/// How far the bridged T's middle swings against its output on its note:
/// `BRIDGE` over the angle it turns in a second.
const QUARTER: f32 = 0.214_59;
/// The leak through the transistor that is meant to be off, once the middle
/// swings under a junction's drop below ground (Werner's fit to the circuit
/// simulated): where it starts (V), how sharply, and how much it pulls.
const LEAK_FROM: f32 = -0.556;
const LEAK_SHARP: f32 = 14.315;
const LEAK_PULL: f32 = 859.9;
/// A silicon junction's drop (V), and the supply (V).
const DROP: f32 = 0.71;
const SUPPLY: f32 = 15.0;
/// How much of the trigger is left on the T once C40 has charged through
/// R162 (R163 over the two of them is what C40 takes), and in how long; and
/// the seconds C39 takes to let the retrigger go through R161.
const SHELF: f32 = 0.955_11;
const SHELF_TIME: f32 = 67.3e-6;
const SIGH_TIME: f32 = 0.033;
/// Seconds the leak takes to fall to a third (1.2 to 1.6 semitones up at
/// 30 ms, a third of one at 80, as recorded).
const LEAK_TIME: f32 = 0.07;
/// Seconds the trigger lasts, and seconds the attack's transistor holds.
const TRIGGER: f32 = 0.001;
const HELD: f32 = 0.006;

/// The 808's bass drum circuit: an op-amp with a bridged T in its feedback
/// (which rings), kicked by a shaped pulse, with an inverting buffer that
/// feeds some of the ring back (the decay knob), a transistor that shorts
/// one of the T's two resistors for 6 ms (the attack: 2.6 times as high),
/// and a capacitor that kicks it once more as that lets go and then leaks
/// for a tenth of a second through the transistor's junction, which holds
/// the pitch up a little: the sigh. In the circuit simulated the leak also
/// goes on for as long as the ring is loud, and a long note would stand a
/// quarter tone sharp for a second; three machines recorded are on their
/// note, within a sixteenth of a semitone, 0.15 s in, however long they
/// ring. So the leak is let die away in [`LEAK_TIME`].
///
/// It is reckoned in volts, at [`HOME`]. To play it at another note both its
/// capacitors are turned at once, which plays the same circuit faster or
/// slower: every voltage in it is what it was, so it can be tuned while it
/// rings and only its pitch moves. The feedback is worked out from the
/// seconds asked, at every note. (C43, in series with the decay knob, is
/// taken as a wire: it blocks what is under a tenth of a Hz.)
///
/// What it was doing is still in its capacitors when it is struck again, so
/// no two strokes of a roll are the same.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bridged {
    rate: f32,
    /// The trigger: samples left of it and how high it is; samples left of
    /// the attack.
    trigger: u32,
    height: f32,
    held: u32,
    /// The charge on C40, C39 and the T's two capacitors (V).
    shelf: f32,
    kick: f32,
    x: [f32; 2],
    /// The T's middle a sample ago.
    middle: f32,
    /// How fast it is played against [`HOME`], and what is fed back.
    speed: f32,
    fed: f32,
    attack: f32,
    sigh: f32,
    shelf_by: f32,
    kick_by: f32,
    leak_by: f32,
}

/// What the circuit gives in a sample (V): its output, the same ring a
/// quarter turn on, and the shaped pulse that is in the output (the click).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rung {
    pub out: f32,
    pub quarter: f32,
    pub pulse: f32,
}

impl Bridged {
    /// How high it rings against the pulse that kicks it.
    pub(crate) const RINGS: f32 = 0.92;

    pub(crate) fn new(rate: f32) -> Bridged {
        Bridged {
            rate,
            trigger: 0,
            height: 0.0,
            held: 0,
            shelf: 0.0,
            kick: 0.0,
            x: [0.0; 2],
            middle: 0.0,
            speed: 1.0,
            fed: 0.0,
            attack: 1.0,
            sigh: 0.0,
            leak_by: fall(rate, LEAK_TIME),
            shelf_by: 1.0 - (-1.0 / (SHELF_TIME * rate)).exp(),
            kick_by: 1.0 - (-1.0 / (SIGH_TIME * rate)).exp(),
        }
    }

    /// Strikes it with a pulse of `height` volts (the machine's are 4 to
    /// 14), its attack knocked up by `attack` (0..1) of the circuit's and
    /// sighing `sigh` times as far.
    pub(crate) fn fire(&mut self, height: f32, attack: f32, sigh: f32) {
        self.trigger = ((TRIGGER * self.rate) as u32).max(1);
        self.held = ((HELD * self.rate / self.speed) as u32).max(1);
        self.height = height;
        self.attack = within(attack, 0.0, 1.0);
        self.sigh = within(sigh, 0.0, 2.0);
    }

    /// Tunes it to `hz`, to ring for `seconds` (to -60 dB; as short as it is
    /// with nothing fed back). It may be ringing.
    pub(crate) fn tune(&mut self, hz: f32, seconds: f32) {
        self.speed = within(hz, 10.0, 0.03 * self.rate) / HOME;
        let falls = 6.908 / within(seconds, 0.001, LONGEST) / self.speed;
        self.fed = (2.0 * (BRIDGE - falls)).max(0.0);
    }

    /// Stops it dead: every capacitor empty.
    pub(crate) fn still(&mut self) {
        (self.trigger, self.held) = (0, 0);
        (self.shelf, self.kick, self.x, self.middle) = (0.0, 0.0, [0.0; 2], 0.0);
    }

    /// Ringing already, `volts` high, at the top of nothing: a note come in
    /// on late.
    pub(crate) fn ringing(&mut self, volts: f32) {
        self.still();
        self.x = [-volts * QUARTER, volts * QUARTER];
        self.middle = volts * QUARTER;
    }

    pub(crate) fn run(&mut self) -> Rung {
        let trigger = if self.trigger > 0 {
            self.trigger -= 1;
            self.height
        } else {
            0.0
        };
        let on = self.held > 0;
        self.held = self.held.saturating_sub(1);
        // The pulse shaper: C40 passes the edges, D53 holds the falling one.
        self.shelf += self.shelf_by * (trigger * SHELF - self.shelf);
        self.shelf = fallen(self.shelf.min(trigger + DROP), 1.0);
        let pulse = trigger - self.shelf;
        // The retrigger: C39 charged through D52 while the attack is held,
        // then let down at once and leaking away.
        let supply = if on { SUPPLY } else { 0.0 };
        self.kick = self.kick.max(supply - DROP);
        let again = supply - self.kick;
        self.kick = fallen(self.kick + self.kick_by * again, 1.0);
        // The transistor's leak, at the middle's place half a sample on.
        // (Played faster, the T takes the same kick in less of its time.)
        let kick = pulse / self.speed;
        let [x, y] = self.x;
        let middle = kick + y;
        let half = 1.5 * middle - 0.5 * self.middle;
        self.middle = middle;
        let leak = if on {
            0.0
        } else {
            let under = LEAK_SHARP * (LEAK_FROM - half);
            let pull = if under > 30.0 {
                under
            } else if under < -20.0 {
                0.0
            } else {
                under.exp().ln_1p()
            };
            self.sigh = fallen(self.sigh, self.leak_by);
            self.sigh * LEAK_PULL * pull / LEAK_SHARP
        };
        // The T, by the trapezoid rule (in tune and as long as asked at any
        // rate).
        let ground = if on {
            SLACK + self.attack * (TIGHT - SLACK)
        } else {
            SLACK
        };
        let step = self.speed / self.rate;
        let m = 0.5 * step;
        let (a, b) = (self.fed - BRIDGE, ground + self.fed - BRIDGE);
        let push = (ground + self.fed) * kick - BRIDGE * again - leak;
        let rx = x + m * (a * x + b * y) + step * push;
        let ry = y - m * BRIDGE * (x + y);
        let (c, d) = (1.0 - m * a, 1.0 + m * BRIDGE);
        let whole = c * d + m * m * BRIDGE * b;
        self.x = [
            fallen((rx * d + m * b * ry) / whole, 1.0),
            fallen((c * ry - m * BRIDGE * rx) / whole, 1.0),
        ];
        let [x, y] = self.x;
        Rung {
            out: pulse + x + y,
            quarter: y / QUARTER,
            pulse,
        }
    }
}

/// The volts a stroke's accent stands at (the machine's 4 to 14), and what
/// the voice is turned by afterwards so that it is as loud as the stroke.
pub(crate) fn volts(vel: f32) -> (f32, f32) {
    let height = 4.0 + 10.0 * vel;
    (height, vel / (Bridged::RINGS * height))
}

/// The 808's bass drum: its circuit ([`Bridged`]), the tone knob's low-pass
/// and the output's high-pass.
///
/// Knobs: `tune` Hz, `decay` seconds (to -60 dB), `tone` 0..1 (305 Hz to
/// 7.2 kHz, as the knob is wired), `attack` 0..1 (how far the pulse knocks
/// the pitch up: 1 the machine's), `sigh` (how far its leak holds it up as
/// it starts: 1 the machine's), `drive` 0..1 (into a soft clipper).
#[derive(Clone, Copy, Debug)]
pub struct Kick808 {
    drum: Bridged,
    top: OnePole,
    out: Lag,
    life: Life,
    gain: f32,
    pub tune: f32,
    pub decay: f32,
    pub tone: f32,
    pub attack: f32,
    pub sigh: f32,
    pub drive: f32,
}

impl Kick808 {
    pub fn new(rate: f32, _seed: u32) -> Kick808 {
        let rate = sane(rate);
        Kick808 {
            drum: Bridged::new(rate),
            top: OnePole::new(rate, 700.0),
            out: Lag::new(rate, 3.4),
            life: Life::new(rate),
            gain: 0.0,
            tune: HOME,
            decay: 0.6,
            tone: 0.5,
            attack: 1.0,
            sigh: 1.0,
            drive: 0.2,
        }
    }

    /// Strikes at `vel` 0..1.
    pub fn hit(&mut self, vel: f32) {
        let (height, gain) = volts(unit(vel));
        self.gain = gain;
        self.drum.tune(self.tune, self.decay);
        self.drum.fire(height, self.attack, self.sigh);
        // (R171, 220 ohm, and the 10 k knob beside R172, 10 k, into C45,
        // 0.1 uF.)
        let knob = 10_000.0 * (1.0 - within(self.tone, 0.0, 1.0));
        let ohms = 220.0 + 10_000.0 * knob / (10_000.0 + knob);
        self.top.set(&[1.0e7 / (std::f32::consts::TAU * ohms)]);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let knob = |x: f32| within(x, 0.0, 1.0);
        let y = self.out.hp(self.top.run(self.drum.run().out)) * self.gain;
        let drive = 1.0 + 3.0 * knob(self.drive);
        self.life.hears(soft(y * drive) / soft(drive))
    }
}

/// The 808's tom (and conga): the same bridged T as its kick, higher,
/// knocked up by the pulse and soon back.
///
/// Knobs: `tune` Hz (a low tom 80, a high one 165), `decay` seconds,
/// `attack` 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Tom808 {
    drum: Bridged,
    life: Life,
    gain: f32,
    /// A high tom is mixed a little over a low one.
    level: f32,
    pub tune: f32,
    pub decay: f32,
    pub attack: f32,
}

impl Tom808 {
    pub fn new(rate: f32, _seed: u32) -> Tom808 {
        let rate = sane(rate);
        Tom808 {
            drum: Bridged::new(rate),
            life: Life::new(rate),
            gain: 0.0,
            level: 1.0,
            tune: 120.0,
            decay: 0.4,
            attack: 0.35,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let (height, gain) = volts(unit(vel));
        self.gain = gain;
        self.drum.tune(self.tune, self.decay);
        self.drum.fire(height, self.attack, 0.3);
        self.level = 1.116 * (within(self.tune, 40.0, 400.0) / 85.0).powf(0.293);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let rung = self.drum.run();
        let y = rung.out - 0.8 * rung.pulse;
        self.life.hears(soft(y * self.gain * 1.7) * self.level)
    }
}

/// The 808's snare: two bridged-T shells (the lower at `tune`, 180 Hz,
/// the other at 330) kicked by the pulse, and its snappy: noise, cut
/// one way by a transistor and high-passed (the top of it rounded off),
/// with its own fall. No room.
///
/// Knobs: `tune` Hz, `tone` 0..1 (the lower shell against the higher),
/// `decay` seconds (the lower shell's; the higher goes in a quarter of
/// it), `snappy` 0..1 (the noise against the shells, and how long it
/// lasts).
#[derive(Clone, Copy, Debug)]
pub struct Snare808 {
    rate: f32,
    pulse: Pulse,
    edge: Lag,
    shells: [Svf; 2],
    snap: Fall,
    hiss: Svf,
    air: OnePole,
    noise: White,
    life: Life,
    gain: f32,
    pub tune: f32,
    pub tone: f32,
    pub decay: f32,
    pub snappy: f32,
}

/// The higher shell against the lower (330 Hz over 180).
const SHELLS: f32 = 330.0 / 180.0;

impl Snare808 {
    pub fn new(rate: f32, seed: u32) -> Snare808 {
        let rate = sane(rate);
        Snare808 {
            rate,
            pulse: Pulse::new(rate, 0.0001),
            edge: Lag::new(rate, 10_600.0),
            shells: [Svf::new(rate, 180.0, 10.0); 2],
            snap: Fall::STILL,
            hiss: Svf::new(rate, 1800.0, 1.1),
            air: OnePole::new(rate, 9000.0),
            noise: White::new(seed),
            life: Life::new(rate),
            gain: 0.0,
            tune: 180.0,
            tone: 0.5,
            decay: 0.25,
            snappy: 0.6,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let (height, gain) = accent(unit(vel));
        self.gain = gain;
        self.pulse.fire(height);
        let tune = within(self.tune, 20.0, 0.03 * self.rate);
        let decay = within(self.decay, 0.01, LONGEST);
        let [low, high] = &mut self.shells;
        low.set(&[tune, rings(tune, decay)]);
        high.set(&[tune * SHELLS, rings(tune * SHELLS, 0.25 * decay)]);
        self.hiss.set(&[10.0 * tune, 1.1]);
        // The snappy, which outlasts the higher shell.
        let snappy = within(self.snappy, 0.0, 1.0);
        self.snap = Fall::from(
            self.rate,
            0.2 * height,
            6.9 * decay * (0.16 + 0.08 * snappy),
        );
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let tone = 0.75 * within(self.tone, 0.0, 1.0);
        let snappy = within(self.snappy, 0.0, 1.0);
        let pulse = self.pulse.next();
        // The lower shell hears the pulse's edges, the higher the pulse.
        let edges = self.edge.hp(pulse) * self.rate / 48_000.0 + 0.006 * pulse;
        let leak = 0.1 * snappy * (2.0 - snappy);
        let kicks = [
            (edges, 1.5 + 4.5 * (1.0 - tone) * (1.0 - tone)),
            (0.026 * pulse, 2.0 * tone + 0.15),
        ];
        let mut shell = 0.0;
        for (filter, (kick, level)) in self.shells.iter_mut().zip(kicks) {
            shell += level * (filter.outputs(kick).band + kick * leak);
        }
        let snap = (1.1 * snappy - 0.05).clamp(0.0, 1.0);
        let white = self.noise.sample().max(0.0);
        let hiss = self.air.run(self.hiss.outputs(white).high);
        let y = soft(shell) * (1.0 - snap) + 2.0 * snap * self.snap.next() * hiss;
        self.life.hears(y * self.gain * 0.45)
    }
}

/// The 808's metal: six square waves at pitches that share nothing (its
/// six Schmitt triggers; Hz, as measured on the machine), free-running, so
/// that no two strokes catch them the same way.
const SQUARES: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

#[derive(Clone, Copy, Debug)]
struct Squares {
    phases: [f32; 6],
}

impl Squares {
    fn new(seed: u32) -> Squares {
        let mut noise = White::new(seed);
        Squares {
            phases: std::array::from_fn(|_| 0.5 + 0.5 * noise.sample()),
        }
    }

    /// One sample of as many of them as there are `pitches` (Hz), `tune`
    /// times as high, each so `loud`.
    fn run(&mut self, rate: f32, tune: f32, pitches: &[f32], loud: &[f32]) -> f32 {
        let mut sum = 0.0;
        for ((phase, hz), loud) in self.phases.iter_mut().zip(pitches).zip(loud) {
            let dt = (hz * tune / rate).clamp(0.0, 0.45);
            sum += loud * square(*phase, dt);
            *phase = turned(*phase, dt);
        }
        sum / pitches.len().max(1) as f32
    }
}

/// A level that falls to nothing, and at once when choked.
#[derive(Clone, Copy, Debug)]
struct Fall {
    level: f32,
    fall: f32,
}

impl Fall {
    const STILL: Fall = Fall {
        level: 0.0,
        fall: 1.0,
    };

    /// From `level`, 60 dB down in `seconds`.
    fn from(rate: f32, level: f32, seconds: f32) -> Fall {
        Fall {
            level,
            fall: fall(rate, within(seconds, 0.001, LONGEST) / 6.9),
        }
    }

    fn choke(&mut self, rate: f32) {
        self.fall = self.fall.min(fall(rate, 0.004));
    }

    fn next(&mut self) -> f32 {
        self.level = fallen(self.level, self.fall);
        self.level
    }
}

/// The 808's hi-hat: the six squares through a resonant band-pass, the
/// swinging amplifier and a high-pass. There is no noise in it.
///
/// Knobs: `tune` (1: the machine's), `tone` Hz (where the band sits),
/// `decay` seconds closed, `long` seconds open, `open` (the next stroke
/// rings `long`). [`Hat808::choke`] is the closed hat cutting the open
/// one.
#[derive(Clone, Copy, Debug)]
pub struct Hat808 {
    rate: f32,
    metal: Squares,
    band: Svf,
    high: Svf,
    env: Fall,
    life: Life,
    gain: f32,
    pub tune: f32,
    pub tone: f32,
    pub decay: f32,
    pub long: f32,
    pub open: bool,
}

impl Hat808 {
    pub fn new(rate: f32, seed: u32) -> Hat808 {
        let rate = sane(rate);
        Hat808 {
            rate,
            metal: Squares::new(seed),
            band: Svf::new(rate, 7100.0, 4.5),
            high: Svf::new(rate, 7100.0, 0.5),
            env: Fall::STILL,
            life: Life::new(rate),
            gain: 0.0,
            tune: 1.0,
            tone: 7100.0,
            decay: 0.09,
            long: 0.7,
            open: false,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let (height, gain) = accent(unit(vel));
        self.gain = gain;
        let seconds = if self.open { self.long } else { self.decay };
        self.env = Fall::from(self.rate, 0.16 * height, seconds);
        let tone = within(self.tone, 1000.0, 0.4 * self.rate);
        self.band.set(&[tone, 4.5]);
        self.high.set(&[tone, 0.5]);
        self.life.start();
    }

    pub fn choke(&mut self) {
        self.env.choke(self.rate);
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let metal = self
            .metal
            .run(self.rate, self.tune.max(0.0), &SQUARES, &[1.0; 6]);
        let rung = swing(self.band.outputs(metal).band, self.env.next());
        self.life
            .hears(self.high.outputs(rung).high * self.gain * 1.8)
    }
}

/// The 808's cymbal: the same six squares through two bands, a low one
/// (3.4 kHz) that rings on and a high one (7.1 kHz) that is gone sooner,
/// each through its own swinging amplifier. No noise.
///
/// Knobs: `tune`, `tone` 0..1 (the high band against the low), `decay`
/// seconds (the low band's; the high one's is 0.4 of it).
#[derive(Clone, Copy, Debug)]
pub struct Cymbal808 {
    rate: f32,
    metal: Squares,
    bands: [Svf; 2],
    high: Svf,
    envs: [Fall; 2],
    life: Life,
    gain: f32,
    pub tune: f32,
    pub tone: f32,
    pub decay: f32,
}

impl Cymbal808 {
    pub fn new(rate: f32, seed: u32) -> Cymbal808 {
        let rate = sane(rate);
        Cymbal808 {
            rate,
            metal: Squares::new(seed),
            bands: [Svf::new(rate, 3440.0, 3.0), Svf::new(rate, 7100.0, 3.5)],
            high: Svf::new(rate, 2600.0, 0.6),
            envs: [Fall::STILL; 2],
            life: Life::new(rate),
            gain: 0.0,
            tune: 1.0,
            tone: 0.5,
            decay: 1.4,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let (height, gain) = accent(unit(vel));
        self.gain = gain;
        let tone = within(self.tone, 0.0, 1.0);
        self.envs = [
            Fall::from(self.rate, 0.16 * height * (1.0 - 0.5 * tone), self.decay),
            Fall::from(
                self.rate,
                0.16 * height * (0.5 + 0.5 * tone),
                0.4 * self.decay,
            ),
        ];
        self.life.start();
    }

    pub fn choke(&mut self) {
        for env in &mut self.envs {
            env.choke(self.rate);
        }
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let metal = self
            .metal
            .run(self.rate, self.tune.max(0.0), &SQUARES, &[1.0; 6]);
        let mut rung = 0.0;
        for (band, env) in self.bands.iter_mut().zip(&mut self.envs) {
            rung += swing(band.outputs(metal).band, env.next());
        }
        self.life
            .hears(self.high.outputs(rung).high * self.gain * 1.1)
    }
}

/// The 808's cowbell: two of the squares (540 and 800 Hz) through a
/// band-pass at 2.6 kHz, with a knock that is gone at once and a ring
/// that stays.
///
/// Knobs: `tune`, `decay` seconds; `band` (Hz) where its band-pass is, `upper` how
/// loud the higher square is beside the lower. (The machine's stay as they are however
/// it is tuned. Whoever plays a tune on it moves the band with the note, or every note
/// squeaks at 2.6 kHz; and turns the upper one down, or the tune is a fifth too high.)
#[derive(Clone, Copy, Debug)]
pub struct Cowbell808 {
    rate: f32,
    metal: Squares,
    band: Svf,
    envs: [Fall; 2],
    life: Life,
    pub tune: f32,
    pub decay: f32,
    pub band_hz: f32,
    pub upper: f32,
}

/// The lower of the cowbell's squares (Hz): what a tune on it is.
pub const COWBELL: f32 = SQUARES[4];

impl Cowbell808 {
    pub fn new(rate: f32, seed: u32) -> Cowbell808 {
        let rate = sane(rate);
        Cowbell808 {
            rate,
            metal: Squares::new(seed),
            band: Svf::new(rate, 2640.0, 1.6),
            envs: [Fall::STILL; 2],
            life: Life::new(rate),
            tune: 1.0,
            decay: 0.4,
            band_hz: 2640.0,
            upper: 1.0,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let vel = unit(vel);
        self.envs = [
            Fall::from(self.rate, 0.65 * vel, 0.03),
            Fall::from(self.rate, 0.35 * vel, self.decay),
        ];
        self.banded();
        self.life.start();
    }

    /// Its band is where `band_hz` says, from here on. (A stroke asks for it itself.)
    pub fn banded(&mut self) {
        self.band.tune(within(self.band_hz, 40.0, 12_000.0), 1.6);
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let pair = SQUARES.get(4..).unwrap_or_default();
        let loud = [1.0, within(self.upper, 0.0, 1.0)];
        let metal = self.metal.run(self.rate, self.tune.max(0.0), pair, &loud);
        let [knock, ring] = &mut self.envs;
        let level = knock.next() + ring.next();
        self.life.hears(self.band.outputs(metal).band * level * 0.9)
    }
}

/// Hands clapping: a few bursts of noise a hundredth of a second apart
/// (the hands do not land together), then one that rings on, all through
/// one band.
#[derive(Clone, Copy, Debug)]
struct Claps {
    rate: f32,
    noise: White,
    band: Svf,
    env: Fall,
    /// Bursts still to come, and samples until the next.
    left: u32,
    wait: u32,
}

impl Claps {
    fn new(rate: f32, seed: u32) -> Claps {
        Claps {
            rate,
            noise: White::new(seed),
            band: Svf::new(rate, 1200.0, 2.0),
            env: Fall::STILL,
            left: 0,
            wait: 0,
        }
    }

    /// `bursts` of them, the tail counted, through a band at `hz` as
    /// sharp as `q`.
    fn fire(&mut self, bursts: u32, hz: f32, q: f32) {
        self.left = bursts;
        self.wait = 0;
        self.band.set(&[within(hz, 100.0, 0.4 * self.rate), q]);
    }

    /// One sample: the bursts each gone in about their `gap`, the last
    /// ringing `tail` seconds.
    fn run(&mut self, gap: f32, tail: f32) -> f32 {
        if self.left > 0 {
            if self.wait == 0 {
                self.left -= 1;
                self.wait = (gap * self.rate) as u32;
                let seconds = if self.left > 0 { 2.5 * gap } else { tail };
                self.env = Fall::from(self.rate, 1.0, seconds);
            }
            self.wait = self.wait.saturating_sub(1);
        }
        self.band
            .outputs(self.noise.sample() * self.env.next())
            .band
    }
}

/// The 808's hand clap: three bursts of noise 10 ms apart and a tail,
/// through a band-pass at 1.2 kHz.
///
/// Knobs: `tone` Hz, `decay` seconds (the tail's).
#[derive(Clone, Copy, Debug)]
pub struct Clap808 {
    claps: Claps,
    life: Life,
    vel: f32,
    pub tone: f32,
    pub decay: f32,
}

impl Clap808 {
    pub fn new(rate: f32, seed: u32) -> Clap808 {
        let rate = sane(rate);
        Clap808 {
            claps: Claps::new(rate, seed),
            life: Life::new(rate),
            vel: 0.0,
            tone: 1200.0,
            decay: 0.35,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.hit_tuned(vel, 1.0);
    }

    /// Struck at `vel`, its claps' band `ratio` times its tone (held to an
    /// eighth to eight times).
    pub fn hit_tuned(&mut self, vel: f32, ratio: f32) {
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.125, 8.0)
        } else {
            1.0
        };
        self.vel = unit(vel);
        self.claps.fire(4, self.tone * ratio, 2.0);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let y = self.claps.run(0.01, self.decay);
        self.life.hears(soft(y * self.vel * 1.4))
    }
}

/// The 909's drum: an oscillator (a triangle rounded off into nearly a
/// sine) that starts high above its note and is swept down onto it, with
/// its own fall.
#[derive(Clone, Copy, Debug)]
struct Swept {
    rate: f32,
    phase: f32,
    sweep: Fall,
    env: Fall,
}

impl Swept {
    fn new(rate: f32) -> Swept {
        Swept {
            rate,
            phase: 0.0,
            sweep: Fall::STILL,
            env: Fall::STILL,
        }
    }

    /// Starts it: the sweep over (to a thousandth) in `sweep` seconds,
    /// the drum in `decay`.
    fn fire(&mut self, sweep: f32, decay: f32) {
        self.phase = 0.25;
        self.sweep = Fall::from(self.rate, 1.0, sweep);
        self.env = Fall::from(self.rate, 1.0, decay);
    }

    /// One sample at `hz`, starting `depth` times that above it.
    fn run(&mut self, hz: f32, depth: f32) -> f32 {
        let dt = (hz * (1.0 + depth * self.sweep.next()) / self.rate).clamp(0.0, 0.45);
        // (The triangle starts at its top a quarter turn in: from zero.)
        let y = soft(1.5 * triangle(self.phase, dt)) / soft(1.5);
        self.phase = turned(self.phase, dt);
        y * self.env.next()
    }
}

/// A short knock of noise under `hz`: a beater, a stick.
#[derive(Clone, Copy, Debug)]
struct Knock {
    noise: White,
    tone: OnePole,
    env: Fall,
}

impl Knock {
    fn new(rate: f32, seed: u32, hz: f32) -> Knock {
        Knock {
            noise: White::new(seed),
            tone: OnePole::new(rate, hz),
            env: Fall::STILL,
        }
    }

    fn run(&mut self) -> f32 {
        self.tone.run(self.noise.sample()) * self.env.next()
    }
}

/// The 909's bass drum: the swept oscillator (far above its note for a
/// few ms: the punch), the beater's knock, and a little overdrive.
///
/// Knobs: `tune` Hz, `decay` seconds, `punch` 0..1 (how far above the
/// note it starts), `click` 0..1, `drive` 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Kick909 {
    rate: f32,
    body: Swept,
    knock: Knock,
    life: Life,
    vel: f32,
    pub tune: f32,
    pub decay: f32,
    pub punch: f32,
    pub click: f32,
    pub drive: f32,
}

impl Kick909 {
    pub fn new(rate: f32, seed: u32) -> Kick909 {
        let rate = sane(rate);
        Kick909 {
            rate,
            body: Swept::new(rate),
            knock: Knock::new(rate, seed, 6000.0),
            life: Life::new(rate),
            vel: 0.0,
            tune: 55.0,
            decay: 0.45,
            punch: 0.7,
            click: 0.5,
            drive: 0.3,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.vel = unit(vel);
        self.body.fire(0.09, self.decay);
        self.knock.env = Fall::from(self.rate, self.vel, 0.012);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let knob = |x: f32| within(x, 0.0, 1.0);
        // A harder stroke starts further up.
        let depth = 6.0 * knob(self.punch) * (0.5 + 0.5 * self.vel);
        let body = self.body.run(within(self.tune, 10.0, 1000.0), depth) * self.vel;
        let drive = 1.0 + 2.0 * knob(self.drive);
        let y = soft(body * drive) / soft(drive) + self.knock.run() * knob(self.click);
        self.life.hears(y * 0.8)
    }
}

/// The 909's tom: the swept oscillator, higher and swept less far, with a
/// stick's knock.
///
/// Knobs: `tune` Hz, `decay` seconds.
#[derive(Clone, Copy, Debug)]
pub struct Tom909 {
    rate: f32,
    body: Swept,
    knock: Knock,
    life: Life,
    vel: f32,
    pub tune: f32,
    pub decay: f32,
}

impl Tom909 {
    pub fn new(rate: f32, seed: u32) -> Tom909 {
        let rate = sane(rate);
        Tom909 {
            rate,
            body: Swept::new(rate),
            knock: Knock::new(rate, seed, 3000.0),
            life: Life::new(rate),
            vel: 0.0,
            tune: 130.0,
            decay: 0.4,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.vel = unit(vel);
        self.body.fire(0.12, self.decay);
        self.knock.env = Fall::from(self.rate, 0.3 * self.vel, 0.02);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let depth = 0.9 * (0.5 + 0.5 * self.vel);
        let body = self.body.run(within(self.tune, 10.0, 2000.0), depth) * self.vel;
        self.life
            .hears((soft(1.3 * body) / soft(1.3) + self.knock.run()) * 0.9)
    }
}

/// The 909's snare: two swept oscillators a little apart for the body,
/// and noise for the wires, part of it dull and with the body, part of it
/// bright and on its own fall (the snappy). Dry: the gated room the
/// records put it in is no part of the drum.
///
/// Knobs: `tune` Hz, `tone` 0..1 (how long the noise lasts), `snappy`
/// 0..1 (the noise against the body).
#[derive(Clone, Copy, Debug)]
pub struct Snare909 {
    rate: f32,
    bodies: [Swept; 2],
    noise: White,
    dull: OnePole,
    bright: Svf,
    envs: [Fall; 2],
    life: Life,
    vel: f32,
    pub tune: f32,
    pub tone: f32,
    pub snappy: f32,
}

impl Snare909 {
    pub fn new(rate: f32, seed: u32) -> Snare909 {
        let rate = sane(rate);
        Snare909 {
            rate,
            bodies: [Swept::new(rate); 2],
            noise: White::new(seed),
            dull: OnePole::new(rate, 7000.0),
            bright: Svf::new(rate, 2800.0, 0.8),
            envs: [Fall::STILL; 2],
            life: Life::new(rate),
            vel: 0.0,
            tune: 185.0,
            tone: 0.5,
            snappy: 0.6,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.vel = unit(vel);
        let [low, high] = &mut self.bodies;
        low.fire(0.03, 0.16);
        high.fire(0.03, 0.09);
        let lasts = 0.12 + 0.1 * within(self.tone, 0.0, 1.0);
        self.envs = [
            Fall::from(self.rate, 1.0, 0.7 * lasts),
            Fall::from(self.rate, 1.0, lasts),
        ];
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let tune = within(self.tune, 20.0, 2000.0);
        let snappy = within(self.snappy, 0.0, 1.0);
        let [low, high] = &mut self.bodies;
        let body = 0.6 * low.run(tune, 0.6) + 0.4 * high.run(1.62 * tune, 0.6);
        let white = self.noise.sample();
        let [with, alone] = &mut self.envs;
        let wires = 0.35 * self.dull.run(white) * with.next()
            + 0.9 * self.bright.outputs(white).high * alone.next();
        let y = body * (1.0 - 0.4 * snappy) + wires * snappy;
        self.life.hears(soft(1.4 * y * self.vel) * 0.7)
    }
}

/// The 909's hand clap: four bursts, closer together than the 808's,
/// through a sharper band, and a short dry tail.
///
/// Knobs: `tone` Hz, `decay` seconds.
#[derive(Clone, Copy, Debug)]
pub struct Clap909 {
    claps: Claps,
    life: Life,
    vel: f32,
    pub tone: f32,
    pub decay: f32,
}

impl Clap909 {
    pub fn new(rate: f32, seed: u32) -> Clap909 {
        let rate = sane(rate);
        Clap909 {
            claps: Claps::new(rate, seed),
            life: Life::new(rate),
            vel: 0.0,
            tone: 1100.0,
            decay: 0.22,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.hit_tuned(vel, 1.0);
    }

    /// Struck at `vel`, its claps' band `ratio` times its tone (held to an
    /// eighth to eight times).
    pub fn hit_tuned(&mut self, vel: f32, ratio: f32) {
        let ratio = if ratio.is_finite() {
            ratio.clamp(0.125, 8.0)
        } else {
            1.0
        };
        self.vel = unit(vel);
        self.claps.fire(5, self.tone * ratio, 3.0);
        self.life.start();
    }

    pub fn done(&self) -> bool {
        self.life.done()
    }

    pub fn run(&mut self) -> f32 {
        if self.done() {
            return 0.0;
        }
        let y = self.claps.run(0.007, self.decay);
        self.life.hears(soft(2.6 * y * self.vel) * 0.9)
    }
}

/// The 909's metal, built and not sampled: three square waves (Hz, the
/// first of each pair) each multiplied by a saw far above it (the
/// second), which lays a dense, even field of partials through the top:
/// Plaits' ring-modulated noise.
const PAIRS: [(f32, f32); 3] = [(200.0, 7530.0), (510.0, 8075.0), (730.0, 10_500.0)];

/// A 909 cymbal: the pairs, high-passed (higher for a harder stroke: it
/// is brighter, not only louder), a narrow ring on top, and a fall that
/// is fast at first and slower once it is half gone.
#[derive(Clone, Copy, Debug)]
struct Metal909 {
    rate: f32,
    phases: [(f32, f32); 3],
    high: Svf,
    ring: Svf,
    env: Fall,
    slow: f32,
    life: Life,
    vel: f32,
}

impl Metal909 {
    fn new(rate: f32, seed: u32) -> Metal909 {
        let mut noise = White::new(seed);
        Metal909 {
            rate,
            phases: std::array::from_fn(|_| {
                (0.5 + 0.5 * noise.sample(), 0.5 + 0.5 * noise.sample())
            }),
            high: Svf::new(rate, 6000.0, 1.2),
            ring: Svf::new(rate, 9000.0, 5.0),
            env: Fall::STILL,
            slow: 1.0,
            life: Life::new(rate),
            vel: 0.0,
        }
    }

    /// Strikes it: cut below `cut` Hz (and up to half as high again for
    /// a full stroke), ringing at `ring` Hz, for `seconds`.
    fn hit(&mut self, vel: f32, cut: f32, ring: f32, seconds: f32) {
        self.vel = unit(vel);
        let top = 0.4 * self.rate;
        let cut = cut * (1.0 + 0.5 * self.vel);
        self.high.set(&[within(cut, 100.0, top), 1.2]);
        self.ring.set(&[within(ring, 100.0, top), 5.0]);
        self.env = Fall::from(self.rate, 1.0, 0.6 * seconds);
        self.slow = fall(self.rate, within(seconds, 0.001, LONGEST) / 6.9);
        self.life.start();
    }

    fn choke(&mut self) {
        self.env.choke(self.rate);
        self.slow = self.env.fall;
    }

    fn run(&mut self, tune: f32) -> f32 {
        if self.life.done() {
            return 0.0;
        }
        let mut metal = 0.0;
        for ((a, b), (low, high)) in self.phases.iter_mut().zip(PAIRS) {
            let (da, db) = (
                (low * tune / self.rate).clamp(0.0, 0.45),
                (high * tune / self.rate).clamp(0.0, 0.45),
            );
            metal += square(*a, da) * saw(*b, db);
            (*a, *b) = (turned(*a, da), turned(*b, db));
        }
        let cut = self.high.outputs(metal / 3.0).high;
        let rung = self.ring.outputs(cut).band;
        if self.env.level < 0.5 {
            self.env.fall = self.env.fall.max(self.slow);
        }
        let y = (cut + 0.25 * self.vel * rung) * self.env.next() * self.vel;
        self.life.hears(y * 0.8)
    }
}

/// The 909's hi-hat.
///
/// Knobs: `tune` (1: as built), `decay` seconds closed, `long` seconds
/// open, `open` (the next stroke rings `long`). [`Hat909::choke`] is the
/// closed hat cutting the open one.
#[derive(Clone, Copy, Debug)]
pub struct Hat909 {
    metal: Metal909,
    pub tune: f32,
    pub decay: f32,
    pub long: f32,
    pub open: bool,
}

impl Hat909 {
    pub fn new(rate: f32, seed: u32) -> Hat909 {
        Hat909 {
            metal: Metal909::new(sane(rate), seed),
            tune: 1.0,
            decay: 0.08,
            long: 0.55,
            open: false,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        let seconds = if self.open { self.long } else { self.decay };
        self.metal.hit(vel, 6000.0, 9500.0, seconds);
    }

    pub fn choke(&mut self) {
        self.metal.choke();
    }

    pub fn done(&self) -> bool {
        self.metal.life.done()
    }

    pub fn run(&mut self) -> f32 {
        self.metal.run(self.tune.max(0.0))
    }
}

/// The 909's ride: the same metal, lower, with more of its ring (the
/// stick's ping) and a long fall.
///
/// Knobs: `tune`, `decay` seconds.
#[derive(Clone, Copy, Debug)]
pub struct Ride909 {
    metal: Metal909,
    pub tune: f32,
    pub decay: f32,
}

impl Ride909 {
    pub fn new(rate: f32, seed: u32) -> Ride909 {
        Ride909 {
            metal: Metal909::new(sane(rate), seed),
            tune: 0.8,
            decay: 2.2,
        }
    }

    pub fn hit(&mut self, vel: f32) {
        self.metal.hit(vel, 3200.0, 5600.0, self.decay);
    }

    pub fn choke(&mut self) {
        self.metal.choke();
    }

    pub fn done(&self) -> bool {
        self.metal.life.done()
    }

    pub fn run(&mut self) -> f32 {
        self.metal.run(self.tune.max(0.0))
    }
}
