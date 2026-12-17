//! The plucked lutes and the struck bars and bells as nodes, on the voices
//! shape ([`super::voices`]).
//!
//! **Lutes** ([`dsp::Plucked`]: oud, kanun, tres, tambura): each voice an
//! instrument playing one note. (The nylon guitar, six strings on one body
//! under one hand, is a kind of its own: [`super::nylon`].) **Hit:** a [`Plucked`]: a pitch and its
//! [`Pluck`] (a note, a tremolo, muted, over the fingerboard, by the bridge,
//! a rest stroke, an upstroke, a rasgueado; on a neck a slide or a
//! hammer-on).
//! A slide and a hammer-on are legato: they hand the latest held voice over
//! and move its ringing string to the new note with no new stroke (the old
//! note is no longer its own); a lute with no neck refuses them when the
//! song is built. A note rings until its `Off`, then the hand stops its
//! course.
//!
//! **Bars and bells** ([`dsp::Struck`]: marimba, vibes, glockenspiel,
//! balafon, the gamelan's bars and gongs, gong, tam-tam, bells, a bowl; a
//! Rhodes's tines through its tremolo, a music box's comb): each voice an
//! instrument striking one note. **Hit:** a [`Struck`]: a pitch and its
//! [`Stroke`] (a note, soft, hard, damped, let ring, dead, a roll). No
//! legato. A note rings until its `Off`; then a bar with dampers is
//! damped, and a bell rings out as it would.
//!
//! Pitches outside what a row's courses or bars sound are refused when the
//! song is built.
//!
//! **Ports (both):** per note `PITCH` (semitones: a lute's finger slides; a
//! bar's ring is turned, every mode as one), `GAIN` (dB) and `TIMBRE` (a
//! tilt: -1 dark, 1 bright).
//!
//! **Outputs:** one stereo pair (a Rhodes swung across it by its tremolo).

use super::voices::{Family, Player, Tilt, Voices};
use crate::{Family as Group, Kind as Role};
use dsp::{Idiophone, Lute, Neck, Pluck, Restore, Stroke, Tag, Tremolo};
use song::{Class, Db, Ratio, Semitones, Shape};

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;
/// The one owner a lute voice's one note has inside its instrument, and
/// the one name a bar voice's has.
const NOTE: u64 = 1;
const BAR: Tag = Tag::MIN;

// ---- The lutes -------------------------------------------------------------

/// A lute's row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LutePreset {
    pub name: &'static str,
    pub says: &'static str,
    pub lute: Lute,
}

pub const OUD: LutePreset = LutePreset {
    name: "oud",
    says: "a fretless Arabic lute in paired strings: dark, dry, short",
    lute: Lute::OUD,
};
pub const KANUN: LutePreset = LutePreset {
    name: "kanun",
    says: "a lap harp, three strings a note: bright and shimmering",
    lute: Lute::KANUN,
};
pub const TRES: LutePreset = LutePreset {
    name: "tres",
    says: "a Cuban guitar in pairs, two of them octaves: bright",
    lute: Lute::TRES,
};
pub const TAMBURA: LutePreset = LutePreset {
    name: "tambura",
    says: "a bright Balkan long-necked lute in pairs of steel",
    lute: Lute::TAMBURA,
};

pub const LUTE_PRESETS: &[LutePreset] = &[OUD, KANUN, TRES, TAMBURA];

impl LutePreset {
    pub fn named(name: &str) -> Option<&'static LutePreset> {
        LUTE_PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Plucked
    }

    pub fn kind(&self) -> Role {
        Role::Lead
    }

    /// Whether it has a neck: a string to slide or hammer on.
    fn necked(&self) -> bool {
        !matches!(self.lute.neck(), Neck::Open(_))
    }
}

/// A note of a lute: a pitch (MIDI) and how it is plucked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plucked {
    pub pitch: f32,
    pub pluck: Pluck,
}

/// A lute node: a row, its strings' noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lutes {
    pub preset: LutePreset,
    pub seed: u32,
}

impl Lutes {
    pub fn new(preset: LutePreset) -> Lutes {
        Lutes {
            preset,
            seed: 0x1_07E,
        }
    }

    pub fn named(name: &str) -> Option<Lutes> {
        LutePreset::named(name).map(|p| Lutes::new(*p))
    }
}

song::kind!(Lutes {
    hit: Plucked,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A course stopped, a body ringing down: a low course longest.)
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |l, prep| Voices::new(l, prep),
    playable: |p| p.pitch.is_finite() && (0.0..=127.0).contains(&p.pitch),
    plays: |l, p| {
        let (lo, hi) = l.preset.lute.range();
        let slides = matches!(p.pluck, Pluck::Slide | Pluck::Hammer);
        (lo..=hi).contains(&p.pitch) && (l.preset.necked() || !slides)
    },
});

impl Family for Lutes {
    type Player = LutePlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    /// A course is its pitch: struck again, the same strings.
    fn string(&self, hit: &Plucked) -> Option<i32> {
        Some((hit.pitch * 100.0).round() as i32)
    }

    fn player(&self, rate: f32, index: usize) -> LutePlayer {
        let seed = self.seed.wrapping_add((index as u32).wrapping_mul(7_919));
        LutePlayer {
            lute: dsp::Plucked::new(rate, self.preset.lute, seed),
            tilt: Tilt::new(rate, 1_500.0),
            struck: 60.0,
            base: 60.0,
            pitch: 0.0,
        }
    }

    fn legato(&self, hit: &Plucked) -> bool {
        matches!(hit.pluck, Pluck::Slide | Pluck::Hammer)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Plucked)> {
        let at = |pluck| Plucked { pitch, pluck };
        let mut hits = vec![
            ("note", at(Pluck::Note)),
            ("tremolo", at(Pluck::Tremolo)),
            ("muted", at(Pluck::Muted)),
            ("tasto", at(Pluck::Tasto)),
            ("ponticello", at(Pluck::Ponticello)),
            ("rest stroke", at(Pluck::Rest)),
            ("upstroke", at(Pluck::Up)),
            ("rasgueado", at(Pluck::Rasgueado)),
        ];
        if self.preset.necked() {
            hits.push(("slide", at(Pluck::Slide)));
            hits.push(("hammer", at(Pluck::Hammer)));
        }
        hits
    }

    fn range(&self) -> (f32, f32) {
        self.preset.lute.range()
    }
}

/// One voice of a lute row: an instrument playing one note.
pub struct LutePlayer {
    lute: dsp::Plucked,
    tilt: Tilt,
    /// The pitch it was struck at, the pitch a slide moved its note to,
    /// and the note's own offset now.
    struck: f32,
    base: f32,
    pitch: f32,
}

impl LutePlayer {
    /// Its string at its note's pitch and offset (from where it was struck).
    fn bend(&mut self) {
        let to = self.base - self.struck + self.pitch;
        self.lute.bend_note(NOTE, to, 32);
    }
}

impl Player for LutePlayer {
    type Hit = Plucked;

    fn start(&mut self, hit: &Plucked, vel: f32, _span: u64, _elapsed: u64) {
        (self.struck, self.base, self.pitch) = (hit.pitch, hit.pitch, 0.0);
        self.lute
            .play(hit.pluck, dsp::hz(hit.pitch), vel, HELD, Some(NOTE));
    }

    fn slide(&mut self, hit: &Plucked, _vel: f32, _span: u64) {
        // (The ringing string moves to the new note: a slide, or a finger
        // hammered on, with no new stroke.)
        self.base = hit.pitch;
        self.bend();
    }

    fn release(&mut self) {
        self.lute.release_note(NOTE);
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = if pitch.is_finite() {
                pitch.clamp(-12.0, 12.0)
            } else {
                0.0
            };
            self.bend();
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self) -> [f32; 2] {
        let y = self.lute.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &LutePlayer) {
        self.lute.restore(&made.lute);
        self.tilt = made.tilt;
        (self.struck, self.base, self.pitch) = (made.struck, made.base, made.pitch);
    }
}

// ---- The bars and bells ------------------------------------------------------

/// A struck row: its name, family, band role, description, body, the
/// stroke its plain note is, and the tremolo it is heard through if any
/// (rate in Hz, depth).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StruckPreset {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub body: Idiophone,
    pub plain: Stroke,
    pub tremolo: Option<(f32, f32)>,
}

const fn bars(
    name: &'static str,
    family: Group,
    says: &'static str,
    body: Idiophone,
) -> StruckPreset {
    StruckPreset {
        name,
        family,
        kind: Role::Colour,
        says,
        body,
        plain: Stroke::Note,
        tremolo: None,
    }
}

pub const MARIMBA: StruckPreset = bars(
    "marimba",
    Group::Bar,
    "rosewood bars over tubes, yarn mallets: warm and short",
    Idiophone::MARIMBA,
);
pub const VIBES: StruckPreset = bars(
    "vibes",
    Group::Bar,
    "metal bars over tubes with a motor: a long slow tremolo",
    Idiophone::VIBES,
);
pub const GLOCKENSPIEL: StruckPreset = bars(
    "glockenspiel",
    Group::Bar,
    "small steel bars, hard mallets: a high bright ring",
    Idiophone::GLOCKENSPIEL,
);
pub const BALAFON: StruckPreset = bars(
    "balafon",
    Group::Bar,
    "West African wooden bars with gourds that buzz when hit",
    Idiophone::BALAFON,
);
pub const SARON: StruckPreset = bars(
    "saron",
    Group::Bar,
    "bronze gamelan bars, a pair tuned apart, so notes pulse",
    Idiophone::SARON,
);
pub const BONANG: StruckPreset = bars(
    "bonang",
    Group::Gong,
    "small bronze pot gongs of a gamelan, round and short",
    Idiophone::BONANG,
);
pub const KENONG: StruckPreset = bars(
    "kenong",
    Group::Gong,
    "a bronze pot gong of the gamelan, tuned, rings a while",
    Idiophone::KENONG,
);
pub const KEMPUL: StruckPreset = bars(
    "kempul",
    Group::Gong,
    "a hanging bronze gong of the gamelan, soft and round",
    Idiophone::KEMPUL,
);
pub const GONG: StruckPreset = bars(
    "gong",
    Group::Gong,
    "a great bossed bronze disc: a deep slow-beating boom",
    Idiophone::GONG,
);
pub const TAM_TAM: StruckPreset = bars(
    "tam-tam",
    Group::Gong,
    "a huge flat gong: struck hard it swells into a roar",
    Idiophone::TAM_TAM,
);
pub const BELL: StruckPreset = bars(
    "bell",
    Group::Gong,
    "cast bronze, one a note: a minor-third clang, a long hum",
    Idiophone::BELL,
);
pub const TEMPLE_BELL: StruckPreset = bars(
    "temple bell",
    Group::Gong,
    "a great hung bronze struck with a beam: a deep slow hum",
    Idiophone::TEMPLE_BELL,
);
pub const BOWL: StruckPreset = bars(
    "bowl",
    Group::Gong,
    "a bronze cup struck on its rim: a long ring that beats",
    Idiophone::BOWL,
);
/// A Suitcase Rhodes: its tines and pickups, its stereo tremolo a little
/// under five times a second, half way.
pub const EPIANO: StruckPreset = StruckPreset {
    name: "epiano",
    family: Group::Keys,
    kind: Role::Chords,
    says: "electric piano: struck tines that bark played hard, tremolo",
    body: Idiophone::TINE,
    plain: Stroke::Note,
    tremolo: Some((4.6, 0.5)),
};
/// A music box's comb, each tooth stopped by its damper when its note is
/// over.
pub const MUSIC_BOX: StruckPreset = StruckPreset {
    name: "music box",
    family: Group::Keys,
    kind: Role::Colour,
    says: "tiny metal teeth plucked: a high, sweet chime",
    body: Idiophone::TOOTH,
    plain: Stroke::Damped,
    tremolo: None,
};

pub const STRUCK_PRESETS: &[StruckPreset] = &[
    MARIMBA,
    VIBES,
    GLOCKENSPIEL,
    BALAFON,
    SARON,
    BONANG,
    KENONG,
    KEMPUL,
    GONG,
    TAM_TAM,
    BELL,
    TEMPLE_BELL,
    BOWL,
    EPIANO,
    MUSIC_BOX,
];

impl StruckPreset {
    pub fn named(name: &str) -> Option<&'static StruckPreset> {
        STRUCK_PRESETS.iter().find(|p| p.name == name)
    }
}

/// A note of a struck row: a pitch (MIDI) and its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub pitch: f32,
    pub stroke: Stroke,
}

/// A bars-and-bells node: a row, its strokes' noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    pub preset: StruckPreset,
    pub seed: u32,
}

impl Bars {
    pub fn new(preset: StruckPreset) -> Bars {
        Bars {
            preset,
            seed: 0xBA25,
        }
    }

    pub fn named(name: &str) -> Option<Bars> {
        StruckPreset::named(name).map(|p| Bars::new(*p))
    }
}

song::kind!(Bars {
    hit: Struck,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A great gong's or a bell's hum, rung out.)
        tail: 40 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |s| s.pitch.is_finite() && (0.0..=127.0).contains(&s.pitch),
    plays: |b, s| {
        let (lo, hi) = b.preset.body.range();
        (lo..=hi).contains(&s.pitch)
    },
});

impl Family for Bars {
    type Player = BarPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    /// A bar (a bell, a gong) is its pitch: struck again, the same bar.
    fn string(&self, hit: &Struck) -> Option<i32> {
        Some((hit.pitch * 100.0).round() as i32)
    }

    fn player(&self, rate: f32, index: usize) -> BarPlayer {
        let seed = self.seed.wrapping_add((index as u32).wrapping_mul(7_919));
        BarPlayer {
            struck: dsp::Struck::new(rate, self.preset.body, seed),
            tremolo: self
                .preset
                .tremolo
                .map(|(hz, depth)| Tremolo::new(rate, hz, depth)),
            tilt: Tilt::new(rate, 1_500.0),
            pitch: 0.0,
        }
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Struck)> {
        let at = |stroke| Struck { pitch, stroke };
        let plain = self.preset.plain;
        vec![
            ("note", at(plain)),
            ("soft", at(Stroke::Soft)),
            ("hard", at(Stroke::Hard)),
            ("damped", at(Stroke::Damped)),
            ("ring", at(Stroke::Ring)),
            ("dead", at(Stroke::Dead)),
            ("roll", at(Stroke::Roll)),
        ]
    }

    fn range(&self) -> (f32, f32) {
        self.preset.body.range()
    }
}

/// One voice of a struck row: an instrument striking one note.
pub struct BarPlayer {
    struck: dsp::Struck,
    tremolo: Option<Tremolo>,
    tilt: Tilt,
    pitch: f32,
}

impl Player for BarPlayer {
    type Hit = Struck;

    fn start(&mut self, hit: &Struck, vel: f32, _span: u64, _elapsed: u64) {
        self.pitch = 0.0;
        self.struck
            .play(hit.stroke, dsp::hz(hit.pitch), vel, HELD, Some(BAR));
    }

    fn slide(&mut self, hit: &Struck, vel: f32, span: u64) {
        self.start(hit, vel, span, 0);
    }

    fn release(&mut self) {
        self.struck.release_note(BAR);
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            let p = if pitch.is_finite() {
                pitch.clamp(-12.0, 12.0)
            } else {
                0.0
            };
            self.struck.bend(2f32.powf(p / 12.0));
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self) -> [f32; 2] {
        let y = self.struck.run();
        let lr = match &mut self.tremolo {
            Some(t) => {
                let (l, r) = t.run(y);
                [l, r]
            }
            None => [y, y],
        };
        self.tilt.run(lr)
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &BarPlayer) {
        self.struck.restore(&made.struck);
        self.tremolo.restore(&made.tremolo);
        self.tilt = made.tilt;
        self.pitch = made.pitch;
    }
}
