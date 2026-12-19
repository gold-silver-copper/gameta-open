//! A tape transport and a turntable as machines: what a reel or a record
//! played off its speed does to what is on it.
//!
//! Four things, each a state stepped a sample at a time, none allocating
//! once made:
//!
//! - [`Transport`]: what turns. A motor with a most torque, held to its
//!   speed by a servo, turning a flywheel or a platter with inertia against
//!   a bearing's drag and friction, a brake and a hand. Its speed is a
//!   state: a start takes time and overshoots a little, a stop coasts
//!   down, a hand slows it and the servo brings it back. A tape stop's
//!   fall and a record's spin-down are one equation with other numbers
//!   ([`Drive`]). Its flaws ([`Flaws`]) are the machine's: an eccentric
//!   capstan or an off-centre record sways the speed once a turn, so the
//!   wow's rate is the rate of turning (it slows as the machine stops)
//!   and its depth is the runout over the radius.
//! - [`Head`] and [`Stylus`]: what reads. A head answers to the wavelength
//!   on the tape, so its gap loss and its low bump move in pitch with the
//!   speed; what is in the electronics stays where it is. A stylus traces
//!   a groove worse the slower the groove passes; its cartridge's
//!   resonance stays where it is. Both are silent at rest, with no
//!   envelope drawn: a head reads change, and a stopped tape has none.
//! - [`Oxide`]: what was recorded. A tape's magnetisation curve with its
//!   hysteresis, the bias that straightens it at the cost of the top, and
//!   highs that saturate sooner the slower the tape ran.
//! - [`Splice`]: an edge. A cut in a tape passes the head over a length of
//!   tape, not at an instant: a start is a short ramp, shorter the faster
//!   the tape runs.
//!
//! **Reading a reel through it.** The caller owns the samples. Each frame
//! the transport gives where its head is and how fast it passes
//! ([`Read`]); the caller reads its recording there with the reader of
//! recorded sound ([`crate::read`]) and gives the sample to the head:
//!
//! ```
//! use dsp::read::Sinc;
//! use dsp::transport::{Drive, Flaws, Format, Head, Motor, Transport};
//! let rate = 48_000.0;
//! let reel = vec![0.0f32; 4_800];
//! let sinc = Sinc::new();
//! let mut deck = Transport::new(rate, Drive::CASSETTE, Flaws::CASSETTE, 1).rolling();
//! let mut head = Head::new(rate, Format::CASSETTE, 2);
//! // Reel frames a frame heard at the machine's own speed (the reel's
//! // rate over the song's, times how much faster the song plays it).
//! let base = 1.25;
//! deck.motor(Motor::Brake);
//! for _ in 0..4_800 {
//!     let read = deck.run();
//!     let x = sinc.read(&reel, base * read.at, base * f64::from(read.speed));
//!     let _heard = head.run(x, read.speed);
//! }
//! ```
//!
//! Two channels of one tape share one transport and have a head each.
//!
//! What it costs, as CI's runners measured it at 44.1 kHz (seconds of
//! sound a second of one core): a whole stereo play (a transport, the
//! sinc's read of two channels, two heads) 71 to 118, with the cubic
//! reading 185 to 300; a transport alone 560 to 700, a head 940 to 1340.
//! The read is most of it. A tape recorded ([`Oxide`]) is the dearest
//! part, since it runs at four times the rate: 105 a channel.
//!
//! Where the numbers are from: the speeds, gaps and track widths are the
//! formats' own; a direct-drive turntable's torque and platter are a
//! Technics SL-1200's as published. The flywheels' inertias, the bearing
//! losses, the head bump's place and the servo's stiffness are estimates,
//! each said to be one where it is named.

use crate::noise::White;
use crate::osc::sin_turns;
use crate::resample::{DELAY, Resampler};
use crate::ring::lagrange;
use std::f32::consts::{PI, SQRT_2, TAU};

/// A number a caller gave, made usable: held to `low..=high`, and `or`
/// where it is no number.
fn clean(x: f32, low: f32, high: f32, or: f32) -> f32 {
    if x.is_finite() {
        x.clamp(low, high)
    } else {
        or
    }
}

/// A state-variable filter whose corner may move every sample (the
/// trapezoidal one): its state, stepped with `g` (the tangent of half the
/// corner's angle) and `k` (one over its Q).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    /// The band-pass and the low-pass of `x`. (Its high-pass is `x - k *
    /// band - low`.)
    #[inline]
    fn run(&mut self, x: f32, g: f32, k: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let v3 = x - self.b;
        let band = a1 * self.a + a2 * v3;
        let low = self.b + a2 * self.a + g * a2 * v3;
        self.a = 2.0 * band - self.a;
        self.b = 2.0 * low - self.b;
        (band, low)
    }
}

/// The tangent of half the angle of `hz` at `rate`, held under the top of
/// the band.
fn warp(hz: f32, rate: f32) -> f32 {
    (PI * (hz / rate).clamp(0.0, 0.45)).tan()
}

/// What turns, and what turns it: a capstan and its flywheel, or a platter.
/// In SI units, about the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    /// The moment of inertia of what turns (kg m²).
    pub inertia: f32,
    /// How fast it turns at its speed (rad/s).
    pub turn: f32,
    /// The most torque its motor gives (N m).
    pub torque: f32,
    /// How stiffly its servo holds the speed: the frequency it would swing
    /// at about its speed (Hz), and its damping (1 is critical; under it,
    /// a start overshoots).
    pub servo: f32,
    pub damping: f32,
    /// The bearing's drag, growing with speed (N m s/rad), and its
    /// friction, the same at any speed (N m): what runs it down with the
    /// power cut.
    pub drag: f32,
    pub friction: f32,
    /// The brake's torque when it is on (N m).
    pub brake: f32,
}

impl Drive {
    /// A cassette deck's capstan: a 2.5 mm shaft turning six times a second
    /// to pull 4.76 cm/s, on a 40 g flywheel of 2 cm radius. (The shaft and
    /// the speed are the format's; the flywheel, a motor that brings it up
    /// in some 0.2 s, a brake that stops it in 60 ms and losses that run it
    /// down in under a second are estimates of a common deck.)
    pub const CASSETTE: Drive = Drive {
        inertia: 8.0e-6,
        turn: 38.1,
        torque: 2.0e-3,
        servo: 8.0,
        damping: 0.6,
        drag: 4.0e-6,
        friction: 3.0e-4,
        brake: 5.0e-3,
    };
    /// A studio reel-to-reel at 38 cm/s: a 10 mm capstan turning twelve
    /// times a second on a half-kilo flywheel of 4 cm radius. (All but the
    /// speed are estimates: up in half a second, braked in 0.3 s, seven
    /// seconds to run down.)
    pub const REEL: Drive = Drive {
        inertia: 4.0e-4,
        turn: 76.2,
        torque: 0.061,
        servo: 4.0,
        damping: 0.6,
        drag: 4.0e-5,
        friction: 3.0e-3,
        brake: 0.1,
    };
    /// A direct-drive turntable at 33⅓ turns a minute: a platter of
    /// 325 kg cm² and a motor of 1.5 kg cm, a Technics SL-1200's published
    /// figures (it is up in 0.7 s, as these give). (Its brake, about a
    /// second, and its bearing, some twelve seconds freewheeling, are
    /// estimates.)
    pub const TURNTABLE: Drive = Drive {
        inertia: 0.0325,
        turn: 3.4907,
        torque: 0.147,
        servo: 2.0,
        damping: 0.6,
        drag: 2.5e-3,
        friction: 6.0e-3,
        brake: 0.12,
    };

    /// Turns a second at its speed: the rate of its wow.
    pub fn turns(&self) -> f32 {
        self.turn / TAU
    }

    /// Seconds its motor needs at full torque to bring it from rest to its
    /// speed, losses aside: a start reaches 99.5 % of its speed in 1 to 1.5
    /// times this, and stays within 0.3 % of it from twice this on.
    pub fn rise(&self) -> f32 {
        self.inertia * self.turn / self.torque
    }

    /// The same machine with every number one a machine can have.
    fn sound(self) -> Drive {
        Drive {
            inertia: clean(self.inertia, 1e-7, 10.0, Drive::TURNTABLE.inertia),
            turn: clean(self.turn, 0.1, 1e4, Drive::TURNTABLE.turn),
            torque: clean(self.torque, 0.0, 100.0, 0.0),
            servo: clean(self.servo, 0.05, 50.0, 2.0),
            damping: clean(self.damping, 0.1, 4.0, 0.6),
            drag: clean(self.drag, 0.0, 10.0, 0.0),
            friction: clean(self.friction, 0.0, 100.0, 0.0),
            brake: clean(self.brake, 0.0, 100.0, 0.0),
        }
    }
}

/// How a machine's speed sways as it turns, each a share of the speed at
/// its peak: what it is built with, not drawn afresh a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flaws {
    /// Once a turn: a capstan's runout over its radius, or how far off its
    /// centre a record's hole is over the groove's radius.
    pub once: f32,
    /// Twice a turn: an oval shaft, a warp.
    pub twice: f32,
    /// A second wheel the tape runs over (the pinch roller): its sway, and
    /// its turns a turn of the capstan.
    pub roller: f32,
    pub roller_turns: f32,
    /// Scrape flutter: the tape sticking and slipping over the heads, a
    /// narrow noise in the speed. Its share of the speed (RMS) and where
    /// it is centred (Hz).
    pub scrape: f32,
    pub scrape_hz: f32,
}

impl Flaws {
    /// A machine with none.
    pub const NONE: Flaws = Flaws {
        once: 0.0,
        twice: 0.0,
        roller: 0.0,
        roller_turns: 0.2,
        scrape: 0.0,
        scrape_hz: 3_500.0,
    };
    /// A decent cassette deck, about 0.1 % in all: a micron of runout on a
    /// 1.25 mm capstan, a 13 mm pinch roller. (The split between its parts
    /// is an estimate; the sum is what decks were sold as.)
    pub const CASSETTE: Flaws = Flaws {
        once: 8.0e-4,
        twice: 2.0e-4,
        roller: 5.0e-4,
        roller_turns: 0.19,
        scrape: 3.0e-4,
        scrape_hz: 3_500.0,
    };
    /// A worn cassette deck: near 1 %, a bent capstan and a hardened roller.
    pub const WORN: Flaws = Flaws {
        once: 6.4e-3,
        twice: 1.0e-3,
        roller: 4.0e-3,
        roller_turns: 0.19,
        scrape: 1.5e-3,
        scrape_hz: 3_000.0,
    };
    /// A studio reel-to-reel: 0.03 % or so.
    pub const REEL: Flaws = Flaws {
        once: 2.0e-4,
        twice: 5.0e-5,
        roller: 2.0e-4,
        roller_turns: 0.2,
        scrape: 2.0e-4,
        scrape_hz: 5_000.0,
    };
    /// A record whose hole is 0.2 mm off its centre (what the standard
    /// allows), read 10 cm out, a little warped: 0.2 % once a turn.
    pub const RECORD: Flaws = Flaws {
        once: 2.0e-3,
        twice: 5.0e-4,
        roller: 0.0,
        roller_turns: 0.2,
        scrape: 0.0,
        scrape_hz: 3_500.0,
    };

    /// The sway of a wheel `off` metres off its centre, `radius` metres
    /// from it: a capstan's runout and its radius, or a record's hole and
    /// the groove's radius (so a record's wow deepens toward its centre).
    pub fn off_centre(off: f32, radius: f32) -> f32 {
        clean(off / radius, 0.0, MOST_SWAY, 0.0)
    }

    fn sound(self) -> Flaws {
        Flaws {
            once: clean(self.once, 0.0, MOST_SWAY, 0.0),
            twice: clean(self.twice, 0.0, MOST_SWAY, 0.0),
            roller: clean(self.roller, 0.0, MOST_SWAY, 0.0),
            roller_turns: clean(self.roller_turns, 0.01, 8.0, 0.2),
            scrape: clean(self.scrape, 0.0, 0.05, 0.0),
            scrape_hz: clean(self.scrape_hz, 100.0, 12_000.0, 3_500.0),
        }
    }
}

/// The most any one flaw sways the speed: a fifth of it.
const MOST_SWAY: f32 = 0.2;
/// The scrape flutter's Q: a narrow noise, an octave or so wide.
const SCRAPE_Q: f32 = 2.0;
/// The fastest a machine is asked to run, times its speed.
pub const MOST_PITCH: f32 = 4.0;

/// What the motor is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motor {
    /// Powered: the servo holds the speed asked.
    Run,
    /// The power cut: it runs down on its bearing alone.
    Coast,
    /// The power cut and the brake on: a stop.
    Brake,
}

/// Where the head is on what it reads, and how fast that passes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Read {
    /// Frames of the recording at the machine's own speed, from where it
    /// was last put ([`Transport::seek`]).
    pub at: f64,
    /// Frames it passes this frame: 1 at the machine's own speed, its sway
    /// in. Never under 0.
    pub speed: f32,
}

/// A transport: a motor, what it turns, and where that has pulled the tape
/// or the groove to. Made at rest with the power cut. Small and plain: a
/// play of a deck may carry one of its own.
#[derive(Clone, Copy, Debug)]
pub struct Transport {
    drive: Drive,
    flaws: Flaws,
    /// Seconds a sample, and the servo's two gains.
    dt: f32,
    kp: f32,
    ki: f32,
    motor: Motor,
    pitch: f32,
    hand: f32,
    /// How fast it turns now (rad/s), and what the servo has wound up.
    speed: f32,
    wound: f32,
    /// Turns of the capstan and of the roller, each within one.
    angle: f64,
    roll: f64,
    scrape: Svf,
    scrape_g: f32,
    scrape_gain: f32,
    white: White,
    at: f64,
}

impl Transport {
    /// A machine at `rate`, at rest, its scrape flutter's noise from `seed`.
    pub fn new(rate: f32, drive: Drive, flaws: Flaws, seed: u32) -> Transport {
        let rate = crate::rate(rate);
        let (drive, flaws) = (drive.sound(), flaws.sound());
        let swing = TAU * drive.servo;
        // (A band-pass of white noise in -1..1 passes this share of its
        // power: its width over the band's.)
        let passed = PI * flaws.scrape_hz / (3.0 * SCRAPE_Q * rate);
        Transport {
            drive,
            flaws,
            dt: 1.0 / rate,
            kp: (2.0 * drive.damping * drive.inertia * swing - drive.drag).max(0.0),
            ki: drive.inertia * swing * swing,
            motor: Motor::Coast,
            pitch: 1.0,
            hand: 0.0,
            speed: 0.0,
            wound: 0.0,
            angle: 0.0,
            roll: 0.0,
            scrape: Svf::default(),
            scrape_g: warp(flaws.scrape_hz, rate),
            scrape_gain: flaws.scrape / passed.max(1e-9).sqrt(),
            white: White::new(seed),
            at: 0.0,
        }
    }

    /// The same machine already running at its speed, settled.
    pub fn rolling(mut self) -> Transport {
        self.motor = Motor::Run;
        self.speed = self.drive.turn * self.pitch;
        self.wound = self.drive.drag * self.speed + self.drive.friction;
        self
    }

    /// Powers it, cuts its power, or stops it.
    pub fn motor(&mut self, motor: Motor) {
        self.motor = motor;
    }

    /// The speed its servo holds, times its own (a varispeed, or 45 for
    /// 33): 0 to [`MOST_PITCH`].
    pub fn pitch(&mut self, ratio: f32) {
        self.pitch = clean(ratio, 0.0, MOST_PITCH, 1.0);
    }

    /// A hand on the platter or a thumb on the reel: the torque its
    /// friction takes (N m), 0 for none.
    pub fn hand(&mut self, torque: f32) {
        self.hand = clean(torque, 0.0, 1e3, 0.0);
    }

    /// Puts the head at frame `at` of the recording.
    pub fn seek(&mut self, at: f64) {
        self.at = if at.is_finite() { at } else { 0.0 };
    }

    /// How fast it turns now, times its speed, its sway aside.
    pub fn speed(&self) -> f32 {
        self.speed / self.drive.turn
    }

    /// What it is.
    pub fn drive(&self) -> Drive {
        self.drive
    }

    /// One frame: the machine turns on, and says where its head is and how
    /// fast the recording passes it.
    #[inline]
    pub fn run(&mut self) -> Read {
        let d = self.drive;
        let mut push = 0.0;
        if self.motor == Motor::Run {
            let short = d.turn * self.pitch - self.speed;
            let ask = self.kp * short + self.wound;
            push = ask.clamp(0.0, d.torque);
            // (The servo winds up only while the motor can follow it, or
            // back toward what it can: a motor held at its most torque
            // through a start has nothing to unwind after.)
            let follows = (0.0..=d.torque).contains(&ask);
            if follows || (ask > d.torque && short < 0.0) || (ask < 0.0 && short > 0.0) {
                self.wound += self.ki * short * self.dt;
            }
        } else {
            self.wound = 0.0;
        }
        let brake = if self.motor == Motor::Brake {
            d.brake
        } else {
            0.0
        };
        let held = d.friction + self.hand + brake;
        // (Friction only ever takes: what it would take past rest, it
        // leaves at rest.)
        let turned = self.speed + self.dt / d.inertia * (push - d.drag * self.speed - held);
        self.speed = clean(turned, 0.0, d.turn * 2.0 * MOST_PITCH, 0.0);
        let ratio = self.speed / d.turn;
        let turns = f64::from(self.speed * self.dt / TAU);
        self.angle += turns;
        self.angle -= self.angle.floor();
        self.roll += turns * f64::from(self.flaws.roller_turns);
        self.roll -= self.roll.floor();
        let f = self.flaws;
        let (a, r) = (self.angle as f32, self.roll as f32);
        let mut sway =
            f.once * sin_turns(a) + f.twice * sin_turns(2.0 * a + 0.15) + f.roller * sin_turns(r);
        if self.scrape_gain > 0.0 {
            let noise = self.white.sample();
            let (band, _) = self.scrape.run(noise, self.scrape_g, 1.0 / SCRAPE_Q);
            // (It scrapes only as it moves.)
            sway += self.scrape_gain * band / SCRAPE_Q * ratio.min(1.0);
        }
        let speed = (ratio * (1.0 + sway)).max(0.0);
        let at = self.at;
        self.at += f64::from(speed);
        Read { at, speed }
    }
}

/// A tape format: how fast it runs, and the head that reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    /// The tape's speed (m/s).
    pub speed: f32,
    /// The playback head's gap (m).
    pub gap: f32,
    /// The wavelength on tape of the head's low bump (m): about the length
    /// of its face.
    pub bump: f32,
    /// How high the bump stands (dB).
    pub lift: f32,
    /// A track's width (m).
    pub track: f32,
}

/// The hiss of a cassette's track without noise reduction, under the
/// level the tape saturates at (dB, RMS): the reference the other formats
/// are worked out from. (About what a Type I tape gives, unweighted.)
pub const HISS: f32 = -52.0;

impl Format {
    /// A compact cassette: 4.76 cm/s, a 1.5 micron gap, a track 0.6 mm
    /// wide. (Its bump, near 70 Hz, is an estimate.)
    pub const CASSETTE: Format = Format {
        speed: 0.0476,
        gap: 1.5e-6,
        bump: 6.8e-4,
        lift: 1.5,
        track: 6.0e-4,
    };
    /// Quarter-inch tape at 38 cm/s on two tracks of 2 mm, a 2.5 micron
    /// gap. (Its bump, near 55 Hz at this speed, is an estimate.)
    pub const REEL_38: Format = Format {
        speed: 0.381,
        gap: 2.5e-6,
        bump: 6.9e-3,
        lift: 2.0,
        track: 2.0e-3,
    };
    /// The same machine at 19 cm/s: the same head, so its bump an octave
    /// lower and its gap loss an octave lower too.
    pub const REEL_19: Format = Format {
        speed: 0.1905,
        ..Format::REEL_38
    };

    /// The frequency (Hz) the gap takes 3 dB from, the tape passing at
    /// `speed` times its own: where the gap is 0.443 of the wavelength.
    pub fn gap_loss(&self, speed: f32) -> f32 {
        0.443 * self.speed * speed / self.gap
    }

    /// Where the head's bump is loudest (Hz), the tape passing at `speed`
    /// times its own: what a head gives is loudest within a tenth of
    /// this at the tape's own speed and over it. (Slowed, the bump nears
    /// the amplifier's coupling, whose fall leans it upward: a sixth at
    /// half a cassette's speed.)
    pub fn bump_at(&self, speed: f32) -> f32 {
        self.speed * speed / self.bump
    }

    /// Its hiss (dB, RMS, under the level the tape saturates at): 3 dB
    /// less for each doubling of the track's width (the signal adds across
    /// a track as a sum, the noise as a root) and of the speed, from
    /// [`HISS`].
    pub fn hiss(&self) -> f32 {
        let c = Format::CASSETTE;
        HISS - 10.0 * (self.track / c.track).log10() - 10.0 * (self.speed / c.speed).log10()
    }

    fn sound(self) -> Format {
        let c = Format::CASSETTE;
        Format {
            speed: clean(self.speed, 1e-3, 10.0, c.speed),
            gap: clean(self.gap, 0.0, 1e-3, c.gap),
            bump: clean(self.bump, 1e-5, 1.0, c.bump),
            lift: clean(self.lift, 0.0, 12.0, 0.0),
            track: clean(self.track, 1e-5, 0.1, c.track),
        }
    }
}

/// Frames the head looks ahead and back to average over its gap: what it
/// gives is this many frames behind what it was given ([`Head::LATENCY`]).
const GAP_REACH: usize = 24;
/// The longest gap it averages over (frames): past it (a tape under a
/// fiftieth of its speed, at 44.1 kHz) the loss stays as it is.
const MOST_GAP: f32 = 46.0;
const RING: usize = 64;
/// The bump's Q, and how far under it the head's low end starts to fall
/// (a share of the bump's frequency). (Estimates: a head's low end is a
/// row of bumps over a fall.)
const BUMP_Q: f32 = 1.0;
const UNDER: f32 = 0.45;
/// The fall under the bump leans it upward: its bell is centred this
/// share of `1 / lift` (dB) under where the format says the bump is, so
/// that the loudest place is where the format says (for a bump of 1 dB
/// or more: a lower one is a shoulder, with no loudest place).
const LEAN: f32 = 0.085;
/// The corner of the playback amplifier's coupling (Hz): fixed in the
/// electronics, whatever the tape does. Under it nothing passes, so a
/// tape slowed to a stop falls silent.
pub const COUPLING: f32 = 16.0;
/// The fastest a head or a stylus is read past (times the machine's speed).
const MOST_READ: f32 = 8.0;

/// Noise that is in the medium, not in the time: a tape's hiss, a
/// groove's surface. A new value each frame of the medium that passes,
/// read in a line between them, so it rises in pitch with the speed and
/// stands still with the tape.
#[derive(Clone, Copy, Debug)]
struct Grain {
    white: White,
    a: f32,
    b: f32,
    phase: f32,
}

impl Grain {
    fn new(seed: u32) -> Grain {
        Grain {
            white: White::new(seed),
            a: 0.0,
            b: 0.0,
            phase: 0.0,
        }
    }

    /// Its value after `passed` frames more of the medium (0 to
    /// [`MOST_READ`]).
    #[inline]
    fn run(&mut self, passed: f32) -> f32 {
        self.phase += passed;
        for _ in 0..MOST_READ as usize {
            if self.phase < 1.0 {
                break;
            }
            self.phase -= 1.0;
            self.a = self.b;
            self.b = self.white.sample();
        }
        self.phase = self.phase.min(1.0);
        self.a + (self.b - self.a) * self.phase
    }
}

/// A playback head and its amplifier: one channel of a tape, read as the
/// tape passes at some speed.
///
/// The gap averages the tape over its length, which is a time when the
/// tape moves: the average of the sound over `gap / speed` seconds, whose
/// loss is 3 dB where the gap is 0.443 of a wavelength, nothing at all
/// where it is a whole one. So the loss falls in pitch as the tape slows.
/// The bump and the fall under it are the head's face against the
/// wavelength, and move the same way. The amplifier's coupling
/// ([`COUPLING`]) does not move. The tape's hiss is on the tape and moves
/// with it.
#[derive(Clone, Debug)]
pub struct Head {
    format: Format,
    rate: f32,
    /// The gap in frames at the tape's own speed.
    gap: f32,
    ring: [f32; RING],
    write: usize,
    /// The bump's `g` at the tape's own speed, its `k`, and how much of
    /// its band is added; and the `g` of the fall under it, as a share of
    /// the bump's.
    bump_g: f32,
    under_g: f32,
    bump_k: f32,
    bump_mix: f32,
    bump: Svf,
    under: Svf,
    /// The coupling: what it has let through of the lows.
    coupled: f32,
    coupling: f32,
    hiss: f32,
    grain: Grain,
    /// The tape's distance from the head (m), and what is left of the
    /// sound across it.
    spacing: f32,
    lifted: f32,
}

impl Head {
    /// Frames from what it is given to what it gives: the caller reads
    /// that far ahead of where it wants to sound.
    pub const LATENCY: usize = GAP_REACH;

    /// A head of `format` at `rate`, its tape's hiss from `seed`.
    pub fn new(rate: f32, format: Format, seed: u32) -> Head {
        let rate = crate::rate(rate);
        let format = format.sound();
        let lift = 10f32.powf(format.lift / 40.0);
        let lean = 1.0 - (LEAN / format.lift.max(0.5)).min(0.15);
        Head {
            format,
            rate,
            gap: rate * format.gap / format.speed,
            ring: [0.0; RING],
            write: 0,
            bump_g: PI * lean * format.bump_at(1.0) / rate,
            under_g: UNDER / lean,
            bump_k: 1.0 / (BUMP_Q * lift),
            bump_mix: (lift * lift - 1.0) / (BUMP_Q * lift),
            bump: Svf::default(),
            under: Svf::default(),
            coupled: 0.0,
            coupling: 1.0 - (-TAU * COUPLING / rate).exp(),
            // (White noise in -1..1 is 0.577 RMS.)
            hiss: 10f32.powf(format.hiss() / 20.0) * 3f32.sqrt(),
            grain: Grain::new(seed),
            spacing: 0.0,
            lifted: 0.0,
        }
    }

    /// The same head over a tape with no hiss.
    pub fn quiet(mut self) -> Head {
        self.hiss = 0.0;
        self
    }

    /// The tape lifted `metres` off the head (a dropout: a crease, a speck
    /// of oxide), 0 to put it back. It takes 54.6 dB a wavelength of
    /// distance (Wallace's spacing loss), so the top goes first.
    pub fn lift(&mut self, metres: f32) {
        self.spacing = clean(metres, 0.0, 1e-3, 0.0);
    }

    /// What it was given `back` frames before the newest.
    #[inline]
    fn past(&self, back: usize) -> f32 {
        let i = self.write.wrapping_sub(back) % RING;
        self.ring.get(i).copied().unwrap_or(0.0)
    }

    /// One frame: `x` is what is on the tape under the head (the caller's
    /// read of its recording), `speed` how fast the tape passes, times its
    /// own ([`Read::speed`]).
    #[inline]
    pub fn run(&mut self, x: f32, speed: f32) -> f32 {
        let s = clean(speed.abs(), 0.0, MOST_READ, 0.0);
        let mut x = if x.is_finite() { x } else { 0.0 };
        if self.hiss > 0.0 {
            x += self.hiss * self.grain.run(s);
        }
        if self.spacing > 0.0 {
            // (3 dB where the distance is an eighteenth of a wavelength.)
            let w = TAU * 0.055 * self.format.speed * s / (self.spacing * self.rate);
            self.lifted += w / (1.0 + w) * (x - self.lifted);
            x = self.lifted;
        } else {
            self.lifted = x;
        }
        self.write = (self.write + 1) % RING;
        if let Some(slot) = self.ring.get_mut(self.write) {
            *slot = x;
        }
        // The gap: an average over its length in frames, as a run of whole
        // frames and a part of one at each end, weighed so that its spread
        // is the gap's (what sets the loss, to the second order).
        let long = (self.gap / s.max(1e-6)).min(MOST_GAP);
        let whole = (0.5 * ((1.0 + long * long).sqrt() - 1.0)).floor().max(0.0);
        let m = (whole as usize).min(GAP_REACH - 2);
        let run = m as f32;
        let spread = long * long / 12.0;
        let end = (spread - run * (run + 1.0) / 3.0) * 1.5 / ((run + 1.0) * (2.0 * run + 3.0));
        let end = end.clamp(0.0, 0.5);
        let each = (1.0 - 2.0 * end) / (2.0 * run + 1.0);
        let mut sum = self.past(GAP_REACH);
        for k in 1..=m {
            sum += self.past(GAP_REACH - k) + self.past(GAP_REACH + k);
        }
        let ends = self.past(GAP_REACH - m - 1) + self.past(GAP_REACH + m + 1);
        let read = each * sum + end * ends;
        // The face: a bump, and the fall under it, both at the wavelength.
        let g = self.bump_g * s;
        let g = (g * (1.0 + g * g / 3.0)).min(2.0);
        let (band, _) = self.bump.run(read, g, self.bump_k);
        let bumped = read + self.bump_mix * band;
        let (band, low) = self.under.run(bumped, self.under_g * g, SQRT_2);
        let faced = bumped - SQRT_2 * band - low;
        // The amplifier: nothing under its coupling.
        self.coupled += self.coupling * (faced - self.coupled);
        faced - self.coupled
    }
}

/// The most a recorder is given (times the level its tape saturates at):
/// past it, it is this.
const LOUDEST: f32 = 64.0;
/// How many widths of loop the tape's hysteresis is made of.
const PLAYS: usize = 4;
/// The widest loop: the field (as a share of the saturating one) under
/// which an unbiased tape's hardest particles do not turn at all.
const COERCE: f32 = 0.12;
/// The wavelength (m) from which the record equaliser lifts the highs to
/// make up what short wavelengths lose (2.5 kHz at a cassette's speed),
/// and how far it lifts them (times): so highs reach the tape hotter the
/// slower it runs, and saturate sooner. (Estimates of a cassette's
/// equaliser; at 38 cm/s the lift is above what is heard.)
pub const SHORT: f32 = 1.9e-5;
const LIFTED: f32 = 4.0;
/// The wavelength (m) a rightly biased tape loses 3 dB at: the bias
/// partly erases what the record head has just written. (16 kHz at a
/// cassette's speed: an estimate.)
pub const ERASED: f32 = 3.0e-6;

/// How many times the rate a tape is recorded at.
pub const OVER: usize = 4;
/// The hardest drive (dB over the level the tape saturates at) its
/// promise of not folding is made for, and the promise (dB under a 9 kHz
/// tone, the loudest thing under it).
pub const MOST_DRIVE: f32 = 6.0;
pub const FOLDED: f32 = -70.0;

/// The integral of the tape's curve ([`langevin`]): the log of
/// `sinh(3x) / 3x`, over 3.
fn potential(x: f64) -> f64 {
    let z = (3.0 * x).abs();
    if z < 0.05 {
        let z2 = z * z;
        (z2 / 6.0 - z2 * z2 / 180.0) / 3.0
    } else {
        (z + (-(-2.0 * z).exp()).ln_1p() - (2.0 * z).ln()) / 3.0
    }
}

/// A first-order filter (one zero, one pole).
#[derive(Clone, Copy, Debug, Default)]
struct First {
    b0: f32,
    b1: f32,
    a1: f32,
    x1: f32,
    y1: f32,
}

impl First {
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// The tape's curve with no hysteresis: Langevin's function, what a crowd
/// of small magnets does in a field. Its slope is 1 at rest and it never
/// passes 1.
#[inline]
fn langevin(x: f32) -> f32 {
    let z = 3.0 * x;
    if z.abs() < 0.3 {
        let z2 = z * z;
        z * (1.0 / 3.0 - z2 / 45.0 + 2.0 * z2 * z2 / 945.0)
    } else {
        1.0 / z.tanh() - 1.0 / z
    }
}

/// A tape being recorded: one channel. What is given at 1 is the level
/// the tape saturates at.
///
/// Its curve is Langevin's (the curve without hysteresis of the
/// Jiles-Atherton model of a magnet, which is what a rightly biased tape
/// follows: the bias shakes each particle to where it would settle).
/// Under less bias, part of what reaches the tape goes through a
/// hysteresis: a sum of four backlashes of growing width (the
/// Prandtl-Ishlinskii model: Brokate and Sprekels, "Hysteresis and Phase
/// Transitions", 1996), which holds no memory of time, cannot run away,
/// and leaves quiet sounds weak and bent as an unbiased tape does. More
/// bias straightens that and costs the top: the bias erases short
/// wavelengths ([`ERASED`], reached lower the more bias and the slower
/// the tape). The record equaliser lifts the highs on the way in and the
/// playback one lowers them as much on the way out ([`SHORT`]), from a
/// frequency that falls with the tape's speed: so a quiet sound comes
/// back as it went in, and a loud high one saturates sooner the slower
/// the tape runs.
///
/// The curve bends what it is given into harmonics that a sampled sound
/// has no room for: it runs at four times the rate ([`OVER`]), and its
/// curve is read as its mean between one sample and the next (from its
/// integral, which has a closed form), so what would fold back is first
/// averaged away. Driven up to 6 dB over the level it saturates at
/// ([`MOST_DRIVE`]: the bound of this promise, not of what it takes),
/// nothing it adds under a 9 kHz tone stands within [`FOLDED`] dB of the
/// tone (measured: -75 dB at 44.1 kHz, -89 at 48; driven 12 dB over, -63
/// and -70). What it gives is [`Oxide::LATENCY`] frames behind what it is
/// given.
///
/// A tape holds what it was last magnetised to, but a head reads only
/// change: what it gives settles to silence.
#[derive(Clone, Debug)]
pub struct Oxide {
    resampler: Resampler<OVER>,
    /// The field a sample ago, and the curve's integral there.
    was: f64,
    stood: f64,
    drive: f32,
    hysteresis: f32,
    pre: First,
    post: First,
    plays: [f32; PLAYS],
    /// The bias's loss: its coefficient and its state.
    loss: f32,
    lost: f32,
    /// What a head does not read: the standing part.
    standing: f32,
    settle: f32,
}

impl Oxide {
    /// A tape at `rate` running at `speed` m/s, recorded `level` dB over
    /// (or under) the level at which 1 is its saturation, with `bias`
    /// times the right bias (0 to 2: none, to twice too much).
    pub fn new(rate: f32, speed: f32, level: f32, bias: f32) -> Oxide {
        let slow = crate::rate(rate);
        // (The tape itself runs at the fast rate.)
        let rate = slow * OVER as f32;
        let speed = clean(speed, 1e-3, 10.0, Format::CASSETTE.speed);
        let bias = clean(bias, 0.0, 2.0, 1.0);
        let (zero, pole) = (
            warp(speed / SHORT, rate),
            warp(LIFTED * speed / SHORT, rate),
        );
        let (z0, z1, p0, p1) = (
            1.0 + 1.0 / zero,
            1.0 - 1.0 / zero,
            1.0 + 1.0 / pole,
            1.0 - 1.0 / pole,
        );
        let erased = speed / (ERASED * bias.max(0.05).powi(2));
        Oxide {
            resampler: Resampler::new(),
            was: 0.0,
            stood: 0.0,
            drive: 10f32.powf(clean(level, -60.0, 36.0, 0.0) / 20.0),
            hysteresis: (1.0 - bias).clamp(0.0, 1.0),
            pre: First {
                b0: z0 / p0,
                b1: z1 / p0,
                a1: p1 / p0,
                ..First::default()
            },
            post: First {
                b0: p0 / z0,
                b1: p1 / z0,
                a1: z1 / z0,
                ..First::default()
            },
            plays: [0.0; PLAYS],
            loss: if erased < 0.45 * rate {
                1.0 - (-TAU * erased / rate).exp()
            } else {
                1.0
            },
            lost: 0.0,
            standing: 0.0,
            settle: 1.0 - (-TAU * 5.0 / slow).exp(),
        }
    }

    /// Frames from what it is given to what it gives.
    pub const LATENCY: usize = DELAY;

    /// One frame recorded and read back.
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let x = clean(x, -LOUDEST, LOUDEST, 0.0);
        for fast in self.resampler.up(x * self.drive) {
            let kept = self.tape(fast);
            self.resampler.push(kept);
        }
        let read = self.resampler.down() / self.drive;
        self.standing += self.settle * (read - self.standing);
        read - self.standing
    }

    /// One sample at the fast rate: the field written, and what the tape
    /// keeps of it.
    #[inline]
    fn tape(&mut self, x: f32) -> f32 {
        let field = self.pre.run(x);
        let mut field = clean(field, -8.0 * LOUDEST, 8.0 * LOUDEST, 0.0);
        if self.hysteresis > 0.0 {
            let mut lagging = field;
            for (i, play) in self.plays.iter_mut().enumerate() {
                let wide = COERCE * (i + 1) as f32 / PLAYS as f32;
                *play = play.clamp(field - wide, field + wide);
                lagging += *play;
            }
            lagging /= (PLAYS + 1) as f32;
            field += self.hysteresis * (lagging - field);
        }
        // The curve's mean over the step from the last sample to this
        // one (where they are all but one place, the curve there).
        let now = f64::from(field);
        let stands = potential(now);
        let step = now - self.was;
        let kept = if step.abs() > 1e-5 {
            ((stands - self.stood) / step) as f32
        } else {
            langevin((0.5 * (now + self.was)) as f32)
        };
        (self.was, self.stood) = (now, stands);
        self.lost += self.loss * (kept - self.lost);
        self.post.run(self.lost)
    }
}

/// A record and what reads it: where on its side the stylus is, and the
/// stylus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    /// How fast the record was cut to turn (rad/s).
    pub turn: f32,
    /// How far from the centre the groove is here (m): 146 mm at the
    /// start of a side, 60 mm at its end.
    pub radius: f32,
    /// The stylus tip's radius (m).
    pub tip: f32,
    /// The groove's sideways speed at full scale (m/s, peak).
    pub cut: f32,
    /// The surface's noise at the record's own speed (dB, RMS, under full
    /// scale).
    pub surface: f32,
    /// The cartridge's two resonances (Hz): its tip on the vinyl, at the
    /// top of what is heard, and the arm on the cartridge's spring, under
    /// it. They are the pickup's: they stay where they are at any speed.
    pub ring: f32,
    pub arm: f32,
}

impl Disc {
    /// The start of a side of a 33⅓ record under an 18 micron (0.7 mil)
    /// round tip, cut to 10 cm/s at its loudest. (The surface's level is
    /// an estimate of a clean pressing.)
    pub const OUTER: Disc = Disc {
        turn: 3.4907,
        radius: 0.146,
        tip: 1.8e-5,
        cut: 0.1,
        surface: -60.0,
        ring: 17_000.0,
        arm: 10.0,
    };
    /// The end of the same side: the groove passes at under half the
    /// speed, so the same tip traces it six times worse.
    pub const INNER: Disc = Disc {
        radius: 0.06,
        ..Disc::OUTER
    };

    /// How fast the groove passes the stylus at the record's own speed (m/s).
    pub fn groove(&self) -> f32 {
        self.turn * self.radius
    }

    /// The tracing error at full scale (s): a round tip touches a sloping
    /// wall ahead of or behind its own centre by its radius times the
    /// slope, and the slope is the groove's sideways speed over the speed
    /// it passes at. So it grows with level, and as the square of how
    /// slowly the groove passes: toward the centre.
    pub fn tracing(&self) -> f32 {
        self.tip * self.cut / (self.groove() * self.groove())
    }

    fn sound(self) -> Disc {
        let o = Disc::OUTER;
        Disc {
            turn: clean(self.turn, 0.1, 100.0, o.turn),
            radius: clean(self.radius, 0.01, 1.0, o.radius),
            tip: clean(self.tip, 0.0, 1e-3, o.tip),
            cut: clean(self.cut, 0.0, 10.0, o.cut),
            surface: clean(self.surface, -120.0, 0.0, o.surface),
            ring: clean(self.ring, 1_000.0, 1e5, o.ring),
            arm: clean(self.arm, 1.0, 100.0, o.arm),
        }
    }
}

/// Frames a stylus reads behind what it is given ([`Stylus::LATENCY`]),
/// and the furthest its tracing error moves that (frames).
const TRACE_REACH: usize = 8;
const MOST_TRACE: f32 = 5.0;
const TRACED: usize = 32;
/// The cartridge's Qs: its tip's ring and its arm's. (Estimates.)
const RING_Q: f32 = 1.4;
const ARM_Q: f32 = 1.5;
/// The corner of the phono equaliser's top cut (Hz: 75 microseconds),
/// which the surface's noise comes through. In the electronics: fixed.
pub const EQUALISER: f32 = 2_122.0;

/// A stylus in a groove and its cartridge: one channel of a record, read
/// as the groove passes at some speed.
///
/// What it reads is the groove a little early or late by how steep the
/// wall is where the tip touches ([`Disc::tracing`]): a distortion that
/// rises with level, with pitch, toward the centre, and as the record
/// slows. The surface's noise is in the groove: it is louder and higher
/// the faster the groove passes, and still when the record is. The
/// cartridge reads the groove's motion, not its place, through two
/// resonances of its own that do not move: so a record slowed to a stop
/// falls silent.
#[derive(Clone, Debug)]
pub struct Stylus {
    /// The tracing error at full scale (frames) at the record's own speed.
    tracing: f32,
    ring: [f32; TRACED],
    write: usize,
    surface: f32,
    grain: Grain,
    /// The equaliser's cut on the surface noise.
    cut: f32,
    hushed: f32,
    tip_g: f32,
    tip: Svf,
    arm_g: f32,
    arm: Svf,
}

impl Stylus {
    /// Frames from what it is given to what it gives.
    pub const LATENCY: usize = TRACE_REACH;

    /// A stylus on `disc` at `rate`, the surface's noise from `seed`.
    pub fn new(rate: f32, disc: Disc, seed: u32) -> Stylus {
        let rate = crate::rate(rate);
        let disc = disc.sound();
        Stylus {
            tracing: rate * disc.tracing(),
            ring: [0.0; TRACED],
            write: 0,
            surface: 10f32.powf(disc.surface / 20.0) * 3f32.sqrt(),
            grain: Grain::new(seed),
            cut: 1.0 - (-TAU * EQUALISER / rate).exp(),
            hushed: 0.0,
            tip_g: warp(disc.ring, rate),
            tip: Svf::default(),
            arm_g: warp(disc.arm, rate),
            arm: Svf::default(),
        }
    }

    /// The same stylus on a record with no surface noise.
    pub fn quiet(mut self) -> Stylus {
        self.surface = 0.0;
        self
    }

    /// What it was given `back` frames before the newest.
    #[inline]
    fn past(&self, back: usize) -> f32 {
        let i = self.write.wrapping_sub(back) % TRACED;
        self.ring.get(i).copied().unwrap_or(0.0)
    }

    /// One frame: `x` is what is in the groove under the stylus (the
    /// caller's read of its recording, 1 at full scale), `speed` how fast
    /// the record turns, times its own.
    #[inline]
    pub fn run(&mut self, x: f32, speed: f32) -> f32 {
        let s = clean(speed.abs(), 0.0, MOST_READ, 0.0);
        let x = clean(x, -LOUDEST, LOUDEST, 0.0);
        self.write = (self.write + 1) % TRACED;
        if let Some(slot) = self.ring.get_mut(self.write) {
            *slot = x;
        }
        // The tip touches the wall off its centre by the wall's slope: it
        // reads the groove that much early or late.
        let here = self.past(TRACE_REACH);
        let off = (self.tracing * here / s.max(0.05)).clamp(-MOST_TRACE, MOST_TRACE);
        let back = TRACE_REACH as f32 + off;
        let whole = back.floor();
        let frac = back - whole;
        let w = whole as usize;
        let taps = [
            self.past(w + 2),
            self.past(w + 1),
            self.past(w),
            self.past(w.saturating_sub(1)),
        ];
        let mut traced = lagrange(taps, 1.0 - frac);
        if self.surface > 0.0 {
            // (A pickup reads speed: the same roughness is louder the
            // faster it passes.)
            let rough = self.surface * s * self.grain.run(s);
            self.hushed += self.cut * (rough - self.hushed);
            traced += self.hushed;
        }
        let (_, rung) = self.tip.run(traced, self.tip_g, 1.0 / RING_Q);
        let (band, low) = self.arm.run(rung, self.arm_g, 1.0 / ARM_Q);
        rung - band / ARM_Q - low
    }
}

/// A cut in a tape, as a head meets it: a splice is cut at a slant, so
/// the head reads a growing share of the tape after it over the length of
/// tape the slant spans. A slice of a recording that starts is a splice
/// from blank leader: a short ramp, centred on the cut (it begins before
/// the cut: the slant's point arrives first), a straight line in tape, so
/// in time it is shorter the faster the tape runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splice {
    half: f64,
}

/// The slant of an editing block's cut, from the tape's length (degrees):
/// 60 on the blocks made for stereo, where 45 smears one track against
/// the other. (90 is a butt splice, which clicks.)
pub const SLANT: f32 = 60.0;

impl Splice {
    /// A splice cut at `slant` degrees from the tape's length across a
    /// track of `format`, at `rate`: its length is the track's width over
    /// the slant's tangent (a 2 mm track at 60 degrees: 1.15 mm of tape,
    /// 3 ms at 38 cm/s).
    pub fn cut(rate: f32, format: Format, slant: f32) -> Splice {
        let format = format.sound();
        let slant = clean(slant, 1.0, 90.0, SLANT).to_radians();
        let long = format.track * (0.5 * PI - slant).tan().max(0.0);
        Splice::of(f64::from(crate::rate(rate) * long / format.speed))
    }

    /// A splice `frames` long (frames of the recording at the machine's
    /// own speed). None long is a butt splice: a hard edge.
    pub fn of(frames: f64) -> Splice {
        let frames = if frames.is_finite() { frames } else { 0.0 };
        Splice {
            half: 0.5 * frames.clamp(0.0, 1e6),
        }
    }

    /// Its length (frames of the recording at the machine's own speed).
    pub fn frames(&self) -> f64 {
        2.0 * self.half
    }

    /// The share of the tape after the cut that the head reads, `past`
    /// frames past the cut's middle (before it: under 0). What is left is
    /// the share of the tape before it. `past` is a place on the
    /// recording ([`Read::at`] less where the cut is): the ramp is in
    /// tape, whatever the speed.
    #[inline]
    pub fn share(&self, past: f64) -> f32 {
        if self.half > 0.0 {
            (0.5 + 0.5 * past / self.half).clamp(0.0, 1.0) as f32
        } else if past >= 0.0 {
            1.0
        } else {
            0.0
        }
    }
}
