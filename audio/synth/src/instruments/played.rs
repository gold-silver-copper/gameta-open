//! Eight instruments, each made from its own excitation and its own
//! body: what the list lacked where its deck was thinnest (the
//! East Asian voices, the free reeds, the electronic oddities).
//!
//! - reeds: the accordion (free reeds in musette or master, a bellows and
//!   its cassotto);
//! - bowed and blown: the erhu (a bow's Helmholtz saw through a python
//!   skin, sliding between notes), the shakuhachi (breath locked to the
//!   bore, the meri scoop, the muraiki burst);
//! - circuits: the theremin (one gliding heterodyne tone), the talkbox (a
//!   synth through a mouth that shapes a vowel each note), the FM bass
//!   (an operator whose index falls after the attack).
//!
//! Each is played as a node ([`crate::instruments::node::played`]): its notes'
//! engines here, through its body.

use crate::instruments::{Family, Kind};
use dsp::Part as _;
use dsp::{Biquad, Svf, White};
use std::f32::consts::TAU;

/// One of the instruments made here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    /// The accordion in musette (three 8' reeds, two tuned wet either
    /// side), in master (16', 8', 4'), and the bandoneon (8' and its
    /// octave): one register an instrument, every key of a chord on it.
    Accordion,
    MasterAccordion,
    Bandoneon,
    Erhu,
    Shakuhachi,
    Theremin,
    Talkbox,
    FmBass,
}

impl Played {
    pub const ALL: [Played; 8] = [
        Played::Accordion,
        Played::MasterAccordion,
        Played::Bandoneon,
        Played::Erhu,
        Played::Shakuhachi,
        Played::Theremin,
        Played::Talkbox,
        Played::FmBass,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Played::Accordion => "accordion",
            Played::MasterAccordion => "master accordion",
            Played::Bandoneon => "bandoneon",
            Played::Erhu => "erhu",
            Played::Shakuhachi => "shakuhachi",
            Played::Theremin => "theremin",
            Played::Talkbox => "talkbox",
            Played::FmBass => "fm bass",
        }
    }

    /// What it is, in plain words (at most [`crate::instruments::SAYS_MAX`] letters).
    pub fn says(self) -> &'static str {
        match self {
            Played::Accordion => "reeds blown by a bellows: a wavering, reedy folk sound",
            Played::MasterAccordion => {
                "an accordion with its low and high reeds: full and organ-like"
            }
            Played::Bandoneon => "a tango's bellows: a reed and its octave, dark and dry",
            Played::Erhu => "a Chinese two-string fiddle: nasal, sliding, singing",
            Played::Shakuhachi => "a Japanese bamboo flute: breathy, bending into notes",
            Played::Theremin => "an eerie, pure electronic tone that glides between notes",
            Played::Talkbox => "a synth played through a mouth: each note says a vowel",
            Played::FmBass => "a punchy digital bass: a bright twang over a round low",
        }
    }

    /// Its lowest and highest notes (MIDI).
    pub fn range(self) -> (f32, f32) {
        match self {
            // The treble keys, F3 to A6, and the bass side under them.
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => (41.0, 93.0),
            // The inner string's D4 up the outer's fingerboard.
            Played::Erhu => (62.0, 93.0),
            // A 1.8 shakuhachi: D4 in its low register to the third.
            Played::Shakuhachi => (62.0, 90.0),
            Played::Theremin => (48.0, 96.0),
            Played::Talkbox => (40.0, 84.0),
            Played::FmBass => (24.0, 60.0),
        }
    }

    /// What it is for in a band.
    pub fn kind(self) -> Kind {
        match self {
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Kind::Chords,
            Played::FmBass => Kind::Bass,
            _ => Kind::Lead,
        }
    }

    /// How it is sounded.
    pub fn family(self) -> Family {
        match self {
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Family::FreeReed,
            Played::Erhu => Family::Bowed,
            Played::Shakuhachi => Family::Flute,
            Played::Theremin | Played::Talkbox | Played::FmBass => Family::Synth,
        }
    }

    /// Whether it plays one note at a time, a new note slurred on.
    pub fn mono(self) -> bool {
        use Played::*;
        !matches!(self, Accordion | MasterAccordion | Bandoneon)
    }

    /// A note's engine of it, made in `air`, and its level (a factor).
    pub(crate) fn engine(self, air: &mut Air) -> (Sounder, f32) {
        match self {
            Played::Accordion => (Sounder::Reeds(Reeds::new(MUSETTE)), 0.035),
            Played::MasterAccordion => (Sounder::Reeds(Reeds::new(MASTER)), 0.035),
            Played::Bandoneon => (Sounder::Reeds(Reeds::new(BANDONEON)), 0.035),
            Played::Erhu => (Sounder::Bow(Bow::new(air)), 0.094),
            Played::Shakuhachi => (Sounder::Breath(Breath::new(air)), 0.15),
            Played::Theremin => (Sounder::Aether(Aether::default()), 0.3),
            Played::Talkbox => {
                let first = air.white.sample();
                (Sounder::Mouth(Mouth::new(first, air)), 0.38)
            }
            Played::FmBass => (Sounder::Operator(Operator::default()), 0.42),
        }
    }

    /// The body all its notes sound through, at `rate`.
    pub(crate) fn body(self, rate: f32) -> Body {
        let shell = |bands: &[Band]| Body::Shell(Shell::new(rate, bands));
        match self {
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => {
                Body::Bellows(Bellows::new(rate))
            }
            Played::Erhu => shell(&ERHU_SHELL),
            Played::Shakuhachi => shell(&FLUTE_SHELL),
            Played::Theremin | Played::Talkbox => shell(&PLAIN),
            Played::FmBass => shell(&FM_SHELL),
        }
    }
}

// ---------------------------------------------------------------------------
// Small parts.

dsp::restored! {
    /// What a note's engine sounds in: its own noise, the rate (Hz), and how
    /// far its pitch is bent now (a ratio).
    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Air {
        pub(crate) white: White,
        pub(crate) rate: f32,
        pub(crate) bend: f32,
    }
}

impl Air {
    pub(crate) fn new(rate: f32, seed: u32) -> Air {
        Air {
            white: White::new(seed),
            rate: dsp::rate(rate),
            bend: 1.0,
        }
    }

    /// A per-sample factor that takes a level down 60 dB in `t60` seconds.
    fn fall(&self, t60: f32) -> f32 {
        (-6.907_755 / (t60.max(1e-4) * self.rate)).exp()
    }

    /// A per-sample step that covers a distance in `seconds`.
    fn per(&self, seconds: f32) -> f32 {
        1.0 / (seconds.max(1e-4) * self.rate)
    }

    /// A one-pole low-pass at `hz`: its coefficient.
    fn smooth(&self, hz: f32) -> f32 {
        1.0 - (-TAU * hz.clamp(1.0, self.rate * 0.45) / self.rate).exp()
    }

    /// `seconds` in frames.
    fn frames(&self, seconds: f32) -> u32 {
        (seconds * self.rate) as u32
    }
}

/// The sine of `phase` cycles: a polynomial, near enough (1e-6) and cheap.
fn sine(phase: f32) -> f32 {
    let t = phase - phase.floor();
    let x = if t < 0.25 {
        t
    } else if t < 0.75 {
        0.5 - t
    } else {
        t - 1.0
    };
    let a = x * TAU;
    let a2 = a * a;
    a * (1.0 - a2 / 6.0 * (1.0 - a2 / 20.0 * (1.0 - a2 / 42.0 * (1.0 - a2 / 72.0))))
}

/// The step of a band-limited edge at phase `t` for a wave stepping `dt`
/// cycles a sample.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// A band-limited saw at phase `t` (0..1).
fn saw(t: f32, dt: f32) -> f32 {
    2.0 * t - 1.0 - blep(t, dt)
}

/// A band-limited pulse of duty `duty` at phase `t`.
fn pulse(t: f32, dt: f32, duty: f32) -> f32 {
    let u = t + 1.0 - duty;
    let u = u - u.floor();
    saw(t, dt) - saw(u, dt)
}

/// Moves on a phase of `cycles`, kept in 0..1.
fn turn(phase: &mut f32, cycles: f32) {
    *phase += cycles;
    *phase -= phase.floor();
}

/// The band of a state-variable filter at `q`, at a gain of one on its
/// centre: a formant, a bore's resonance.
fn band(f: &mut Svf, x: f32, q: f32) -> f32 {
    f.outputs(x).band / q.max(0.1)
}

// ---------------------------------------------------------------------------
// The keyboard: notes on engines, through a body.

/// One note's sound maker.
pub(crate) trait Engine: Send {
    /// A note of `hz` at `loud` begins.
    fn start(&mut self, hz: f32, loud: f32, air: &mut Air);
    /// A new note on a sounding one, slurred (a mono voice's legato).
    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.start(hz, loud, air);
    }
    /// The key is let go.
    fn stop(&mut self, air: &Air);
    fn run(&mut self, air: &mut Air) -> f32;
    fn sounding(&self) -> bool;
    /// The note just started, as it is `age` samples in (a note entered
    /// late): a sustained engine is sounding there, with no attack; a
    /// struck one strikes from its start.
    fn enter(&mut self, _age: u64, _air: &Air) {}
}

/// What all its notes sound through: from one sum to two sides.
pub(crate) trait Room: Send {
    fn run(&mut self, x: f32) -> (f32, f32);
}

/// A note's engine, of whichever instrument.
#[derive(Clone, Debug)]
pub(crate) enum Sounder {
    Reeds(Reeds),
    Bow(Bow),
    Breath(Breath),
    Aether(Aether),
    Mouth(Mouth),
    Operator(Operator),
}

macro_rules! each {
    ($on:expr, $e:ident => $do:expr) => {
        match $on {
            Sounder::Reeds($e) => $do,
            Sounder::Bow($e) => $do,
            Sounder::Breath($e) => $do,
            Sounder::Aether($e) => $do,
            Sounder::Mouth($e) => $do,
            Sounder::Operator($e) => $do,
        }
    };
}

impl Engine for Sounder {
    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        each!(self, e => e.start(hz, loud, air))
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        each!(self, e => e.glide(hz, loud, air))
    }

    fn stop(&mut self, air: &Air) {
        each!(self, e => e.stop(air))
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        each!(self, e => e.run(air))
    }

    fn sounding(&self) -> bool {
        each!(self, e => e.sounding())
    }

    fn enter(&mut self, age: u64, air: &Air) {
        each!(self, e => e.enter(age, air))
    }
}

impl dsp::Restore for Sounder {
    /// As made (an engine is made of one kind and stays it: of another
    /// kind, `made` is not its own, and it is left).
    fn restore(&mut self, made: &Sounder) {
        match (self, made) {
            (Sounder::Reeds(a), Sounder::Reeds(b)) => *a = *b,
            (Sounder::Bow(a), Sounder::Bow(b)) => *a = *b,
            (Sounder::Breath(a), Sounder::Breath(b)) => *a = *b,
            (Sounder::Aether(a), Sounder::Aether(b)) => *a = *b,
            (Sounder::Mouth(a), Sounder::Mouth(b)) => *a = *b,
            (Sounder::Operator(a), Sounder::Operator(b)) => *a = *b,
            _ => {}
        }
    }
}

/// The body every note of one of them sounds through.
#[derive(Clone, Debug)]
pub(crate) enum Body {
    Shell(Shell),
    Bellows(Bellows),
}

impl Body {
    pub(crate) fn run(&mut self, x: f32) -> (f32, f32) {
        match self {
            Body::Shell(b) => b.run(x),
            Body::Bellows(b) => b.run(x),
        }
    }
}

impl dsp::Restore for Body {
    /// As made (of another kind, `made` is not its own, and it is left).
    fn restore(&mut self, made: &Body) {
        match (self, made) {
            (Body::Shell(a), Body::Shell(b)) => a.restore(b),
            (Body::Bellows(a), Body::Bellows(b)) => a.restore(b),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Rooms.

dsp::restored! {
    /// A body of fixed resonances, heard the same on both sides.
    #[derive(Clone, Debug)]
    pub(crate) struct Shell {
        filters: Vec<Biquad>,
    }
}

/// A body's filters: (kind, hz, q, dB).
#[derive(Clone, Copy)]
enum Band {
    High(f32, f32),
    Low(f32, f32),
    Peak(f32, f32, f32),
}

impl Shell {
    fn new(rate: f32, bands: &[Band]) -> Shell {
        let rate = dsp::rate(rate);
        let made = bands.iter().map(|b| match *b {
            Band::High(f, q) => Biquad::highpass(rate, f, q),
            Band::Low(f, q) => Biquad::lowpass(rate, f, q),
            Band::Peak(f, q, db) => Biquad::peak(rate, f, q, db),
        });
        Shell {
            filters: made.collect(),
        }
    }
}

impl Room for Shell {
    fn run(&mut self, x: f32) -> (f32, f32) {
        let y = self.filters.iter_mut().fold(x, |x, f| f.run(x));
        (y, y)
    }
}

const PLAIN: [Band; 1] = [Band::High(30.0, 0.7)];
/// A python skin on a small hexagonal box: no low end, a nasal middle.
const ERHU_SHELL: [Band; 5] = [
    Band::High(300.0, 0.7),
    Band::Peak(560.0, 1.6, 8.0),
    Band::Peak(1300.0, 2.0, 6.0),
    Band::Peak(3000.0, 2.0, 3.0),
    Band::Low(7000.0, 0.7),
];
const FLUTE_SHELL: [Band; 2] = [Band::High(200.0, 0.7), Band::Low(9000.0, 0.7)];
const FM_SHELL: [Band; 1] = [Band::High(25.0, 0.7)];

dsp::restored! {
    /// The accordion's bellows and its cassotto: the chamber the reeds
    /// speak into, and the slow unsteadiness of an arm drawing air.
    #[derive(Clone, Debug)]
    pub(crate) struct Bellows {
        shell: Shell,
        rate: f32,
        arm: f32,
    }
}

impl Bellows {
    pub(crate) fn new(rate: f32) -> Bellows {
        Bellows {
            shell: Shell::new(
                rate,
                &[
                    Band::High(110.0, 0.7),
                    Band::Peak(1100.0, 1.2, 5.0),
                    Band::Peak(2600.0, 2.0, 2.0),
                    Band::Low(7000.0, 0.7),
                ],
            ),
            rate: dsp::rate(rate),
            arm: 0.0,
        }
    }
}

impl Room for Bellows {
    fn run(&mut self, x: f32) -> (f32, f32) {
        turn(&mut self.arm, 0.37 / self.rate);
        let x = x * (1.0 + 0.035 * sine(self.arm));
        self.shell.run(x)
    }
}

// ---------------------------------------------------------------------------
// The accordion's reeds.

/// Reeds a key opens: (pitch ratio, level). Musette: three 8' reeds, two
/// tuned wet either side; master: 16', 8', 4'; bandoneon: 8' and its
/// octave.
const MUSETTE: [(f32, f32); 3] = [(1.0, 1.0), (1.0081, 0.8), (0.9920, 0.8)];
const MASTER: [(f32, f32); 3] = [(0.5, 0.6), (1.0, 1.0), (2.0, 0.35)];
const BANDONEON: [(f32, f32); 3] = [(1.0, 1.0), (2.0, 0.5), (1.0, 0.0)];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reeds {
    reeds: [(f32, f32); 3],
    phases: [f32; 3],
    hz: f32,
    env: f32,
    gate: bool,
    loud: f32,
    lp: f32,
    bright: f32,
}

impl Reeds {
    pub(crate) fn new(reeds: [(f32, f32); 3]) -> Reeds {
        Reeds {
            reeds,
            phases: [0.0; 3],
            hz: 220.0,
            env: 0.0,
            gate: false,
            loud: 0.0,
            lp: 0.0,
            bright: 0.5,
        }
    }
}

impl Engine for Reeds {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            self.env = 1.0;
        }
    }

    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.hz = hz;
        for p in &mut self.phases {
            *p = 0.5 + 0.5 * air.white.sample();
        }
        self.gate = true;
        // The bellows' pressure: louder and brighter together.
        self.loud = loud.min(1.2);
        self.bright = air.smooth(900.0 + 4200.0 * loud.min(1.0));
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.env = if self.gate {
            // (A free reed takes a moment to speak.)
            self.env + (1.0 - self.env) * air.per(0.03) * 3.0
        } else {
            self.env * air.fall(0.25)
        };
        let mut y = 0.0;
        for (p, &(ratio, level)) in self.phases.iter_mut().zip(&self.reeds) {
            if level == 0.0 {
                continue;
            }
            let dt = (self.hz * air.bend * ratio / air.rate).min(0.45);
            turn(p, dt);
            // The air through the slot the reed swings in and out of:
            // a narrow pulse.
            y += level * pulse(*p, dt, 0.3);
        }
        self.lp += (y - self.lp) * self.bright;
        self.lp * self.env * self.loud
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5
    }
}

// ---------------------------------------------------------------------------
// Mono leads: the erhu, the shakuhachi, the theremin, the talkbox, the FM bass.

/// A pitch that slides to where it is sent, in octaves a sample.
#[derive(Clone, Copy, Debug, Default)]
struct Slide {
    now: f32,
    to: f32,
    step: f32,
}

impl Slide {
    fn at(&mut self, hz: f32) {
        self.now = hz.log2();
        self.to = self.now;
    }

    fn go(&mut self, hz: f32, seconds: f32, air: &Air) {
        self.to = hz.log2();
        self.step = air.per(seconds) * 4.0;
    }

    /// There already.
    fn landed(&mut self) {
        self.now = self.to;
    }

    fn hz(&mut self) -> f32 {
        self.now += (self.to - self.now) * self.step.min(1.0);
        self.now.exp2()
    }
}

/// The erhu: the bow drives its string in Helmholtz motion (a sawtooth),
/// unsteady with the bow's pressure and its hair's noise, heard through
/// the python skin; the left hand slides from note to note and sways.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bow {
    pitch: Slide,
    phase: f32,
    env: f32,
    level: f32,
    gate: bool,
    age: u32,
    vib: f32,
    jitter: f32,
    hair: Svf,
}

impl Bow {
    pub(crate) fn new(air: &Air) -> Bow {
        Bow {
            pitch: Slide::default(),
            phase: 0.0,
            env: 0.0,
            level: 0.0,
            gate: false,
            age: 0,
            vib: 0.0,
            jitter: 0.0,
            hair: Svf::new(air.rate, 2600.0, 1.2),
        }
    }
}

impl Engine for Bow {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            self.env = self.level;
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
            self.pitch.landed();
        }
    }

    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        // (A bowed note is found from a little under it.)
        self.pitch.at(hz * 0.966);
        self.pitch.go(hz, 0.05, air);
        self.level = loud.min(1.2).powf(0.8);
        self.gate = true;
        self.age = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        // The slide: the finger moves along the string, audibly.
        self.pitch.go(hz, 0.09, air);
        self.level = loud.min(1.2).powf(0.8);
        self.gate = true;
        self.age = self.age.min(air.frames(0.15));
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.age = self.age.saturating_add(1);
        self.env = if self.gate {
            self.env + (self.level - self.env) * air.per(0.07) * 3.0
        } else {
            self.env * air.fall(0.35)
        };
        let t = self.age as f32 / air.rate;
        let deep = ((t - 0.15) / 0.35).clamp(0.0, 1.0);
        turn(&mut self.vib, 6.0 / air.rate);
        let bend = (deep * 0.3 * sine(self.vib) / 12.0).exp2();
        let dt = (self.pitch.hz() * bend * air.bend / air.rate).min(0.45);
        turn(&mut self.phase, dt);
        self.jitter += (air.white.sample() - self.jitter) * air.smooth(25.0);
        let string = saw(self.phase, dt) * (1.0 + 0.6 * self.jitter);
        let noise = air.white.sample();
        let hair = band(&mut self.hair, noise, 1.2);
        (string + 0.25 * hair) * self.env
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5
    }
}

/// The shakuhachi: a tone with little over its fundamental, and breath
/// noise the bore makes ring at the note and its octave; the note is
/// found from under it (meri to kari) and, blown hard, starts in a burst
/// of air (muraiki); held, the head sways it (yuri).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Breath {
    pitch: Slide,
    phase: f32,
    env: f32,
    level: f32,
    gate: bool,
    age: u32,
    burst: f32,
    vib: f32,
    bore: [Svf; 2],
    air: f32,
    tick: u32,
}

impl Breath {
    pub(crate) fn new(air: &Air) -> Breath {
        Breath {
            pitch: Slide::default(),
            phase: 0.0,
            env: 0.0,
            level: 0.0,
            gate: false,
            age: 0,
            burst: 0.0,
            vib: 0.0,
            bore: [Svf::new(air.rate, 1_000.0, 0.707); 2],
            air: 0.0,
            tick: 0,
        }
    }
}

impl Engine for Breath {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            (self.env, self.burst) = (self.level, 0.0);
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
            self.pitch.landed();
        }
    }

    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.pitch.at(hz * 0.944);
        self.pitch.go(hz, 0.12, air);
        self.level = loud.min(1.2);
        self.burst = 0.9 * (loud.min(1.0) - 0.5).max(0.0) * 2.0;
        self.gate = true;
        self.age = 0;
        self.tick = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.pitch.go(hz, 0.06, air);
        self.level = loud.min(1.2);
        self.gate = true;
        self.age = self.age.min(air.frames(0.2));
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.age = self.age.saturating_add(1);
        self.env = if self.gate {
            self.env + (self.level - self.env) * air.per(0.09) * 3.0
        } else {
            self.env * air.fall(0.4)
        };
        self.burst *= air.fall(0.35);
        let t = self.age as f32 / air.rate;
        let deep = ((t - 0.35) / 0.5).clamp(0.0, 1.0);
        turn(&mut self.vib, 4.8 / air.rate);
        let bend = (deep * 0.25 * sine(self.vib) / 12.0).exp2();
        let f = self.pitch.hz() * bend * air.bend;
        if self.tick == 0 {
            self.bore[0].set(&[f, 16.0]);
            self.bore[1].set(&[2.0 * f, 14.0]);
        }
        self.tick = (self.tick + 1) % 32;
        turn(&mut self.phase, (f / air.rate).min(0.45));
        let p = self.phase;
        let tone = sine(p) + 0.2 * sine(2.0 * p) + 0.08 * sine(3.0 * p);
        let n = air.white.sample();
        let [low, high] = &mut self.bore;
        let ringing = band(low, n, 16.0) * 5.0 + band(high, n, 14.0) * 2.5;
        self.air += (n - self.air) * air.smooth(5000.0);
        let air = n - self.air * 0.5;
        self.env * (0.75 * tone + 0.5 * ringing) + air * (0.06 * self.env + 0.5 * self.burst)
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5 || self.burst > 1e-4
    }
}

/// The theremin: two radio oscillators beating, heard as one tone, a
/// little lopsided; the pitch hand never lifts, so every note is reached
/// by gliding from the last, swaying.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Aether {
    pitch: Slide,
    last: f32,
    phase: f32,
    env: f32,
    level: f32,
    gate: bool,
    age: u32,
    vib: f32,
}

impl Engine for Aether {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            self.env = self.level;
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
            self.pitch.landed();
        }
    }

    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        if self.last > 0.0 {
            self.pitch.at(self.last);
            self.pitch.go(hz, 0.08, air);
        } else {
            self.pitch.at(hz);
        }
        self.last = hz;
        self.level = loud.min(1.2);
        self.gate = true;
        self.age = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.pitch.go(hz, 0.12, air);
        self.last = hz;
        self.level = loud.min(1.2);
        self.gate = true;
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.age = self.age.saturating_add(1);
        // (The volume hand: slow in, slow away.)
        self.env = if self.gate {
            self.env + (self.level - self.env) * air.per(0.08) * 3.0
        } else {
            self.env * air.fall(0.45)
        };
        let deep = (self.age as f32 / air.rate / 0.25).min(1.0);
        turn(&mut self.vib, 5.8 / air.rate);
        let bend = (deep * 0.32 * sine(self.vib) / 12.0).exp2();
        turn(
            &mut self.phase,
            (self.pitch.hz() * bend * air.bend / air.rate).min(0.45),
        );
        let s = sine(self.phase);
        (s + 0.15 * s * s - 0.075 + 0.05 * sine(3.0 * self.phase)) * self.env
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5
    }
}

/// Vowels' first three formants (Hz): ah, eh, oh, ee, ae; and the
/// closed mouth (oo) a note opens from and shuts to.
const VOWELS: [[f32; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [570.0, 840.0, 2410.0],
    [300.0, 2250.0, 3000.0],
    [660.0, 1720.0, 2410.0],
];
const SHUT: [f32; 3] = [300.0, 870.0, 2240.0];

/// The talkbox: a bright synth (a saw and a square) piped into the
/// player's mouth, which shapes it: each note opens from a closed oo to
/// a vowel ("wow", "yeah") and shuts again as it ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mouth {
    pitch: Slide,
    phase: f32,
    env: f32,
    level: f32,
    gate: bool,
    open: f32,
    vowel: usize,
    formants: [Svf; 3],
    tick: u32,
}

impl Mouth {
    pub(crate) fn new(first: f32, air: &Air) -> Mouth {
        Mouth {
            pitch: Slide::default(),
            phase: 0.0,
            env: 0.0,
            level: 0.0,
            gate: false,
            open: 0.0,
            vowel: ((first * 0.5 + 0.5) * 5.0) as usize % 5,
            formants: [Svf::new(air.rate, 1_000.0, 0.707); 3],
            tick: 0,
        }
    }
}

const FORMANT_Q: [f32; 3] = [8.0, 11.0, 13.0];

impl Engine for Mouth {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            (self.env, self.open) = (self.level, 1.0);
            self.pitch.landed();
        }
    }

    fn start(&mut self, hz: f32, loud: f32, _air: &mut Air) {
        self.pitch.at(hz);
        self.level = loud.min(1.2);
        self.gate = true;
        self.open = 0.0;
        self.vowel = (self.vowel + 2) % VOWELS.len();
        self.tick = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.pitch.go(hz, 0.03, air);
        self.level = loud.min(1.2);
        self.gate = true;
        // (A slurred note closes the mouth part way: a new syllable.)
        self.open *= 0.4;
        self.vowel = (self.vowel + 2) % VOWELS.len();
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        if self.gate {
            self.env += (self.level - self.env) * air.per(0.01) * 3.0;
            self.open += (1.0 - self.open) * air.per(0.07) * 3.0;
        } else {
            self.env *= air.fall(0.3);
            self.open *= air.fall(0.25);
        }
        if self.tick == 0 {
            let to = VOWELS.get(self.vowel).copied().unwrap_or(SHUT);
            for ((f, (shut, vowel)), q) in self
                .formants
                .iter_mut()
                .zip(SHUT.iter().zip(to))
                .zip(FORMANT_Q)
            {
                f.set(&[shut + (vowel - shut) * self.open, q]);
            }
        }
        self.tick = (self.tick + 1) % 16;
        let dt = (self.pitch.hz() * air.bend / air.rate).min(0.45);
        turn(&mut self.phase, dt);
        let source = 0.6 * saw(self.phase, dt) + 0.4 * pulse(self.phase, dt, 0.5);
        let gains = [1.0, 0.7, 0.35];
        let mut y = 0.0;
        for ((f, q), g) in self.formants.iter_mut().zip(FORMANT_Q).zip(gains) {
            y += g * band(f, source, q) * q.sqrt();
        }
        y * self.env
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5
    }
}

/// The FM bass: a sine carrier whose phase a sine modulator at the same
/// pitch (fed back on itself) pushes about; the push (the index) is wide
/// at the attack, a bright twang, and narrows to a round body.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Operator {
    hz: f32,
    carrier: f32,
    modulator: f32,
    last: f32,
    index: f32,
    floor: f32,
    env: f32,
    level: f32,
    gate: bool,
    age: u32,
}

impl Engine for Operator {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            self.age = u32::try_from(age).unwrap_or(u32::MAX);
        }
    }

    fn start(&mut self, hz: f32, loud: f32, _air: &mut Air) {
        self.hz = hz;
        self.carrier = 0.0;
        self.modulator = 0.0;
        self.last = 0.0;
        self.index = 1.0 + 4.0 * loud.min(1.2);
        self.floor = 0.9;
        self.level = loud.min(1.2);
        self.gate = true;
        self.age = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        // (A bass player's next note: struck again.)
        self.start(hz, loud, air);
    }

    fn stop(&mut self, _air: &Air) {
        self.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.age = self.age.saturating_add(1);
        let t = self.age as f32 / air.rate;
        self.env = if self.gate {
            let attack = (t / 0.002).min(1.0);
            let body = 0.7 + 0.3 * (-t / 0.25).exp();
            attack * body * self.level
        } else {
            self.env * air.fall(0.12)
        };
        let index = self.floor + (self.index - self.floor) * (-t / 0.09).exp();
        turn(&mut self.modulator, self.hz * air.bend / air.rate);
        let m = sine(self.modulator + 0.12 * self.last);
        self.last = m;
        turn(&mut self.carrier, self.hz * air.bend / air.rate);
        let c = sine(self.carrier + index * m / TAU);
        let body = sine(self.carrier);
        ((c + 0.5 * body) * 0.8).tanh() * self.env
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 1e-5
    }
}
