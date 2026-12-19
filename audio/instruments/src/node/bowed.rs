//! The bowed strings as a node, on the voices shape ([`super::voices`]):
//! dsp's string under a bow ([`dsp::Bowed`]) in its sizes, the violin, the
//! viola, the cello, the double bass and a folk fiddle. Each voice is a
//! whole instrument playing one note: a section, a player a note.
//!
//! **Hit:** a [`Bow`]: a pitch, how it is bowed ([`Bowing`]: a long
//! stroke, staccato, tremolo, pizzicato, near the bridge, over the
//! fingerboard, a slide along the string) and whether it is slurred on
//! from the note before ([`Bow::slurred`]), how its stroke starts
//! ([`Bow::attack`]) and how fast its vibrato is ([`Bow::rocked`]).
//!
//! **Ownership:** the shape's, a voice a note, and a string a note: a note
//! takes over whatever still sounds on the string it is played on (the
//! highest under it, or the one its hit asks for: [`Bow::on`]). A slurred note takes over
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
//! **Open strings:** a preset whose patch says so
//! (`dsp::BowedPatch::sympathy`) has its open strings ring with whatever
//! its notes play, all of them through the one set (the shape's room), for
//! as long as an open string rings after the notes are gone. They are not
//! stopped by a note held on them: every voice is a string of its own.
//!
//! **Outputs:** one stereo pair (the instrument in the middle).

use super::voices::{Family, Player, Room, Tilt, Voices};
use crate::{Family as Group, Kind as Role};
use dsp::{BowedPatch, Bowing, Restore, Tag};
use song::{Class, Db, Ratio, Semitones, Shape};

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

/// A note of a bowed string: a pitch (MIDI), its bowing, whether it is
/// slurred on from the note before it (a long bow only: the stroke that
/// note began goes on), and how its stroke starts against a plain one (1):
/// under 1 the bow is laid on that many times as gently (a quarter at the
/// least), over 1 it starts that many times as fast and bites (four at the
/// most). A slurred note has no start of its own. And how fast the finger
/// rocks it against the player's own vibrato (1): half as fast to twice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bow {
    pub pitch: f32,
    pub bowing: Bowing,
    pub slur: bool,
    pub attack: f32,
    pub rock: f32,
    /// The string it is played on (lowest 0), where the note is on it (its
    /// open pitch: an open string; to two octaves over). None: the highest
    /// string under the note, stopped.
    pub string: Option<u8>,
}

impl Bow {
    /// A long stroke at `pitch`.
    pub const fn at(pitch: f32) -> Bow {
        Bow {
            pitch,
            bowing: Bowing::Long,
            slur: false,
            attack: 1.0,
            rock: 1.0,
            string: None,
        }
    }

    /// The same note, played on string `string` (lowest 0) where it is on
    /// that string: at its open pitch, the open string.
    pub const fn on(self, string: u8) -> Bow {
        Bow {
            string: Some(string),
            ..self
        }
    }

    /// The same note, its vibrato `times` as fast as the player's own (a
    /// half to twice); how wide it is is the note's `VIBRATO`.
    pub const fn rocked(self, times: f32) -> Bow {
        Bow {
            rock: times,
            ..self
        }
    }

    /// The same note, its stroke started `attack` times as hard as a plain
    /// one (a quarter: laid on; four: bitten).
    pub const fn attack(self, attack: f32) -> Bow {
        Bow { attack, ..self }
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

impl Strings {
    /// The patch one voice of it is made of: the preset's, its open
    /// strings left to the instrument's one set.
    fn patch_of_a_voice(&self) -> BowedPatch {
        BowedPatch {
            sympathy: 0.0,
            ..self.preset.patch
        }
    }
}

/// What a note held until its `Off` is played as: longer than any song.
const HELD: u64 = u64::MAX / 4;
/// The one name a voice's one note has inside its instrument.
const NOTE: Tag = Tag::MIN;

song::kind!(Strings {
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
    playable: |b| {
        b.pitch.is_finite()
            && (0.0..=127.0).contains(&b.pitch)
            && (0.25..=4.0).contains(&b.attack)
            && (0.5..=2.0).contains(&b.rock)
    },
    plays: |s, b| {
        let (lo, hi) = s.preset.patch.range();
        (lo..=hi).contains(&b.pitch)
    },
});

/// The instrument's open strings, shared by its voices: pulled by their
/// sum, ringing into it.
pub struct OpenStrings(dsp::BowedSympathy);

impl Room for OpenStrings {
    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self, x: [f32; 2], _held: usize) -> [f32; 2] {
        let rung = self.0.run(0.5 * (x[0] + x[1]));
        [x[0] + rung, x[1] + rung]
    }

    fn restore(&mut self, made: &OpenStrings) {
        self.0.restore(&made.0);
    }
}

impl Family for Strings {
    type Player = BowPlayer;
    type Room = OpenStrings;

    fn room(&self, rate: f32) -> OpenStrings {
        OpenStrings(dsp::BowedSympathy::new(rate, &self.preset.patch))
    }

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> BowPlayer {
        let seed = self.seed.wrapping_add((index as u32).wrapping_mul(7_919));
        BowPlayer {
            // (The open strings are the instrument's, not each voice's:
            // the room.)
            bowed: dsp::Bowed::new(rate, self.patch_of_a_voice(), seed),
            tilt: Tilt::new(rate, 1_500.0),
            pitch: 0.0,
            felt: [1.0, 1.0],
        }
    }

    fn legato(&self, hit: &Bow) -> bool {
        hit.slur && hit.bowing == Bowing::Long
    }

    /// The string a note is played on: a string sounds one note, so a note
    /// on a string takes over whatever still sounds on it.
    fn string(&self, hit: &Bow) -> Option<i32> {
        let asked = hit.string.map(usize::from);
        Some(self.preset.patch.string_of(hit.pitch, asked) as i32)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Bow)> {
        let bow = Bow::at(pitch);
        vec![
            ("long", bow),
            ("slurred", bow.slurred()),
            ("laid on", bow.attack(0.25)),
            ("bitten", bow.attack(3.0)),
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
        self.bowed.onset(hit.attack);
        self.bowed.rock(hit.rock);
        self.bowed.on_string(hit.string.map(usize::from));
        self.bowed
            .play_from(hit.bowing, dsp::hz(hit.pitch), vel, gate, Some(NOTE));
    }

    fn slide(&mut self, hit: &Bow, vel: f32, span: u64) {
        self.pitch = 0.0;
        self.bowed.rock(hit.rock);
        self.bowed.on_string(hit.string.map(usize::from));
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
