//! A kick and a sub that share the bottom of a mix without fighting over
//! it.
//!
//! A kick drum's tail and a sub bass are two tones on one note. Left to
//! themselves they meet at whatever phase their strokes happen to give:
//! in step they boom (6 dB over either), against each other they cancel,
//! and from stroke to stroke the low end wanders between the two. A
//! producer cures it by ear, and what he does is here, each a small block
//! that works alone:
//!
//! - the ear: a [`Listener`] reads the level of each of the pair and of
//!   their sum in the band where they overlap ([`BAND`]), and so what the
//!   sum loses ([`Reading`]); a [`Lock`] reads one tone's level and phase
//!   against a note;
//! - a sub struck where the kick's tail is ([`start_phase`],
//!   [`start_delay`], [`Lock::start`]), from what is known of the kick's
//!   sweep ([`Sweep`]) or from what a lock hears of it;
//! - a [`Duck`]: the sub pulled down under the kick's body by a sidechain,
//!   and let back as the body falls;
//! - a [`Split`]: the kick keeps what is over a [`Crossover`] and the sub
//!   what is under it, while both sound;
//! - a [`Yield`]: the quieter of the two gives way, and only while the
//!   two together are less than the louder alone;
//! - the kick's tuning read against the bar's note ([`Tuner`], and
//!   [`Sweep::cents`] for a sweep that is known).
//!
//! [`LowEnd`] is the pair's place on a desk: the kick on one side, the sub
//! on the other, one [`Cure`] chosen, and its ear on what comes out.
//!
//! What no gain on the sub can do: a kick that falls from over the sub to
//! under it, exactly against it, passes through the level where the two
//! are equal and their sum is nothing. A duck makes that moment short and
//! puts it in the kick's tail; only a sub in step with the kick (the
//! start) or a kick with no bottom of its own (the split) has no such
//! moment.

use crate::combine::{Delayed, Dry};
use crate::filter::Biquad;
use crate::part::{Part, Table};
use std::f64::consts::TAU;

/// The band a kick's tail and a sub share (Hz): what is read of the pair
/// is read here.
pub const BAND: (f32, f32) = (30.0, 120.0);

/// The Q of a second-order Butterworth section.
const BUTTER: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The largest sample heard (some 80 dB over full scale): a wilder one is
/// held to it, and one that is no number is silence.
const LOUDEST: f32 = 1.0e4;
/// The power under which a follower is let go to exact silence.
const GONE: f64 = 1.0e-30;
/// The least ratio of powers a reading tells apart: no loss reads under
/// -120 dB.
const LEAST: f64 = 1.0e-12;

/// A sample as it is heard: finite and no louder than [`LOUDEST`].
fn clean(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-LOUDEST, LOUDEST)
    } else {
        0.0
    }
}

/// The step a one-pole follower takes each sample to go 63% of the way in
/// `seconds`.
fn pole(rate: f32, seconds: f32) -> f64 {
    let seconds = if seconds.is_finite() {
        seconds.max(1.0e-5)
    } else {
        1.0e-5
    };
    1.0 - (-1.0 / (f64::from(seconds) * f64::from(rate))).exp()
}

/// A ratio of powers in dB, no lower than -120.
fn db(ratio: f64) -> f32 {
    (10.0 * ratio.max(LEAST).log10()) as f32
}

/// The overlap band of one signal: a second-order Butterworth high-pass
/// at the band's foot and low-pass at its top. The kick and the sub pass
/// the same filters, so what is between them in phase is kept.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    foot: Biquad,
    top: Biquad,
}

impl Band {
    pub fn new(rate: f32) -> Band {
        let rate = crate::rate(rate);
        Band {
            foot: Biquad::highpass(rate, BAND.0, BUTTER),
            top: Biquad::lowpass(rate, BAND.1, BUTTER),
        }
    }

    /// What of `x` lies in the band.
    pub fn run(&mut self, x: f32) -> f32 {
        self.top.run(self.foot.run(clean(x)))
    }

    pub fn reset(&mut self) {
        self.foot.reset();
        self.top.reset();
    }

    pub fn quiet(&self) -> bool {
        self.foot.quiet() && self.top.quiet()
    }
}

/// A running mean of a signal's power, smooth enough that a low tone's
/// own swing does not show in it: the square through two one-pole
/// followers.
#[derive(Clone, Copy, Debug)]
struct Level {
    c: f64,
    a: f64,
    b: f64,
}

impl Level {
    fn new(rate: f32, seconds: f32) -> Level {
        Level {
            c: pole(rate, seconds),
            a: 0.0,
            b: 0.0,
        }
    }

    /// The mean power after `x`.
    fn hear(&mut self, x: f32) -> f64 {
        let p = f64::from(x) * f64::from(x);
        self.a += self.c * (p - self.a);
        self.b += self.c * (self.a - self.b);
        if self.a < GONE && self.b < GONE {
            (self.a, self.b) = (0.0, 0.0);
        }
        self.b
    }

    fn reset(&mut self) {
        (self.a, self.b) = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.a == 0.0 && self.b == 0.0
    }
}

/// A running mean of a signal that goes both ways (the product of two
/// others): two one-pole followers, as a [`Level`]'s.
#[derive(Clone, Copy, Debug)]
struct Mean {
    c: f64,
    a: f64,
    b: f64,
}

impl Mean {
    fn new(rate: f32, seconds: f32) -> Mean {
        Mean {
            c: pole(rate, seconds),
            a: 0.0,
            b: 0.0,
        }
    }

    /// The mean after `x`.
    fn hear(&mut self, x: f64) -> f64 {
        self.a += self.c * (x - self.a);
        self.b += self.c * (self.a - self.b);
        if self.a.abs() < GONE && self.b.abs() < GONE {
            (self.a, self.b) = (0.0, 0.0);
        }
        self.b
    }

    fn reset(&mut self) {
        (self.a, self.b) = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.a == 0.0 && self.b == 0.0
    }
}

/// What a [`Listener`] reads of a kick and a sub: the mean power of each
/// in the band, and of their sum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub kick: f64,
    pub sub: f64,
    pub both: f64,
}

impl Reading {
    /// Whether both sound (each over -100 dB): where one is silent nothing
    /// is lost and nothing is between them.
    pub fn paired(&self) -> bool {
        self.kick > 1.0e-10 && self.sub > 1.0e-10
    }

    /// The sum against the two powers added (dB): 0 for two sounds that
    /// have nothing to do with each other or stand a quarter turn apart,
    /// +3 for two equal ones in step, without bound under 0 (read to -120)
    /// for two equal ones against each other. 0 where one is silent.
    pub fn over_powers(&self) -> f32 {
        if self.paired() {
            db(self.both / (self.kick + self.sub))
        } else {
            0.0
        }
    }

    /// The sum against what the two would give in step (dB): 0 in step,
    /// under it by what their phase loses. 0 where one is silent.
    pub fn under_step(&self) -> f32 {
        if self.paired() {
            let most = self.kick.sqrt() + self.sub.sqrt();
            db(self.both / (most * most))
        } else {
            0.0
        }
    }

    /// The sum against the louder of the two alone (dB): over 0 where the
    /// other adds to it, under where it takes away.
    pub fn over_louder(&self) -> f32 {
        if self.paired() {
            db(self.both / self.kick.max(self.sub))
        } else {
            0.0
        }
    }

    /// How far apart the two are in phase, in turns: 0 in step, a quarter
    /// where they neither add nor take away, a half against each other.
    /// (Which of the two leads is not read here: a [`Lock`] on each tells.)
    pub fn apart(&self) -> f32 {
        if !self.paired() {
            return 0.0;
        }
        let cos = (self.both - self.kick - self.sub) / (2.0 * (self.kick * self.sub).sqrt());
        (cos.clamp(-1.0, 1.0).acos() / TAU) as f32
    }
}

/// The ear on the pair: from the kick's and the sub's signals, the running
/// power of each and of their sum in [`BAND`], over a window some
/// twentieth of a second long (set by [`Listener::window`]).
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    rate: f32,
    kick: Band,
    sub: Band,
    c: f64,
    read: Reading,
}

impl Listener {
    /// Seconds its window is (a one-pole time constant) as it is made.
    pub const WINDOW: f32 = 0.05;

    pub fn new(rate: f32) -> Listener {
        let rate = crate::rate(rate);
        Listener {
            rate,
            kick: Band::new(rate),
            sub: Band::new(rate),
            c: pole(rate, Listener::WINDOW),
            read: Reading {
                kick: 0.0,
                sub: 0.0,
                both: 0.0,
            },
        }
    }

    /// Reads over `seconds` from here on (a one-pole time constant).
    pub fn window(&mut self, seconds: f32) {
        self.c = pole(self.rate, seconds);
    }

    /// One sample of each heard.
    pub fn hear(&mut self, kick: f32, sub: f32) {
        let k = f64::from(self.kick.run(kick));
        let s = f64::from(self.sub.run(sub));
        let c = self.c;
        let r = &mut self.read;
        r.kick += c * (k * k - r.kick);
        r.sub += c * (s * s - r.sub);
        r.both += c * ((k + s) * (k + s) - r.both);
        if r.kick < GONE && r.sub < GONE && r.both < GONE {
            (r.kick, r.sub, r.both) = (0.0, 0.0, 0.0);
        }
    }

    /// What it reads now.
    pub fn reading(&self) -> Reading {
        self.read
    }

    pub fn reset(&mut self) {
        self.kick.reset();
        self.sub.reset();
        (self.read.kick, self.read.sub, self.read.both) = (0.0, 0.0, 0.0);
    }

    pub fn quiet(&self) -> bool {
        let r = &self.read;
        self.kick.quiet() && self.sub.quiet() && r.kick == 0.0 && r.sub == 0.0 && r.both == 0.0
    }
}

/// A sine that sweeps onto its note, as a kick's body does and an 808's
/// hum: from `high` Hz it falls to `land` Hz with time constant `tau`
/// seconds, having started at `turn` turns of phase. Its frequency `t`
/// seconds in is `land + (high - land) e^(-t/tau)` and its phase the
/// integral of that, both closed forms; so where its tail stands is known
/// the moment it is struck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub high: f32,
    pub land: f32,
    pub tau: f32,
    pub turn: f32,
}

impl Sweep {
    /// A tone that does not sweep: `hz` from its start, from phase 0.
    pub fn held(hz: f32) -> Sweep {
        Sweep {
            high: hz,
            land: hz,
            tau: 0.01,
            turn: 0.0,
        }
    }

    /// Its note (Hz), how far over it the sweep starts (Hz) and the
    /// sweep's time constant (s).
    fn parts(&self) -> (f64, f64, f64) {
        let land = f64::from(self.land);
        (
            land,
            f64::from(self.high) - land,
            f64::from(self.tau).max(1.0e-6),
        )
    }

    /// Its frequency (Hz) `t` seconds in.
    pub fn hz(&self, t: f64) -> f64 {
        let (land, over, tau) = self.parts();
        land + over * (-t.max(0.0) / tau).exp()
    }

    /// Its phase `t` seconds in, in turns from its start, not wrapped.
    pub fn turns(&self, t: f64) -> f64 {
        let (land, over, tau) = self.parts();
        let t = t.max(0.0);
        f64::from(self.turn) + land * t + over * tau * (1.0 - (-t / tau).exp())
    }

    /// Its phase `t` seconds in, 0..1 turns: it sounds `sin` of that many
    /// turns.
    pub fn phase(&self, t: f64) -> f64 {
        self.turns(t).rem_euclid(1.0)
    }

    /// Its sample `t` seconds in, at full level.
    pub fn sample(&self, t: f64) -> f32 {
        (self.phase(t) * TAU).sin() as f32
    }

    /// The turns its sweep leaves it ahead of a tone held at `land` from
    /// phase 0 at the same start: once it has landed it sounds `sin` of
    /// `land * t + settled()` turns.
    pub fn settled(&self) -> f64 {
        let (_, over, tau) = self.parts();
        f64::from(self.turn) + over * tau
    }

    /// How far it is from its note `t` seconds in, in cents (sharp is
    /// over 0).
    pub fn cents(&self, t: f64) -> f64 {
        1200.0 * (self.hz(t) / f64::from(self.land).max(1.0e-6)).log2()
    }

    /// Seconds until it is within `cents` of its note for good (0 for one
    /// that starts there).
    pub fn within(&self, cents: f64) -> f64 {
        let (land, over, tau) = self.parts();
        let near = land * ((cents.abs().max(1.0e-3) / 1200.0).exp2() - 1.0);
        if over.abs() <= near {
            0.0
        } else {
            tau * (over.abs() / near).ln()
        }
    }
}

/// The phase (turns, 0..1) a sub should start at to add to a kick's tail:
/// `kick` was struck `age` seconds before the sub is, and `sub` is the
/// sub's own sweep (its `turn` is not read: it is what is asked for). Once
/// both have landed the two sound the same phase. The rule is for a sub on
/// the kick's note; an octave off there is no phase the two keep.
///
/// Both tails are `sin` of `land * t + c` turns: the kick's `c` is what
/// its sweep left it ahead and the turns of `age`; the sub's is its start
/// and what its own sweep leaves it ahead. The start that makes them equal
/// is the one given.
pub fn start_phase(kick: &Sweep, age: f64, sub: &Sweep) -> f32 {
    let ahead = sub.settled() - f64::from(sub.turn);
    (f64::from(kick.land) * age.max(0.0) + kick.settled() - ahead).rem_euclid(1.0) as f32
}

/// The same cure for a sub whose starting phase cannot be chosen: the
/// seconds to hold its stroke back (less than one swing of its note) so
/// that, starting at its own `sub.turn`, it lands in step with the kick
/// struck `age` seconds before.
pub fn start_delay(kick: &Sweep, age: f64, sub: &Sweep) -> f64 {
    let land = f64::from(kick.land).max(1.0e-6);
    (sub.settled() - kick.settled() - land * age.max(0.0)).rem_euclid(1.0) / land
}

/// A lock on one tone near a note. The signal is turned against a sine
/// and a cosine at the note and the two products smoothed over a swing of
/// the note or two (a lock-in amplifier), which leaves the tone's level
/// and how far its phase stands from the note's own; how fast that phase
/// turns is how far the tone is off the note.
///
/// It is for a tone that holds (a kick's tail once landed, a sub): while
/// a tone falls away its smoothing still holds what the tone was, and its
/// reading of the distance from the note runs short. A [`Tuner`] reads a
/// falling tail's tuning.
#[derive(Clone, Copy, Debug)]
pub struct Lock {
    rate: f64,
    hz: f64,
    /// The note's own phase at the next sample (turns).
    turn: f64,
    /// The smoothing's step and its time constant (s).
    c: f64,
    tc: f64,
    /// The two products, each smoothed twice.
    i: [f64; 2],
    q: [f64; 2],
    /// The smoothed pair one sample ago.
    was: (f64, f64),
    /// How the pair turned from one sample to the next, summed as it
    /// fades: its angle is the tone's distance from the note.
    spin: (f64, f64),
    spin_c: f64,
    /// The loudest the tone has lately been (power), fading.
    top: f64,
    top_c: f64,
}

impl Lock {
    /// The swings of the note each smoothing is long.
    const SWINGS: f64 = 1.0;
    /// Seconds its tuning is read over.
    const TUNING: f32 = 0.03;
    /// How far under its loudest the tone is still read (power): 30 dB.
    const HEARD: f64 = 1.0e-3;

    /// A lock on the note `hz` (held to 10 Hz .. a fifth of the rate).
    pub fn new(rate: f32, hz: f32) -> Lock {
        let rate = crate::rate(rate);
        let mut lock = Lock {
            rate: f64::from(rate),
            hz: 0.0,
            turn: 0.0,
            c: 0.0,
            tc: 0.0,
            i: [0.0; 2],
            q: [0.0; 2],
            was: (0.0, 0.0),
            spin: (0.0, 0.0),
            spin_c: pole(rate, Lock::TUNING),
            top: 0.0,
            top_c: pole(rate, 0.5),
        };
        lock.tune(hz);
        lock
    }

    /// Locks on another note: what it read of the last is let go.
    pub fn tune(&mut self, hz: f32) {
        let hz = if hz.is_finite() { hz } else { 55.0 };
        self.hz = f64::from(hz).clamp(10.0, (0.2 * self.rate).max(10.0));
        self.tc = Lock::SWINGS / self.hz;
        self.c = 1.0 - (-1.0 / (self.tc * self.rate)).exp();
        self.reset();
    }

    /// The note it is locked on (Hz).
    pub fn note(&self) -> f64 {
        self.hz
    }

    /// One sample heard.
    pub fn hear(&mut self, x: f32) {
        let x = 2.0 * f64::from(clean(x));
        let (sin, cos) = (self.turn * TAU).sin_cos();
        let c = self.c;
        let [i1, i2] = &mut self.i;
        *i1 += c * (x * sin - *i1);
        *i2 += c * (*i1 - *i2);
        let i = *i2;
        let [q1, q2] = &mut self.q;
        *q1 += c * (x * cos - *q1);
        *q2 += c * (*q1 - *q2);
        let q = *q2;
        let power = i * i + q * q;
        self.top = power.max(self.top * (1.0 - self.top_c));
        if self.top < GONE {
            self.top = 0.0;
        }
        if power > Lock::HEARD * self.top && power > LEAST {
            let (wi, wq) = self.was;
            let turned = (i * wi + q * wq, q * wi - i * wq);
            self.spin.0 += self.spin_c * (turned.0 - self.spin.0);
            self.spin.1 += self.spin_c * (turned.1 - self.spin.1);
        }
        self.was = (i, q);
        self.turn = (self.turn + self.hz / self.rate).fract();
    }

    /// How far a held tone is from the note (Hz, sharp over 0).
    pub fn off(&self) -> f64 {
        if self.spin.0 == 0.0 && self.spin.1 == 0.0 {
            0.0
        } else {
            self.spin.1.atan2(self.spin.0) * self.rate / TAU
        }
    }

    /// What the smoothing does to a tone as far off the note as this one
    /// is: the angle it lags by (radians) and how much of it is left.
    fn lag(&self) -> (f64, f64) {
        let x = TAU * self.off() * self.tc;
        (2.0 * x.atan(), 1.0 / (1.0 + x * x))
    }

    /// The tone's level now: the height of its sine.
    pub fn level(&self) -> f32 {
        let (i, q) = self.was;
        ((i * i + q * q).sqrt() / self.lag().1) as f32
    }

    /// The tone's phase at the next sample (turns, 0..1): it sounds
    /// `level() * sin` of that many turns there.
    pub fn phase(&self) -> f32 {
        let (i, q) = self.was;
        if i == 0.0 && q == 0.0 {
            return 0.0;
        }
        let from_note = (q.atan2(i) + self.lag().0) / TAU;
        (self.turn + from_note + self.off() / self.rate).rem_euclid(1.0) as f32
    }

    /// The phase (turns) a sub struck at the next sample should start at
    /// to add to the tone this lock hears (a kick's tail, landed): what
    /// [`start_phase`] gives, from the ear instead of the kick's sweep.
    pub fn start(&self, sub: &Sweep) -> f32 {
        let ahead = sub.settled() - f64::from(sub.turn);
        (f64::from(self.phase()) - ahead).rem_euclid(1.0) as f32
    }

    /// Forgets what it heard; the note's own phase starts again.
    pub fn reset(&mut self) {
        self.turn = 0.0;
        (self.i, self.q) = ([0.0; 2], [0.0; 2]);
        (self.was, self.spin, self.top) = ((0.0, 0.0), (0.0, 0.0), 0.0);
    }
}

/// A tuner for a kick's tail: where it is against a note, in cents. It
/// times the swings of the signal in [`BAND`], from each upward crossing
/// of zero to the next (placed between samples), and reads the last two
/// or so. A tone that falls away crosses zero where it did at full level,
/// and so does one driven into a square, so the reading is the tail's
/// own; and it is of what is loud: under 30 dB from the loudest the tail
/// has lately been the last reading is kept, so after a kick has gone its
/// reading is of where its tail was as it went.
#[derive(Clone, Copy, Debug)]
pub struct Tuner {
    rate: f64,
    band: Band,
    level: Level,
    /// The loudest the tail has lately been (power), fading.
    top: f64,
    top_c: f64,
    /// The band's last sample, and the samples since its last upward
    /// crossing (none yet: under 0).
    last: f32,
    since: f64,
    /// The reading (Hz; 0 before the first).
    hz: f64,
}

impl Tuner {
    /// How far under its loudest the tail is still read (power): 30 dB.
    const HEARD: f64 = 1.0e-3;
    /// The notes it reads (Hz): a swing shorter or longer is no swing.
    const NOTES: (f64, f64) = (20.0, 400.0);

    pub fn new(rate: f32) -> Tuner {
        let rate = crate::rate(rate);
        Tuner {
            rate: f64::from(rate),
            band: Band::new(rate),
            level: Level::new(rate, 0.008),
            top: 0.0,
            top_c: pole(rate, 0.5),
            last: 0.0,
            since: -1.0,
            hz: 0.0,
        }
    }

    /// One sample heard.
    pub fn hear(&mut self, x: f32) {
        let y = self.band.run(x);
        let power = self.level.hear(y);
        self.top = power.max(self.top * (1.0 - self.top_c));
        if self.top < GONE {
            self.top = 0.0;
        }
        if self.last <= 0.0 && y > 0.0 {
            // (Where between the two samples it crossed, as a part of one.)
            let part = f64::from(-self.last) / (f64::from(y) - f64::from(self.last));
            let swing = self.since + part;
            let hz = self.rate / swing.max(1.0e-9);
            let loud = power > Tuner::HEARD * self.top && power > LEAST;
            if self.since >= 0.0 && loud && hz > Tuner::NOTES.0 && hz < Tuner::NOTES.1 {
                self.hz = if self.hz > 0.0 {
                    self.hz + 0.5 * (hz - self.hz)
                } else {
                    hz
                };
            }
            self.since = 1.0 - part;
        } else if self.since >= 0.0 {
            self.since += 1.0;
            // (Long past any swing: the next crossing starts afresh.)
            if self.since > self.rate {
                self.since = -1.0;
            }
        }
        self.last = y;
    }

    /// Where the tail is (Hz): 0 before any has been read.
    pub fn hz(&self) -> f64 {
        self.hz
    }

    /// The tail's tuning against `note` Hz, in cents (sharp over 0): 0
    /// for a tail that settles on the note, 100 for one a semitone over
    /// it. 0 before any tail has been read.
    pub fn cents(&self, note: f32) -> f32 {
        if self.hz > 0.0 && note.is_finite() && note > 0.0 {
            (1200.0 * (self.hz / f64::from(note)).log2()) as f32
        } else {
            0.0
        }
    }

    /// Forgets what it heard.
    pub fn reset(&mut self) {
        self.band.reset();
        self.level.reset();
        (self.top, self.last, self.since, self.hz) = (0.0, 0.0, -1.0, 0.0);
    }
}

/// A duck: the sub pulled down under the kick's body and let back as the
/// body falls. It is a sidechain compressor whose key is the kick in
/// [`BAND`] and whose threshold rides at half the sub's own level there:
/// a kick 6 dB or more under the sub does nothing; over that the sub is
/// pressed to `depth` dB under the louder of the two, falling over
/// `attack` and coming back over `release` (one-pole time constants, as a
/// producer sets them: a few milliseconds, and 60 to 200).
///
/// Under the kick's body the pair then gives the kick alone, within what
/// a sub `depth` under it can add or take away (18 dB: 1.2 dB, whatever
/// their phase). The key is the kick in the band, so the duck comes down
/// as the kick's sweep arrives there, not at its click.
#[derive(Clone, Copy, Debug)]
pub struct Duck {
    rate: f32,
    kick: Band,
    sub: Band,
    heard: (Level, Level),
    attack: f64,
    release: f64,
    /// How far under the louder the sub is pressed (a gain, under 1).
    under: f64,
    /// What is taken off the sub now: 0 is none, 1 is all of it.
    cut: f64,
}

impl Duck {
    /// Seconds the kick's and the sub's levels are each read over.
    const READ: f32 = 0.008;
    /// How far under the sub (a ratio of powers: 6 dB) a kick still does
    /// nothing.
    const THRESHOLD: f64 = 0.25;
    /// The attack (s) it is made with.
    pub const ATTACK: f32 = 0.003;
    /// The release (s) it is made with.
    pub const RELEASE: f32 = 0.1;
    /// The depth (dB) it is made with.
    pub const DEPTH: f32 = 18.0;

    pub fn new(rate: f32) -> Duck {
        let rate = crate::rate(rate);
        let mut duck = Duck {
            rate,
            kick: Band::new(rate),
            sub: Band::new(rate),
            heard: (Level::new(rate, Duck::READ), Level::new(rate, Duck::READ)),
            attack: 0.0,
            release: 0.0,
            under: 0.0,
            cut: 0.0,
        };
        duck.times(Duck::ATTACK, Duck::RELEASE);
        duck.depth(Duck::DEPTH);
        duck
    }

    /// Its attack and release (s): held to 0.1 ms .. 0.1 s and 5 ms .. 2 s.
    pub fn times(&mut self, attack: f32, release: f32) {
        let held = |x: f32, low: f32, high: f32, or: f32| {
            if x.is_finite() {
                x.clamp(low, high)
            } else {
                or
            }
        };
        self.attack = pole(self.rate, held(attack, 1.0e-4, 0.1, Duck::ATTACK));
        self.release = pole(self.rate, held(release, 5.0e-3, 2.0, Duck::RELEASE));
    }

    /// How far under the louder of the two the sub is pressed (dB, 0 to
    /// 60; 0 presses nothing).
    pub fn depth(&mut self, db: f32) {
        let db = if db.is_finite() {
            db.clamp(0.0, 60.0)
        } else {
            Duck::DEPTH
        };
        self.under = 10f64.powf(-f64::from(db) / 20.0);
    }

    /// The gain the sub is given now.
    pub fn gain(&self) -> f32 {
        (1.0 - self.cut) as f32
    }

    /// The sub as it is let through under this sample of the kick.
    pub fn run(&mut self, kick: f32, sub: f32) -> f32 {
        let sub = clean(sub);
        let k = self.heard.0.hear(self.kick.run(kick));
        let s = self.heard.1.hear(self.sub.run(sub));
        // (A sub far under the kick is pressed by nothing: it takes
        // nothing from it.)
        let want = if s <= 0.0 || k <= Duck::THRESHOLD * s {
            1.0
        } else {
            (self.under * (k.max(s) / s).sqrt()).min(1.0)
        };
        let cut = 1.0 - want;
        let c = if cut > self.cut {
            self.attack
        } else {
            self.release
        };
        self.cut += c * (cut - self.cut);
        if self.cut < 1.0e-9 {
            self.cut = 0.0;
        }
        sub * (1.0 - self.cut) as f32
    }

    pub fn reset(&mut self) {
        self.kick.reset();
        self.sub.reset();
        self.heard.0.reset();
        self.heard.1.reset();
        self.cut = 0.0;
    }

    pub fn quiet(&self) -> bool {
        self.kick.quiet()
            && self.sub.quiet()
            && self.heard.0.quiet()
            && self.heard.1.quiet()
            && self.cut == 0.0
    }
}

/// A crossover whose two halves sum flat: a fourth-order Linkwitz-Riley,
/// each half two second-order Butterworth filters in a row. Each half is
/// 6 dB down at the crossover and the two are in phase with each other at
/// every frequency (a Butterworth low-pass and high-pass squared differ by
/// a whole turn), so their sum is as loud as the input everywhere: it is
/// the input through a second-order all-pass (its Q a Butterworth's),
/// which turns its phase and takes nothing away. A plain Butterworth pair
/// stands a quarter turn apart at the crossover and sums 3 dB over there.
#[derive(Clone, Copy, Debug)]
pub struct Crossover {
    low: [Biquad; 2],
    high: [Biquad; 2],
}

impl Crossover {
    /// The crossover a split is made with (Hz): the top of [`BAND`],
    /// between the note of a low kick and its third harmonic.
    pub const HZ: f32 = 120.0;

    fn held(hz: f32) -> f32 {
        if hz.is_finite() {
            hz.clamp(20.0, 2_000.0)
        } else {
            Crossover::HZ
        }
    }

    /// A crossover at `hz` (held to 20 Hz .. 2 kHz).
    pub fn new(rate: f32, hz: f32) -> Crossover {
        let (rate, hz) = (crate::rate(rate), Crossover::held(hz));
        Crossover {
            low: [Biquad::lowpass(rate, hz, BUTTER); 2],
            high: [Biquad::highpass(rate, hz, BUTTER); 2],
        }
    }

    /// Moves the crossover to `hz`; what rings in it rings on.
    pub fn tune(&mut self, hz: f32) {
        let hz = Crossover::held(hz);
        for f in self.low.iter_mut().chain(self.high.iter_mut()) {
            f.set(&[hz, BUTTER, 0.0]);
        }
    }

    /// What of `x` is under the crossover, and what is over it.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let x = clean(x);
        let [a, b] = &mut self.low;
        let low = b.run(a.run(x));
        let [a, b] = &mut self.high;
        let high = b.run(a.run(x));
        (low, high)
    }

    pub fn reset(&mut self) {
        for f in self.low.iter_mut().chain(self.high.iter_mut()) {
            f.reset();
        }
    }

    pub fn quiet(&self) -> bool {
        self.low.iter().chain(self.high.iter()).all(|f| f.quiet())
    }
}

/// A split: while a kick sounds over a sub, the kick keeps what is over
/// the crossover and the sub what is under it, so the bottom is the sub's
/// alone and there is nothing of the kick's there to add to it or take
/// from it. The kick gives up its bottom only while the sub is there to
/// carry it (the sub's lows within 12 dB of the kick's): a kick with no
/// sub under it keeps all of itself, and a sub with no kick over it all
/// of itself, each through the crossover's all-pass (as loud at every
/// frequency, its phase turned). The two come apart over 5 ms and back
/// together over 100.
#[derive(Clone, Copy, Debug)]
pub struct Split {
    kick: Crossover,
    sub: Crossover,
    heard: (Level, Level),
    rise: f64,
    fall: f64,
    /// How far apart the two are: 0 is each whole, 1 is split.
    apart: f64,
}

impl Split {
    /// Seconds the two lows are each read over.
    const READ: f32 = 0.008;
    /// The least the sub's lows are against the kick's (a ratio of
    /// powers: 12 dB under) for the kick to give its own up.
    const CARRIES: f64 = 1.0 / 16.0;
    /// The least power of the kick's lows that counts as a kick (-80 dB).
    const SOUNDS: f64 = 1.0e-8;

    /// A split at `hz` (held to 20 Hz .. 2 kHz).
    pub fn new(rate: f32, hz: f32) -> Split {
        let rate = crate::rate(rate);
        Split {
            kick: Crossover::new(rate, hz),
            sub: Crossover::new(rate, hz),
            heard: (Level::new(rate, Split::READ), Level::new(rate, Split::READ)),
            rise: pole(rate, 0.005),
            fall: pole(rate, 0.1),
            apart: 0.0,
        }
    }

    /// Moves the crossover to `hz`.
    pub fn tune(&mut self, hz: f32) {
        self.kick.tune(hz);
        self.sub.tune(hz);
    }

    /// How far apart the two are now: 0 is each whole, 1 is split.
    pub fn apart(&self) -> f32 {
        self.apart as f32
    }

    /// The kick and the sub as they are let through.
    pub fn run(&mut self, kick: f32, sub: f32) -> (f32, f32) {
        let (kick_low, kick_high) = self.kick.run(kick);
        let (sub_low, sub_high) = self.sub.run(sub);
        let k = self.heard.0.hear(kick_low);
        let s = self.heard.1.hear(sub_low);
        let want = if k > Split::SOUNDS && s >= Split::CARRIES * k {
            1.0
        } else {
            0.0
        };
        let c = if want > self.apart {
            self.rise
        } else {
            self.fall
        };
        self.apart += c * (want - self.apart);
        if self.apart < 1.0e-9 {
            self.apart = 0.0;
        }
        let whole = (1.0 - self.apart) as f32;
        (kick_high + whole * kick_low, sub_low + whole * sub_high)
    }

    pub fn reset(&mut self) {
        self.kick.reset();
        self.sub.reset();
        self.heard.0.reset();
        self.heard.1.reset();
        self.apart = 0.0;
    }

    pub fn quiet(&self) -> bool {
        self.kick.quiet()
            && self.sub.quiet()
            && self.heard.0.quiet()
            && self.heard.1.quiet()
            && self.apart == 0.0
    }
}

/// A duck that listens before it presses: the quieter of the two gives
/// way, and only while the two together are less than the louder alone.
///
/// It reads the kick, the sub and their sum in [`BAND`] (the sum's power
/// is the two powers and twice the mean of their product, so the phase
/// between them is in it). While the sum is within half a decibel of the
/// louder alone, or over it, nothing is pressed and both pass sample for
/// sample: two in step are left to add. Under that the quieter is pressed
/// `depth` dB, over `attack`, and let back over `release`: the sub by its
/// level; the kick by its bottom alone, through a fourth-order high-pass a
/// third over the crossover, so its click and its drive stay. Which of
/// the two gives way changes only when the other has become the quieter
/// by a decibel.
///
/// Pressed, the pair is the louder alone within what the pressed one can
/// still take from it (18 dB down: about 1.5 dB, whichever is the louder
/// and whatever their phase); while one is on its way down the pair can
/// pass a little lower, 1.6 dB under at the most.
#[derive(Clone, Copy, Debug)]
pub struct Yield {
    rate: f32,
    kick: Band,
    sub: Band,
    heard: (Level, Level),
    /// The mean of the two's product in the band.
    cross: Mean,
    /// The kick's high-pass.
    high: [Biquad; 2],
    attack: f64,
    release: f64,
    /// How far down the one that gives way is pressed (a gain, under 1).
    under: f64,
    /// What is taken off the kick's bottom and off the sub now: 0 is
    /// none, 1 is all of it.
    cut: (f64, f64),
}

impl Yield {
    /// Seconds the levels and the product are each read over.
    const READ: f32 = 0.008;
    /// How far under the louder alone (a ratio of powers: half a decibel)
    /// the pair may be with nothing pressed.
    const UNDER: f64 = 0.891;
    /// How much the quieter (a ratio of powers: a decibel) the other must
    /// become for the one that gives way to change.
    const CLEAR: f64 = 1.26;
    /// The kick's high-pass over the crossover.
    const OVER: f32 = 4.0 / 3.0;

    /// A yield whose kick gives way under a third over `hz`.
    pub fn new(rate: f32, hz: f32) -> Yield {
        let rate = crate::rate(rate);
        let mut y = Yield {
            rate,
            kick: Band::new(rate),
            sub: Band::new(rate),
            heard: (Level::new(rate, Yield::READ), Level::new(rate, Yield::READ)),
            cross: Mean::new(rate, Yield::READ),
            high: [Biquad::highpass(rate, Yield::OVER * Crossover::held(hz), BUTTER); 2],
            attack: 0.0,
            release: 0.0,
            under: 0.0,
            cut: (0.0, 0.0),
        };
        y.times(Duck::ATTACK, Duck::RELEASE);
        y.depth(Duck::DEPTH);
        y
    }

    /// Moves the crossover to `hz`.
    pub fn tune(&mut self, hz: f32) {
        let hz = Yield::OVER * Crossover::held(hz);
        for f in &mut self.high {
            f.set(&[hz, BUTTER, 0.0]);
        }
    }

    /// Its attack and release (s), held as a [`Duck`]'s.
    pub fn times(&mut self, attack: f32, release: f32) {
        let held = |x: f32, low: f32, high: f32, or: f32| {
            if x.is_finite() {
                x.clamp(low, high)
            } else {
                or
            }
        };
        self.attack = pole(self.rate, held(attack, 1.0e-4, 0.1, Duck::ATTACK));
        self.release = pole(self.rate, held(release, 5.0e-3, 2.0, Duck::RELEASE));
    }

    /// How far the one that gives way is pressed (dB, 0 to 60).
    pub fn depth(&mut self, db: f32) {
        let db = if db.is_finite() {
            db.clamp(0.0, 60.0)
        } else {
            Duck::DEPTH
        };
        self.under = 10f64.powf(-f64::from(db) / 20.0);
    }

    /// The gains on the kick's bottom and on the sub now.
    pub fn gains(&self) -> (f32, f32) {
        ((1.0 - self.cut.0) as f32, (1.0 - self.cut.1) as f32)
    }

    /// The kick and the sub as they are let through.
    pub fn run(&mut self, kick: f32, sub: f32) -> (f32, f32) {
        let (kick, sub) = (clean(kick), clean(sub));
        let (in_kick, in_sub) = (self.kick.run(kick), self.sub.run(sub));
        let k = self.heard.0.hear(in_kick);
        let s = self.heard.1.hear(in_sub);
        let cross = self.cross.hear(f64::from(in_kick) * f64::from(in_sub));
        let (pair, louder) = (k + s + 2.0 * cross, k.max(s));
        let press = louder > 0.0 && pair < Yield::UNDER * louder;
        // (The one giving way goes on doing so until the other is clearly
        // the quieter; with neither pressed and little between them, the
        // sub.)
        let kick_yields = if self.cut.0 > self.cut.1 {
            k <= Yield::CLEAR * s
        } else {
            Yield::CLEAR * k < s
        };
        let deep = 1.0 - self.under;
        let want = match (press, kick_yields) {
            (false, _) => (0.0, 0.0),
            (true, true) => (deep, 0.0),
            (true, false) => (0.0, deep),
        };
        let (attack, release) = (self.attack, self.release);
        let moved = |cut: f64, want: f64| {
            let c = if want > cut { attack } else { release };
            let cut = cut + c * (want - cut);
            if cut < 1.0e-9 { 0.0 } else { cut }
        };
        self.cut = (moved(self.cut.0, want.0), moved(self.cut.1, want.1));
        let [a, b] = &mut self.high;
        let high = b.run(a.run(kick));
        // (With nothing taken off, each exactly as it came.)
        let kick = if self.cut.0 == 0.0 {
            kick
        } else {
            kick + self.cut.0 as f32 * (high - kick)
        };
        (kick, sub * (1.0 - self.cut.1) as f32)
    }

    pub fn reset(&mut self) {
        self.kick.reset();
        self.sub.reset();
        self.heard.0.reset();
        self.heard.1.reset();
        self.cross.reset();
        for f in &mut self.high {
            f.reset();
        }
        self.cut = (0.0, 0.0);
    }

    pub fn quiet(&self) -> bool {
        self.kick.quiet()
            && self.sub.quiet()
            && self.heard.0.quiet()
            && self.heard.1.quiet()
            && self.cross.quiet()
            && self.high.iter().all(|f| f.quiet())
            && self.cut == (0.0, 0.0)
    }
}

/// The cure a [`LowEnd`] puts on its pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cure {
    /// None: the kick and the sub pass as they came.
    #[default]
    Off,
    /// The sub is struck where the kick's tail is ([`start_phase`]): done
    /// where the sub is struck, not here, so the two pass as they came
    /// and the ear reads what the start did.
    Start,
    /// The sub ducks under the kick ([`Duck`]).
    Duck,
    /// The kick over the crossover, the sub under it ([`Split`]).
    Split,
    /// The quieter of the two gives way while the two together are less
    /// than the louder alone ([`Yield`]).
    Yield,
}

impl Cure {
    /// The cure a `CURE` value names: 0 off, 1 start, 2 duck, 3 split, 4
    /// yield (the nearest; off for what is no number).
    pub fn of(value: f32) -> Cure {
        if !value.is_finite() || value < 0.5 {
            Cure::Off
        } else if value < 1.5 {
            Cure::Start
        } else if value < 2.5 {
            Cure::Duck
        } else if value < 3.5 {
            Cure::Split
        } else {
            Cure::Yield
        }
    }

    /// The `CURE` value that names it.
    pub fn value(self) -> f32 {
        match self {
            Cure::Off => 0.0,
            Cure::Start => 1.0,
            Cure::Duck => 2.0,
            Cure::Split => 3.0,
            Cure::Yield => 4.0,
        }
    }
}

/// The place a kick and a sub meet: a two-sided part, the kick on its
/// left and the sub on its right (both are mono), one [`Cure`] between
/// them, and a [`Listener`] on what leaves. `CURE` chooses (0 off, 1
/// start, 2 duck, 3 split, 4 yield); `CROSSOVER` is the split's and the
/// yield's (Hz), `ATTACK`, `RELEASE` and `DEPTH` the duck's and the
/// yield's. With the cure off, or `Start`, the two leave exactly as they
/// came.
#[derive(Clone, Copy, Debug)]
pub struct LowEnd {
    cure: Cure,
    duck: Duck,
    split: Split,
    give: Yield,
    ear: Listener,
}

crate::params!(LowEnd {
    CURE: Ratio = Block(0.0, 4.0, 0.0),
    CROSSOVER: Hz = Block(40.0, 400.0, 120.0),
    ATTACK: Seconds = Block(0.000_5, 0.05, 0.003),
    RELEASE: Seconds = Block(0.02, 1.0, 0.1),
    DEPTH: Db = Block(0.0, 40.0, 18.0),
});

impl LowEnd {
    pub fn new(rate: f32) -> LowEnd {
        let rate = crate::rate(rate);
        LowEnd {
            cure: Cure::Off,
            duck: Duck::new(rate),
            split: Split::new(rate, Crossover::HZ),
            give: Yield::new(rate, Crossover::HZ),
            ear: Listener::new(rate),
        }
    }

    /// A low end with `cure` on it, the rest as it is made.
    pub fn with(rate: f32, cure: Cure) -> LowEnd {
        let mut low = LowEnd::new(rate);
        low.choose(cure);
        low
    }

    /// Puts `cure` on the pair; a cure taken off forgets what it held.
    pub fn choose(&mut self, cure: Cure) {
        if cure != self.cure {
            self.duck.reset();
            self.split.reset();
            self.give.reset();
            self.cure = cure;
        }
    }

    /// The cure on the pair.
    pub fn cure(&self) -> Cure {
        self.cure
    }

    /// What its ear reads of the pair as it leaves.
    pub fn heard(&self) -> Reading {
        self.ear.reading()
    }

    /// The gain its duck gives the sub now (1 where the duck is not the
    /// cure).
    pub fn ducked(&self) -> f32 {
        self.duck.gain()
    }

    /// The gains its yield gives the kick's bottom and the sub now (1
    /// each where the yield is not the cure).
    pub fn yielded(&self) -> (f32, f32) {
        self.give.gains()
    }
}

impl Part for LowEnd {
    type Frame = [f32; 2];
    const PARAMS: Table = LowEnd::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [cure, crossover, attack, release, depth, ..] = *p {
            self.choose(Cure::of(cure));
            self.split.tune(crossover);
            self.duck.times(attack, release);
            self.duck.depth(depth);
            self.give.tune(crossover);
            self.give.times(attack, release);
            self.give.depth(depth);
        }
    }

    fn run(&mut self, [kick, sub]: [f32; 2]) -> [f32; 2] {
        let (kick, sub) = (clean(kick), clean(sub));
        let (kick, sub) = match self.cure {
            Cure::Off | Cure::Start => (kick, sub),
            Cure::Duck => (kick, self.duck.run(kick, sub)),
            Cure::Split => self.split.run(kick, sub),
            Cure::Yield => self.give.run(kick, sub),
        };
        self.ear.hear(kick, sub);
        [kick, sub]
    }

    fn reset(&mut self) {
        self.duck.reset();
        self.split.reset();
        self.give.reset();
        self.ear.reset();
    }

    fn quiet(&self) -> bool {
        self.duck.quiet() && self.split.quiet() && self.give.quiet() && self.ear.quiet()
    }
}

/// (With no cure on it the pair passes as it came, so its dry twin is its
/// input.)
impl Dry for LowEnd {
    type Twin = Delayed<LowEnd>;

    fn twin(&self) -> Delayed<LowEnd> {
        Delayed::default()
    }
}

crate::restore_copy!(Band, Listener, Lock, Tuner, Duck, Crossover, Split, Yield, LowEnd);
