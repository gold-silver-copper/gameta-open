//! An electric piano of the Rhodes kind: rubber hammers on steel tines,
//! each in front of a magnetic pickup, dampers under a pedal, a preamplifier
//! and a tremolo that swings the sound from side to side.
//!
//! The tine is a steel rod held at one end, a tuning spring slipped over it
//! near the tip. Its modes are a cantilever's (1 : 6.27 : 17.5 : 34.4),
//! pushed apart by the spring's weight: on a 1977 Mark I (Jeff Learman's
//! recordings from the harp's own socket, measured) the second stands at 7.3
//! or 7.4 through the middle of the keys, 6.3 at the top, and the third at 19
//! to 20.6. The lowest rings long, some 45 s in the bass, 20 in the middle and
//! 2 at C7 (to 60 dB under); the second, the chime of the stroke, about a
//! second.
//!
//! The hammer is a mass on rubber that stiffens as it is squeezed (Hertz's
//! law). It strikes near the root, where the rod gives little, and the tine
//! moves under it: how much of each mode it rings follows from the time it
//! lies there and from the place it strikes (the cantilever's own shapes),
//! not from a table.
//!
//! The pickup gives how fast the field through its coil changes, and that
//! field falls off either side of its middle as `1 / (1 + w²)` of the tip's
//! place `w`, in widths of the field. This one law with two numbers (how far
//! the tip swings, how far off the middle it rests) gives the first eight
//! harmonics of the measured piano to about 1.5 dB, from C2 to G6 and from the
//! softest stroke to the hardest. So all of the bark is here: a low tine
//! struck hard swings three or four widths and its harmonics stand OVER its
//! note; as it dies back into the field the note itself grows for seconds; a
//! high one swings a twentieth of a width and is nearly a sine. [`REACH`] is
//! that swing, key by key, as measured.
//!
//! No two keys are voiced alike (measured: a third to one and a half widths
//! off the middle), and [`Setup::age`] is how far they have drifted, in
//! voicing and in tuning.
//!
//! Fitted, not measured: the hammer's weight and contact, how much a damped
//! tine rings, the knock of the keys and the preamplifier.

use crate::filter::Biquad;
use crate::noise::White;
use crate::part::Part as _;
use crate::shape::AdaaTanh;
use crate::tube::own;
use std::f64::consts::TAU;

/// The keys: E1 to G7 (MIDI), a Stage 73's and three over it.
pub const RANGE: (f32, f32) = (28.0, 103.0);
/// How many.
pub const KEYS: usize = 76;
/// Modes a tine has here.
const MODES: usize = 4;

/// How the piano is set up: what its player and its technician turn. Every
/// one is held to its range ([`Setup::held`]); 1 (or 0) is the piano as
/// measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    /// How hard the hammers' rubber is: 0.25 felt-soft, 1 as made, 4 worn
    /// down to the wood.
    pub hammer: f32,
    /// Where along the tine the hammer lands: 0.2 by its root (more chime)
    /// to 0.78 by its second mode's still point (none).
    pub strike: f32,
    /// How close the pickups stand: 0.2 far (clean) to 3 (barks at a touch).
    pub close: f32,
    /// How far off a pickup's middle a tine rests: 0 (hollow, an octave up)
    /// to 3 (thin); 1 as measured.
    pub voicing: f32,
    /// How long the tines ring, times as long as measured: 0.05 to 2.
    pub ring: f32,
    /// How long a tine rings on under its damper, seconds in the middle of
    /// the keys: 0.03 to 2.
    pub damper: f32,
    /// How loud the keys knock and the dampers land: 0 to 4.
    pub knock: f32,
    /// How far tuning and voicing have drifted: 0 to 1.
    pub age: f32,
    /// How hard the preamplifier is driven, from its own (dB): 0 to 36.
    pub drive: f32,
    /// The preamplifier's two knobs (dB): under 150 Hz and over 1.6 kHz.
    pub bass: f32,
    pub treble: f32,
    /// The tremolo: swings a second (0.1 to 16) and how far across (0 to 1).
    pub rate: f32,
    pub depth: f32,
    /// Its volume, after all that (dB): -24 to 24.
    pub level: f32,
}

impl Setup {
    /// A Suitcase piano as it left the works, its tremolo on.
    pub const STAGE: Setup = Setup {
        hammer: 1.0,
        strike: 0.35,
        close: 1.0,
        voicing: 1.0,
        ring: 1.0,
        damper: 0.12,
        knock: 1.0,
        age: 0.2,
        drive: 0.0,
        bass: 0.0,
        treble: 0.0,
        rate: 4.6,
        depth: 0.5,
        level: 9.1,
    };

    /// Everything in its range; what is no number, as [`Setup::STAGE`] has
    /// it.
    pub fn held(self) -> Setup {
        let d = Setup::STAGE;
        let to =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        Setup {
            hammer: to(self.hammer, 0.25, 4.0, d.hammer),
            strike: to(self.strike, PLACES.0, PLACES.1, d.strike),
            close: to(self.close, 0.2, 3.0, d.close),
            voicing: to(self.voicing, 0.0, 3.0, d.voicing),
            ring: to(self.ring, 0.05, 2.0, d.ring),
            damper: to(self.damper, 0.03, 2.0, d.damper),
            knock: to(self.knock, 0.0, 4.0, d.knock),
            age: to(self.age, 0.0, 1.0, d.age),
            drive: to(self.drive, 0.0, 36.0, d.drive),
            bass: to(self.bass, -18.0, 18.0, d.bass),
            treble: to(self.treble, -18.0, 18.0, d.treble),
            rate: to(self.rate, 0.1, 16.0, d.rate),
            depth: to(self.depth, 0.0, 1.0, d.depth),
            level: to(self.level, -24.0, 24.0, d.level),
        }
    }
}

/// Widths of the field a tip swings to either side, struck as hard as can be
/// (measured, by the note), read in between on a line of its logarithm.
const REACH: [(f32, f32); 11] = [
    (28.0, 3.8),
    (40.0, 3.5),
    (50.0, 2.4),
    (59.0, 1.8),
    (65.0, 0.95),
    (71.0, 0.62),
    (76.0, 0.42),
    (81.0, 0.27),
    (86.0, 0.19),
    (96.0, 0.13),
    (103.0, 0.09),
];
/// Seconds the lowest mode rings to 60 dB under (measured).
const RING: [(f32, f32); 7] = [
    (28.0, 45.0),
    (40.0, 40.0),
    (50.0, 25.0),
    (65.0, 19.0),
    (76.0, 9.0),
    (86.0, 9.0),
    (96.0, 2.1),
];
/// Where the second mode stands over the first, and the third (measured).
const SECOND: [(f32, f32); 5] = [
    (28.0, 7.7),
    (50.0, 7.35),
    (76.0, 7.3),
    (86.0, 6.5),
    (96.0, 6.27),
];
const THIRD: f64 = 2.68;
const FOURTH: f64 = 4.95;
/// Seconds the second mode rings (measured), and the third's and the
/// fourth's share of that.
const CHIME: [(f32, f32); 4] = [(28.0, 1.1), (65.0, 1.1), (76.0, 0.6), (91.0, 0.14)];
const UPPER: [f64; 2] = [0.45, 0.2];
/// Widths a tine rests off its pickup's middle (measured: near it through the
/// middle of the keys, where a voicer hunts the bark, farther in the bass), and
/// how far the keys lie to either side of that.
const OFFSET: [(f32, f32); 6] = [
    (28.0, 1.1),
    (40.0, 0.85),
    (50.0, 0.6),
    (62.0, 0.5),
    (76.0, 0.46),
    (91.0, 0.44),
];
const APART: f64 = 0.28;

/// Where along a tine a hammer can be set to land: by its root, and by its
/// second mode's still point.
pub const PLACES: (f32, f32) = (0.2, 0.78);

/// The cantilever's wave numbers.
const WAVES: [f64; MODES] = [1.875_104_07, 4.694_091_13, 7.854_757_44, 10.995_540_73];

/// The hammer's weight at the tine (kg), its speed played as hard as can be
/// (m/s), the seconds it lies on a rigid thing at 1 m/s at A 440 and how that
/// goes with the pitch, and Hertz's power for its rubber.
const HEAD: f64 = 0.012;
const SPEED: f64 = 3.0;
const CONTACT: (f64, f64) = (0.0018, -0.3);
const POWER: f64 = 2.4;
/// The tine's weight as its lowest mode has it at the tip (kg) at A 440, and
/// how that goes with the pitch.
const WEIGHT: (f64, f64) = (0.000_35, -0.4);
/// The longest a hammer can lie on a tine (s).
const LONGEST: f64 = 0.03;

/// The whole instrument's loudness, and how much of the difference in
/// loudness between the keys its voicing evens out.
const GAIN: f64 = 0.12;
const EVEN: f64 = 0.7;
/// The preamplifier's push as it stands: a full chord is hardly bent.
const PUSH: f32 = 0.35;
/// How loud a chord is where it meets the bend (squared).
const LOUD: f32 = 0.02;
/// A key's knock on its bed (level, Hz, seconds) and a damper's landing.
const KNOCK: (f32, f32, f32) = (0.035, 95.0, 0.03);
const LANDS: (f32, f32) = (0.014, 0.018);
/// Seconds a staccato key is held.
const SHORT: f64 = 0.06;
/// A mode under this (m/s, squared, at the tip) is still.
const STILL: f64 = 1e-13;
/// Samples between two looks at what still rings.
const LOOK: u32 = 256;
/// Semitones a tine is bent at most.
const BENDS: f32 = 12.0;

/// How a key is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Pressed and held as the note is written.
    Note,
    /// Let go at once.
    Staccato,
    /// With the pedal down: its damper stays off when the key comes up.
    Ring,
}

/// `at` on a table's line (the logarithm of its values).
pub(crate) fn along(table: &[(f32, f32)], at: f32) -> f64 {
    let mut was: Option<(f32, f32)> = None;
    for &(x, y) in table {
        if at <= x {
            return match was {
                Some((x0, y0)) if x > x0 => {
                    let t = f64::from((at - x0) / (x - x0));
                    (f64::from(y0).ln() * (1.0 - t) + f64::from(y).ln() * t).exp()
                }
                _ => f64::from(y),
            };
        }
        was = Some((x, y));
    }
    was.map_or(1.0, |(_, y)| f64::from(y))
}

/// How far a cantilever's mode `n` moves at `x` of its length, against its
/// tip.
pub fn cantilever(n: usize, x: f64) -> f64 {
    let Some(b) = WAVES.get(n).copied() else {
        return 0.0;
    };
    let s = (b.cosh() + b.cos()) / (b.sinh() + b.sin());
    let shape = |z: f64| z.cosh() - z.cos() - s * (z.sinh() - z.sin());
    shape(b * x.clamp(0.0, 1.0)) / shape(b)
}

/// The field through a pickup's coil with the tip at `w` widths.
fn field(w: f64) -> f64 {
    1.0 / (1.0 + w * w)
}

/// A tremolo from side to side (a Suitcase piano's): the sound swings to one
/// speaker and back `hz` times a second, `depth` (0..1) of the way.
#[derive(Clone, Copy, Debug)]
pub struct Tremolo {
    phase: f32,
    step: f32,
    glide: f32,
    held: f32,
    pub depth: f32,
}

impl Tremolo {
    pub fn new(rate: f32, hz: f32, depth: f32) -> Tremolo {
        let mut tremolo = Tremolo {
            phase: 0.0,
            step: 0.0,
            glide: crate::smooth::coef(crate::rate(rate), 0.02),
            held: crate::unit(depth),
            depth,
        };
        tremolo.turn(rate, hz);
        tremolo
    }

    /// Swings `hz` times a second from here on.
    pub fn turn(&mut self, rate: f32, hz: f32) {
        let step = hz / rate;
        self.step = if step.is_finite() {
            step.clamp(0.0, 0.5)
        } else {
            0.0
        };
    }

    /// One sample, heard on the left and on the right.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let swing = crate::osc::sin_turns(self.phase);
        self.phase = (self.phase + self.step).fract();
        self.held += self.glide * (crate::unit(self.depth) - self.held);
        let depth = self.held;
        let x = if x.is_finite() { x } else { 0.0 };
        (
            x * (1.0 - 0.5 * depth * (1.0 + swing)),
            x * (1.0 - 0.5 * depth * (1.0 - swing)),
        )
    }
}

/// One mode of a tine, as its tip moves.
#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    /// Radians a sample, metres of swing a metre a second of speed is, and
    /// the seconds it rings free.
    turn: f64,
    wide: f64,
    ring: f64,
    /// The turn and shrink a sample, now.
    c: f64,
    s: f64,
    /// Its speed and its swing times its angular frequency (m/s).
    re: f64,
    im: f64,
    /// How the hammer's place moves in it, against the tip.
    at: f64,
}

impl Mode {
    /// Turned `bent` times as fast, ringing `seconds`.
    fn set(&mut self, bent: f64, seconds: f64, rate: f64) {
        let w = self.turn * bent;
        if !(w > 0.0 && w < 0.9 * std::f64::consts::PI) {
            (self.c, self.s, self.re, self.im) = (0.0, 0.0, 0.0, 0.0);
            return;
        }
        let r = (-6.907_755 / (seconds.max(1e-4) * rate)).exp();
        (self.c, self.s) = (r * w.cos(), r * w.sin());
    }

    /// Its swing (m) from its state.
    fn swing(&self) -> f64 {
        self.im * self.wide
    }

    fn energy(&self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

/// A hammer on its way to a tine or on it.
#[derive(Clone, Copy, Debug, Default)]
struct Hammer {
    on: bool,
    /// Where its head is (m), how fast it comes, the rubber's stiffness.
    y: f64,
    u: f64,
    stiff: f64,
    steps: u32,
    left: u32,
}

/// One key: its tine, its hammer, its damper, its pickup.
#[derive(Clone, Copy, Debug)]
struct Key {
    modes: [Mode; MODES],
    hammer: Hammer,
    /// Its place among the keys (MIDI), and against A 440.
    note: f32,
    up: f64,
    /// The tine's weight (kg) and the hammer's time on it (s).
    weight: f64,
    contact: f64,
    /// Widths of the field a metre is, how far off its middle the tip rests
    /// at a voicing of 1, and what brings the key level with the others.
    wide: f64,
    offset: f64,
    astray: f64,
    drift: f64,
    /// Samples a radian of its note is (what the field's change is read
    /// against), and the field last sample.
    per: f64,
    flux: f64,
    coupled: (f64, f64),
    /// Who holds it, whether its key is down, whether the pedal holds it
    /// alone, and samples a staccato key is yet held.
    owner: Option<u64>,
    down: bool,
    rings: bool,
    short: Option<u32>,
    /// How far its damper is on it (0 off, 1 on) as its modes are set now.
    damped: f64,
    live: bool,
    looked: u32,
    /// Its note's own bend (a ratio), level and tilt.
    bent: f64,
    level: f32,
    tilt: f32,
    dark: f32,
}

/// The electric piano. Stereo; allocates only in [`Tines::new`].
#[derive(Clone, Debug)]
pub struct Tines {
    rate: f64,
    setup: Setup,
    keys: Vec<Key>,
    /// The pedal: 0 up, 1 down, between them the dampers brush the tines.
    pedal: f64,
    /// What evens the keys, as the pickups stand now: a gain a key.
    even: Vec<f64>,
    /// What each is on its way to, and how aged it is heard.
    level: Vec<f64>,
    aged: f64,
    keep: f64,
    tilt: f32,
    /// The setup as it is heard (glides to what is asked).
    close: f64,
    voicing: f64,
    glide: f64,
    noise: White,
    thump: (f32, f32),
    thud: Biquad,
    landing: f32,
    hiss: Biquad,
    fades: (f32, f32),
    tube: AdaaTanh,
    push: f32,
    pushed: f32,
    volume: f32,
    wanted: f32,
    low: Biquad,
    high: Biquad,
    tremolo: Tremolo,
    silent: bool,
}

impl Tines {
    pub fn new(rate: f32, setup: Setup, seed: u32) -> Tines {
        let r = crate::tube::rate(rate);
        let rate = f64::from(r);
        let setup = setup.held();
        let keys: Vec<Key> = (0..KEYS)
            .map(|k| Key::new(rate, RANGE.0 + k as f32, seed, &setup))
            .collect();
        let mut tines = Tines {
            rate,
            even: vec![1.0; keys.len()],
            level: vec![1.0; keys.len()],
            aged: f64::from(setup.age),
            keys,
            setup,
            pedal: 0.0,
            keep: 1.0 - TAU * 20.0 / rate,
            tilt: (1.0 - (-TAU * 1_200.0 / rate).exp()) as f32,
            close: f64::from(setup.close),
            voicing: f64::from(setup.voicing),
            glide: f64::from(crate::smooth::coef(r, 0.02)),
            noise: White::new(seed ^ 0x71E5),
            thump: (0.0, 0.0),
            thud: Biquad::bandpass(r, KNOCK.1, 1.2),
            landing: 0.0,
            hiss: Biquad::bandpass(r, 900.0, 0.6),
            fades: ((-1.0 / (KNOCK.2 * r)).exp(), (-1.0 / (LANDS.1 * r)).exp()),
            tube: AdaaTanh::default(),
            wanted: 10f32.powf(setup.level / 20.0),
            volume: 10f32.powf(setup.level / 20.0),
            pushed: PUSH * 10f32.powf(setup.drive / 20.0),
            push: PUSH * 10f32.powf(setup.drive / 20.0),
            low: Biquad::lowshelf(r, 150.0, 0.7, setup.bass),
            high: Biquad::highshelf(r, 1_600.0, 0.7, setup.treble),
            tremolo: Tremolo::new(r, setup.rate, setup.depth),
            silent: true,
        };
        tines.level_keys();
        tines.even.clone_from(&tines.level);
        tines
    }

    /// How it is set up now.
    pub fn setup(&self) -> Setup {
        self.setup
    }

    /// Sets it up otherwise, sounding or not. The hammers' part is heard
    /// from the next stroke; the pickups glide there.
    pub fn set(&mut self, setup: Setup) {
        let setup = setup.held();
        if setup == self.setup {
            return;
        }
        let was = std::mem::replace(&mut self.setup, setup);
        let r = self.rate as f32;
        if setup.age != was.age || setup.ring != was.ring || setup.damper != was.damper {
            for key in &mut self.keys {
                key.set(self.rate, &setup);
            }
        }
        if (setup.close, setup.voicing, setup.age) != (was.close, was.voicing, was.age) {
            self.level_keys();
        }
        if setup.bass != was.bass {
            self.low.set(&[150.0, 0.7, setup.bass]);
        }
        if setup.treble != was.treble {
            self.high.set(&[1_600.0, 0.7, setup.treble]);
        }
        if setup.rate != was.rate {
            self.tremolo.turn(r, setup.rate);
        }
        self.pushed = PUSH * 10f32.powf(setup.drive / 20.0);
        self.wanted = 10f32.powf(setup.level / 20.0);
        self.tremolo.depth = setup.depth;
    }

    /// Every key's gain, so that all are about as loud played medium hard
    /// wherever the pickups stand (as a technician sets them).
    fn level_keys(&mut self) {
        let (close, voicing) = (f64::from(self.setup.close), f64::from(self.setup.voicing));
        for (even, key) in self.level.iter_mut().zip(&self.keys) {
            let swing = 0.7 * along(&REACH, key.note) * close;
            let rest = key.rests(voicing, f64::from(self.setup.age));
            let (mut sum, mut was) = (0.0, field(-rest));
            const STEPS: usize = 48;
            for i in 1..=STEPS {
                let turn = TAU * i as f64 / STEPS as f64;
                let now = field(swing * turn.sin() - rest);
                sum += (now - was).powi(2);
                was = now;
            }
            // (The change a radian, as the coil gives it.)
            let loud = (sum / STEPS as f64).sqrt() * STEPS as f64 / TAU;
            *even = loud.max(1e-3).powf(-EVEN);
        }
    }

    /// The key that plays `note` (MIDI).
    pub fn key_of(note: f32) -> Option<usize> {
        let near = note.is_finite() && (RANGE.0 - 1e-3..=RANGE.1 + 1e-3).contains(&note);
        near.then(|| ((note - RANGE.0).round().max(0.0) as usize).min(KEYS - 1))
    }

    /// Strikes the key of `note` at `vel` (0..1) for `owner`, with the
    /// hammers and at the place it is set up with. False where no key was
    /// touched.
    pub fn play(&mut self, press: Press, note: f32, vel: f32, owner: Option<u64>) -> bool {
        let (hammer, strike) = (self.setup.hammer, self.setup.strike);
        self.play_with(press, note, vel, owner, (hammer, strike))
    }

    /// The same with a hammer of its own hardness, at a place of its own.
    pub fn play_with(
        &mut self,
        press: Press,
        note: f32,
        vel: f32,
        owner: Option<u64>,
        (hammer, strike): (f32, f32),
    ) -> bool {
        let Setup { hammer, strike, .. } = Setup {
            hammer,
            strike,
            ..self.setup
        }
        .held();
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let Some(key) = Tines::key_of(note).and_then(|k| self.keys.get_mut(k)) else {
            return false;
        };
        if vel <= 0.0 {
            return false;
        }
        (key.owner, key.down, key.rings) = (owner, true, press == Press::Ring);
        key.short = (press == Press::Staccato).then_some((SHORT * self.rate) as u32);
        (key.level, key.tilt, key.bent) = (1.0, 0.0, 1.0);
        if !key.live {
            key.still();
        }
        key.live = true;
        key.damp(0.0, self.rate, &self.setup);
        key.strikes_at(f64::from(strike));
        key.throw(f64::from(vel) * SPEED, f64::from(hammer), self.rate);
        let low = 1.0 - 0.5 * (key.note - RANGE.0) / (RANGE.1 - RANGE.0);
        self.thump.0 = self.thump.0.max(vel * vel * low * self.setup.knock);
        self.silent = false;
        true
    }

    /// The key `owner` holds comes up. True if there is one.
    pub fn let_go(&mut self, owner: u64) -> bool {
        let Some(key) = self.keys.iter_mut().find(|k| k.owner == Some(owner)) else {
            return false;
        };
        key.owner = None;
        self.landing = self
            .landing
            .max(key.comes_up(self.pedal, self.rate, &self.setup) * self.setup.knock);
        true
    }

    /// The pedal: 0 up, 1 down; between them the dampers brush the tines.
    pub fn pedal(&mut self, down: f32) {
        let down = f64::from(crate::unit(down));
        if down == self.pedal {
            return;
        }
        self.pedal = down;
        for key in &mut self.keys {
            if key.live && !key.down {
                let on = if key.rings { 0.0 } else { 1.0 - down };
                key.damp(on, self.rate, &self.setup);
            }
        }
    }

    /// Bend (semitones), level (a factor) and tilt (-1 dark .. 1 bright) of
    /// every held key, by its owner.
    pub fn express(&mut self, mut of: impl FnMut(u64) -> (f32, f32, f32)) {
        for key in self.keys.iter_mut().filter(|k| k.live) {
            if let Some(owner) = key.owner {
                key.express(of(owner), self.rate, &self.setup);
            }
        }
    }

    /// The same for one owner's key.
    pub fn express_one(&mut self, owner: u64, how: (f32, f32, f32)) {
        for key in self.keys.iter_mut().filter(|k| k.owner == Some(owner)) {
            key.express(how, self.rate, &self.setup);
        }
    }

    /// Whether nothing rings, knocks or is held.
    pub fn quiet(&self) -> bool {
        self.silent
    }

    /// One sample, left and right.
    pub fn run(&mut self) -> (f32, f32) {
        self.close += self.glide * (f64::from(self.setup.close) - self.close);
        self.voicing += self.glide * (f64::from(self.setup.voicing) - self.voicing);
        self.push += self.glide as f32 * (self.pushed - self.push);
        let (mut out, mut any) = (0.0f64, false);
        self.aged += self.glide * (f64::from(self.setup.age) - self.aged);
        let age = self.aged;
        let levels = self.even.iter_mut().zip(&self.level);
        for (key, (even, to)) in self.keys.iter_mut().zip(levels) {
            *even += self.glide * (to - *even);
            if !key.live {
                continue;
            }
            any = true;
            if let Some(left) = key.short {
                key.short = left.checked_sub(1);
                if left == 0 {
                    let lands = key.comes_up(self.pedal, self.rate, &self.setup);
                    self.landing = self.landing.max(lands * self.setup.knock);
                }
            }
            let rest = key.rests(self.voicing, age);
            out += *even * key.run(self.rate, self.close, rest, self.keep, self.tilt);
        }
        let mut y = (GAIN * out) as f32;
        // The keys' knock and the dampers landing.
        let white = self.noise.sample();
        let (thump, landing) = (self.thump, self.landing);
        if thump.0 > 1e-5 || thump.1 > 1e-5 || landing > 1e-5 {
            any = true;
            self.thump.1 += 0.02 * (thump.0 - thump.1);
            self.thump.0 *= self.fades.0;
            self.landing *= self.fades.1;
        }
        y += self.thud.run(white * thump.1 * KNOCK.0 * 12.0);
        y += self.hiss.run(white * landing * LANDS.0 * 4.0);
        // The preamplifier.
        y = self.high.run(self.low.run(y));
        // (What the bend takes from a chord is given back.)
        let push = self.push;
        y = self.tube.run(push * y) / push * (1.0 + LOUD * push * push).sqrt();
        if !y.is_finite() {
            for key in &mut self.keys {
                key.still();
                key.live = false;
            }
            (self.thump, self.landing) = ((0.0, 0.0), 0.0);
            y = 0.0;
        }
        self.silent = !any;
        self.volume += self.glide as f32 * (self.wanted - self.volume);
        self.tremolo.run(self.volume * y)
    }
}

impl Key {
    fn new(rate: f64, note: f32, seed: u32, setup: &Setup) -> Key {
        let hz = f64::from(crate::hz(note));
        let up = hz / 440.0;
        let k = note as u32;
        // (One key against the next: from -1 to 1, its own for good.)
        let own = |which| f64::from(own(seed, k, which)) * 2.0 - 1.0;
        let second = along(&SECOND, note) * (1.0 + 0.012 * own(1));
        let chime = along(&CHIME, note);
        let ratios = [1.0, second, second * THIRD, second * FOURTH];
        let rings = [
            along(&RING, note) * (1.0 + 0.2 * own(2)),
            chime,
            chime * UPPER[0],
            chime * UPPER[1],
        ];
        let mut modes = [Mode::default(); MODES];
        for ((m, ratio), ring) in modes.iter_mut().zip(ratios).zip(rings) {
            (m.turn, m.wide, m.ring) = (TAU * hz * ratio / rate, 1.0 / (TAU * hz * ratio), ring);
        }
        let mut key = Key {
            modes,
            hammer: Hammer::default(),
            note,
            up,
            weight: WEIGHT.0 * up.powf(WEIGHT.1),
            contact: CONTACT.0 * up.powf(CONTACT.1),
            wide: 1.0,
            offset: along(&OFFSET, note),
            astray: APART * own(3),
            drift: own(4),
            per: rate / (TAU * hz),
            flux: 0.0,
            coupled: (0.0, 0.0),
            owner: None,
            down: false,
            rings: false,
            short: None,
            damped: 0.0,
            live: false,
            looked: 0,
            bent: 1.0,
            level: 1.0,
            tilt: 0.0,
            dark: 0.0,
        };
        // How far the tine as made swings struck as hard as can be is what
        // the pickup's field is measured by: strike it once and see.
        key.strikes_at(f64::from(Setup::STAGE.strike));
        key.set(
            rate,
            &Setup {
                age: 0.0,
                ring: 1.0,
                ..*setup
            },
        );
        key.throw(SPEED, 1.0, rate);
        while key.hammer.on {
            key.strike(rate);
            key.turns();
        }
        let first = key.modes.first().copied().unwrap_or_default();
        let swing = first.energy().sqrt() / (first.turn * rate).max(1e-9);
        key.wide = along(&REACH, note) / swing.max(1e-9);
        key.still();
        key.strikes_at(f64::from(setup.strike));
        key.set(rate, setup);
        key
    }

    /// The hammer lands at `x` of the tine. (The lowest mode is given as
    /// much wherever it lands: a player at another place plays as loud.)
    fn strikes_at(&mut self, x: f64) {
        let first = cantilever(0, x).max(1e-6);
        let made = cantilever(0, f64::from(Setup::STAGE.strike));
        for (n, m) in self.modes.iter_mut().enumerate() {
            m.at = cantilever(n, x) / first * made;
        }
    }

    /// Widths the tip rests off its pickup's middle.
    fn rests(&self, voicing: f64, age: f64) -> f64 {
        // (New, the keys lie half as far apart as on the measured one, a
        // piano some 45 years old.)
        let apart = 0.5 + 1.5 * age;
        voicing * (self.offset + self.astray * apart).max(0.05)
    }

    /// Its modes as it is bent, tuned and damped.
    fn set(&mut self, rate: f64, setup: &Setup) {
        // (A spring that slipped: up to a sixth of a tone.)
        let cents = f64::from(setup.age) * f64::from(setup.age) * 32.0 * self.drift;
        let bent = self.bent * (cents / 1200.0).exp2();
        let middle = f64::from(setup.damper);
        let felt = (middle * self.up.powf(-0.35)).clamp(0.02, 4.0);
        for (n, m) in self.modes.iter_mut().enumerate() {
            let free = m.ring * f64::from(setup.ring);
            // (The felt takes the high modes sooner.)
            let shut = (felt / (1.0 + n as f64)).min(free);
            let seconds = (free.ln() * (1.0 - self.damped) + shut.ln() * self.damped).exp();
            m.set(bent, seconds, rate);
        }
    }

    /// Its damper so far on the tine.
    fn damp(&mut self, on: f64, rate: f64, setup: &Setup) {
        if on != self.damped || self.bent != 1.0 || on == 0.0 {
            self.damped = on;
            self.set(rate, setup);
        }
    }

    /// The key comes up: its damper falls as far as the pedal lets it. How
    /// loud it lands.
    fn comes_up(&mut self, pedal: f64, rate: f64, setup: &Setup) -> f32 {
        (self.down, self.short) = (false, None);
        let on = if self.rings { 0.0 } else { 1.0 - pedal };
        self.damp(on, rate, setup);
        on as f32
    }

    fn express(&mut self, (bend, level, tilt): (f32, f32, f32), rate: f64, setup: &Setup) {
        let held =
            |x: f32, lo: f32, hi: f32, or: f32| if x.is_finite() { x.clamp(lo, hi) } else { or };
        self.level = held(level, 0.0, 16.0, 1.0);
        self.tilt = held(tilt, -1.0, 1.0, 0.0);
        let bend = held(bend, -BENDS, BENDS, 0.0);
        let bent = if bend == 0.0 {
            1.0
        } else {
            (f64::from(bend) / 12.0).exp2()
        };
        if bent != self.bent {
            self.bent = bent;
            self.set(rate, setup);
        }
    }

    fn still(&mut self) {
        for m in &mut self.modes {
            (m.re, m.im) = (0.0, 0.0);
        }
        self.hammer = Hammer::default();
        (self.flux, self.coupled, self.dark) = (0.0, (0.0, 0.0), 0.0);
    }

    /// The hammer comes at `speed` (m/s), its rubber `hard` times as hard.
    fn throw(&mut self, speed: f64, hard: f64, rate: f64) {
        let contact = self.contact / hard;
        // (On a rigid thing at 1 m/s it is on it for `contact`: squeezed to
        // `contact / 2.9`, whose spring takes just that speed away.)
        let squeeze = contact / 2.9;
        let stiff = (POWER + 1.0) * HEAD / (2.0 * squeeze.powf(POWER + 1.0));
        let on = contact * speed.max(0.03).powf(-(POWER - 1.0) / (POWER + 1.0));
        self.hammer = Hammer {
            on: true,
            y: self.under(),
            u: speed,
            stiff,
            steps: (32.0 / (on * rate).max(1e-3)).ceil().clamp(1.0, 48.0) as u32,
            left: (LONGEST * rate) as u32,
        };
    }

    /// Where the tine is under the hammer (m).
    fn under(&self) -> f64 {
        self.modes.iter().map(|m| m.at * m.swing()).sum()
    }

    /// The hammer on the tine for one sample.
    fn strike(&mut self, rate: f64) {
        let place = self.under();
        let speed: f64 = self.modes.iter().map(|m| m.at * m.re).sum();
        // (How much the tine itself gives under a push within the sample.)
        let gives: f64 = self.modes.iter().map(|m| m.at * m.at).sum::<f64>() / self.weight;
        let h = &mut self.hammer;
        let dt = 1.0 / (rate * f64::from(h.steps.max(1)));
        let (mut tine, mut gave, mut squeeze) = (place, 0.0, 0.0);
        for _ in 0..h.steps.max(1) {
            squeeze = h.y - tine;
            let push = if squeeze > 0.0 {
                h.stiff * squeeze.powf(POWER) * dt
            } else {
                0.0
            };
            gave += push;
            h.u -= push / HEAD;
            h.y += h.u * dt;
            tine += (speed + gave * gives) * dt;
        }
        h.left = h.left.saturating_sub(1);
        if h.left == 0 || (squeeze <= 0.0 && h.u <= speed + gave * gives) {
            h.on = false;
        }
        for m in self.modes.iter_mut().filter(|m| m.c != 0.0 || m.s != 0.0) {
            m.re += m.at * gave / self.weight;
        }
    }

    /// Every mode one sample on.
    fn turns(&mut self) {
        for m in &mut self.modes {
            (m.re, m.im) = (m.c * m.re - m.s * m.im, m.s * m.re + m.c * m.im);
        }
    }

    fn run(&mut self, rate: f64, close: f64, rest: f64, keep: f64, tilt: f32) -> f64 {
        if self.hammer.on {
            self.strike(rate);
        }
        self.turns();
        let tip: f64 = self.modes.iter().map(|m| m.swing()).sum();
        // What the coil gives: how fast the field changes, a radian of the
        // note, its slow drift taken out.
        let flux = field(self.wide * close * tip - rest) - field(rest);
        let coil = (flux - self.flux) * self.per;
        self.flux = flux;
        let (given, out) = self.coupled;
        let y = coil - given + keep * out;
        self.coupled = (coil, y);
        self.looked += 1;
        if self.looked >= LOOK {
            self.looked = 0;
            let energy: f64 = self.modes.iter().map(Mode::energy).sum();
            if energy < STILL && !self.hammer.on && y.abs() < 1e-6 {
                self.still();
                (self.live, self.owner) = (false, None);
            }
        }
        let mut y = y as f32;
        self.dark += tilt * (y - self.dark);
        if self.tilt != 0.0 {
            y = self.dark + (1.0 + self.tilt) * (y - self.dark);
        }
        f64::from(y * self.level)
    }
}

crate::restore_fields!(Tines {
    rate,
    setup,
    keys,
    pedal,
    even,
    level,
    aged,
    keep,
    tilt,
    close,
    voicing,
    glide,
    noise,
    thump,
    thud,
    landing,
    hiss,
    fades,
    tube,
    push,
    pushed,
    volume,
    wanted,
    low,
    high,
    tremolo,
    silent
});
crate::restore_copy!(Key, Setup, Tremolo);
