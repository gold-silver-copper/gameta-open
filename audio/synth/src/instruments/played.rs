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
//!   ivory pick by the bridge, the left hand's press);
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
use dsp::{Biquad, Ring, Svf, White};
use std::f32::consts::{PI, TAU};

/// One of the instruments made here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    SteelPan,
    TubularBells,
    Kora,
    Koto,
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
    pub const ALL: [Played; 12] = [
        Played::SteelPan,
        Played::TubularBells,
        Played::Kora,
        Played::Koto,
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
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Kind::Chords,
            Played::FmBass => Kind::Bass,
            _ => Kind::Lead,
        }
    }

    /// How it is sounded.
    pub fn family(self) -> Family {
        match self {
            Played::SteelPan | Played::TubularBells => Family::Gong,
            Played::Kora | Played::Koto => Family::Plucked,
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Family::FreeReed,
            Played::Erhu => Family::Bowed,
            Played::Shakuhachi => Family::Flute,
            Played::Theremin | Played::Talkbox | Played::FmBass => Family::Synth,
        }
    }

    /// How its notes are played.
    fn mode(self) -> Playing {
        match self {
            Played::SteelPan | Played::TubularBells | Played::Kora | Played::Koto => {
                Playing::PolyRing
            }
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => Playing::PolyHeld,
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
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => {
                Body::Bellows(Bellows::new(rate))
            }
            Played::Erhu => Body::Skin(Skin::new(rate)),
            Played::Shakuhachi => shell(&FLUTE_SHELL),
            Played::Theremin | Played::Talkbox => shell(&PLAIN),
            Played::FmBass => shell(&FM_SHELL),
        }
    }
}

/// How one of them plays its notes: one at a time, a new note slurred
/// onto a sounding one; many that ring on, all in their start (a string
/// or a bar struck again is the same one); or many, each held.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Playing {
    MonoGlide,
    PolyRing,
    PolyHeld,
}

/// What its player turns on it, for all its notes. Each instrument has some of
/// these ([`Played::turns`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turned {
    /// The stick: how hard, where on the note area (-1 by its rim, 1 in its
    /// middle), how loud its own click.
    pub hammer: f32,
    pub strike: f32,
    pub knock: f32,
    /// How long it rings, and how far the tuned octave and twelfth come up.
    pub ring: f32,
    pub bloom: f32,
    /// How far apart what is tuned nearly alike is, and how far out of tune it
    /// all has gone (0 to 1).
    pub spread: f32,
    pub age: f32,
    /// How quickly a reed speaks: -1 to 1.
    pub attack: f32,
    /// The reeds drawn, an octave down, as written, an octave up, and the two
    /// tuned either side: under 0, as made.
    pub sixteen: f32,
    pub eight: f32,
    pub four: f32,
    pub musette: f32,
    /// The slot a reed swings in, and the chamber round them: -1 open, 1 shut.
    pub slot: f32,
    pub chamber: f32,
    /// The arm: how unsteady, and how deep and quick it shakes the bellows.
    pub unsteady: f32,
    pub tremolo: f32,
    pub tremolo_speed: f32,
    /// The theremin's hands: its vibrato and how quick it is, how slow the way to
    /// the next note, and what there is over the one pure tone (factors).
    pub vibrato: f32,
    pub vibrato_speed: f32,
    pub hand: f32,
    pub reedy: f32,
    /// How high the talkbox's formants lie, how sharp they are and how quick its
    /// mouth is (factors).
    pub mouth: f32,
    pub sharp: f32,
    pub quick: f32,
    /// The vowel it says (0: one after another), and its source (0: its own, 1
    /// saws, 2 squares, 3 sines).
    pub says: usize,
    pub core: u8,
    /// What these make it louder by, taken back (a level).
    pub level: f32,
    /// How long these two take to speak and to go (factors: `onset` is what
    /// `attack` comes to for them).
    pub onset: f32,
    pub release: f32,
    /// The erhu's box: how much larger (octaves its resonances lie lower), and
    /// how bright it speaks (-1 to 1); and how much of the bow's hair is heard.
    pub larger: f32,
    pub speaks: f32,
    pub hair: f32,
}

impl Turned {
    pub(crate) const PLAIN: Turned = Turned {
        hammer: 1.0,
        strike: 0.0,
        knock: 1.0,
        ring: 1.0,
        bloom: 1.0,
        spread: 1.0,
        age: 0.0,
        attack: 0.0,
        sixteen: -1.0,
        eight: -1.0,
        four: -1.0,
        musette: -1.0,
        slot: 1.0,
        chamber: 0.0,
        unsteady: 1.0,
        tremolo: 0.0,
        tremolo_speed: 1.0,
        vibrato: 1.0,
        vibrato_speed: 1.0,
        hand: 1.0,
        reedy: 1.0,
        mouth: 1.0,
        sharp: 1.0,
        quick: 1.0,
        says: 0,
        core: 0,
        level: 1.0,
        onset: 1.0,
        release: 1.0,
        larger: 0.0,
        speaks: 0.0,
        hair: 1.0,
    };
}

impl Played {
    /// Whether it has what `word` turns. (A port with no word is every one's.)
    pub fn turns(self, word: &str) -> bool {
        let own: &[&str] = match self {
            Played::SteelPan => &[
                "hammer", "strike", "knock", "ring", "bloom", "spread", "age",
            ],
            Played::Accordion | Played::MasterAccordion | Played::Bandoneon => &[
                "spread",
                "age",
                "attack",
                "sixteen",
                "eight",
                "four",
                "musette",
                "slot",
                "chamber",
                "unsteady",
                "tremolo",
                "tremolo-speed",
            ],
            Played::Theremin => &[
                "vibrato",
                "vibrato-speed",
                "glide",
                "reedy",
                "tremolo",
                "attack",
                "release",
            ],
            Played::Erhu => &[
                "vibrato",
                "vibrato-speed",
                "glide",
                "attack",
                "unsteady",
                "age",
                "hair",
                "box",
                "box-bright",
            ],
            Played::Talkbox => &[
                "mouth-size",
                "mouth-speed",
                "bite",
                "says",
                "core",
                "attack",
                "release",
            ],
            _ => &[],
        };
        word.is_empty() || word == "bright" || own.contains(&word)
    }
}

// ---------------------------------------------------------------------------
// Small parts.

/// What a note's engine sounds in: its own noise, the rate (Hz), how far its
/// pitch is bent now (a ratio), and what is turned on the instrument.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Air {
    pub(crate) white: White,
    pub(crate) rate: f32,
    pub(crate) bend: f32,
    pub(crate) turned: Turned,
}

dsp::restore_copy!(Turned);
dsp::restore_fields!(Air {
    white,
    rate,
    bend,
    turned
});

impl Air {
    pub(crate) fn new(rate: f32, seed: u32) -> Air {
        Air {
            white: White::new(seed),
            rate: dsp::rate(rate),
            bend: 1.0,
            turned: Turned::PLAIN,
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

/// What was pushed `d` pushes ago (1: the last), between samples: the one
/// fractional reader, which counts from 0.
fn frac(ring: &Ring<f32>, d: f32) -> f32 {
    ring.read(d - 1.0)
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
    /// (Sixteen modes: kept apart, not to make every note that size.)
    Modes(Box<Modes>),
    Wire(Wire),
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
            (Sounder::Modes(a), Sounder::Modes(b)) => **a = **b,
            (Sounder::Wire(a), Sounder::Wire(b)) => a.restore(b),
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
    Skin(Skin),
}

impl Body {
    /// What its player turns: a shell is as it is.
    pub(crate) fn set(&mut self, turned: &Turned) {
        match self {
            Body::Shell(_) => {}
            Body::Bellows(b) => b.turned = *turned,
            Body::Skin(s) => s.to = [turned.larger, turned.speaks],
        }
    }

    pub(crate) fn run(&mut self, x: f32) -> (f32, f32) {
        match self {
            Body::Shell(b) => b.run(x),
            Body::Bellows(b) => b.run(x),
            Body::Skin(b) => b.run(x),
        }
    }
}

impl dsp::Restore for Body {
    /// As made (of another kind, `made` is not its own, and it is left).
    fn restore(&mut self, made: &Body) {
        match (self, made) {
            (Body::Shell(a), Body::Shell(b)) => a.restore(b),
            (Body::Bellows(a), Body::Bellows(b)) => a.restore(b),
            (Body::Skin(a), Body::Skin(b)) => a.restore(b),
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
/// A python skin on a small hexagonal box: no low end, a nasal middle.
const ERHU_SHELL: [Band; 5] = [
    Band::High(300.0, 0.7),
    Band::Peak(560.0, 1.6, 8.0),
    Band::Peak(1300.0, 2.0, 6.0),
    Band::Peak(3000.0, 2.0, 3.0),
    Band::Low(7000.0, 0.7),
];

/// The erhu's box, as large and as bright as it is turned, and as loud.
#[derive(Clone, Debug)]
pub(crate) struct Skin {
    shell: Shell,
    /// How much larger it is and how bright it speaks: asked, and by now.
    to: [f32; 2],
    now: [f32; 2],
    level: f32,
    rate: f32,
    tick: u32,
}

dsp::restore_fields!(Skin {
    shell,
    to,
    now,
    level,
    rate,
    tick
});

impl Skin {
    pub(crate) fn new(rate: f32) -> Skin {
        Skin {
            shell: Shell::new(rate, &ERHU_SHELL),
            to: [0.0; 2],
            now: [0.0; 2],
            level: 1.0,
            rate: dsp::rate(rate),
            tick: 0,
        }
    }

    /// How loud it makes a bowed string, over its two octaves (a power).
    fn loud(&self) -> f32 {
        let at = |hz: f32| {
            self.shell
                .filters
                .iter()
                .map(|f| f.gain_at(hz))
                .product::<f32>()
        };
        let note = |hz: f32| {
            (1..10)
                .map(|k| (at(hz * k as f32) / k as f32).powi(2))
                .sum::<f32>()
        };
        [330.0, 440.0, 587.0, 784.0].map(note).iter().sum()
    }

    /// Its resonances where `now` has them.
    fn tune(&mut self) {
        let [larger, speaks] = self.now;
        for (f, band) in self.shell.filters.iter_mut().zip(&ERHU_SHELL) {
            let (hz, q, db) = match *band {
                Band::High(hz, q) => (hz, q, 0.0),
                Band::Low(hz, q) => (hz * (0.9 * speaks).exp2(), q, 0.0),
                // (What is hard speaks high, what is veiled low.)
                Band::Peak(hz, q, db) => (hz, q, db + 5.0 * speaks * (hz / 1_000.0).log2()),
            };
            f.set(&[hz * (-larger).exp2(), q, db]);
        }
    }
}

impl Room for Skin {
    fn run(&mut self, x: f32) -> (f32, f32) {
        if self.tick == 0 && self.now != self.to {
            for (now, to) in self.now.iter_mut().zip(self.to) {
                *now += (to - *now).clamp(-0.02, 0.02);
            }
            // (As loud as its own box would be.)
            let now = std::mem::take(&mut self.now);
            self.tune();
            let own = self.loud();
            self.now = now;
            self.tune();
            self.level = (own / self.loud()).sqrt();
        }
        self.tick = (self.tick + 1) % 64;
        let (l, r) = self.shell.run(x);
        (self.level * l, self.level * r)
    }
}

const FLUTE_SHELL: [Band; 2] = [Band::High(200.0, 0.7), Band::Low(9000.0, 0.7)];
const FM_SHELL: [Band; 1] = [Band::High(25.0, 0.7)];

/// The accordion's bellows and its cassotto: the chamber the reeds
/// speak into, and the slow unsteadiness of an arm drawing air.
#[derive(Clone, Debug)]
pub(crate) struct Bellows {
    shell: Shell,
    /// The same reeds shut in their chamber, and with it open.
    shut: Shell,
    open: Shell,
    rate: f32,
    arm: f32,
    shakes: f32,
    turned: Turned,
    /// The chamber, the arm's unsteadiness and its shake, on their way.
    now: [f32; 3],
}

dsp::restore_fields!(Bellows {
    shell,
    shut,
    open,
    rate,
    arm,
    shakes,
    turned,
    now
});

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
            shut: Shell::new(
                rate,
                &[
                    Band::High(110.0, 0.7),
                    Band::Peak(620.0, 1.4, 7.0),
                    Band::Low(1500.0, 0.7),
                ],
            ),
            open: Shell::new(
                rate,
                &[
                    Band::High(180.0, 0.7),
                    Band::Peak(3100.0, 0.9, 7.0),
                    Band::Low(13_000.0, 0.7),
                ],
            ),
            rate: dsp::rate(rate),
            arm: 0.0,
            shakes: 0.0,
            turned: Turned::PLAIN,
            now: [0.0, 1.0, 0.0],
        }
    }
}

/// How quick an arm shakes the bellows by itself (Hz).
const SHAKES: f32 = 5.5;

impl Room for Bellows {
    fn run(&mut self, x: f32) -> (f32, f32) {
        let t = self.turned;
        let glide = 60.0 / self.rate;
        for (now, to) in self.now.iter_mut().zip([t.chamber, t.unsteady, t.tremolo]) {
            *now += glide * (to - *now);
        }
        let [chamber, unsteady, tremolo] = self.now;
        turn(&mut self.arm, 0.37 / self.rate);
        turn(&mut self.shakes, SHAKES * t.tremolo_speed / self.rate);
        // (Shaken, it is about as loud: what the swing takes is given back.)
        let shake = (1.0 - 0.5 * tremolo * (1.0 + sine(self.shakes))) * (1.0 + 0.6 * tremolo);
        let x = x * (1.0 + 0.035 * unsteady * sine(self.arm)) * shake;
        let (own, _) = self.shell.run(x);
        let far = chamber.abs().min(1.0);
        if far < 1e-4 {
            return (own, own);
        }
        let other = if chamber > 0.0 {
            1.5 * self.shut.run(x).0
        } else {
            0.8 * self.open.run(x).0
        };
        let y = own + far * (other - own);
        (y, y)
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
    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        let (partials, ring): (&[Partial], f32) = match self.kind {
            Ringing::Pan => (&PAN, (1.5 * (523.0 / hz).powf(0.4)).clamp(0.35, 3.0)),
            Ringing::Bells => (&BELLS, (6.5 * (392.0 / hz).powf(0.3)).clamp(2.0, 9.0)),
        };
        let turned = air.turned;
        let ring = ring * turned.ring;
        // (A hard stick wakes what is high, and so does one by the rim; in the
        // middle there is little but the note.)
        let up = 0.55 * turned.hammer.max(0.05).log2() - 1.1 * turned.strike;
        let wakes = |k: usize, ratio: f32| match k {
            0 => 1.0,
            _ => {
                ratio.powf(up)
                    * if k > 2 {
                        2f32.powf(-turned.strike)
                    } else {
                        1.0
                    }
            }
        };
        let power = |of: &dyn Fn(usize, f32) -> f32| -> f32 {
            let all = partials.iter().enumerate();
            all.map(|(k, p)| (p.1 * of(k, p.0)).powi(2)).sum()
        };
        // (As loud as with its own stick.)
        let even = (power(&|_, _| 1.0) / power(&wakes).max(1e-9)).sqrt();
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
            let amp = loud * level * if k == 0 { 1.0 } else { hard } * even * wakes(k, ratio);
            // (An old pan's tuned partials have gone, each its own way.)
            let gone = 1.0 + 0.012 * turned.age.max(0.0) * astray(hz, k);
            let f = hz * ratio * if k == 0 { 1.0 } else { gone };
            let amp = if bloom { amp * turned.bloom } else { amp };
            add(f, amp, ring * share);
            if twin > 0.0 {
                add(f + twin * turned.spread, 0.45 * amp, ring * share * 0.9);
            }
            if bloom {
                add(f, -amp, 0.012);
            }
        }
        self.used = used;
        self.bent = bend;
        self.click = air.frames(0.003);
        self.click_loud = 0.3 * loud * hard * turned.knock;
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
// Strings: the kora, the koto.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Plucking {
    Kora,
    Koto,
}

/// How a string is set going and what it rings in.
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
}

const KORA: Strung = Strung {
    ring: 3.2,
    shorter: 0.45,
    dark: 0.18,
    at: 0.22,
    rough: 0.35,
    buzz: 0.9,
};
const KOTO: Strung = Strung {
    ring: 2.4,
    shorter: 0.5,
    dark: 0.3,
    at: 0.09,
    rough: 0.15,
    buzz: 0.0,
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
    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        let s = self.strung();
        self.hz = hz.max(air.rate / longest(&self.ring));
        self.p = s.dark;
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
            Plucking::Kora => 0,
        };
        self.click_lp = 0.0;
    }

    /// Both ring on.
    fn stop(&mut self, _air: &Air) {}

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
            out += self.click_lp * 0.06 * self.rattle.min(1.0) * 6.0;
        }
        self.env = self.env.max(y.abs()) * 0.9995 + 0.0005 * y.abs();
        out
    }

    fn sounding(&self) -> bool {
        self.env > 2e-6 || self.click > 0
    }
}

// ---------------------------------------------------------------------------
// The accordion's reeds.

/// The reeds a key can open: their pitch against the note's, and how far they
/// are tuned off it: 16', 8', 4', and two 8' either side.
const RANKS: [(f32, f32); 5] = [
    (0.5, 0.0),
    (1.0, 0.0),
    (2.0, 0.0),
    (1.0, 0.0081),
    (1.0, -0.0080),
];
/// How loud each is, as made. Musette: three 8' reeds, two of them tuned wet;
/// master: 16', 8', 4'; bandoneon: 8' and its octave.
const MUSETTE: [f32; 5] = [0.0, 1.0, 0.0, 0.8, 0.8];
const MASTER: [f32; 5] = [0.6, 1.0, 0.35, 0.0, 0.0];
const BANDONEON: [f32; 5] = [0.0, 1.0, 0.5, 0.0, 0.0];
/// How much of its turn a reed lets air through its slot.
const SLOT: f32 = 0.3;

/// Which way, and how far (-1 to 1), part `k` of the note at `hz` has gone out
/// of tune in time: each its own way, always the same.
fn astray(hz: f32, k: usize) -> f32 {
    let x = (hz.round() * 12.9898 + k as f32 * 78.233).sin() * 437.585;
    2.0 * (x - x.floor()) - 1.0
}

/// The squares of these levels, summed.
fn power(levels: &[f32; 5]) -> f32 {
    levels.iter().map(|l| l * l).sum()
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reeds {
    /// Its reeds' levels as made, and as they are now; and its slots.
    made: [f32; 5],
    now: [f32; 5],
    slot: f32,
    phases: [f32; 5],
    /// How far each has gone out of tune.
    astray: [f32; 5],
    hz: f32,
    env: f32,
    gate: bool,
    loud: f32,
    lp: f32,
    bright: f32,
}

impl Reeds {
    /// The reeds it opens now, as loud together as those it was made with.
    fn drawn(&self, turned: &Turned) -> [f32; 5] {
        let t = turned;
        let said = [t.sixteen, t.eight, t.four, t.musette, t.musette];
        let mut all = self.made;
        for (own, said) in all.iter_mut().zip(said) {
            if said >= 0.0 {
                *own = said;
            }
        }
        let even = (power(&self.made) / power(&all).max(0.02)).sqrt();
        all.map(|l| l * even)
    }

    pub(crate) fn new(made: [f32; 5]) -> Reeds {
        Reeds {
            made,
            now: made,
            slot: SLOT,
            phases: [0.0; 5],
            astray: [0.0; 5],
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
        for (k, (p, gone)) in self.phases.iter_mut().zip(&mut self.astray).enumerate() {
            *p = 0.5 + 0.5 * air.white.sample();
            *gone = astray(hz, k);
        }
        // (It opens the reeds that are drawn: none of them has to come.)
        if self.env < 1e-3 {
            self.now = self.drawn(&air.turned);
            self.slot = SLOT * air.turned.slot;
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
            let speaks = 0.03 * 5f32.powf(-air.turned.attack);
            self.env + (1.0 - self.env) * air.per(speaks) * 3.0
        } else {
            self.env * air.fall(0.25)
        };
        let mut y = 0.0;
        let turned = air.turned;
        let glide = 60.0 / air.rate;
        let to = self.drawn(&turned);
        self.slot += glide * (SLOT * turned.slot - self.slot);
        let slot = self.slot.clamp(0.02, 0.5);
        let old = 0.008 * turned.age.max(0.0);
        let reeds = self.now.iter_mut().zip(to).zip(RANKS).zip(self.astray);
        for (p, (((level, to), (ratio, off)), astray)) in self.phases.iter_mut().zip(reeds) {
            *level += glide * (to - *level);
            if *level < 1e-5 {
                continue;
            }
            let ratio = ratio * (1.0 + off * turned.spread + old * astray);
            let dt = (self.hz * air.bend * ratio / air.rate).min(0.45);
            turn(p, dt);
            // The air through the slot the reed swings in and out of:
            // a narrow pulse.
            y += *level * pulse(*p, dt, slot);
        }
        // (A narrow slot lets less through: given back.)
        y *= (SLOT * (1.0 - SLOT) / (slot * (1.0 - slot))).sqrt();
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
    /// What of the string lies under its top.
    dull: f32,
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
            dull: 0.0,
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
        // (A bowed note is found from a little under it: slowly by a slow hand,
        // if not as slowly as it goes from note to note.)
        self.pitch.at(hz * 0.966);
        self.pitch.go(hz, 0.05 * air.turned.hand.sqrt(), air);
        self.level = loud.min(1.2).powf(0.8);
        self.gate = true;
        self.age = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        // The slide: the finger moves along the string, audibly.
        self.pitch.go(hz, 0.09 * air.turned.hand, air);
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
            self.env + (self.level - self.env) * (air.per(0.07 * air.turned.onset) * 3.0).min(1.0)
        } else {
            self.env * air.fall(0.35)
        };
        let t = self.age as f32 / air.rate;
        let deep = ((t - 0.15) / 0.35).clamp(0.0, 1.0);
        let turned = air.turned;
        turn(&mut self.vib, 6.0 * turned.vibrato_speed / air.rate);
        let bend = (deep * 0.3 * turned.vibrato * sine(self.vib) / 12.0).exp2();
        let dt = (self.pitch.hz() * bend * air.bend / air.rate).min(0.45);
        turn(&mut self.phase, dt);
        self.jitter += (air.white.sample() - self.jitter) * air.smooth(25.0);
        let string = saw(self.phase, dt) * (1.0 + 0.6 * turned.unsteady * self.jitter);
        // (A new string has more of a top than its own, a dead one little.)
        self.dull += (string - self.dull) * air.smooth(1_600.0);
        let top = if turned.age > 0.0 { 0.9 } else { 0.7 };
        let string = string - top * turned.age * (string - self.dull);
        // (An old one is drawn harder, to be as loud.)
        let string = string * (0.3 * turned.age).exp2();
        let noise = air.white.sample();
        let hair = band(&mut self.hair, noise, 1.2);
        (string + 0.25 * turned.hair * hair) * self.env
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
    /// What it has over its tone and how deep it trembles, on their way to what
    /// they are turned to: a step of either would click.
    over: Option<(f32, f32)>,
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
            self.pitch.go(hz, 0.08 * air.turned.hand, air);
        } else {
            self.pitch.at(hz);
        }
        self.last = hz;
        self.level = loud.min(1.2);
        self.gate = true;
        self.age = 0;
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        self.pitch.go(hz, 0.12 * air.turned.hand, air);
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
        let by = air.turned;
        self.env = if self.gate {
            self.env + (self.level - self.env) * (air.per(0.08 * by.onset) * 3.0).min(1.0)
        } else {
            self.env * air.fall(0.45 * by.release)
        };
        let deep = (self.age as f32 / air.rate / 0.25).min(1.0);
        turn(&mut self.vib, 5.8 * by.vibrato_speed / air.rate);
        let sway = sine(self.vib);
        let bend = (deep * 0.32 * by.vibrato * sway / 12.0).exp2();
        turn(
            &mut self.phase,
            (self.pitch.hz() * bend * air.bend / air.rate).min(0.45),
        );
        let s = sine(self.phase);
        let (reedy, trembles) = self.over.get_or_insert((by.reedy, by.tremolo));
        let ease = (air.per(0.02) * 3.0).min(1.0);
        *reedy += (by.reedy - *reedy) * ease;
        *trembles += (by.tremolo - *trembles) * ease;
        let (reedy, trembles) = (*reedy, *trembles);
        let over = reedy * (0.15 * s * s - 0.075 + 0.05 * sine(3.0 * self.phase));
        let swell = (1.0 - trembles * (0.5 - 0.5 * sway)) * (1.0 + 0.6 * trembles);
        // (Fuller, not louder.)
        (s + over) / (1.0 + 0.05 * (reedy - 1.0).max(0.0)) * swell * self.env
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
    /// What its note says and is made of, as it was struck (a mouth does not say
    /// another in the middle of one), and how loud it is let out now.
    says: usize,
    core: u8,
    out: Option<f32>,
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
            says: 0,
            core: 0,
            out: None,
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

    fn start(&mut self, hz: f32, loud: f32, air: &mut Air) {
        (self.says, self.core) = (air.turned.says, air.turned.core);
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
            let by = air.turned;
            self.env += (self.level - self.env) * (air.per(0.01 * by.onset) * 3.0).min(1.0);
            self.open += (1.0 - self.open) * (air.per(0.07 / by.quick) * 3.0).min(1.0);
        } else {
            self.env *= air.fall(0.3 * air.turned.release);
            self.open *= air.fall(0.25 / air.turned.quick);
        }
        if self.tick == 0 {
            let says = self.says.checked_sub(1).unwrap_or(self.vowel);
            let to = VOWELS.get(says).copied().unwrap_or(SHUT);
            for ((f, (shut, vowel)), q) in self
                .formants
                .iter_mut()
                .zip(SHUT.iter().zip(to))
                .zip(FORMANT_Q)
            {
                let hz = (shut + (vowel - shut) * self.open) * air.turned.mouth;
                f.set(&[hz, q * air.turned.sharp]);
            }
        }
        self.tick = (self.tick + 1) % 16;
        let dt = (self.pitch.hz() * air.bend / air.rate).min(0.45);
        turn(&mut self.phase, dt);
        let source = match self.core {
            1 => saw(self.phase, dt),
            2 => 0.7 * pulse(self.phase, dt, 0.5),
            // (A sine through a mouth: enough of one to be heard there.)
            3 => 3.0 * sine(self.phase) + sine(2.0 * self.phase),
            _ => 0.6 * saw(self.phase, dt) + 0.4 * pulse(self.phase, dt, 0.5),
        };
        let gains = [1.0, 0.7, 0.35];
        let mut y = 0.0;
        for ((f, q), g) in self.formants.iter_mut().zip(FORMANT_Q).zip(gains) {
            let q = q * air.turned.sharp;
            y += g * band(f, source, q) * q.sqrt();
        }
        let out = self.out.get_or_insert(air.turned.level);
        *out += (air.turned.level - *out) * (air.per(0.02) * 3.0).min(1.0);
        y * self.env * *out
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
    note: Pushed,
    /// The note it was taken from, and how much of it is left (1 .. 0): cut off
    /// where it was, it would click.
    leaving: Option<(Pushed, f32)>,
}

/// One note of it.
#[derive(Clone, Copy, Debug, Default)]
struct Pushed {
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

impl Pushed {
    fn run(&mut self, air: &Air) -> f32 {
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

impl Engine for Operator {
    fn enter(&mut self, age: u64, _air: &Air) {
        if age > 0 && self.note.gate {
            self.note.age = u32::try_from(age).unwrap_or(u32::MAX);
        }
    }

    fn start(&mut self, hz: f32, loud: f32, _air: &mut Air) {
        if self.note.sounding() {
            self.leaving = Some((self.note, 1.0));
        }
        self.note = Pushed {
            hz,
            index: 1.0 + 4.0 * loud.min(1.2),
            floor: 0.9,
            level: loud.min(1.2),
            gate: true,
            ..Pushed::default()
        };
    }

    fn glide(&mut self, hz: f32, loud: f32, air: &mut Air) {
        // (A bass player's next note: struck again.)
        self.start(hz, loud, air);
    }

    fn stop(&mut self, _air: &Air) {
        self.note.gate = false;
    }

    fn run(&mut self, air: &mut Air) -> f32 {
        let mut y = self.note.run(air);
        if let Some((note, left)) = &mut self.leaving {
            y += note.run(air) * (0.5 - 0.5 * (PI * *left).cos());
            *left -= 1.0 / (0.005 * air.rate);
            if *left <= 0.0 {
                self.leaving = None;
            }
        }
        y
    }

    fn sounding(&self) -> bool {
        self.note.sounding() || self.leaving.is_some()
    }
}
