//! The brass and the woodwinds as nodes, on the voices shape
//! ([`super::voices`]): dsp's lips on a tube with a bell ([`dsp::Brass`]:
//! horn, trumpet, trombone, tuba) and its reed or jet on a tube with tone
//! holes ([`dsp::Wind`]: clarinet, oboe, flute, bansuri, ney, the gaida's
//! chanter). One player blows each: mono.
//!
//! **Hit:** a [`Blow`]: a pitch and its breath (long, staccato, a swell, a
//! slur, sung; a brass fall or rip; a woodwind's flutter or cut).
//!
//! **Ownership:** the shape's, mono: a new note takes the player over. A
//! slurred note is legato: it carries on the breath and the tube moves to
//! the new note (the old note is no longer its own); any other is tongued
//! afresh. A note sounds until its `Off`, then the breath ends. Pitches
//! outside what the instrument's tubes can sound are refused when the song
//! is built.
//!
//! **Ports:** per note `PITCH` (semitones: a lipped bend, two at most each
//! way), `GAIN` (dB), `TIMBRE` (a tilt: -1 dark, 1 bright), `BREATH` (times
//! the breath its stroke asks: a quarter is a whisper, twice a blare),
//! `EMBOUCHURE` (the lips or the jet set off the note: -1 a semitone flat,
//! 1 sharp: what the tube's resonance answers is the colour and the
//! pitch's lean) and `VIBRATO` (times the player's depth).
//!
//! **Outputs:** one stereo pair (the instrument in the middle).

use super::voices::{Family, Player, Tilt, Voices};
use crate::instruments::{Family as Group, Kind as Role};
use dsp::{Blowing, BrassPatch, Breath, Restore, WindPatch};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use std::fmt::Debug;

/// What a note of a brass or woodwind is: a pitch (MIDI) and its breath
/// (the model's own: [`dsp::Breath`] for brass, [`dsp::Blowing`] for the
/// woodwinds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow<B> {
    pub pitch: f32,
    pub breath: B,
}

/// What both models are to a player.
pub trait Tube: Restore + Debug + Send + 'static {
    type Breath: Copy + PartialEq + Debug + Send + Sync + 'static;
    /// The slur: a note carried on from the one before.
    const SLUR: Self::Breath;
    /// A note held `hold` samples (or until `let_go`), its gesture `span`
    /// long (0: the hold), entered `age` samples in.
    fn play(&mut self, breath: Self::Breath, hz: f32, vel: f32, gate: (u64, u64, u64));
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32);
    fn let_go(&mut self);
    fn run(&mut self) -> f32;
}

impl Tube for dsp::Brass {
    type Breath = Breath;
    const SLUR: Breath = Breath::Slur;
    fn play(&mut self, breath: Breath, hz: f32, vel: f32, gate: (u64, u64, u64)) {
        dsp::Brass::play_from(self, breath, hz, vel, gate);
    }
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        dsp::Brass::express(self, breath, embouchure, vibrato, ratio);
    }
    fn let_go(&mut self) {
        dsp::Brass::let_go(self);
    }
    fn run(&mut self) -> f32 {
        dsp::Brass::run(self)
    }
}

impl Tube for dsp::Wind {
    type Breath = Blowing;
    const SLUR: Blowing = Blowing::Slur;
    fn play(&mut self, breath: Blowing, hz: f32, vel: f32, gate: (u64, u64, u64)) {
        dsp::Wind::play_from(self, breath, hz, vel, gate);
    }
    fn express(&mut self, breath: f32, embouchure: f32, vibrato: f32, ratio: f32) {
        dsp::Wind::express(self, breath, embouchure, vibrato, ratio);
    }
    fn let_go(&mut self) {
        dsp::Wind::let_go(self);
    }
    fn run(&mut self) -> f32 {
        dsp::Wind::run(self)
    }
}

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;

/// One player of a brass or a woodwind.
#[derive(Debug)]
pub struct BlowPlayer<T: Tube> {
    tube: T,
    tilt: Tilt,
    /// The note's own pitch offset, breath, embouchure and vibrato now.
    felt: [f32; 4],
}

impl<T: Tube> Player for BlowPlayer<T> {
    type Hit = Blow<T::Breath>;

    fn start(&mut self, hit: &Blow<T::Breath>, vel: f32, span: u64, elapsed: u64) {
        // One breath, even if the written gates overlap. Letting go does
        // not advance the tube: a slur can still take that breath over.
        self.tube.let_go();
        self.tube
            .play(hit.breath, dsp::hz(hit.pitch), vel, (HELD, span, elapsed));
    }

    fn release(&mut self) {
        self.tube.let_go();
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let at = |i: usize, or: f32| extras.get(i).copied().unwrap_or(or);
        let felt = [pitch, at(0, 1.0), at(1, 0.0), at(2, 1.0)];
        if felt.map(f32::to_bits) != self.felt.map(f32::to_bits) {
            self.felt = felt;
            let pitch = if pitch.is_finite() { pitch } else { 0.0 };
            let ratio = 2f32.powf(pitch.clamp(-2.0, 2.0) / 12.0);
            self.tube.express(felt[1], felt[2], felt[3], ratio);
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self) -> [f32; 2] {
        let y = self.tube.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &Self) {
        self.tube.restore(&made.tube);
        self.tilt = made.tilt;
        self.felt = made.felt;
    }
}

/// A brass row: its name, band role, description and instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrassPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub patch: BrassPatch,
}

pub const HORN: BrassPreset = BrassPreset {
    name: "horn",
    kind: Role::Lead,
    says: "lips on a long coiled tube: round, far off, noble",
    patch: BrassPatch::HORN,
};
pub const TRUMPET: BrassPreset = BrassPreset {
    name: "trumpet",
    kind: Role::Lead,
    says: "the highest brass: bright, and it blares played hard",
    patch: BrassPatch::TRUMPET,
};
pub const TROMBONE: BrassPreset = BrassPreset {
    name: "trombone",
    kind: Role::Lead,
    says: "a slide of brass an octave under the trumpet: broad",
    patch: BrassPatch::TROMBONE,
};
pub const TUBA: BrassPreset = BrassPreset {
    name: "tuba",
    kind: Role::Bass,
    says: "the largest brass: a deep, wide, soft-edged bass",
    patch: BrassPatch::TUBA,
};

pub const BRASS_PRESETS: &[BrassPreset] = &[HORN, TRUMPET, TROMBONE, TUBA];

impl BrassPreset {
    pub fn named(name: &str) -> Option<&'static BrassPreset> {
        BRASS_PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Brass
    }
}

/// A woodwind row: its name, family, band role, description and
/// instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodPreset {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub patch: WindPatch,
}

pub const CLARINET: WoodPreset = WoodPreset {
    name: "clarinet",
    family: Group::Reed,
    kind: Role::Lead,
    says: "one reed on a straight tube: hollow and dark low down",
    patch: WindPatch::CLARINET,
};
pub const OBOE: WoodPreset = WoodPreset {
    name: "oboe",
    family: Group::Reed,
    kind: Role::Lead,
    says: "two reeds on a narrow cone: nasal, bright, it carries",
    patch: WindPatch::OBOE,
};
pub const FLUTE: WoodPreset = WoodPreset {
    name: "flute",
    family: Group::Flute,
    kind: Role::Lead,
    says: "breath across a hole: pure and soft low, bright high",
    patch: WindPatch::FLUTE,
};
pub const BANSURI: WoodPreset = WoodPreset {
    name: "bansuri",
    family: Group::Flute,
    kind: Role::Lead,
    says: "an Indian bamboo flute blown across: warm and breathy",
    patch: WindPatch::BANSURI,
};
pub const NEY: WoodPreset = WoodPreset {
    name: "ney",
    family: Group::Flute,
    kind: Role::Lead,
    says: "a Middle Eastern cane flute blown over its rim: mostly air",
    patch: WindPatch::NEY,
};
pub const GAIDA: WoodPreset = WoodPreset {
    name: "gaida",
    family: Group::Reed,
    kind: Role::Lead,
    says: "a Balkan bagpipe's chanter: nasal, never stops for breath",
    patch: WindPatch::CHANTER,
};

pub const WOOD_PRESETS: &[WoodPreset] = &[CLARINET, OBOE, FLUTE, BANSURI, NEY, GAIDA];

impl WoodPreset {
    pub fn named(name: &str) -> Option<&'static WoodPreset> {
        WOOD_PRESETS.iter().find(|p| p.name == name)
    }
}

/// A brass node: a row, its breath's noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brass {
    pub preset: BrassPreset,
    pub seed: u32,
}

impl Brass {
    pub fn new(preset: BrassPreset) -> Brass {
        Brass {
            preset,
            seed: 0xB2A5,
        }
    }

    pub fn named(name: &str) -> Option<Brass> {
        BrassPreset::named(name).map(|p| Brass::new(*p))
    }
}

/// A woodwind node: a row, its breath's noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Woodwind {
    pub preset: WoodPreset,
    pub seed: u32,
}

impl Woodwind {
    pub fn new(preset: WoodPreset) -> Woodwind {
        Woodwind { preset, seed: 0x3D }
    }

    pub fn named(name: &str) -> Option<Woodwind> {
        WoodPreset::named(name).map(|p| Woodwind::new(*p))
    }
}

/// A breath ending, a tube ringing out: what a note sounds after its `Off`.
const TAIL: u32 = 96_000;

crate::song::kind!(Brass {
    hit: Blow<Breath>,
    ports: {
        PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        BREATH: Ratio = Held(0.25, 2.0, 1.0) [Drive, Timbre] as "breath",
        EMBOUCHURE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "embouchure",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato],
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |b, h| {
        let (lo, hi) = b.preset.patch.range();
        (lo..=hi).contains(&h.pitch)
    },
});

crate::song::kind!(Woodwind {
    hit: Blow<Blowing>,
    ports: {
        PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        BREATH: Ratio = Held(0.25, 2.0, 1.0) [Drive, Timbre] as "breath",
        EMBOUCHURE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "embouchure",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |w, prep| Voices::new(w, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |w, h| {
        let (lo, hi) = w.preset.patch.range();
        (lo..=hi).contains(&h.pitch)
    },
});

/// The player of a model, as made.
fn player<T: Tube>(tube: T, rate: f32) -> BlowPlayer<T> {
    BlowPlayer {
        tube,
        tilt: Tilt::new(rate, 1_500.0),
        felt: [0.0, 1.0, 0.0, 1.0],
    }
}

impl Family for Brass {
    type Player = BlowPlayer<dsp::Brass>;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> Self::Player {
        player(dsp::Brass::new(rate, self.preset.patch, self.seed), rate)
    }

    fn legato(&self, hit: &Blow<Breath>) -> bool {
        hit.breath == dsp::Brass::SLUR
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Blow<Breath>)> {
        [
            ("long", Breath::Long),
            ("staccato", Breath::Staccato),
            ("swell", Breath::Swell),
            ("fall", Breath::Fall),
            ("rip", Breath::Rip),
            ("slur", Breath::Slur),
            ("sung", Breath::Sung),
        ]
        .into_iter()
        .map(|(n, breath)| (n, Blow { pitch, breath }))
        .collect()
    }

    fn range(&self) -> (f32, f32) {
        self.preset.patch.range()
    }
}

impl Family for Woodwind {
    type Player = BlowPlayer<dsp::Wind>;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> Self::Player {
        player(dsp::Wind::new(rate, self.preset.patch, self.seed), rate)
    }

    fn legato(&self, hit: &Blow<Blowing>) -> bool {
        hit.breath == dsp::Wind::SLUR
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Blow<Blowing>)> {
        [
            ("long", Blowing::Long),
            ("staccato", Blowing::Staccato),
            ("swell", Blowing::Swell),
            ("slur", Blowing::Slur),
            ("sung", Blowing::Sung),
            ("flutter", Blowing::Flutter),
            ("cut", Blowing::Cut),
        ]
        .into_iter()
        .map(|(n, breath)| (n, Blow { pitch, breath }))
        .collect()
    }

    fn range(&self) -> (f32, f32) {
        self.preset.patch.range()
    }
}
