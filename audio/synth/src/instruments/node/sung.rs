//! The sung voices as a single-instance physical node: one persistent
//! [`dsp::Singers`] choir per node, with a fixed headcount of singers
//! (each with vocal folds and a vocal tract) that divide across chord tones
//! and voice-lead smoothly across legato lines.
//!
//! **Hit:** a [`Sung`]: a pitch and how it is sung ([`Sing`]: a note, a
//! legato, staccato, a swell, a turn, or on a vowel of its own: aah, ooh,
//! eeh, oh).
//!
//! **Ownership:** each note occurrence owns the singers assigned to it.
//! Simultaneous chord tones share the choir's fixed headcount; a legato
//! note takes over the singers of the nearest held note in the same breath
//! (the old note is no longer its own). Notes past the song's pool steal
//! the oldest held note (counted). A note sounds until its `Off`, then its
//! singers breathe out. Pitches no part of the choir sings are refused when
//! the song is built.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB), `TIMBRE` (a tilt:
//! -1 dark, 1 bright), `VIBRATO` (times the singers' own depth) and `VOWEL`
//! (under 0 the hit's own; 0 to 3 through aah, oh, ooh and eeh, and
//! between: a held note's mouths move there).
//!
//! **Outputs:** one stereo pair (the choir in the middle).

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Listed, Outs, gain};
use crate::instruments::{Family as Group, Kind as Role};
use dsp::sung::Part;
use dsp::{Choir, Restore, Sing, Vowel};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};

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

crate::song::kind!(Choirs {
    hit: Sung,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        VOWEL: Ratio = Held(-1.0, 3.0, -1.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A breath out, a tract ringing down: a second and a half.)
        tail: 3 * 48_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| ChoirsNode::new(c, prep),
    playable: |s| s.pitch.is_finite() && (0.0..=127.0).contains(&s.pitch),
    plays: |c, s| {
        let (lo, hi) = c.preset.choir.range();
        (lo..=hi).contains(&s.pitch)
    },
});

impl Listed for Choirs {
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

    fn mono(&self) -> bool {
        false
    }

    fn legato(&self, hit: &Sung) -> bool {
        hit.sing == Sing::Legato
    }

    fn shape_name(&self) -> &'static str {
        "choir: fixed singers dividing across chord tones"
    }
}

/// One persistent choir node backed by a single [`dsp::Singers`].
pub struct ChoirsNode {
    singers: dsp::Singers,
    made: dsp::Singers,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl ChoirsNode {
    fn new(c: &Choirs, prep: Prepare) -> ChoirsNode {
        let mut singers = dsp::Singers::new(prep.rate as f32, c.preset.choir, c.seed);
        singers.hand(prep.pool);
        ChoirsNode {
            made: singers.clone(),
            singers,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }
}

/// A sung note's pitch bend, linear gain, timbre tilt, vibrato multiplier,
/// and vowel shape at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32, f32, f32) {
    let pitch = cx.note_value(occ, Choirs::PITCH).at(at);
    let level = gain(cx.note_value(occ, Choirs::GAIN).at(at));
    let timbre = cx.note_value(occ, Port::<Choirs, Ratio>::new(2)).at(at);
    let vibrato = cx.note_value(occ, Choirs::VIBRATO).at(at);
    let vowel = cx.note_value(occ, Choirs::VOWEL).at(at);
    (pitch, level, timbre, vibrato, vowel)
}

impl Node for ChoirsNode {
    fn reset(&mut self) {
        self.singers.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        span,
                        elapsed,
                        ..
                    } => {
                        let Some(s) = cx.hit::<Sung>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let (pitch, level, timbre, vibrato, vowel) = shade(cx, e.occ, i);
                        self.singers.play_owned(
                            s.sing,
                            dsp::hz(s.pitch),
                            velocity,
                            (HELD, span, elapsed),
                            Some(e.occ.0),
                            (level, timbre, pitch, vibrato, vowel),
                        );
                    }
                    What::Off => {
                        let (pitch, level, timbre, vibrato, vowel) = shade(cx, e.occ, i);
                        self.singers
                            .express_owner(e.occ.0, pitch, level, timbre, vibrato, vowel);
                        self.singers.release_note(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            self.singers
                .express_held(|owner| shade(cx, Occurrence(owner), i));
            let y = if self.settled {
                0.0
            } else {
                self.singers.run()
            };
            if !self.settled {
                let quiet = y.abs() < SETTLE_LEVEL && self.singers.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.singers.restore(&self.made);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        let steals = self.singers.steals();
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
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
