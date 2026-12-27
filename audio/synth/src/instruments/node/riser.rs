//! The noise riser as a node, on the voices shape ([`super::voices`]): noise
//! through a resonant band whose centre sweeps up over the note (a rise into
//! a drop) or down (a fall out of one), swelling as it goes, wide above the
//! low end. Its sirens are the same band over two detuned saws whose pitch
//! rises and falls between the note's two pitches, again and again (an
//! air-raid siren slowly, a rave siren fast), coming nearer.
//!
//! **Hit:** a [`Sweep`]: up or down, and the band's lowest and highest
//! centre (Hz).
//!
//! **Ownership:** the shape's, a voice a note, from the song's pool: a rise
//! and a fall may cross.
//!
//! **Gesture and gate:** the centre sweeps over the note's written length,
//! exponentially (an even rise in pitch), and its level swells with it (a
//! rise from nothing to full, a fall from full to nothing); held past its
//! length it stays where it arrived; its `Off` fades it out over 30 ms. A
//! note struck late is that note at its age: its noise is a function of its
//! age (stateless), its centre and level too; only its band's state starts
//! from rest (settled within a few milliseconds).
//!
//! **Ports:** per note `PITCH` (semitones the centre is moved), `GAIN` (dB),
//! `RESONANCE` (-1 a wide band .. 1 a narrow ringing one) and `WIDTH` (0
//! mono .. 2 twice the preset's), `COLOUR` (its band an octave and a half
//! lower .. higher), `CLIMB` (early .. late) and `FLUTTER`: each read every
//! frame while the note is
//! held (its value at the `Off` kept through the fade), so a source bound to
//! them moves every riser.
//!
//! **Outputs:** one stereo pair; under the corner where the band's centre
//! is low the two sides are one.

use super::gabber::noise;
use super::sounds::Draw;
use super::voices::{Family, Player};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{Part, Svf, SvfMode};

/// A riser's sound: what goes through the band, the band's Q, its stereo
/// width (0..1) and how often it rises and falls (a second; 0: once, the
/// riser's own sweep).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiserPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub source: Source,
    pub q: f32,
    pub width: f32,
    pub cycle: f32,
}

/// What a riser's band is fed: white noise (its centre swept), or two saws
/// `detune` cents apart (their pitch swept, the band twice over it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Noise,
    Saws { detune: f32 },
}

/// White noise through a resonant band.
pub const NOISE: RiserPreset = RiserPreset {
    name: "noise riser",
    says: "white noise through a resonant band swept up into a drop, or down out of one",
    source: Source::Noise,
    q: 2.5,
    width: 0.7,
    cycle: 0.0,
};
/// A narrow ringing band: a whistle more than a wash.
pub const WHISTLE: RiserPreset = RiserPreset {
    name: "whistle riser",
    says: "noise through a narrow ringing band: a rising whistle",
    source: Source::Noise,
    q: 9.0,
    width: 0.4,
    cycle: 0.0,
};
/// An air-raid siren: a slow wail, up over two seconds and down again.
pub const AIR_RAID: RiserPreset = RiserPreset {
    name: "air-raid siren",
    says: "two saws wailing slowly up and down between the note's pitches: an air-raid siren",
    source: Source::Saws { detune: 14.0 },
    q: 0.9,
    width: 0.8,
    cycle: 0.25,
};
/// A rave siren: a fast wail, up and down twice a second, the saws apart.
pub const RAVE: RiserPreset = RiserPreset {
    name: "rave siren",
    says: "two detuned saws whooping up and down twice a second: a rave siren",
    source: Source::Saws { detune: 22.0 },
    q: 1.2,
    width: 0.9,
    cycle: 2.0,
};

pub const PRESETS: &[RiserPreset] = &[NOISE, WHISTLE, AIR_RAID, RAVE];
/// Those that wail.
pub const SIRENS: &[RiserPreset] = &[AIR_RAID, RAVE];

impl RiserPreset {
    pub fn named(name: &str) -> Option<&'static RiserPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

/// Which way a riser's band goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
}

/// A riser's note: which way its band goes, between which centres (Hz,
/// `low` under `high`, both 40 Hz to 16 kHz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub way: Way,
    pub low: f32,
    pub high: f32,
}

impl Sweep {
    /// Up from 250 Hz to 10 kHz: a rise into a drop.
    pub const RISE: Sweep = Sweep {
        way: Way::Up,
        low: 250.0,
        high: 10_000.0,
    };
    /// Down from 10 kHz to 250 Hz: a fall out of one.
    pub const FALL: Sweep = Sweep {
        way: Way::Down,
        low: 250.0,
        high: 10_000.0,
    };
    /// A siren's wail, from 300 Hz up to 900 and back (down first, `Down`).
    pub const WAIL: Sweep = Sweep {
        way: Way::Up,
        low: 300.0,
        high: 900.0,
    };
}

/// A riser node: a preset, its noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Riser {
    pub preset: RiserPreset,
    pub seed: u32,
}

impl Riser {
    pub fn new(preset: RiserPreset) -> Riser {
        Riser {
            preset,
            seed: 0x7155,
        }
    }

    pub fn named(name: &str) -> Option<Riser> {
        RiserPreset::named(name).map(|p| Riser::new(*p))
    }
}

/// What is drawn of the noise that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "noise",
        &[
            Draw::Of(&[
                (
                    "a wide wash",
                    &[
                        ("bite", -1.0, -0.6),
                        ("width", 1.2, 1.4),
                        ("bright", -0.2, 0.4),
                    ],
                ),
                (
                    "a dark wind",
                    &[
                        ("bite", -0.90, -0.50),
                        ("width", 0.60, 1.20),
                        ("bright", -1.00, -0.70),
                    ],
                ),
                (
                    "a low roar",
                    &[
                        ("bright", -1.00, -0.85),
                        ("bite", 0.10, 0.35),
                        ("width", 0.90, 1.30),
                    ],
                ),
                (
                    "a fluttering one",
                    &[
                        ("shiver", 0.50, 0.90),
                        ("bite", 0.20, 0.50),
                        ("bright", -0.10, 0.30),
                    ],
                ),
                (
                    "one in the middle",
                    &[
                        ("width", 0.00, 0.20),
                        ("bite", -0.40, 0.00),
                        ("bright", 0.60, 1.00),
                    ],
                ),
                (
                    "a storm far off",
                    &[
                        ("bright", -0.60, -0.30),
                        ("bite", 0.30, 0.45),
                        ("shiver", 0.30, 0.60),
                        ("width", 0.90, 1.30),
                    ],
                ),
            ]),
            Draw::Word("climb", -0.7, 0.8),
        ],
    ),
    (
        "air-raid siren",
        &[
            Draw::Of(&[
                (
                    "far off",
                    &[("bright", -1.00, -0.60), ("bite", -1.00, -0.70)],
                ),
                ("overhead", &[("bright", 0.0, 0.4), ("bite", -0.2, 0.3)]),
                (
                    "through a horn",
                    &[("bite", 0.60, 1.00), ("bright", 0.00, 0.40)],
                ),
                (
                    "behind the houses",
                    &[
                        ("bright", -1.00, -0.80),
                        ("bite", 0.40, 0.70),
                        ("shiver", 0.30, 0.60),
                    ],
                ),
                (
                    "in the wind",
                    &[
                        ("shiver", 0.5, 0.9),
                        ("bright", -0.2, 0.3),
                        ("bite", -0.5, 0.0),
                    ],
                ),
                ("bare", &[("bite", -1.0, -0.7), ("bright", 0.3, 0.7)]),
            ]),
            Draw::Word("width", 0.5, 1.25),
            Draw::Word("climb", -0.6, 0.6),
        ],
    ),
    (
        "rave siren",
        &[
            Draw::Of(&[
                ("deep", &[("bright", -1.0, -0.6), ("bite", -0.4, 0.2)]),
                ("open", &[("bright", -0.2, 0.2), ("bite", -0.8, -0.3)]),
                ("nasal", &[("bite", 0.4, 0.8), ("bright", -0.5, -0.1)]),
                (
                    "stuttering",
                    &[
                        ("shiver", 0.5, 0.9),
                        ("bright", -0.4, 0.1),
                        ("bite", -0.1, 0.3),
                    ],
                ),
                (
                    "through a pipe",
                    &[
                        ("bite", 0.40, 0.60),
                        ("bright", -0.80, -0.50),
                        ("shiver", 0.0, 0.2),
                    ],
                ),
                (
                    "bare and bright",
                    &[
                        ("bite", -1.0, -0.8),
                        ("bright", 0.3, 0.7),
                        ("shiver", 0.0, 0.3),
                    ],
                ),
            ]),
            Draw::Word("width", 0.4, 1.1),
        ],
    ),
];

/// Seconds a riser comes in over, and fades out over after its `Off`.
const EDGE: f64 = 0.01;
const RELEASE: f64 = 0.03;
/// Seconds a riser of no written length (injected) sweeps over.
const UNWRITTEN: f64 = 2.0;
/// The centre under which a riser's sides fold to one (Hz), and how far
/// over it they are apart.
const LOW_END: f32 = 150.0;
const OPENS: f32 = 350.0;

crate::song::kind!(Riser {
    hit: Sweep,
    ports: {
        PITCH: Semitones = Held(-36.0, 36.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        RESONANCE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bite",
        WIDTH: Ratio = Held(0.0, 2.0, 1.0)
            as "width": "how far its two sides are apart, times its own: 0 one in the middle",
        COLOUR: Ratio = Held(-1.0, 1.0, 0.0)
            as "bright",
        CLIMB: Ratio = Held(-1.0, 1.0, 0.0)
            as "climb": "when it climbs: -1 early, 0 evenly, 1 late and all at once",
        FLUTTER: Ratio = Held(0.0, 1.0, 0.0)
            as "shiver": "how deep it flutters, quicker as it goes: 0 not at all, 1 to nothing",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: (RELEASE * 96_000.0) as u32 + 1,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |r, prep| super::voices::Voices::new(r, prep),
    playable: |w| {
        let ok = |hz: f32| hz.is_finite() && (40.0..=16_000.0).contains(&hz);
        ok(w.low) && ok(w.high) && w.low < w.high
    },
});

impl Family for Riser {
    type Player = Rising;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, _index: usize) -> Rising {
        let rate = dsp::rate(rate);
        let band = Svf::new(rate, 1_000.0, self.preset.q).mode(SvfMode::Band);
        Rising {
            rate,
            preset: self.preset,
            seed: self.seed,
            sweep: None,
            band: [band; 2],
            pitch: 0.0,
            resonance: 0.0,
            width: 1.0,
            colour: 0.0,
            climb: 0.0,
            flutter: 0.0,
            vel: 0.0,
            phase: [0.0; 2],
        }
    }

    fn hits(&self, _pitch: f32) -> Vec<(&'static str, Sweep)> {
        if self.preset.cycle > 0.0 {
            return vec![("wail", Sweep::WAIL)];
        }
        vec![("rise", Sweep::RISE), ("fall", Sweep::FALL)]
    }

    fn range(&self) -> (f32, f32) {
        (60.0, 60.0)
    }

    fn lasts(&self) -> bool {
        true
    }
}

/// A sweep under way: its note, its age and length (frames), and when it was
/// let go.
#[derive(Clone, Copy, Debug)]
struct Going {
    hit: Sweep,
    age: u64,
    span: u64,
    off: Option<u64>,
}

/// One voice of a riser.
pub struct Rising {
    rate: f32,
    preset: RiserPreset,
    seed: u32,
    sweep: Option<Going>,
    band: [Svf; 2],
    pitch: f32,
    resonance: f32,
    width: f32,
    colour: f32,
    climb: f32,
    flutter: f32,
    vel: f32,
    /// A siren's two saws' phases (turns).
    phase: [f32; 2],
}

impl Rising {
    /// Where the band's centre (a siren's pitch) is (Hz) and how loud the
    /// riser is (0..1), `x` of the way through its sweep, `t` seconds in.
    fn at(&self, hit: Sweep, x: f64, t: f64) -> (f32, f64) {
        let x = x.powf(f64::from(1.6 * self.climb).exp2());
        let cycle = f64::from(self.preset.cycle);
        let along = match (hit.way, cycle > 0.0) {
            // (A siren rises and falls, from its low pitch, or its high.)
            (way, true) => {
                let from = if way == Way::Down { 0.5 } else { 0.0 };
                0.5 - 0.5 * (std::f64::consts::TAU * (cycle * t + from)).cos()
            }
            (Way::Up, false) => x,
            (Way::Down, false) => 1.0 - x,
        };
        let span = f64::from(hit.high / hit.low);
        let centre = f64::from(hit.low) * span.powf(along);
        let centre = centre * (f64::from(self.pitch) / 12.0 + 1.5 * f64::from(self.colour)).exp2();
        let top = 0.45 * f64::from(self.rate);
        // (A siren comes nearer.)
        let swell = if cycle > 0.0 {
            0.4 + 0.6 * x
        } else {
            along * along
        };
        (centre.clamp(20.0, top) as f32, swell)
    }
}

impl Player for Rising {
    type Hit = Sweep;

    fn start(&mut self, hit: &Sweep, vel: f32, span: u64, elapsed: u64) {
        let span = if span > 0 {
            span
        } else {
            (UNWRITTEN * f64::from(self.rate)) as u64
        };
        self.band.iter_mut().for_each(Part::reset);
        self.phase = [0.0; 2];
        self.vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.sweep = Some(Going {
            hit: *hit,
            age: elapsed,
            span,
            off: None,
        });
    }

    fn release(&mut self) {
        if let Some(g) = &mut self.sweep
            && g.off.is_none()
        {
            g.off = Some(g.age);
        }
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let clean =
            |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.pitch = clean(pitch, -36.0, 36.0, 0.0);
        self.resonance = clean(timbre, -1.0, 1.0, 0.0);
        let extra = |k: usize, lo: f32, d: f32| extras.get(k).map_or(d, |w| clean(*w, lo, 2.0, d));
        self.width = extra(0, 0.0, 1.0);
        self.colour = extra(1, -1.0, 0.0);
        self.climb = extra(2, -1.0, 0.0);
        self.flutter = extra(3, 0.0, 0.0);
    }

    fn run(&mut self) -> [f32; 2] {
        let Some(mut g) = self.sweep else {
            return [0.0; 2];
        };
        let rate = f64::from(self.rate);
        let x = (g.age as f64 / g.span.max(1) as f64).min(1.0);
        let t = g.age as f64 / rate;
        let (centre, swell) = self.at(g.hit, x, t);
        let shaken = 0.5 - 0.5 * (std::f64::consts::TAU * t * (3.0 + 5.0 * x)).cos();
        let mut level = swell * (t / EDGE).min(1.0) * (1.0 - f64::from(self.flutter) * shaken);
        let mut over = false;
        if let Some(off) = g.off {
            let since = (g.age - off.min(g.age)) as f64 / rate;
            level *= (1.0 - since / RELEASE).max(0.0);
            over = since >= RELEASE;
        }
        let q = self.preset.q * 3f32.powf(self.resonance);
        let (a, b, band) = match self.preset.source {
            Source::Noise => {
                // (Its noise the node's and its note's: a rise and a fall
                // that cross are apart, whichever voice either sounds on.)
                let seed = self.seed
                    ^ g.hit.low.to_bits()
                    ^ g.hit.high.to_bits().rotate_left(7)
                    ^ u32::from(g.hit.way == Way::Down) << 31;
                (noise(seed, 2 * g.age), noise(seed, 2 * g.age + 1), centre)
            }
            Source::Saws { detune } => {
                // (The saws either side of the pitch, the band an octave
                // over it: a wail with a nasal edge.)
                let half = (detune / 2400.0).exp2();
                let mut saw = |k: usize, hz: f32| {
                    let inc = (hz / self.rate).min(0.45);
                    let p = self.phase.get_mut(k).map_or(0.0, |p| {
                        *p = (*p + inc).fract();
                        *p
                    });
                    dsp::osc::saw(p, inc)
                };
                let (a, b) = (saw(0, centre / half), saw(1, centre * half));
                (0.5 * a, 0.5 * b, (2.0 * centre).min(0.45 * self.rate))
            }
        };
        for f in &mut self.band {
            f.set(&[band, q]);
        }
        // (Mid and side, the side folded away where the centre is low.)
        let open = ((centre - LOW_END) / OPENS).clamp(0.0, 1.0);
        let side = 0.5 * (a - b) * self.preset.width * self.width * open;
        let mid = 0.5 * (a + b);
        let [l, r] = &mut self.band;
        // (What each word makes it louder by, taken back.)
        let louder = 4.9 * self.resonance + 1.9 * (self.width - 1.0) + 3.0 * self.colour
            - 2.3 * self.climb
            - 4.0 * self.flutter;
        let gain = (level * f64::from(self.vel)) as f32 * 1.4 * super::gain(-louder);
        let y = [l.run(mid + side) * gain, r.run(mid - side) * gain];
        g.age += 1;
        self.sweep = (!over).then_some(g);
        if over {
            self.band.iter_mut().for_each(Part::reset);
        }
        y
    }

    fn quiet(&self) -> bool {
        self.sweep.is_none() && self.band.iter().all(Part::quiet)
    }

    fn restore(&mut self, made: &Rising) {
        (self.rate, self.preset, self.seed, self.sweep) =
            (made.rate, made.preset, made.seed, made.sweep);
        (self.band, self.pitch, self.resonance) = (made.band, made.pitch, made.resonance);
        (self.width, self.vel, self.phase) = (made.width, made.vel, made.phase);
        (self.colour, self.climb, self.flutter) = (made.colour, made.climb, made.flutter);
    }
}
