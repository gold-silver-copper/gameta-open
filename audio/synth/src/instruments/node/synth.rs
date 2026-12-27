//! The rack's synths as nodes, on the voices shape ([`super::voices`]), a
//! kind an engine so that every port a row has moves it: four-operator FM
//! ([`FmSynth`]), wavetables through a low-pass that follows the note
//! ([`WaveSynth`]), and the 303's acid line ([`AcidSynth`]). Each row is its
//! own synth: a song gives it its own pool, sized by what it plays.
//!
//! **Hit:** a [`Tone`]: a pitch, legato or not.
//!
//! **Ownership:** the shape's. A row that leads or plays bass is mono (one
//! voice: a new note takes it over, gliding there when the note is legato
//! and something sounds, else starting again); the others are a voice a
//! note.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (the
//! FM's modulator depth, the wavetable's and acid's filter opening: -1
//! half, 0 as written, 1 twice). For the node, at once on what sounds: the
//! FM's `ROUGH` (every modulator's depth, two octaves either way) and
//! `OVERTONES` (times every modulator's frequency ratio); the wavetable's
//! `MORPH` (added to its position); the wavetable's and the acid's `TOP`
//! (times the filter's cutoff) and `BITE` (its resonance, two octaves either
//! way); the acid's `OPENS` (times what a note opens its filter by). From the
//! next note: the acid's `DRIVE` (dB), the twins' `SPREAD`, `VIBRATO`, and on
//! all three `ONSET` and `RELEASE` (their envelopes).
//!
//! **Outputs:** one stereo pair (the voices sound in the middle).

use super::voices::{Family, Player, Tone, Voices};
use crate::instruments::rack::acid::AcidVoice;
use crate::instruments::rack::fm::{Fm, FmVoice};
use crate::instruments::rack::patch::Acid;
use crate::instruments::rack::wavetable::{Wave, WaveSet, WaveVoice};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use std::sync::Arc;

/// What a synth row is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Fm(Fm),
    Wave(Wave),
    Acid(Acid),
}

/// A synth's row: its name, family, band role, description, its sound on
/// its engine `S` (a row of one engine is no row of another's kind), and
/// whether it plays one note at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthPreset<S> {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub sound: S,
    pub mono: bool,
}

/// A synth engine's patch: what one kind's rows are made of.
pub trait Engine: Copy + std::fmt::Debug + PartialEq + Send + Sync + 'static {
    /// Its slowest release (s), as its patch has it.
    fn release(&self) -> f32;
    /// How much of a note is left while it is held, of what it began as.
    fn held(&self) -> f32;
    /// It as a sound of the synth's players.
    fn sound(self) -> Sound;
}

impl Engine for Fm {
    fn release(&self) -> f32 {
        self.ops.iter().map(|o| o.env.r).fold(0.0, f32::max)
    }
    fn held(&self) -> f32 {
        // (The first is heard itself in every route; the others colour it.)
        self.ops.first().map_or(0.0, |o| o.env.s)
    }
    fn sound(self) -> Sound {
        Sound::Fm(self)
    }
}

impl Engine for Wave {
    fn release(&self) -> f32 {
        self.amp.r
    }
    fn held(&self) -> f32 {
        self.amp.s
    }
    fn sound(self) -> Sound {
        Sound::Wave(self)
    }
}

impl Engine for Acid {
    fn release(&self) -> f32 {
        self.amp.r
    }
    fn held(&self) -> f32 {
        self.amp.s
    }
    fn sound(self) -> Sound {
        Sound::Acid(self)
    }
}

pub use crate::instruments::rack::patch::{
    ACID, BASS, GLASS, HARMONICA, PLUCK, SITAR, STRINGS, SUB, SUBBASS, TANPURA, UPRIGHT,
};

/// The rows of each engine's kind. A row of one engine is not a row of
/// another's kind: that does not compile.
///
/// ```
/// use instruments::node::{FmSynth, synth};
/// let _ = FmSynth::new(synth::BASS);
/// ```
///
/// ```compile_fail
/// use instruments::node::{FmSynth, synth};
/// let _ = FmSynth::new(synth::SUB);
/// ```
pub const FM_PRESETS: &[SynthPreset<Fm>] = &[HARMONICA, SITAR, TANPURA, BASS, UPRIGHT, PLUCK];
pub const WAVE_PRESETS: &[SynthPreset<Wave>] = &[STRINGS, GLASS, SUB, SUBBASS];
pub const ACID_PRESETS: &[SynthPreset<Acid>] = &[ACID];

/// How a kind's node values are laid out, by engine.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout {
    /// `ROUGH`, `OVERTONES`, `VIBRATO`, then `ONSET`, `RELEASE`.
    Fm,
    /// `MORPH`, `TOP`, `BITE`, `SPREAD`, `VIBRATO`, then `ONSET`, `RELEASE`.
    Wave,
    /// `TOP`, `BITE`, `OPENS`, `DRIVE`, then `ONSET`, `RELEASE`.
    Acid,
}

impl<S: Engine> SynthPreset<S> {
    /// Seconds its notes ring after their `Off`, at most (its release, as
    /// slow as `RELEASE` makes it).
    fn release(&self) -> f32 {
        // (The rack's release falls 60 dB in 1.73 times its time.)
        self.sound.release() * 1.75 * LONGEST
    }
}

/// The slowest `ATTACK` and `RELEASE` make the envelopes.
const LONGEST: f32 = 4.0;

macro_rules! synth_kind {
    ($kind:ident, $layout:ident, $rows:ident, $engine:ident, $doc:literal, { $($ports:tt)* }) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $kind {
            pub preset: SynthPreset<$engine>,
        }

        impl $kind {
            pub fn new(preset: SynthPreset<$engine>) -> $kind {
                $kind { preset }
            }

            /// The row of this engine called `name`.
            pub fn named(name: &str) -> Option<$kind> {
                $rows.iter().find(|p| p.name == name).map(|p| $kind::new(*p))
            }
        }

        crate::song::kind!($kind {
            hit: Tone,
            ports: {
                PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
                GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
                TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
                $($ports)*
                ONSET: Ratio = Block(-1.0, 1.0, 0.0) [Attack] as "attack",
                RELEASE: Ratio = Block(0.1, LONGEST, 1.0) [Decay] as "release",
            },
            shape: |s| Shape {
                audio_out: 2,
                // (Its longest release, at the highest rate a song is made at.)
                tail: (s.preset.release() * 96_000.0) as u32,
                class: Class::Voice,
                ..Shape::default()
            },
            make: |s, prep| Voices::new(s, prep),
            playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
        });

        impl Family for $kind {
            type Player = SynthPlayer;
            type Room = ();

            fn room(&self, _rate: f32) {}

            fn mono(&self) -> bool {
                self.preset.mono
            }

            fn player(&self, rate: f32, _index: usize) -> SynthPlayer {
                SynthPlayer::new(rate, self.preset.sound.sound(), Layout::$layout)
            }

            fn legato(&self, hit: &Tone) -> bool {
                hit.legato
            }

            /// (One oscillator has none beside it, and what is not rocked is not
            /// rocked further.)
            fn turns(&self, word: &str) -> bool {
                let (twins, rocked) = match self.preset.sound.sound() {
                    Sound::Fm(f) => (false, f.vibrato.depth > 0.0),
                    Sound::Wave(w) => (w.detune != 0.0, w.vibrato.depth > 0.0),
                    Sound::Acid(_) => (false, false),
                };
                match word {
                    "spread" => twins,
                    "vibrato" => rocked,
                    _ => true,
                }
            }

            fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
                vec![
                    ("note", Tone::at(pitch)),
                    ("legato", Tone::at(pitch).legato()),
                ]
            }

            fn range(&self) -> (f32, f32) {
                (0.0, 127.0)
            }

            fn lasts(&self) -> bool {
                self.preset.sound.held() > 0.25
            }
        }
    };
}

synth_kind!(FmSynth, Fm, FM_PRESETS, Fm, "A four-operator FM synth: a row of [`FM_PRESETS`].", {
    ROUGH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
        as "rough": "how far its sine is pushed about: -1 smooth, 0 its own, 1 rough",
    OVERTONES: Ratio = Block(0.25, 4.0, 1.0) [Timbre]
        as "overtones": "how far up what pushes it about lies, times its own: a whole number stays in tune",
    VIBRATO: Ratio = Block(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
});

synth_kind!(WaveSynth, Wave, WAVE_PRESETS, Wave, "A wavetable synth: a row of [`WAVE_PRESETS`].", {
    MORPH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
        as "morph": "which of its waves it plays: 0 its own, lower down and higher up",
    TOP: Ratio = Block(0.05, 4.0, 1.0) [Timbre]
        as "cutoff": "how high its filter stands over the note, times its own",
    BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
    SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "spread",
    VIBRATO: Ratio = Block(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
});

synth_kind!(AcidSynth, Acid, ACID_PRESETS, Acid, "The 303's acid line: a row of [`ACID_PRESETS`].", {
    TOP: Ratio = Block(0.05, 4.0, 1.0) [Timbre]
        as "cutoff": "how high its filter stands over the note, times its own",
    BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
    OPENS: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "opens",
    DRIVE: Db = Block(-12.0, 18.0, 0.0) [Drive] as "drive",
});

/// What is drawn of a synth that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "pluck",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("rough", -0.30, 0.10)]),
                (
                    "wooden",
                    &[("rough", -1.00, -0.70), ("bright", -0.60, -0.20)],
                ),
                (
                    "of metal",
                    &[("overtones", 2.00, 2.00), ("rough", -0.30, 0.00)],
                ),
                (
                    "a fifth under it",
                    &[("overtones", 0.50, 0.50), ("rough", -0.20, 0.30)],
                ),
                ("hard", &[("rough", 0.30, 0.60), ("release", 0.80, 1.20)]),
                (
                    "high and thin",
                    &[("overtones", 3.00, 3.00), ("rough", -0.60, -0.30)],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.40, 0.20),
        ],
    ),
    (
        "strings",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("morph", -0.05, 0.10), ("cutoff", 0.80, 1.20)]),
                (
                    "under cloth",
                    &[("cutoff", 0.25, 0.40), ("bite", -0.40, 0.00)],
                ),
                (
                    "higher in its waves",
                    &[("morph", 0.45, 0.60), ("cutoff", 1.00, 1.40)],
                ),
                ("ringing", &[("bite", 0.40, 0.70), ("cutoff", 0.35, 0.55)]),
                (
                    "a still pair",
                    &[
                        ("vibrato", 0.00, 0.20),
                        ("spread", 0.10, 0.40),
                        ("morph", 0.15, 0.30),
                        ("cutoff", 0.50, 0.80),
                    ],
                ),
                (
                    "open and wide",
                    &[
                        ("spread", 1.50, 2.00),
                        ("cutoff", 2.40, 3.40),
                        ("morph", -0.15, 0.00),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.30, 0.30),
            super::sounds::Draw::Word("release", 0.80, 1.60),
        ],
    ),
    (
        "glass",
        &[
            super::sounds::Draw::Of(&[
                (
                    "crystalline",
                    &[("cutoff", 0.60, 0.90), ("morph", -0.10, 0.10)],
                ),
                (
                    "its own, darker",
                    &[("cutoff", 0.12, 0.20), ("morph", -0.10, 0.10)],
                ),
                (
                    "deep under",
                    &[("cutoff", 0.06, 0.09), ("morph", -0.30, -0.10)],
                ),
                (
                    "softer in its waves",
                    &[("morph", -0.70, -0.50), ("cutoff", 0.15, 0.30)],
                ),
                ("ringing", &[("bite", 0.40, 0.70), ("cutoff", 0.08, 0.13)]),
                (
                    "one alone",
                    &[
                        ("spread", 0.00, 0.00),
                        ("morph", 0.10, 0.20),
                        ("cutoff", 0.30, 0.40),
                        ("bite", -0.90, -0.60),
                    ],
                ),
                (
                    "half shut",
                    &[
                        ("morph", -0.45, -0.30),
                        ("cutoff", 0.08, 0.14),
                        ("bite", 0.00, 0.30),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.80, 0.00),
            super::sounds::Draw::Word("release", 0.80, 1.60),
        ],
    ),
    (
        "acid",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("cutoff", 0.70, 1.10), ("opens", 0.80, 1.20)]),
                (
                    "wide open",
                    &[
                        ("opens", 3.00, 4.00),
                        ("cutoff", 0.50, 0.80),
                        ("bite", -0.30, -0.10),
                    ],
                ),
                (
                    "driven",
                    &[
                        ("drive", 10.00, 16.00),
                        ("cutoff", 0.90, 1.30),
                        ("opens", 1.20, 1.80),
                        ("bite", -0.10, 0.10),
                    ],
                ),
                ("shut", &[("cutoff", 0.20, 0.35), ("opens", 0.50, 1.50)]),
                (
                    "without its bite",
                    &[("bite", -1.00, -0.70), ("cutoff", 0.80, 1.40)],
                ),
                (
                    "clean and high",
                    &[
                        ("drive", -9.00, -5.00),
                        ("cutoff", 1.30, 1.90),
                        ("bite", -0.30, -0.10),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("release", 0.80, 3.00),
        ],
    ),
];

/// What a voice sounds now.
#[derive(Clone, Copy, Debug)]
#[allow(clippy::large_enum_variant)]
enum Gen {
    Idle,
    Fm(FmVoice),
    Wave(WaveVoice),
    Acid(AcidVoice),
}

impl Gen {
    /// Its next sample, and whether it has died away.
    fn next(&mut self, sets: &[WaveSet], bright: f32) -> (f32, bool) {
        match self {
            Gen::Fm(f) => (f.next(bright * 2.0), f.done()),
            Gen::Wave(w) => (w.next(sets, bright), w.done()),
            Gen::Acid(a) => (a.next(bright), a.done()),
            Gen::Idle => (0.0, true),
        }
    }
}

/// Seconds a note takes to go where the next one takes its voice.
const LEAVES: f32 = 0.005;

/// One voice of a synth.
pub struct SynthPlayer {
    rate: f32,
    layout: Layout,
    /// The row's sound, and as the node's ports set it.
    made: Sound,
    sound: Sound,
    voice: Gen,
    /// The note it was taken from, its level, its brightness and how much of it
    /// is left (1 .. 0): cut off where it was, it would click.
    leaving: Option<(Gen, f32, f32, f32)>,
    sets: Arc<Vec<WaveSet>>,
    /// Its note's level from its velocity, and its brightness.
    vel: f32,
    bright: f32,
}

/// A ratio held to a range (1 where it is no number).
fn ratio(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_finite() { x.clamp(lo, hi) } else { 1.0 }
}

impl SynthPlayer {
    fn new(rate: f32, sound: Sound, layout: Layout) -> SynthPlayer {
        SynthPlayer {
            rate,
            layout,
            made: sound,
            sound,
            voice: Gen::Idle,
            leaving: None,
            sets: crate::instruments::rack::sets(),
            vel: 0.0,
            bright: 0.5,
        }
    }
}

/// `made` as the node's values set it, laid out as `layout` says.
fn shaped(made: Sound, layout: Layout, v: &[f32]) -> Sound {
    let at = |i: usize, or: f32| v.get(i).copied().filter(|x| x.is_finite()).unwrap_or(or);
    let after = match layout {
        Layout::Fm => 3,
        Layout::Wave => 5,
        Layout::Acid => 4,
    };
    let (onset, release) = (at(after, 0.0), ratio(at(after + 1, 1.0), 0.1, LONGEST));
    // (Softly: sixteen times as slow. Hard: an eighth.)
    let attack = if onset < 0.0 {
        -4.0 * onset
    } else {
        -3.0 * onset
    }
    .exp2();
    let times = |e: crate::instruments::rack::Adsr| crate::instruments::rack::Adsr {
        a: e.a * attack,
        r: e.r * release,
        ..e
    };
    match made {
        Sound::Fm(mut f) => {
            let index = (2.0 * at(0, 0.0)).exp2();
            let overtones = ratio(at(1, 1.0), 0.25, 4.0);
            for (i, o) in f.ops.iter_mut().enumerate() {
                if f.carriers & (1 << i) == 0 {
                    o.level *= index;
                    o.ratio *= overtones;
                }
                o.env = times(o.env);
            }
            f.vibrato.depth *= at(2, 1.0);
            Sound::Fm(f)
        }
        Sound::Wave(mut w) => {
            let shift = at(0, 0.0);
            w.morph.0 = (w.morph.0 + shift).clamp(0.0, 1.0);
            w.morph.1 = (w.morph.1 + shift).clamp(0.0, 1.0);
            w.cutoff.0 *= ratio(at(1, 1.0), 0.05, 4.0);
            w.q /= (2.0 * at(2, 0.0)).exp2();
            // (What rings is louder: taken back.)
            w.gain *= super::gain(-4.0 * at(2, 0.0).max(0.0) + 6.0 * (shift - 0.15).max(0.0));
            w.detune *= at(3, 1.0);
            w.vibrato.depth *= at(4, 1.0);
            w.amp = times(w.amp);
            Sound::Wave(w)
        }
        Sound::Acid(mut a) => {
            a.cutoff *= ratio(at(0, 1.0), 0.05, 4.0);
            a.res = (a.res * (2.0 * at(1, 0.0)).exp2()).clamp(0.0, 1.0);
            a.sweep *= at(2, 1.0);
            // (Under its own the filter is driven less; over it what comes out is
            // torn: a filter driven harder still only drowns.)
            let drive = at(3, 0.0);
            a.drive *= super::gain(drive.min(0.0));
            a.burn = super::gain(drive.max(0.0));
            // (What each makes it louder by, measured, taken back.)
            a.gain *= super::gain(
                8.0 * at(1, 0.0)
                    - 0.8 * drive.min(0.0)
                    - 0.38 * drive.max(0.0)
                    - 0.7 * (at(2, 1.0) - 1.0),
            );
            a.amp = times(a.amp);
            Sound::Acid(a)
        }
    }
}

impl Player for SynthPlayer {
    type Hit = Tone;

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, elapsed: u64) {
        let hz = dsp::hz(hit.pitch);
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if !matches!(self.voice, Gen::Idle) {
            self.leaving = Some((self.voice, self.vel, self.bright, 1.0));
        }
        self.vel = vel.powf(1.4);
        let rate = self.rate;
        self.voice = match self.sound {
            Sound::Fm(f) => Gen::Fm(FmVoice::new(rate, f, hz, vel)),
            Sound::Wave(w) => Gen::Wave(WaveVoice::new(rate, w, hz, vel)),
            Sound::Acid(a) => Gen::Acid(AcidVoice::new(rate, a, hz, vel)),
        };
        // (Entered late: its envelopes where they would be by then.)
        match &mut self.voice {
            Gen::Fm(v) => v.enter(elapsed),
            Gen::Wave(v) => v.enter(elapsed),
            Gen::Acid(v) => v.enter(elapsed),
            _ => {}
        }
    }

    fn slide(&mut self, hit: &Tone, vel: f32, _span: u64) {
        let hz = dsp::hz(hit.pitch);
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match &mut self.voice {
            Gen::Fm(f) => f.slide(hz, vel),
            Gen::Wave(w) => w.slide(hz, vel),
            Gen::Acid(a) => a.slide(hz, vel),
            Gen::Idle => self.start(hit, vel, 0, 0),
        }
    }

    fn release(&mut self) {
        match &mut self.voice {
            Gen::Fm(f) => f.release(),
            Gen::Wave(w) => w.release(),
            Gen::Acid(a) => a.release(),
            Gen::Idle => {}
        }
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        let push = if pitch.is_finite() {
            2f32.powf(pitch.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        };
        let timbre = if timbre.is_finite() {
            timbre.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.bright = 0.5 * 2f32.powf(timbre);
        match &mut self.voice {
            Gen::Fm(f) => f.push = push,
            Gen::Wave(w) => w.push = push,
            Gen::Acid(a) => a.push = push,
            Gen::Idle => {}
        }
    }

    fn set(&mut self, settings: &[f32]) {
        self.sound = shaped(self.made, self.layout, settings);
        // (What sounds takes its new sound at once; its envelopes' times,
        // from the next note.)
        match (&mut self.voice, self.sound) {
            (Gen::Fm(f), Sound::Fm(s)) => {
                for (o, n) in f.patch.ops.iter_mut().zip(s.ops) {
                    (o.level, o.ratio) = (n.level, n.ratio);
                }
            }
            (Gen::Wave(w), Sound::Wave(s)) => {
                (w.patch.morph, w.patch.cutoff, w.patch.q) = (s.morph, s.cutoff, s.q);
            }
            (Gen::Acid(a), Sound::Acid(s)) => a.tone(s.cutoff, s.res),
            _ => {}
        }
    }

    fn run(&mut self) -> [f32; 2] {
        let (y, done) = self.voice.next(&self.sets, self.bright);
        if done {
            self.voice = Gen::Idle;
        }
        let mut y = y * self.vel;
        if let Some((voice, vel, bright, left)) = &mut self.leaving {
            // (Down as a cosine falls: no corner at either end.)
            let level = 0.5 - 0.5 * (std::f32::consts::PI * *left).cos();
            y += voice.next(&self.sets, *bright).0 * *vel * level;
            *left -= 1.0 / (LEAVES * self.rate);
            if *left <= 0.0 {
                self.leaving = None;
            }
        }
        [y, y]
    }

    fn quiet(&self) -> bool {
        matches!(self.voice, Gen::Idle) && self.leaving.is_none()
    }

    fn restore(&mut self, made: &SynthPlayer) {
        (self.made, self.sound, self.voice) = (made.made, made.sound, made.voice);
        (self.vel, self.bright, self.rate) = (made.vel, made.bright, made.rate);
        self.layout = made.layout;
        self.leaving = made.leaving;
    }
}
