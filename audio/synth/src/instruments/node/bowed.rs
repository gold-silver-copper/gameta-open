//! The bowed strings as a node, on the voices shape ([`super::voices`]):
//! dsp's string under a bow ([`dsp::Bowed`]) in its sizes, the violin, the
//! viola, the cello, the double bass and a folk fiddle. Each voice is a
//! whole instrument playing one note: a section, a player a note.
//!
//! **Hit:** a [`Bow`]: a pitch, how it is bowed ([`Bowing`]: a long
//! stroke, staccato, tremolo, pizzicato, near the bridge, over the
//! fingerboard, a slide along the string) and whether it is slurred on
//! from the note before ([`Bow::slurred`]).
//!
//! **Ownership:** the shape's, a voice a note, and a string a note: a note
//! takes over whatever still sounds on the string it is played on (the
//! highest under it). A slurred note takes over
//! the latest note still held (write that note to last a little past the
//! slurred one's start): the same bow goes on, with no new bite, and the
//! finger or the string changes, by any step. With no note held it is a
//! note begun afresh. A note sounds until its `Off`: its bow then lifts
//! (a plucked string is damped), whatever was written.
//! Pitches under its lowest open string or over the end of its
//! fingerboard are refused when the song is built.
//!
//! **Ports:** per note `PITCH` (semitones: the finger slides), `GAIN` (dB),
//! `TIMBRE` (a tilt: -1 dark, 1 bright), `FORCE` (the bow pressed this many
//! times as hard as its stroke asks: a quarter is a whisper over the
//! string, four a crushed growl) and `VIBRATO` (times the hand's depth: 0
//! none, 4 a wide wobble).
//!
//! **Outputs:** one stereo pair (the instrument in the middle).

use super::voices::{Family, Player, Tilt, Voices};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{BowedPatch, Bowing, Restore, Tag};

/// A bowed row: its name, band role, description and instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BowedPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub patch: BowedPatch,
}

pub const VIOLIN: BowedPreset = BowedPreset {
    name: "violin",
    kind: Role::Lead,
    says: "the highest bowed string: it sings, vibrato on held notes",
    patch: BowedPatch::VIOLIN,
};
pub const VIOLA: BowedPreset = BowedPreset {
    name: "viola",
    kind: Role::Lead,
    says: "a bigger violin a fifth lower: bowed, darker, a little nasal",
    patch: BowedPatch::VIOLA,
};
pub const CELLO: BowedPreset = BowedPreset {
    name: "cello",
    kind: Role::Lead,
    says: "a big bowed string held between the knees: warm and low",
    patch: BowedPatch::CELLO,
};
pub const DOUBLE_BASS: BowedPreset = BowedPreset {
    name: "double bass",
    kind: Role::Bass,
    says: "the largest bowed string: deep, and slow to speak",
    patch: BowedPatch::BASS,
};
pub const FIDDLE: BowedPreset = BowedPreset {
    name: "fiddle",
    kind: Role::Lead,
    says: "a folk violin: bright, no vibrato, scooping up into notes",
    patch: BowedPatch::FIDDLE,
};
pub const BOWED_LOW: BowedPreset = BowedPreset {
    name: "bowed low",
    kind: Role::Pad,
    says: "dark sul-tasto low cellos and basses: deep, warm, no rosin bite",
    patch: BowedPatch {
        strings: [28.0, 35.0, 42.0, 49.0],
        body: 0.21,
        place: 0.22,
        press: 0.56,
        vibrato: 0.14,
        bright: 2.8,
        stiff: 8.0e-6,
        gain: 0.16,
        ..BowedPatch::CELLO
    },
};

pub const PRESETS: &[BowedPreset] = &[VIOLIN, VIOLA, CELLO, DOUBLE_BASS, FIDDLE];

impl BowedPreset {
    pub fn named(name: &str) -> Option<&'static BowedPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    /// Its family, for a list.
    pub fn family(&self) -> Group {
        Group::Bowed
    }
}

/// A note of a bowed string: a pitch (MIDI), its bowing, and whether it is
/// slurred on from the note before it (a long bow only: the stroke that
/// note began goes on).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bow {
    pub pitch: f32,
    pub bowing: Bowing,
    pub slur: bool,
}

impl Bow {
    /// A long stroke at `pitch`.
    pub const fn at(pitch: f32) -> Bow {
        Bow {
            pitch,
            bowing: Bowing::Long,
            slur: false,
        }
    }

    /// The same note, slurred on from the note still held when it starts.
    pub const fn slurred(self) -> Bow {
        Bow { slur: true, ..self }
    }

    pub const fn bowing(self, bowing: Bowing) -> Bow {
        Bow { bowing, ..self }
    }
}

/// A bowed node: a row, its bows' noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strings {
    pub preset: BowedPreset,
    pub seed: u32,
}

impl Strings {
    pub fn new(preset: BowedPreset) -> Strings {
        Strings {
            preset,
            seed: 0xB0_3D,
        }
    }

    pub fn named(name: &str) -> Option<Strings> {
        BowedPreset::named(name).map(|p| Strings::new(*p))
    }

    pub fn seed(self, seed: u32) -> Strings {
        Strings { seed, ..self }
    }
}

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;
/// The one name a voice's one note has inside its instrument.
const NOTE: Tag = Tag::MIN;

crate::song::kind!(Strings {
    hit: Bow,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        FORCE: Ratio = Held(0.25, 4.0, 1.0) [Drive, Timbre],
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A bow lifted, a body ringing out: two seconds at most.)
        tail: 2 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |s, prep| Voices::new(s, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |s, b| {
        let (lo, hi) = s.preset.patch.range();
        (lo..=hi).contains(&b.pitch)
    },
});

impl Family for Strings {
    type Player = BowPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> BowPlayer {
        let seed = self.seed.wrapping_add((index as u32).wrapping_mul(7_919));
        BowPlayer {
            bowed: dsp::Bowed::new(rate, self.preset.patch, seed),
            tilt: Tilt::new(rate, 1_500.0),
            pitch: 0.0,
            felt: [1.0, 1.0],
        }
    }

    fn legato(&self, hit: &Bow) -> bool {
        hit.slur && hit.bowing == Bowing::Long
    }

    /// The string a note is played on: a solo instrument's string sounds one
    /// note at a time, while a section pad lets every chord tone ring together.
    fn string(&self, hit: &Bow) -> Option<i32> {
        (self.preset.kind != Role::Pad).then(|| self.preset.patch.string_of(hit.pitch) as i32)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Bow)> {
        let bow = Bow::at(pitch);
        vec![
            ("long", bow),
            ("slurred", bow.slurred()),
            ("staccato", bow.bowing(Bowing::Staccato)),
            ("tremolo", bow.bowing(Bowing::Tremolo)),
            ("pizzicato", bow.bowing(Bowing::Pizzicato)),
            ("ponticello", bow.bowing(Bowing::Ponticello)),
            ("tasto", bow.bowing(Bowing::Tasto)),
            ("slide up", bow.bowing(Bowing::Slide(2))),
        ]
    }

    fn range(&self) -> (f32, f32) {
        let (lo, hi) = self.preset.patch.range();
        // (A slide lands two semitones on: the range less that at the top.)
        (lo, hi - 2.0)
    }
}

/// One voice of a bowed row: an instrument, playing one note.
pub struct BowPlayer {
    bowed: dsp::Bowed,
    tilt: Tilt,
    /// The note's own pitch offset now, and its force and vibrato.
    pitch: f32,
    felt: [f32; 2],
}

impl Player for BowPlayer {
    type Hit = Bow;

    fn start(&mut self, hit: &Bow, vel: f32, span: u64, elapsed: u64) {
        self.pitch = 0.0;
        let gate = (HELD, span, elapsed);
        // (A voice is a note: one still held here, its string struck again
        // or its voice taken, ends as this one starts.)
        self.bowed.stop();
        self.bowed
            .play_from(hit.bowing, dsp::hz(hit.pitch), vel, gate, Some(NOTE));
    }

    fn slide(&mut self, hit: &Bow, vel: f32, span: u64) {
        self.pitch = 0.0;
        self.bowed
            .slur(dsp::hz(hit.pitch), vel, (HELD, span), Some(NOTE));
    }

    fn release(&mut self) {
        self.bowed.let_go();
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let pitch = if pitch.is_finite() {
            pitch.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            self.bowed.bend_note(NOTE, pitch, 32);
        }
        let felt = [
            extras.first().copied().unwrap_or(1.0),
            extras.get(1).copied().unwrap_or(1.0),
        ];
        if felt.map(f32::to_bits) != self.felt.map(f32::to_bits) {
            self.felt = felt;
            self.bowed.express(felt[0], felt[1]);
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self) -> [f32; 2] {
        let y = self.bowed.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &BowPlayer) {
        self.bowed.restore(&made.bowed);
        self.tilt = made.tilt;
        (self.pitch, self.felt) = (made.pitch, made.felt);
    }
}
