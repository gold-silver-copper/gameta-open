//! The gabber kick as a node, on the voices shape ([`super::voices`]): a sine
//! swept from high down onto its note, driven into a square with round
//! shoulders, a click on its front and a clean sub under it; mono. The kick
//! breakcore's barrages are made of.
//!
//! **Hit:** a [`Boom`]: the note it lands on (MIDI 24 to 60: the bar's bass
//! note, a pitched run).
//!
//! **Ownership:** one player (mono): a hit struck while another sounds takes
//! it over (not a steal), the one before falling away over 2 ms under the
//! new one's attack, so a barrage of 32nds stays a row of kicks.
//!
//! **Gesture and gate:** a kick holds its body for its written length (at
//! most its preset's hold), then falls; its `Off` starts the fall where it
//! comes first. A hit struck late (a seek, a swap) is that hit at its age:
//! its sweep's phase is the closed form of its frequency's integral, and
//! its envelope a function of its age (its tone filter and drive start from
//! rest there: within a few milliseconds of the hit heard from its start).
//!
//! **Ports:** per hit `PITCH` (semitones on its note), `GAIN` (dB) and
//! `TIMBRE` (its tone: -1 dark .. 1 bright); for the node `DRIVE` (dB on the
//! preset's), `SWEEP` and `DECAY` (times the preset's sweep and fall),
//! `SUB` (dB on its clean sub) and `CUT` (0..1: how much of the whole kick,
//! drive and all, is let go within a few milliseconds of its note's end; 1
//! is a kick as short as it is written, what a barrage of sixteenths at 240
//! bpm needs to stay a row of kicks: a driven body falls slowly through its
//! drive, and without it overlaps the next).
//!
//! **Outputs:** one stereo pair, the same on both sides (a kick is mono).

use super::voices::{Family, Player};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{AdaaTanh, OnePole, Part};

/// A gabber kick's sound: where its sweep starts (Hz) and how fast it falls
/// (s, a time constant), how long its body holds and how fast it falls after
/// (s), the gain into its drive, its click and its clean sub (0..1), and the
/// corner of its tone (Hz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GabberPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub high: f32,
    pub sweep: f32,
    pub hold: f32,
    pub decay: f32,
    pub drive: f32,
    pub click: f32,
    pub sub: f32,
    pub tone: f32,
}

/// The Rotterdam kick: a hard square boom.
pub const GABBER: GabberPreset = GabberPreset {
    name: "gabber kick",
    says: "a sine swept 600 Hz onto its note, driven into a square, a click on its front",
    high: 600.0,
    sweep: 0.015,
    hold: 0.12,
    decay: 0.035,
    drive: 8.0,
    click: 0.5,
    sub: 0.6,
    tone: 6_000.0,
};
/// A brighter, punchier hard kick.
pub const HARDKICK: GabberPreset = GabberPreset {
    name: "hard kick",
    says: "a kick swept from 900 Hz, driven less, a long tail and a sharp click",
    high: 900.0,
    sweep: 0.01,
    hold: 0.2,
    decay: 0.08,
    drive: 4.0,
    click: 0.7,
    sub: 0.7,
    tone: 9_000.0,
};
/// A long tuned boom, hardly driven: an 808's.
pub const BOOM: GabberPreset = GabberPreset {
    name: "boom kick",
    says: "an 808 boom: a short sweep onto a long tuned sine, barely driven",
    high: 180.0,
    sweep: 0.02,
    hold: 0.4,
    decay: 0.3,
    drive: 1.2,
    click: 0.15,
    sub: 0.9,
    tone: 3_000.0,
};

/// A clean round punch, barely driven (the old app's "punch": its sweep
/// three of these time constants long).
pub const PUNCH: GabberPreset = GabberPreset {
    name: "punch kick",
    says: "a clean punch: swept from 220 Hz, barely driven",
    high: 220.0,
    sweep: 0.017,
    hold: 0.18,
    decay: 0.035,
    drive: 1.5,
    click: 0.4,
    sub: 0.8,
    tone: 5_000.0,
};
/// The punch driven: between the punch and the gabber.
pub const DISTORTED_PUNCH: GabberPreset = GabberPreset {
    name: "distorted punch kick",
    says: "the punch driven: swept from 300 Hz into a crunch",
    high: 300.0,
    sweep: 0.017,
    hold: 0.2,
    decay: 0.035,
    drive: 6.0,
    click: 0.5,
    sub: 0.7,
    tone: 6_000.0,
};
/// A speedcore kick: a square wall, short.
pub const SPEEDCORE: GabberPreset = GabberPreset {
    name: "speedcore kick",
    says: "a square wall swept from 600 Hz, short: speedcore",
    high: 600.0,
    sweep: 0.013,
    hold: 0.16,
    decay: 0.03,
    drive: 30.0,
    click: 0.6,
    sub: 0.5,
    tone: 7_000.0,
};
/// A terror kick: the hardest and shortest.
pub const TERROR: GabberPreset = GabberPreset {
    name: "terror kick",
    says: "the hardest, shortest square wall, swept from 900 Hz: terrorcore",
    high: 900.0,
    sweep: 0.01,
    hold: 0.11,
    decay: 0.025,
    drive: 40.0,
    click: 0.7,
    sub: 0.45,
    tone: 8_000.0,
};

pub const PRESETS: &[GabberPreset] = &[
    GABBER,
    HARDKICK,
    BOOM,
    PUNCH,
    DISTORTED_PUNCH,
    SPEEDCORE,
    TERROR,
];

impl GabberPreset {
    pub fn named(name: &str) -> Option<&'static GabberPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }
}

/// The note a kick lands on (MIDI).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boom {
    pub pitch: f32,
}

/// The notes a kick lands on (MIDI): C1 to C4.
pub const RANGE: (f32, f32) = (24.0, 60.0);

/// A gabber kick node: a preset, its click's noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gabber {
    pub preset: GabberPreset,
    pub seed: u32,
}

impl Gabber {
    pub fn new(preset: GabberPreset) -> Gabber {
        Gabber {
            preset,
            seed: 0x6A_BB,
        }
    }

    pub fn named(name: &str) -> Option<Gabber> {
        GabberPreset::named(name).map(|p| Gabber::new(*p))
    }
}

/// Seconds the hit before falls away under a new one.
const TAKEN: f32 = 0.002;
/// Seconds a hit comes in over.
const ATTACK: f32 = 0.000_5;
/// The time constant (s) a cut kick is let go over after its note ends.
const CUT_FALL: f64 = 0.004;

use super::sounds::Draw;

const GABBER_DRAWS: &[Draw] = &[
    Draw::Of(&[
        (
            "deep sub rumble",
            &[
                ("bright", -0.90, -0.50),
                ("drive", -9.0, -3.0),
                ("sub", 2.0, 6.0),
                ("sweep", 1.40, 2.60),
            ],
        ),
        (
            "mid-bite crunch",
            &[
                ("bright", -0.15, 0.25),
                ("drive", 2.0, 8.0),
                ("sub", -6.0, -1.0),
                ("sweep", 0.75, 1.30),
            ],
        ),
        (
            "sharp laser punch",
            &[
                ("bright", 0.45, 0.90),
                ("drive", 5.0, 12.0),
                ("sub", -12.0, -5.0),
                ("sweep", 0.30, 0.65),
            ],
        ),
        (
            "hollow woody thump",
            &[
                ("bright", -0.60, -0.20),
                ("drive", -13.0, -6.0),
                ("sub", -3.0, 2.0),
                ("sweep", 0.45, 0.90),
            ],
        ),
        (
            "blown industrial wall",
            &[
                ("bright", 0.15, 0.55),
                ("drive", 10.0, 17.0),
                ("sub", -18.0, -9.0),
                ("sweep", 1.10, 2.00),
            ],
        ),
        (
            "dark rubber bounce",
            &[
                ("bright", -0.45, -0.05),
                ("drive", -3.0, 3.0),
                ("sub", 0.0, 4.5),
                ("sweep", 0.35, 0.75),
            ],
        ),
    ]),
    Draw::Word("ring", 0.45, 2.0),
    Draw::Word("tight", 0.0, 0.85),
];

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    ("gabber kick", GABBER_DRAWS),
    ("hard kick", GABBER_DRAWS),
    ("boom kick", GABBER_DRAWS),
    ("punch kick", GABBER_DRAWS),
    ("distorted punch kick", GABBER_DRAWS),
    ("speedcore kick", GABBER_DRAWS),
    ("terror kick", GABBER_DRAWS),
];

crate::song::kind!(Gabber {
    hit: Boom,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        DRIVE: Db = Block(-24.0, 24.0, 0.0) [Drive] as "drive",
        SWEEP: Ratio = Block(0.25, 4.0, 1.0) [Attack] as "sweep": "how long the kick's opening pitch drop lasts, times its own",
        DECAY: Ratio = Block(0.25, 4.0, 1.0) [Decay] as "ring",
        SUB: Db = Block(-60.0, 12.0, 0.0) [Gain] as "sub": "how loud the clean sub under the kick sits (dB)",
        CUT: Ratio = Block(0.0, 1.0, 0.0) [Decay] as "tight": "how sharply the kick stops at its note's end: 0 rings on, 1 cuts clean",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (Its longest fall, four times the boom's, to silence.)
        tail: 16 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| super::voices::Voices::new(g, prep),
    playable: |b| b.pitch.is_finite() && (RANGE.0..=RANGE.1).contains(&b.pitch),
});

impl Family for Gabber {
    type Player = Kick;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> Kick {
        Kick {
            rate: dsp::rate(rate),
            preset: self.preset,
            seed: self.seed,
            now: None,
            old: None,
            pitch: 0.0,
            pitch_ratio: 1.0,
            timbre: 0.0,
            drive: 1.0,
            sweep: 1.0,
            decay: 1.0,
            sub: 1.0,
            cut: 0.0,
        }
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Boom)> {
        vec![("boom", Boom { pitch })]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn lasts(&self) -> bool {
        false
    }
}

/// One hit: its age (frames), the note it lands on (Hz), how hard, how long
/// it holds (frames) and when it was let go, its drive's and tone's state,
/// and its click's seed (every click alike: a click is the kick's).
#[derive(Clone, Copy, Debug)]
struct Hit {
    age: u64,
    land: f64,
    vel: f32,
    hold: u64,
    off: Option<u64>,
    phase: f64,
    shape: AdaaTanh,
    tone: OnePole,
    seed: u32,
}

/// One voice of a gabber kick: the hit sounding and the one falling away
/// under it, and the node's values.
pub struct Kick {
    rate: f32,
    preset: GabberPreset,
    seed: u32,
    now: Option<Hit>,
    old: Option<(Hit, f32)>,
    pitch: f32,
    pitch_ratio: f64,
    timbre: f32,
    /// The node's values: the drive's gain, the sweep's and the decay's
    /// factors, and the sub's gain.
    drive: f32,
    sweep: f32,
    decay: f32,
    sub: f32,
    cut: f32,
}

/// The `k`th of a seed's white values (-1..1): stateless, so a hit entered
/// late hears the same click, and a riser entered late the same noise.
pub(crate) fn noise(seed: u32, k: u64) -> f32 {
    let mut x = u64::from(seed) ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    ((x >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
}

impl Kick {
    /// The sweep's time constant and the fall's (s).
    fn times(&self) -> (f64, f64) {
        (
            f64::from(self.preset.sweep * self.sweep).max(1e-4),
            f64::from(self.preset.decay * self.decay).max(1e-4),
        )
    }

    /// Where the sweep's phase is `t` seconds in, for a note of `land` Hz:
    /// the integral of `land + (high - land) e^(-t/tau)`, in turns.
    fn phase_at(&self, land: f64, t: f64) -> f64 {
        let (tau, _) = self.times();
        let high = f64::from(self.preset.high).max(land);
        (land * t + (high - land) * tau * (1.0 - (-t / tau).exp())).fract()
    }

    /// One hit's next sample, and whether it has fallen silent.
    fn tick(&self, h: &mut Hit) -> (f32, bool) {
        let rate = f64::from(self.rate);
        let t = h.age as f64 / rate;
        let (tau, fall) = self.times();
        let land = h.land * self.pitch_ratio;
        let high = f64::from(self.preset.high).max(land);
        let hz = land + (high - land) * (-t / tau).exp();
        let end = h.off.map_or(h.hold, |o| o.min(h.hold)) as f64 / rate;
        let env = if t < end {
            1.0 - 0.3 * t / end.max(1e-6)
        } else {
            0.7 * (-(t - end) / fall).exp()
        };
        let attack = (t / f64::from(ATTACK)).min(1.0);
        let env = (env * attack) as f32;
        let p = self.preset;
        let s = (h.phase * std::f64::consts::TAU).sin() as f32;
        let body = h.tone.run(h.shape.run(s * env * p.drive * self.drive));
        // (The sub is the body's own sine, undriven: it shares the body's
        // zero crossings, so the two never beat through the sweep.)
        let sub = s * env * p.sub * self.sub;
        // (The click comes in over the body's attack: no step.)
        let click = if p.click != 0.0 && t < 0.02 {
            noise(h.seed, h.age) * ((-t / 0.000_7).exp() * attack) as f32 * p.click
        } else {
            0.0
        };
        // (Cut: past its note's end the whole kick, its drive's square
        // too, is let go over a few milliseconds.)
        let gone = if t > end && self.cut != 0.0 {
            1.0 - f64::from(self.cut) * (1.0 - (-(t - end) / CUT_FALL).exp())
        } else {
            1.0
        };
        let y = (0.55 * body * env.powf(0.3) + 0.4 * sub + 0.3 * click) * h.vel * gone as f32;
        h.phase = (h.phase + hz / rate).fract();
        h.age += 1;
        (y, t > end && (env < 1e-5 || gone < 1e-5))
    }
}

impl Player for Kick {
    type Hit = Boom;

    fn start(&mut self, hit: &Boom, vel: f32, span: u64, elapsed: u64) {
        // (What sounds falls away under it.)
        if let Some(h) = self.now.take() {
            self.old = Some((h, 1.0));
        }
        let rate = f64::from(self.rate);
        let land = f64::from(dsp::hz(hit.pitch));
        let most = (f64::from(self.preset.hold * self.decay) * rate) as u64;
        let hold = if span > 0 { span.min(most) } else { most };
        let corner = self.preset.tone * 4f32.powf(self.timbre);
        let t = elapsed as f64 / rate;
        self.now = Some(Hit {
            age: elapsed,
            land,
            vel: if vel.is_finite() {
                vel.clamp(0.0, 1.0)
            } else {
                0.0
            },
            hold: hold.max(1),
            off: None,
            phase: self.phase_at(land * self.pitch_ratio, t),
            shape: AdaaTanh::default(),
            tone: OnePole::new(self.rate, corner.clamp(200.0, 0.45 * self.rate)),
            seed: self.seed,
        });
    }

    /// Its `Off` starts its fall, where its body still holds.
    fn release(&mut self) {
        if let Some(h) = &mut self.now
            && h.off.is_none()
        {
            h.off = Some(h.age);
        }
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        let pitch = if pitch.is_finite() {
            pitch.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            self.pitch_ratio = (f64::from(pitch) / 12.0).exp2();
        }
        let timbre = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if timbre.to_bits() != self.timbre.to_bits() {
            self.timbre = timbre;
            let corner = (self.preset.tone * 4f32.powf(timbre)).clamp(200.0, 0.45 * self.rate);
            if let Some(h) = &mut self.now {
                h.tone.set(&[corner]);
            }
        }
    }

    fn set(&mut self, settings: &[f32]) {
        let gain = |db: f32| {
            if db.is_finite() {
                10f32.powf(db / 20.0)
            } else {
                1.0
            }
        };
        if let [drive, sweep, decay, sub, ..] = *settings {
            self.drive = gain(drive);
            self.sweep = if sweep.is_finite() {
                sweep.clamp(0.25, 4.0)
            } else {
                1.0
            };
            self.decay = if decay.is_finite() {
                decay.clamp(0.25, 4.0)
            } else {
                1.0
            };
            self.sub = gain(sub);
            if let Some(cut) = settings.get(4) {
                self.cut = if cut.is_finite() {
                    cut.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    }

    fn run(&mut self) -> [f32; 2] {
        let mut y = 0.0;
        if let Some(mut h) = self.now.take() {
            let (v, done) = self.tick(&mut h);
            y += v;
            if !done {
                self.now = Some(h);
            }
        }
        if let Some((mut h, left)) = self.old.take() {
            let (v, done) = self.tick(&mut h);
            let fade = 0.5 - 0.5 * (std::f32::consts::PI * left).cos();
            y += v * fade;
            let left = left - 1.0 / (TAKEN * self.rate);
            if !done && left > 0.0 {
                self.old = Some((h, left));
            }
        }
        [y, y]
    }

    fn quiet(&self) -> bool {
        self.now.is_none() && self.old.is_none()
    }

    fn restore(&mut self, made: &Kick) {
        (self.rate, self.preset, self.seed) = (made.rate, made.preset, made.seed);
        (self.now, self.old, self.pitch, self.timbre) =
            (made.now, made.old, made.pitch, made.timbre);
        (self.drive, self.sweep, self.decay, self.sub) =
            (made.drive, made.sweep, made.decay, made.sub);
    }
}
