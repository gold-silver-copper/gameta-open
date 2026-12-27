//! The rack's drum machine as a node, on the voices shape
//! ([`super::voices`]): every drum word of the catalogue's kits played by
//! its own one or two synthesised hits ([`crate::instruments::rack::drum`]), in rows for
//! the kit and for the hand drums (tabla, darbuka, bodhran, kendhang), each
//! row the words its players use.
//!
//! **Hit:** a [`Word`]: a drum word ([`Word::named`] resolves "k", "dha",
//! "sl"... before the song sees it; a row refuses a word that is not one of
//! its own), tuned by semitones.
//!
//! **Ownership:** the shape's, a voice a stroke, from the song's pool. A
//! stroke's sound is all in its start: its `Off` lets it ring out.
//!
//! **Ports:** per stroke `PITCH` (semitones over its tuning), `GAIN` (dB)
//! and `TIMBRE` (a tilt: -1 dark, 1 bright); for the node, each group's
//! level (dB) and tuning (semitones), from the next stroke: the kicks, the
//! snares (with the claps and the slaps), the hats and shakers, the toms
//! (and the kettle and war drums), the cymbals (rides, crashes, a china, a
//! cowbell), the hands (the tabla's, the darbuka's, the bodhran's and the
//! kendhang's strokes).
//!
//! **Outputs:** one stereo pair.

use super::trims::PieceTrims;
use super::voices::{Family, Player, Tilt, Voices};
use crate::instruments::Family as Group;
use crate::instruments::KIT_PIECES;
use crate::instruments::rack::drum::DrumVoice;
use crate::instruments::rack::patch;
use crate::song::{Class, Db, Ratio, Semitones, Shape};

/// The groups whose level and tuning the node sets, in port order.
pub const GROUPS: [&str; 6] = ["kick", "snare", "hats", "toms", "cymbals", "hands"];

/// The group of drum word `word` (an index into [`KIT_PIECES`]).
pub fn group(word: u8) -> usize {
    let w = KIT_PIECES.get(usize::from(word)).map_or("", |p| p.0);
    match w {
        "k" | "boom" | "ak" | "dum" | "bom" | "dung" => 0,
        "s" | "g" | "as" | "ag" | "cl" | "sl" | "rim" | "b" => 1,
        "h" | "o" | "sh" => 2,
        "t1" | "t2" | "t3" | "timp" | "war" => 3,
        "c" | "rd" | "cr" | "ch" | "ar" => 4,
        _ => 5,
    }
}

/// A drum machine row: its name, family, description and the words its
/// players use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MachinePreset {
    pub name: &'static str,
    pub family: Group,
    pub says: &'static str,
    pub words: &'static [&'static str],
}

pub const MACHINE: MachinePreset = MachinePreset {
    name: "drum machine",
    family: Group::Kit,
    says: "a drum machine: synthetic kick, snare, cymbals and many more",
    words: &[
        "k", "s", "h", "o", "b", "c", "rd", "cl", "sh", "cr", "ch", "t1", "t2", "t3", "boom", "g",
        "ak", "as", "ag", "ar", "timp", "war",
    ],
};
pub const TABLA: MachinePreset = MachinePreset {
    name: "tabla",
    family: Group::Percussion,
    says: "the drum machine's Indian hand drums: low booms, high taps",
    words: &[
        "dha", "dhin", "na", "tin", "ta", "tun", "ge", "ke", "dhi", "ti", "te", "re",
    ],
};
pub const DARBUKA: MachinePreset = MachinePreset {
    name: "darbuka",
    family: Group::Percussion,
    says: "the drum machine's goblet drum: a deep note and sharp taps",
    words: &["dum", "tek", "ka", "sl"],
};
pub const BODHRAN: MachinePreset = MachinePreset {
    name: "bodhran",
    family: Group::Percussion,
    says: "the drum machine's Irish frame drum: a thud, a tap, a rim",
    words: &["bom", "tap", "rim"],
};
pub const KENDHANG: MachinePreset = MachinePreset {
    name: "kendhang",
    family: Group::Percussion,
    says: "the drum machine's Javanese drum: low thuds and sharp slaps",
    words: &["dhe", "tak", "dung", "ket"],
};

pub const PRESETS: &[MachinePreset] = &[MACHINE, TABLA, DARBUKA, BODHRAN, KENDHANG];

impl MachinePreset {
    pub fn named(name: &str) -> Option<&'static MachinePreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    /// Whether word `word` is one of its own.
    fn speaks(&self, word: u8) -> bool {
        KIT_PIECES
            .get(usize::from(word))
            .is_some_and(|(w, _)| self.words.contains(w))
    }
}

/// A stroke of a drum machine: a drum word (an index into [`KIT_PIECES`])
/// tuned by `tune` semitones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Word {
    pub word: u8,
    pub tune: f32,
}

impl Word {
    /// The stroke a word names, at its own tuning.
    pub fn named(word: &str) -> Option<Word> {
        let i = KIT_PIECES.iter().position(|(w, _)| *w == word)?;
        Some(Word {
            word: u8::try_from(i).ok()?,
            tune: 0.0,
        })
    }
}

/// A drum machine node: a row, its noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    pub preset: MachinePreset,
    pub seed: u32,
    /// Each word's own level and tuning ([`Machine::trim`]).
    pub trims: PieceTrims,
}

/// A drum word's place among [`KIT_PIECES`], by its word ("k") or its name
/// ("kick").
pub fn word_at(name: &str) -> Option<usize> {
    KIT_PIECES
        .iter()
        .position(|(w, n)| *w == name || *n == name)
}

impl Machine {
    pub fn new(preset: MachinePreset) -> Machine {
        Machine {
            preset,
            seed: 0xD2_0A,
            trims: PieceTrims::NONE,
        }
    }

    /// The same machine with the word `piece` (its word or its name) at
    /// `db` and tuned `semitones`; refused for a word it has not.
    pub fn trim(self, piece: &str, db: f32, semitones: f32) -> Result<Machine, String> {
        let at = word_at(piece)
            .filter(|k| u8::try_from(*k).is_ok_and(|w| self.preset.speaks(w)))
            .ok_or_else(|| format!("the {} has no \"{piece}\"", self.preset.name))?;
        Ok(Machine {
            trims: self.trims.set(at, piece, db, semitones)?,
            ..self
        })
    }

    pub fn named(name: &str) -> Option<Machine> {
        MachinePreset::named(name).map(|p| Machine::new(*p))
    }
}

/// The pitch tuned hits are tuned to (Hz).
const TONIC: f32 = 110.0;

crate::song::kind!(Machine {
    hit: Word,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        KICK_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "kick-level",
        SNARE_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "snare-level",
        HATS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "hats-level",
        TOMS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "toms-level",
        CYMBALS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "cymbals-level",
        HANDS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "clap-level",
        KICK_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "kick-tune",
        SNARE_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "snare-tune",
        HATS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "hats-tune",
        TOMS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "toms-tune",
        CYMBALS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "cymbals-tune",
        HANDS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "clap-tune",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A crash's, a kettle's or a tabla's ring.)
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |m, prep| Voices::new(m, prep),
    playable: |w| usize::from(w.word) < KIT_PIECES.len() && w.tune.is_finite() && w.tune.abs() <= 24.0,
    plays: |m, w| m.preset.speaks(w.word),
});

impl Family for Machine {
    type Player = MachinePlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> MachinePlayer {
        MachinePlayer {
            rate,
            seed: self.seed.wrapping_add((index as u32).wrapping_mul(7_919)),
            hits: None,
            group: 0,
            levels: [1.0; 6],
            tunes: [1.0; 6],
            pitch: 0.0,
            tilt: Tilt::new(rate, 2_000.0),
            trims: self.trims,
            piece: 1.0,
        }
    }

    fn hits(&self, _pitch: f32) -> Vec<(&'static str, Word)> {
        self.preset
            .words
            .iter()
            .filter_map(|w| Word::named(w).map(|h| (*w, h)))
            .collect()
    }

    fn range(&self) -> (f32, f32) {
        (60.0, 60.0)
    }

    fn lasts(&self) -> bool {
        false
    }
}

/// One voice of a drum machine: a stroke's one or two hits.
pub struct MachinePlayer {
    rate: f32,
    seed: u32,
    hits: Option<(DrumVoice, Option<DrumVoice>)>,
    /// Its stroke's group, and every group's level and tuning (ratios).
    group: usize,
    levels: [f32; 6],
    tunes: [f32; 6],
    pitch: f32,
    tilt: Tilt,
    /// Every word's own trim, and the struck word's level (a gain).
    trims: PieceTrims,
    piece: f32,
}

impl Player for MachinePlayer {
    type Hit = Word;

    fn start(&mut self, hit: &Word, vel: f32, _span: u64, _elapsed: u64) {
        self.group = group(hit.word);
        self.pitch = 0.0;
        let tune = self.tunes.get(self.group).copied().unwrap_or(1.0);
        let at = usize::from(hit.word);
        self.piece = self.trims.gain(at);
        let semitones = (hit.tune + self.trims.semitones(at)).clamp(-36.0, 36.0);
        let ratio = 2f32.powf(semitones / 12.0) * tune;
        let [a, b] = patch::word(hit.word);
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = DrumVoice::new(self.rate, a, TONIC, self.seed, ratio).loud(vel);
        let b = (b.body > 0.0 || b.noise > 0.0)
            .then(|| DrumVoice::new(self.rate, b, TONIC, self.seed ^ 77, ratio).loud(vel));
        self.hits = Some((a, b));
    }

    fn slide(&mut self, hit: &Word, vel: f32, span: u64) {
        self.start(hit, vel, span, 0);
    }

    /// A stroke rings out: its `Off` ends nothing.
    fn release(&mut self) {}

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            let push = if pitch.is_finite() {
                2f32.powf(pitch.clamp(-12.0, 12.0) / 12.0)
            } else {
                1.0
            };
            if let Some((a, b)) = &mut self.hits {
                a.push = push;
                if let Some(b) = b {
                    b.push = push;
                }
            }
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        let given = settings.split_at(settings.len().min(6));
        let into = (&mut self.levels[..], &mut self.tunes[..]);
        super::trims::groups(given, into, super::trims::ratio);
    }

    fn run(&mut self) -> [f32; 2] {
        let level = self.levels.get(self.group).copied().unwrap_or(1.0) * self.piece;
        let y = match &mut self.hits {
            Some((a, b)) => {
                let y = a.tick() + b.as_mut().map_or(0.0, DrumVoice::tick);
                if a.done() && b.as_ref().is_none_or(DrumVoice::done) {
                    self.hits = None;
                }
                y * level
            }
            None => 0.0,
        };
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        self.hits.is_none() && self.tilt.quiet()
    }

    fn restore(&mut self, made: &MachinePlayer) {
        (self.rate, self.seed, self.hits, self.group) =
            (made.rate, made.seed, made.hits, made.group);
        (self.levels, self.tunes, self.pitch, self.tilt) =
            (made.levels, made.tunes, made.pitch, made.tilt);
        (self.trims, self.piece) = (made.trims, made.piece);
    }
}
