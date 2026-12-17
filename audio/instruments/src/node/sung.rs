//! The sung voices as a node, on the voices shape ([`super::voices`]):
//! dsp's singers ([`dsp::Singers`]: folds and a vocal tract each), in their
//! choirs: the four parts, their pads, a chant, and the voices of a dance
//! floor. Each voice is a choir singing one note (its part whose range holds
//! the note sings it).
//!
//! **Hit:** a [`Sung`]: a pitch and how it is sung ([`Sing`]: a note, a
//! legato, staccato, a swell, a turn, or on a vowel of its own: aah, ooh,
//! eeh, oh).
//!
//! **Ownership:** the shape's, a voice a note. A legato note hands the
//! latest held voice over: its singers glide to the new pitch in the same
//! breath (the old note is no longer its own). A note sounds until its
//! `Off`, then its singers breathe out. Pitches no part of the choir sings
//! are refused when the song is built.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB), `TIMBRE` (a tilt:
//! -1 dark, 1 bright), `VIBRATO` (times the singers' own depth) and `VOWEL`
//! (under 0 the hit's own; 0 to 3 through aah, oh, ooh and eeh, and
//! between: a held note's mouths move there).
//!
//! **Outputs:** one stereo pair (the choir in the middle).

use super::voices::{Family, Player, Tilt, Voices};
use crate::{Family as Group, Kind as Role};
use dsp::sung::Part;
use dsp::{Choir, Restore, Sing, Vowel};
use song::{Class, Db, Ratio, Semitones, Shape};

/// A choir's row: its name, description and choir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoirPreset {
    pub name: &'static str,
    pub says: &'static str,
    pub choir: Choir,
}

impl ChoirPreset {
    pub fn named(name: &str) -> Option<&'static ChoirPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Voice
    }

    pub fn kind(&self) -> Role {
        Role::Pad
    }
}

/// A note of a choir: a pitch (MIDI) and how it is sung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sung {
    pub pitch: f32,
    pub sing: Sing,
}

impl Sung {
    pub const fn at(pitch: f32) -> Sung {
        Sung {
            pitch,
            sing: Sing::Note,
        }
    }

    pub const fn sing(self, sing: Sing) -> Sung {
        Sung { sing, ..self }
    }
}

/// A choir node: a row, its singers' own wanderings from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choirs {
    pub preset: ChoirPreset,
    pub seed: u32,
}

impl Choirs {
    pub fn new(preset: ChoirPreset) -> Choirs {
        Choirs {
            preset,
            seed: 0x5ED,
        }
    }

    pub fn named(name: &str) -> Option<Choirs> {
        ChoirPreset::named(name).map(|p| Choirs::new(*p))
    }

    pub fn seed(self, seed: u32) -> Choirs {
        Choirs { seed, ..self }
    }
}

/// What a note held until its `Off` is sung as: longer than any song.
const HELD: u64 = u64::MAX / 4;

song::kind!(Choirs {
    hit: Sung,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato],
        VOWEL: Ratio = Held(-1.0, 3.0, -1.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A breath out, a tract ringing down: a second and a half.)
        tail: 3 * 48_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| Voices::new(c, prep),
    playable: |s| s.pitch.is_finite() && (0.0..=127.0).contains(&s.pitch),
    plays: |c, s| {
        let (lo, hi) = c.preset.choir.range();
        (lo..=hi).contains(&s.pitch)
    },
});

impl Family for Choirs {
    type Player = ChoirPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> ChoirPlayer {
        let seed = self.seed.wrapping_add((index as u32).wrapping_mul(7_919));
        ChoirPlayer {
            singers: dsp::Singers::new(rate, self.preset.choir, seed),
            tilt: Tilt::new(rate, 1_500.0),
            felt: [0.0, 1.0],
        }
    }

    fn legato(&self, hit: &Sung) -> bool {
        hit.sing == Sing::Legato
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Sung)> {
        let n = Sung::at(pitch);
        vec![
            ("note", n),
            ("legato", n.sing(Sing::Legato)),
            ("staccato", n.sing(Sing::Staccato)),
            ("swell", n.sing(Sing::Swell)),
            ("turn", n.sing(Sing::Turn)),
            ("aah", n.sing(Sing::On(Vowel::Aah))),
            ("ooh", n.sing(Sing::On(Vowel::Ooh))),
            ("eeh", n.sing(Sing::On(Vowel::Eeh))),
            ("oh", n.sing(Sing::On(Vowel::Oh))),
        ]
    }

    fn range(&self) -> (f32, f32) {
        self.preset.choir.range()
    }
}

/// One voice of a choir row: a choir singing one note.
pub struct ChoirPlayer {
    singers: dsp::Singers,
    tilt: Tilt,
    /// The note's own pitch offset and vibrato now.
    felt: [f32; 2],
}

impl Player for ChoirPlayer {
    type Hit = Sung;

    fn start(&mut self, hit: &Sung, vel: f32, span: u64, elapsed: u64) {
        self.singers
            .play_from(hit.sing, dsp::hz(hit.pitch), vel, HELD, span, elapsed);
    }

    fn slide(&mut self, hit: &Sung, vel: f32, span: u64) {
        self.singers
            .play_from(Sing::Legato, dsp::hz(hit.pitch), vel, HELD, span, 0);
    }

    fn release(&mut self) {
        self.singers.let_go();
    }

    fn express(&mut self, pitch: f32, timbre: f32, extras: &[f32]) {
        let felt = [pitch, extras.first().copied().unwrap_or(1.0)];
        if felt.map(f32::to_bits) != self.felt.map(f32::to_bits) {
            self.felt = felt;
            let pitch = if pitch.is_finite() {
                pitch.clamp(-12.0, 12.0)
            } else {
                0.0
            };
            self.singers.express(2f32.powf(pitch / 12.0), felt[1]);
        }
        // (The vowel: the hit's own under 0, else aah, oh, ooh, eeh and
        // between; a held note's mouth moves there.)
        self.singers.shape(extras.get(1).copied().unwrap_or(-1.0));
        self.tilt.set(timbre);
    }

    fn set(&mut self, _settings: &[f32]) {}

    fn run(&mut self) -> [f32; 2] {
        let y = self.singers.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &ChoirPlayer) {
        self.singers.restore(&made.singers);
        self.tilt = made.tilt;
        self.felt = made.felt;
    }
}

// ---- The rows --------------------------------------------------------------

pub const CHOIR: ChoirPreset = ChoirPreset {
    name: "choir",
    says: "basses, tenors, altos and sopranos singing aah together",
    choir: Choir::CHOIR,
};

pub const CHOIR_PADS: ChoirPreset = ChoirPreset {
    name: "choir pads",
    says: "the four parts singing ooh softly: breathy, for held chords",
    choir: Choir::PADS,
};

pub const CHANT: ChoirPreset = ChoirPreset {
    name: "chant",
    says: "men in unison on oh, gliding from note to note in one breath",
    choir: Choir::CHANT,
};

pub const DIVA: ChoirPreset = ChoirPreset {
    name: "diva",
    says: "a house singer, doubled: a soprano belting aah, sliding up",
    choir: Choir::of(&[Part::SOPRANO], 2, Vowel::Aah, (0.4, 1.0), true, 0.0, 3.2),
};

pub const GHETTO_CHANT: ChoirPreset = ChoirPreset {
    name: "ghetto chant",
    says: "two men barking a dirty hook on eeh, short and dry",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Eeh, (0.4, 0.9), false, 0.04, 2.9),
};

pub const GIRL_GROUP: ChoirPreset = ChoirPreset {
    name: "girl group",
    says: "girls answering in two parts on aah, bright, together",
    choir: Choir::of(
        &[Part::ALTO, Part::SOPRANO],
        2,
        Vowel::Aah,
        (0.35, 0.85),
        false,
        0.0,
        2.6,
    ),
};

pub const BASS_SHOUT: ChoirPreset = ChoirPreset {
    name: "bass shout",
    says: "a crowd of men shouting aah on the beat",
    choir: Choir::of(&[Part::MEN], 4, Vowel::Aah, (0.4, 1.0), false, 0.0, 2.6),
};

pub const FUNK_MC: ChoirPreset = ChoirPreset {
    name: "funk mc",
    says: "a baile MC, doubled: nasal, clipped, half sung on eeh",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Eeh, (0.4, 0.95), false, 0.06, 3.2),
};

pub const DEEJAY: ChoirPreset = ChoirPreset {
    name: "deejay",
    says: "a dancehall toaster on eeh, sliding between notes",
    choir: Choir::of(&[Part::TENOR], 2, Vowel::Eeh, (0.4, 0.9), true, 0.05, 3.2),
};

pub const DARK_CHOIR: ChoirPreset = ChoirPreset {
    name: "dark choir",
    says: "low men in two parts on oh: a darkside choir stab",
    choir: Choir::of(
        &[Part::BASS, Part::TENOR],
        3,
        Vowel::Oh,
        (0.2, 0.7),
        false,
        0.0,
        2.5,
    ),
};

pub const DUB_VOCAL: ChoirPreset = ChoirPreset {
    name: "dub vocal",
    says: "a woman doubled on ooh, slow and gliding, deep in echo",
    choir: Choir::of(&[Part::ALTO], 2, Vowel::Ooh, (0.25, 0.75), true, 0.03, 3.2),
};

pub const EBM_SHOUT: ChoirPreset = ChoirPreset {
    name: "ebm shout",
    says: "one man barking orders on aah, hard and flat",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Aah, (0.4, 1.0), false, 0.0, 3.2),
};

pub const VOCAL_CHOP: ChoirPreset = ChoirPreset {
    name: "vocal chop",
    says: "a woman's line cut to syllables on eeh, retriggered",
    choir: Choir::of(&[Part::ALTO], 2, Vowel::Eeh, (0.4, 0.9), false, 0.02, 3.2),
};

pub const EWE_CALL: ChoirPreset = ChoirPreset {
    name: "ewe call",
    says: "Ewe singers in two parts on aah: call and answer",
    choir: Choir::of(
        &[Part::TENOR, Part::ALTO],
        3,
        Vowel::Aah,
        (0.35, 0.85),
        false,
        0.0,
        2.6,
    ),
};

pub const RNB_VOCAL: ChoirPreset = ChoirPreset {
    name: "rnb vocal",
    says: "a pitched-up R&B singer on ooh, gliding, breathy",
    choir: Choir::of(
        &[Part::SOPRANO],
        2,
        Vowel::Ooh,
        (0.3, 0.85),
        true,
        0.06,
        3.2,
    ),
};

pub const GQOM_CHANT: ChoirPreset = ChoirPreset {
    name: "gqom chant",
    says: "men chanting a loop on aah, low and hard, no glide",
    choir: Choir::of(&[Part::MEN], 3, Vowel::Aah, (0.4, 0.95), false, 0.0, 2.6),
};

pub const PITCHED_VOCAL: ChoirPreset = ChoirPreset {
    name: "pitched vocal",
    says: "a voice pitched high and nasal on eeh, sliding",
    choir: Choir::of(&[Part::SOPRANO], 2, Vowel::Eeh, (0.35, 0.9), true, 0.1, 3.2),
};

pub const JERSEY_CHOP: ChoirPreset = ChoirPreset {
    name: "jersey chop",
    says: "two women's syllables on oh, chopped to the bounce",
    choir: Choir::of(&[Part::ALTO], 2, Vowel::Oh, (0.4, 0.95), false, 0.0, 2.9),
};

pub const JUKE_LOOP: ChoirPreset = ChoirPreset {
    name: "juke loop",
    says: "one man's phrase on oh, looped and stuttered",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Oh, (0.4, 0.9), false, 0.03, 3.2),
};

pub const KUDURO_MC: ChoirPreset = ChoirPreset {
    name: "kuduro mc",
    says: "two MCs shouting on eeh, high and fast",
    choir: Choir::of(&[Part::TENOR], 2, Vowel::Eeh, (0.4, 1.0), false, 0.05, 2.9),
};

pub const HOWL: ChoirPreset = ChoirPreset {
    name: "howl",
    says: "one man crying aah at full force, sliding",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Aah, (0.4, 1.0), true, 0.0, 3.2),
};

pub const MEMPHIS_CHANT: ChoirPreset = ChoirPreset {
    name: "memphis chant",
    says: "two low men murmuring on ooh, dark and nasal",
    choir: Choir::of(&[Part::BASS], 2, Vowel::Ooh, (0.3, 0.7), false, 0.1, 2.9),
};

pub const FUNKY_VOCAL: ChoirPreset = ChoirPreset {
    name: "funky vocal",
    says: "two women on aah in parts, gliding over the shuffle",
    choir: Choir::of(
        &[Part::ALTO, Part::SOPRANO],
        2,
        Vowel::Aah,
        (0.3, 0.85),
        true,
        0.02,
        2.6,
    ),
};

pub const LOA: ChoirPreset = ChoirPreset {
    name: "loa",
    says: "the caller, doubled, on aah: the song over the baque",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Aah, (0.4, 0.9), true, 0.0, 3.2),
};

pub const CORO: ChoirPreset = ChoirPreset {
    name: "coro",
    says: "the chorus answering the caller in two parts on aah",
    choir: Choir::of(
        &[Part::TENOR, Part::ALTO],
        4,
        Vowel::Aah,
        (0.35, 0.8),
        false,
        0.0,
        2.6,
    ),
};

pub const HARDCORE_MC: ChoirPreset = ChoirPreset {
    name: "hardcore mc",
    says: "a hardcore MC shouting on eeh, clipped",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Eeh, (0.4, 1.0), false, 0.04, 3.2),
};

pub const MONKS: ChoirPreset = ChoirPreset {
    name: "monks",
    says: "low men droning on ooh, one breath into the next",
    choir: Choir::of(&[Part::BASS], 3, Vowel::Ooh, (0.2, 0.6), true, 0.05, 2.5),
};

pub const WITCH_VOICE: ChoirPreset = ChoirPreset {
    name: "witch voice",
    says: "a slowed voice pitched down on ooh, smeared",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Ooh, (0.2, 0.6), true, 0.08, 3.2),
};

pub const PUXADOR: ChoirPreset = ChoirPreset {
    name: "puxador",
    says: "the samba's singer, doubled, on aah, leading the bateria",
    choir: Choir::of(&[Part::TENOR], 2, Vowel::Aah, (0.4, 0.95), true, 0.02, 3.2),
};

pub const PERREO_CHANT: ChoirPreset = ChoirPreset {
    name: "perreo chant",
    says: "two men chanting the dembow hook on eeh",
    choir: Choir::of(&[Part::MEN], 2, Vowel::Eeh, (0.4, 0.95), false, 0.05, 2.9),
};

pub const PRESETS: &[ChoirPreset] = &[
    CHOIR,
    CHOIR_PADS,
    CHANT,
    DIVA,
    GHETTO_CHANT,
    GIRL_GROUP,
    BASS_SHOUT,
    FUNK_MC,
    DEEJAY,
    DARK_CHOIR,
    DUB_VOCAL,
    EBM_SHOUT,
    VOCAL_CHOP,
    EWE_CALL,
    RNB_VOCAL,
    GQOM_CHANT,
    PITCHED_VOCAL,
    JERSEY_CHOP,
    JUKE_LOOP,
    KUDURO_MC,
    HOWL,
    MEMPHIS_CHANT,
    FUNKY_VOCAL,
    LOA,
    CORO,
    HARDCORE_MC,
    MONKS,
    WITCH_VOICE,
    PUXADOR,
    PERREO_CHANT,
];
