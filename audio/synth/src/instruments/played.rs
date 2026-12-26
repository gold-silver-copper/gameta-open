//! Twelve instruments, each made from its own excitation and its own
//! body: what the list lacked where its deck was thinnest (the Caribbean,
//! West African and East Asian voices, the funk and soul keyboards, the
//! free reeds, the electronic oddities).
//!
//! - struck metal: the steel pan (a hammered note area whose octave and
//!   twelfth bloom after the stick), tubular bells (a free-free tube: its
//!   strike note is the virtual pitch of partials 4 to 6);
//! - plucked and struck strings, a waveguide each: the kora (a thumb's
//!   bright pluck, the bridge's rattle and the calabash), the koto (an
//!   ivory pick by the bridge, the left hand's press), the clavinet (a
//!   tangent struck on an anvil, two pickups, yarn that damps on key-up);
//! - tonewheels and reeds: the Hammond (drawbars, single-trigger
//!   percussion, key click, a valve preamp and the rotating leslie), the
//!   accordion (free reeds in musette or master, a bellows and its
//!   cassotto);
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
use dsp::{Biquad, Ring, Svf, White};
use std::f32::consts::TAU;

/// One of the instruments made here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    SteelPan,
    TubularBells,
    Kora,
    Koto,
    Clavinet,
    Hammond,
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
    pub const ALL: [Played; 14] = [
        Played::SteelPan,
        Played::TubularBells,
        Played::Kora,
        Played::Koto,
        Played::Clavinet,
        Played::Hammond,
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
            Played::SteelPan => "steel pan",
            Played::TubularBells => "tubular bells",
            Played::Kora => "kora",
            Played::Koto => "koto",
            Played::Clavinet => "clavinet",
            Played::Hammond => "hammond",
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
            Played::SteelPan => "a hammered oil drum from Trinidad: sweet, ringing, bright",
            Played::TubularBells => "long brass tubes hit with a mallet: church-like, long ring",
            Played::Kora => "a West African harp on a gourd: bright plucks, buzzing",
            Played::Koto => "a Japanese zither picked with ivory: sharp, nasal, bending",
            Played::Clavinet => "a funky electric keyboard: struck strings, snappy, damped",
            Played::Hammond => "a tonewheel organ through a spinning speaker: warm, swirling",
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
            // A tenor pan: D4 to F#6.
            Played::SteelPan => (62.0, 90.0),
            // A chime set's eighteen tubes, C4 to F5, and a few below.
            Played::TubularBells => (55.0, 79.0),
            // Twenty-one strings, F2 to A5.
            Played::Kora => (41.0, 81.0),
            // Thirteen strings tuned through two octaves and a half, and pressed.
            Played::Koto => (50.0, 86.0),
            // Sixty keys, F1 to E6.
            Played::Clavinet => (29.0, 88.0),
            // Sixty-one keys, C2 to C7.
            Played::Hammond => (36.0, 96.0),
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
            Played::SteelPan | Played::TubularBells => Kind::Colour,
            Played::Clavinet
            | Played::Hammond
            | Played::Accordion
            | Played::MasterAccordion
            | Played::Bandoneon => Kind::Chords,
            Played::FmBass => Kind::Bass,
            _ => Kind::Lead,
        }
    }

    /// How it is sounded.
    pub fn family(self) -> Family {
        match self {
            Played::SteelPan | Played::TubularBells => Family::Gong,
            Played::Kora | Played::Koto => Family::Plucked,
            Played::Clavinet | Played::Hammond => Family::Keys,
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Family::FreeReed,
            Played::Erhu => Family::Bowed,
            Played::Shakuhachi => Family::Flute,
            Played::Theremin | Played::Talkbox | Played::FmBass => Family::Synth,
        }
    }

    /// How its notes are played.
    fn mode(self) -> Playing {
        match self {
            Played::SteelPan
            | Played::TubularBells
            | Played::Kora
            | Played::Koto
            | Played::Clavinet => Playing::PolyRing,
            Played::Hammond | Played::Accordion | Played::MasterAccordion | Played::Bandoneon => {
                Playing::PolyHeld
            }
            Played::Erhu
            | Played::Shakuhachi
            | Played::Theremin
            | Played::Talkbox
            | Played::FmBass => Playing::MonoGlide,
        }
    }

    /// Whether a note's sound is all in its start (struck, plucked): it
    /// holds no note, and its notes ring on together.
    pub fn struck(self) -> bool {
        self.mode() == Playing::PolyRing
    }

    /// Whether it plays one note at a time, a new note slurred on.
    pub fn mono(self) -> bool {
        self.mode() == Playing::MonoGlide
    }

    /// A note's engine of it, made in `air`, and its level (a factor).
    pub(crate) fn engine(self, air: &mut Air) -> (Sounder, f32) {
        match self {
            Played::SteelPan => (Sounder::Modes(Box::new(Modes::of(Ringing::Pan))), 0.12),
            Played::TubularBells => (Sounder::Modes(Box::new(Modes::of(Ringing::Bells))), 0.078),
            Played::Kora => (Sounder::Wire(Wire::new(Plucking::Kora, air)), 1.3),
            Played::Koto => (Sounder::Wire(Wire::new(Plucking::Koto, air)), 1.4),
            Played::Clavinet => (Sounder::Wire(Wire::new(Plucking::Clavinet, air)), 0.19),
            Played::Hammond => (Sounder::Wheels(Wheels::new(JAZZ, air)), 0.11),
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
            Played::SteelPan => shell(&PAN_SHELL),
            Played::TubularBells => shell(&BELL_SHELL),
            Played::Kora => shell(&KORA_SHELL),
            Played::Koto => shell(&KOTO_SHELL),
            Played::Clavinet => shell(&CLAV_SHELL),
            Played::Hammond => Body::Leslie(Leslie::new(rate)),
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

/// How one of them plays its notes: one at a time, a new note slurred
/// onto a sounding one; many that ring on, all in their start (a string
/// or a bar struck again is the same one); or many, each held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playing {
    MonoGlide,
    PolyRing,
    PolyHeld,
}

// ---------------------------------------------------------------------------
// Small parts.

/// What a note's engine sounds in: its own noise, the rate (Hz), and how
/// far its pitch is bent now (a ratio).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Air {
    pub(crate) white: White,
    pub(crate) rate: f32,
    pub(crate) bend: f32,
}

dsp::restore_fields!(Air { white, rate, bend });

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

/// A damped phasor: one mode of a struck body, ringing at its own
/// frequency until it dies.
#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    re: f32,
    im: f32,
    cos: f32,
    sin: f32,
}

impl Mode {
    fn tune(&mut self, hz: f32, t60: f32, air: &Air) {
        let r = air.fall(t60);
        let w = TAU * hz / air.rate;
        self.cos = r * w.cos();
        self.sin = r * w.sin();
    }

    fn run(&mut self) -> f32 {
        let re = self.re * self.cos - self.im * self.sin;
        let im = self.re * self.sin + self.im * self.cos;
        self.re = re;
        self.im = im;
        im
    }

    fn energy(&self) -> f32 {
        self.re * self.re + self.im * self.im
    }
}

/// The band of a state-variable filter at `q`, at a gain of one on its
/// centre: a formant, a bore's resonance.
fn band(f: &mut Svf, x: f32, q: f32) -> f32 {
    f.outputs(x).band / q.max(0.1)
}

/// The longest delay `ring` reads, in pushes (1: the last).
fn longest(ring: &Ring<f32>) -> f32 {
    ring.len().saturating_sub(2) as f32
}

/// What a pickup `place` of a `period` along the string hears of it, read
/// after this frame is pushed (so what was pushed `t` frames ago is `t` back),
/// at least a frame back.
fn pickup(ring: &Ring<f32>, place: f32, period: f32) -> f32 {
    ring.read((place * period).max(1.0))
}

/// What was pushed `d` pushes ago (1: the last), between samples: the one
/// fractional reader, which counts from 0.
fn frac(ring: &Ring<f32>, d: f32) -> f32 {
    ring.read(d - 1.0)
}

// ---------------------------------------------------------------------------
// The keyboard: notes on engines, through a body.

/// One note's sound maker.
pub(crate) trait Engine: Send {
    /// A note of `hz` at `loud` begins; `alone`: no other key is down.
    fn start(&mut self, hz: f32, loud: f32, alone: bool, air: &mut Air);
    /// A new note on a sounding one, slurred (a mono voice's legato).
    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.start(hz, loud, false, air);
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
    /// (Sixteen modes: kept apart, not to make every note that size.)
    Modes(Box<Modes>),
    Wire(Wire),
    Wheels(Wheels),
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
            Sounder::Modes($e) => $do,
            Sounder::Wire($e) => $do,
            Sounder::Wheels($e) => $do,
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
    fn start(&mut self, hz: f32, loud: f32, alone: bool, air: &mut Air) {
        each!(self, e => e.start(hz, loud, alone, air))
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
            (Sounder::Modes(a), Sounder::Modes(b)) => **a = **b,
            (Sounder::Wire(a), Sounder::Wire(b)) => a.restore(b),
            (Sounder::Wheels(a), Sounder::Wheels(b)) => *a = *b,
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

impl Sounder {
    /// A Hammond's drawbars drawn to `bars` (0..8 each); nothing on another.
    pub(crate) fn draw(&mut self, bars: &[f32]) {
        if let Sounder::Wheels(w) = self {
            w.draw(bars);
        }
    }
}

/// The body every note of one of them sounds through.
#[derive(Clone, Debug)]
pub(crate) enum Body {
    Shell(Shell),
    Leslie(Leslie),
    Bellows(Bellows),
}

impl Body {
    pub(crate) fn run(&mut self, x: f32, held: usize) -> (f32, f32) {
        match self {
            Body::Shell(b) => b.run(x),
            Body::Leslie(b) => {
                b.held = held;
                b.run(x)
            }
            Body::Bellows(b) => b.run(x),
        }
    }

    /// A leslie's switch (0 slow, 1 fast) and whether it runs itself
    /// (`auto`: fast under held chords); nothing on another body.
    pub(crate) fn switch(&mut self, speed: f32, auto: bool) {
        if let Body::Leslie(l) = self {
            (l.speed, l.auto) = (speed, auto);
        }
    }
}

impl dsp::Restore for Body {
    /// As made (of another kind, `made` is not its own, and it is left).
    fn restore(&mut self, made: &Body) {
        match (self, made) {
            (Body::Shell(a), Body::Shell(b)) => a.restore(b),
            (Body::Leslie(a), Body::Leslie(b)) => a.restore(b),
            (Body::Bellows(a), Body::Bellows(b)) => a.restore(b),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Rooms.

/// A body of fixed resonances, heard the same on both sides.
#[derive(Clone, Debug)]
pub(crate) struct Shell {
    filters: Vec<Biquad>,
}

dsp::restore_fields!(Shell { filters });

/// A body's filters: (kind, hz, q, dB).
#[derive(Clone, Copy, Debug)]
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
/// The pan's skirt and the stick's ring: a lift where its notes speak.
const PAN_SHELL: [Band; 2] = [Band::High(150.0, 0.7), Band::Peak(2400.0, 1.0, 2.0)];
const BELL_SHELL: [Band; 1] = [Band::High(90.0, 0.7)];
/// The calabash (a Helmholtz resonance low down) and its cowhide.
const KORA_SHELL: [Band; 4] = [
    Band::High(70.0, 0.7),
    Band::Peak(140.0, 2.5, 7.0),
    Band::Peak(330.0, 2.0, 3.0),
    Band::Peak(2800.0, 1.0, 3.0),
];
/// A long paulownia box: hollow and nasal.
const KOTO_SHELL: [Band; 4] = [
    Band::High(90.0, 0.7),
    Band::Peak(260.0, 2.0, 4.0),
    Band::Peak(1150.0, 2.5, 5.0),
    Band::Low(7500.0, 0.7),
];
/// Two pickups under the strings and the amp's honk.
const CLAV_SHELL: [Band; 3] = [
    Band::High(80.0, 0.7),
    Band::Peak(1400.0, 1.2, 5.0),
    Band::Low(9000.0, 0.7),
];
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

/// The leslie: a valve preamp, then a horn and a drum that turn, each
/// heard by a microphone on either side: their path to it grows and
/// shrinks (a pitch that wavers), they face it and turn away (a level
/// that swells). Its switch sets how fast they are sent to turn (0 slow,
/// 1 fast, between: between); it takes the horn under a second to get
/// there and the drum several.
#[derive(Clone, Debug)]
pub(crate) struct Leslie {
    air: Air,
    pub(crate) speed: f32,
    /// The automatic mode: fast once three keys have been held half a
    /// second, slow otherwise (the switch is not read); the keys held now,
    /// and for how long three have been.
    pub(crate) auto: bool,
    pub(crate) held: usize,
    held_for: u32,
    horn: f32,
    drum: f32,
    horn_hz: f32,
    drum_hz: f32,
    split: f32,
    high: Ring<f32>,
    low: Ring<f32>,
}

dsp::restore_fields!(Leslie {
    air,
    speed,
    auto,
    held,
    held_for,
    horn,
    drum,
    horn_hz,
    drum_hz,
    split,
    high,
    low
});

impl Leslie {
    const SLOW: (f32, f32) = (0.83, 0.67);
    const FAST: (f32, f32) = (6.7, 5.8);

    pub(crate) fn new(rate: f32) -> Leslie {
        let air = Air::new(rate, 0);
        // (The longest path a microphone hears, 2.05 ms, and room to read
        // between samples.)
        let reach = (air.rate * 0.003) as usize + 4;
        Leslie {
            air,
            speed: 0.0,
            auto: false,
            held: 0,
            held_for: 0,
            horn: 0.0,
            drum: 0.3,
            horn_hz: Self::SLOW.0,
            drum_hz: Self::SLOW.1,
            split: 0.0,
            high: Ring::new(reach),
            low: Ring::new(reach),
        }
    }
}

impl Room for Leslie {
    fn run(&mut self, x: f32) -> (f32, f32) {
        let air = &self.air;
        let x = (x * 1.8).tanh() / 1.8;
        self.held_for = if self.held >= 3 {
            self.held_for.saturating_add(1)
        } else {
            0
        };
        let fast = if self.auto {
            if self.held_for as f32 > 0.5 * air.rate {
                1.0
            } else {
                0.0
            }
        } else if self.speed.is_finite() {
            self.speed.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let h = Self::SLOW.0 + (Self::FAST.0 - Self::SLOW.0) * fast;
        let d = Self::SLOW.1 + (Self::FAST.1 - Self::SLOW.1) * fast;
        self.horn_hz += (h - self.horn_hz) * air.per(0.7);
        self.drum_hz += (d - self.drum_hz) * air.per(3.5);
        turn(&mut self.horn, self.horn_hz / air.rate);
        turn(&mut self.drum, self.drum_hz / air.rate);
        self.split += (x - self.split) * air.smooth(800.0);
        self.low.push(self.split);
        self.high.push(x - self.split);
        let ms = air.rate / 1000.0;
        let side = |ring: &Ring<f32>, at: f32, depth: f32, swell: f32| {
            let path = frac(ring, (1.6 + depth * sine(at)) * ms);
            path * (1.0 - swell * (0.5 + 0.5 * sine(at + 0.25)))
        };
        let l = side(&self.high, self.horn, 0.45, 0.55) + side(&self.low, self.drum, 0.2, 0.3);
        let r = side(&self.high, self.horn + 0.5, 0.45, 0.55)
            + side(&self.low, self.drum + 0.5, 0.2, 0.3);
        // (The preamp is driven; the cabinet is heard at a mix's level.)
        (l * 0.16, r * 0.16)
    }
}

/// The accordion's bellows and its cassotto: the chamber the reeds
/// speak into, and the slow unsteadiness of an arm drawing air.
#[derive(Clone, Debug)]
pub(crate) struct Bellows {
    shell: Shell,
    rate: f32,
    arm: f32,
}

dsp::restore_fields!(Bellows { shell, rate, arm });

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
// Struck metal: the steel pan and the tubular bells.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ringing {
    Pan,
    Bells,
}

/// A partial: its ratio to the note, its level, its share of the note's
/// ring, whether it blooms after the stroke, and a twin that beats with
/// it (Hz apart).
type Partial = (f32, f32, f32, bool, f32);

/// A tenor pan's note area: the fundamental and the octave and twelfth
/// the tuner hammers in, each a pair of near modes (the area is not
/// round), and two untuned ones over them. The octave and twelfth take
/// their energy from the fundamental after the stick: they bloom.
const PAN: [Partial; 5] = [
    (1.0, 1.0, 1.0, false, 0.9),
    (2.0015, 0.75, 0.55, true, 1.3),
    (3.004, 0.32, 0.38, true, 0.0),
    (4.07, 0.08, 0.25, false, 0.0),
    (5.31, 0.05, 0.2, false, 0.0),
];

/// A tube free at both ends: its modes go as (2n+1)^2. The ear hears the
/// strike note an octave under the fourth mode (the fourth, fifth and
/// sixth are near 2:3:4); the hum of the first two is faint.
const BELLS: [Partial; 6] = [
    (0.2239, 0.04, 1.4, false, 0.0),
    (0.6170, 0.12, 1.6, false, 0.3),
    (1.2098, 0.42, 1.3, false, 0.4),
    (2.0, 1.0, 1.0, false, 0.6),
    (2.9874, 0.75, 0.7, false, 0.5),
    (4.1726, 0.4, 0.42, false, 0.0),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Modes {
    kind: Ringing,
    modes: [Mode; 16],
    /// Each mode's frequency and ring as struck, and the bend they are
    /// tuned to now.
    tuned: [(f32, f32); 16],
    bent: f32,
    used: usize,
    click: u32,
    click_loud: f32,
    click_lp: f32,
    alive: bool,
    tick: u32,
}

impl Modes {
    pub(crate) fn of(kind: Ringing) -> Modes {
        Modes {
            kind,
            modes: [Mode::default(); 16],
            tuned: [(0.0, 0.0); 16],
            bent: 1.0,
            used: 0,
            click: 0,
            click_loud: 0.0,
            click_lp: 0.0,
            alive: false,
            tick: 0,
        }
    }
}

impl Engine for Modes {
    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
        let (partials, ring): (&[Partial], f32) = match self.kind {
            Ringing::Pan => (&PAN, (1.5 * (523.0 / hz).powf(0.4)).clamp(0.35, 3.0)),
            Ringing::Bells => (&BELLS, (6.5 * (392.0 / hz).powf(0.3)).clamp(2.0, 9.0)),
        };
        // (A harder stroke is brighter: the upper partials grow more.)
        let hard = 0.45 + 0.55 * loud.min(1.0);
        let mut used = 0;
        let bend = air.bend;
        let mut add = |f: f32, amp: f32, t60: f32| {
            if f > 0.45 * air.rate || amp == 0.0 {
                return;
            }
            if let (Some(m), Some(t)) = (self.modes.get_mut(used), self.tuned.get_mut(used)) {
                m.tune(f * bend, t60, air);
                *t = (f, t60);
                m.re = amp;
                m.im = 0.0;
                used += 1;
            }
        };
        for (k, &(ratio, level, share, bloom, twin)) in partials.iter().enumerate() {
            let amp = loud * level * if k == 0 { 1.0 } else { hard };
            let f = hz * ratio;
            add(f, amp, ring * share);
            if twin > 0.0 {
                add(f + twin, 0.45 * amp, ring * share * 0.9);
            }
            if bloom {
                add(f, -amp, 0.012);
            }
        }
        self.used = used;
        self.bent = bend;
        self.click = air.frames(0.003);
        self.click_loud = 0.3 * loud * hard;
        self.alive = true;
        self.tick = 0;
    }

    fn stop(&mut self, _air: &Air) {}

    fn run(&mut self, air: &mut Air) -> f32 {
        if air.bend.to_bits() != self.bent.to_bits() {
            self.bent = air.bend;
            for (m, (f, t60)) in self.modes.iter_mut().zip(self.tuned).take(self.used) {
                if f * air.bend < 0.45 * air.rate {
                    m.tune(f * air.bend, t60, air);
                }
            }
        }
        let mut y = 0.0;
        for m in self.modes.iter_mut().take(self.used) {
            y += m.run();
        }
        if self.click > 0 {
            self.click -= 1;
            let c = match self.kind {
                Ringing::Pan => 2500.0,
                Ringing::Bells => 4500.0,
            };
            self.click_lp += (air.white.sample() - self.click_lp) * air.smooth(c);
            y += self.click_lp * self.click_loud;
        }
        self.tick += 1;
        if self.tick >= 256 {
            self.tick = 0;
            let left: f32 = self.modes.iter().take(self.used).map(Mode::energy).sum();
            self.alive = left > 1e-11 || self.click > 0;
        }
        y
    }

    fn sounding(&self) -> bool {
        self.alive
    }
}

// ---------------------------------------------------------------------------
// Strings: the kora, the koto, the clavinet.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Plucking {
    Kora,
    Koto,
    Clavinet,
}

/// How a string is set going and what it rings in.
#[derive(Debug)]
struct Strung {
    /// Its ring (s) at 110 Hz, and how that shortens higher (an exponent).
    ring: f32,
    shorter: f32,
    /// The loop's low-pass (0: none), dark to bright.
    dark: f32,
    /// Where on the string it is struck or plucked (a share of it).
    at: f32,
    /// How much of the shape is noise (a finger's flesh, a pick's scrape).
    rough: f32,
    /// The bridge's rattle.
    buzz: f32,
    /// A pickup, where along the string (a share), heard against the string.
    pickup: f32,
}

const KORA: Strung = Strung {
    ring: 3.2,
    shorter: 0.45,
    dark: 0.18,
    at: 0.22,
    rough: 0.35,
    buzz: 0.9,
    pickup: 0.0,
};
const KOTO: Strung = Strung {
    ring: 2.4,
    shorter: 0.5,
    dark: 0.3,
    at: 0.09,
    rough: 0.15,
    buzz: 0.0,
    pickup: 0.0,
};
const CLAV: Strung = Strung {
    ring: 4.5,
    shorter: 0.5,
    dark: 0.06,
    at: 0.035,
    rough: 0.05,
    buzz: 0.0,
    pickup: 0.13,
};

#[derive(Clone, Debug)]
pub(crate) struct Wire {
    kind: Plucking,
    ring: Ring<f32>,
    hz: f32,
    /// Its loop's gain a period and its low-pass's.
    g: f32,
    p: f32,
    lp: f32,
    age: u32,
    /// How hard it was set going: where the bridge begins to rattle.
    rattle: f32,
    hp: f32,
    env: f32,
    damped: bool,
    click: u32,
    click_lp: f32,
    /// The koto's press: how sharp the string is now (a ratio), how
    /// sharp its pluck stretched it, and the left hand's slow wavering
    /// of it on a long note.
    sharp: f32,
    stretch: f32,
    sway: f32,
}

dsp::restore_fields!(Wire {
    kind,
    ring,
    hz,
    g,
    p,
    lp,
    age,
    rattle,
    hp,
    env,
    damped,
    click,
    click_lp,
    sharp,
    stretch,
    sway,
});
dsp::restore_copy!(Plucking);

impl Wire {
    pub(crate) fn new(kind: Plucking, air: &Air) -> Wire {
        // (A loop as long as its lowest note's period, 20 Hz, and room.)
        let longest = (air.rate / 20.0) as usize + 8;
        Wire {
            kind,
            ring: Ring::new(longest),
            hz: 220.0,
            g: 0.0,
            p: 0.0,
            lp: 0.0,
            age: 0,
            rattle: 1.0,
            hp: 0.0,
            env: 0.0,
            damped: false,
            click: 0,
            click_lp: 0.0,
            sharp: 1.0,
            stretch: 0.0,
            sway: 0.0,
        }
    }

    fn strung(&self) -> &'static Strung {
        match self.kind {
            Plucking::Kora => &KORA,
            Plucking::Koto => &KOTO,
            Plucking::Clavinet => &CLAV,
        }
    }

    /// The loop's length in samples for its pitch now.
    fn period(&self, air: &Air) -> f32 {
        let lag = self.p / (1.0 - self.p);
        (air.rate / (self.hz * self.sharp * air.bend) - lag).clamp(2.0, longest(&self.ring))
    }

    fn set_ring(&mut self, t60: f32) {
        self.g = 10f32.powf(-3.0 / (t60.max(0.005) * self.hz));
    }
}

impl Engine for Wire {
    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
        let s = self.strung();
        self.hz = hz.max(air.rate / longest(&self.ring));
        self.p = s.dark;
        self.damped = false;
        self.stretch = match self.kind {
            // (Struck hard, the koto's string is stretched sharp a moment.)
            Plucking::Koto => 0.008 * loud.min(1.0),
            _ => 0.0,
        };
        self.sharp = 1.0 + self.stretch;
        self.sway = 0.0;
        let t60 = s.ring * (110.0 / self.hz).powf(s.shorter);
        self.set_ring(t60);
        // The string's shape as it is let go: a triangle peaked where it
        // is plucked, roughened, and duller played softly.
        let n = self.period(air).round().max(2.0) as usize;
        let soft = air.smooth(1500.0 + 9000.0 * loud.min(1.0) * loud.min(1.0));
        let mut shape = 0.0f32;
        let mut sum = 0.0f32;
        self.ring.clear();
        for k in 0..n {
            let x = k as f32 / n as f32;
            let tri = if x < s.at {
                x / s.at
            } else {
                (1.0 - x) / (1.0 - s.at)
            };
            let raw = tri * (1.0 - s.rough) + s.rough * air.white.sample();
            shape += (raw - shape) * soft;
            sum += shape;
            self.ring.push(shape);
        }
        // (No offset is left in the loop: it would thump.)
        let mean = sum / n as f32;
        let amp = loud * 0.5;
        for k in 1..=n {
            let v = (self.ring.back(k - 1) - mean) * amp;
            self.ring.put(k - 1, v);
        }
        self.rattle = 0.3 * amp;
        self.lp = 0.0;
        self.hp = 0.0;
        self.age = 0;
        self.env = amp;
        // The pick's or the tangent's tick.
        self.click = match self.kind {
            Plucking::Koto => air.frames(0.0015),
            Plucking::Clavinet => air.frames(0.001),
            Plucking::Kora => 0,
        };
        self.click_lp = 0.0;
    }

    fn stop(&mut self, air: &Air) {
        // The clavinet's yarn damps the string as the key comes up, with
        // a thud of its own; the kora and koto ring on.
        if self.kind == Plucking::Clavinet && !self.damped {
            self.damped = true;
            self.set_ring(0.05);
            self.click = air.frames(0.004);
        }
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.age = self.age.saturating_add(1);
        if self.kind == Plucking::Koto {
            // The stretch eases off; on a long note the left hand
            // presses behind the bridge, slowly, a little either way.
            self.stretch *= 1.0 - air.per(0.04);
            let deep = ((self.age as f32 / air.rate - 0.3) * 2.0).clamp(0.0, 1.0);
            if deep > 0.0 {
                turn(&mut self.sway, 5.0 / air.rate);
            }
            self.sharp = (1.0 + self.stretch) * (1.0 + 0.0035 * deep * sine(self.sway));
        }
        let d = self.period(air);
        let x = frac(&self.ring, d);
        self.lp = (1.0 - self.p) * x + self.p * self.lp;
        let y = self.g * self.lp;
        self.ring.push(y);
        let s = self.strung();
        let mut out = y;
        if s.pickup > 0.0 {
            out = y - pickup(&self.ring, s.pickup, d);
            out = (out * 1.5).tanh() / 1.5;
        }
        if s.buzz > 0.0 {
            // The bridge's rattle: what the string's swing passes over
            // the metal leaf, sharp-edged, heard high.
            let over = (y.abs() - self.rattle).max(0.0) * y.signum();
            self.hp += (over - self.hp) * air.smooth(1800.0);
            out += s.buzz * (over - self.hp) * 4.0;
        }
        if self.click > 0 {
            self.click -= 1;
            self.click_lp += (air.white.sample() - self.click_lp) * air.smooth(5000.0);
            let loud = if self.damped { 0.02 } else { 0.06 };
            out += self.click_lp * loud * self.rattle.min(1.0) * 6.0;
        }
        self.env = self.env.max(y.abs()) * 0.9995 + 0.0005 * y.abs();
        out
    }

    fn sounding(&self) -> bool {
        self.env > 2e-6 || self.click > 0
    }
}

// ---------------------------------------------------------------------------
// The Hammond's tonewheels.

/// Drawbar pipe lengths as ratios to the note: 16', 5 1/3', 8', 4',
/// 2 2/3', 2', 1 3/5', 1 1/3', 1'.
const FOOTAGE: [f32; 9] = [0.5, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

/// The registration a Hammond is drawn to as made: jazz's 888000000.
pub(crate) const JAZZ: [f32; 9] = [8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Wheels {
    levels: [f32; 9],
    phases: [f32; 9],
    hz: f32,
    env: f32,
    gate: bool,
    loud: f32,
    perc: f32,
    perc_fall: f32,
    perc_phase: f32,
    click: u32,
    click_lp: f32,
}

impl Wheels {
    pub(crate) fn new(bars: [f32; 9], air: &Air) -> Wheels {
        // (A drawbar's step is 3 dB.)
        Wheels {
            levels: bars.map(Wheels::level),
            phases: [0.0; 9],
            hz: 220.0,
            env: 0.0,
            gate: false,
            loud: 0.0,
            perc: 0.0,
            perc_fall: air.fall(0.6),
            perc_phase: 0.0,
            click: 0,
            click_lp: 0.0,
        }
    }

    /// A drawbar's level from how far it is drawn (0..8; a step is 3 dB,
    /// between steps between).
    fn level(b: f32) -> f32 {
        if !(b.is_finite() && b > 0.0) {
            return 0.0;
        }
        10f32.powf(-3.0 * (8.0 - b.min(8.0)) / 20.0)
    }

    /// The drawbars drawn as `bars` (0..8 each), from now.
    pub(crate) fn draw(&mut self, bars: &[f32]) {
        for (l, b) in self.levels.iter_mut().zip(bars) {
            *l = Wheels::level(*b);
        }
    }
}

impl Engine for Wheels {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.gate {
            (self.env, self.perc, self.click) = (1.0, 0.0, 0);
        }
    }

    fn start(&mut self, hz: f32, loud: f32, alone: bool, air: &mut Air) {
        self.hz = hz;
        // (The wheels turn all the time: a key closes a contact on
        // wherever they are.)
        for p in &mut self.phases {
            *p = 0.5 + 0.5 * air.white.sample();
        }
        self.gate = true;
        // An organ hears no touch; the swell pedal is a little.
        self.loud = 0.7 + 0.3 * loud.min(1.0);
        // Percussion sounds only on a key struck with no other down.
        self.perc = if alone { 0.9 } else { 0.0 };
        self.perc_phase = 0.0;
        self.click = air.frames(0.004);
    }

    fn stop(&mut self, air: &Air) {
        if self.gate {
            self.gate = false;
            self.click = air.frames(0.002);
        }
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        self.env = if self.gate {
            (self.env + air.per(0.004)).min(1.0)
        } else {
            (self.env - air.per(0.012)).max(0.0)
        };
        let mut y = 0.0;
        for ((p, level), ratio) in self.phases.iter_mut().zip(self.levels).zip(FOOTAGE) {
            if level == 0.0 {
                continue;
            }
            // (Wheels over the top fold back an octave.)
            let mut f = self.hz * air.bend * ratio;
            while f > 6000.0 {
                f *= 0.5;
            }
            turn(p, f / air.rate);
            y += level * sine(*p);
        }
        turn(
            &mut self.perc_phase,
            (self.hz * air.bend * 3.0).min(8000.0) / air.rate,
        );
        y += self.perc * sine(self.perc_phase);
        self.perc *= self.perc_fall;
        y *= self.env * self.loud;
        if self.click > 0 {
            self.click -= 1;
            self.click_lp += (air.white.sample() - self.click_lp) * air.smooth(3500.0);
            y += 0.5 * self.click_lp;
        }
        y
    }

    fn sounding(&self) -> bool {
        self.gate || self.env > 0.0 || self.click > 0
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, air: &mut Air) {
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, _air: &mut Air) {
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

    fn start(&mut self, hz: f32, loud: f32, _alone: bool, _air: &mut Air) {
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
        self.start(hz, loud, false, air);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A clavinet's pickup (0.13 of the string) on a string of 12 samples
    /// reads 1.56 frames back, read off a ramp (the reader is exact on lines),
    /// not the 2-frame tap.
    #[test]
    fn a_pickup_reads_its_place_on_a_short_string() {
        let mut ring = Ring::new(64);
        for t in 0..64 {
            ring.push(t as f32);
        }
        let heard = pickup(&ring, 0.13, 12.0);
        assert!(
            (heard - (63.0 - 1.56)).abs() < 1e-4,
            "read {} back",
            63.0 - heard
        );
    }
}
