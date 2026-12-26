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
//! between: a held note's mouths move there), and how its singers are led
//! ([`Led`]): `BREATH`, `AIR`, `GROWL`, `VIBRATO_SPEED` and `UNSTEADY` while
//! it is held, `SLIDE`, `SCOOP`, `ATTACK` and `SIZE` where it begins. A page
//! says all but the first three by their words.
//!
//! **Outputs:** one stereo pair (the choir in the middle).

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Listed, Outs, gain};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Seconds, Semitones, Shape,
    What,
};
use dsp::sung::{Led, Manner, Part};
use dsp::{Choir, Restore, Sing, Vowel};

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

    /// One who sings alone leads; more hold.
    pub fn kind(&self) -> Role {
        if self.alone() { Role::Lead } else { Role::Pad }
    }

    /// Whether it is one singer: one note at a time, the newest.
    pub fn alone(&self) -> bool {
        self.choir.parts().len() * self.choir.singers() == 1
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

/// A choir node: a row, and who sings in it today, drawn from `seed`.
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
        VOWEL: Ratio = Held(-1.0, 3.0, -1.0) [Timbre]
            as "vowel" own 0.0 "the vowel it is known by, its mouths drifting a little"
            : "the mouth, over a held note too: 0 aah, 1 oh, 2 ooh, 3 eeh, and between",
        BREATH: Ratio = Held(0.25, 2.0, 1.0) [Drive, Timbre] as "breath",
        AIR: Ratio = Held(0.0, 4.0, 1.0) [Timbre] as "air",
        GROWL: Ratio = Held(-1.0, 1.0, -1.0) [Timbre]
            as "growl" own 0.0 "none, but where the voice is a rough one",
        VIBRATO_SPEED: Ratio = Held(0.3, 2.5, 1.0) [Vibrato] as "vibrato-speed",
        UNSTEADY: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "unsteady",
        SLIDE: Seconds = Strike(-1.0, 1.5, -1.0) [Pitch]
            as "slide" own 0.02 "each singer's own way, and only voices that slide of themselves",
        SCOOP: Ratio = Strike(0.0, 4.0, 1.0) [Pitch]
            as "scoop": "how far from under a note it is come to, times the singer's own",
        ATTACK: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "attack",
        SIZE: Ratio = Strike(0.75, 1.2, 1.0) [Timbre]
            as "size": "how big the singer's throat is where a line begins: 0.75 a child's, 1.2 a giant's",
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
        self.preset.alone()
    }

    fn legato(&self, hit: &Sung) -> bool {
        hit.sing == Sing::Legato
    }

    fn shape_name(&self) -> &'static str {
        "choir: fixed singers dividing across chord tones"
    }
}

/// One persistent choir node backed by a single [`dsp::Singers`].
#[derive(Debug)]
pub struct ChoirsNode {
    singers: dsp::Singers,
    made: dsp::Singers,
    silent: u32,
    settled: bool,
    /// One singer: a new note takes him from the old, and steals nothing.
    alone: bool,
    out: Outs<2>,
}

impl ChoirsNode {
    fn new(c: &Choirs, prep: Prepare) -> ChoirsNode {
        let mut singers = dsp::Singers::new(prep.rate as f32, c.preset.choir, c.seed);
        let alone = c.preset.alone();
        singers.hand(if alone { 1 } else { prep.pool });
        ChoirsNode {
            made: singers.clone(),
            singers,
            silent: 0,
            settled: true,
            alone,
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

/// How a note's singers are led at frame `at`.
fn led(cx: &Run<'_>, occ: Occurrence, at: usize) -> Led {
    Led {
        breath: cx.note_value(occ, Choirs::BREATH).at(at),
        air: cx.note_value(occ, Choirs::AIR).at(at),
        growl: cx.note_value(occ, Choirs::GROWL).at(at),
        vibrato_speed: cx.note_value(occ, Choirs::VIBRATO_SPEED).at(at),
        unsteady: cx.note_value(occ, Choirs::UNSTEADY).at(at),
        slide: cx.note_value(occ, Choirs::SLIDE).at(at),
        scoop: cx.note_value(occ, Choirs::SCOOP).at(at),
        attack: cx.note_value(occ, Choirs::ATTACK).at(at),
        size: cx.note_value(occ, Choirs::SIZE).at(at),
    }
}

impl Node for ChoirsNode {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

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
                            (dsp::hz(s.pitch), velocity),
                            (HELD, span, elapsed),
                            Some(e.occ.0),
                            (level, timbre, pitch, vibrato, vowel),
                            led(cx, e.occ, i),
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
            if self.singers.looks() {
                self.singers
                    .lead_held(|owner| led(cx, Occurrence(owner), i));
            }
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
        for _ in 0..if self.alone { 0 } else { steals } {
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
    says: "a house singer alone: a soprano belting aah, sliding up",
    choir: Choir::of(&[Part::SOPRANO], 1, Vowel::Aah, (0.4, 1.0), true, 0.0, 3.2)
        .manner(Manner::SOLO),
};

pub const DEEJAY: ChoirPreset = ChoirPreset {
    name: "deejay",
    says: "a dancehall toaster on eeh, sliding between notes",
    choir: Choir::of(&[Part::TENOR], 1, Vowel::Eeh, (0.4, 0.9), true, 0.05, 3.2).manner(Manner {
        swing: 0.4,
        ..Manner::SOLO
    }),
};

pub const DARK_CHOIR: ChoirPreset = ChoirPreset {
    name: "dark choir",
    says: "eight low men in two parts on oh",
    choir: Choir::of(
        &[Part::BASS, Part::TENOR],
        4,
        Vowel::Oh,
        (0.2, 0.7),
        false,
        0.0,
        2.5,
    ),
};

pub const DUB_VOCAL: ChoirPreset = ChoirPreset {
    name: "dub vocal",
    says: "four women on ooh, slow and gliding, deep in echo",
    choir: Choir::of(&[Part::ALTO], 4, Vowel::Ooh, (0.25, 0.75), true, 0.03, 3.2),
};

pub const HOWL: ChoirPreset = ChoirPreset {
    name: "howl",
    says: "one man crying aah at full force, from under the note, his throat rough",
    choir: Choir::of(&[Part::MEN], 1, Vowel::Aah, (0.4, 1.0), true, 0.0, 3.2).manner(Manner {
        scoop: 2.5,
        growl: 0.35,
        ..Manner::SOLO
    }),
};

pub const MONKS: ChoirPreset = ChoirPreset {
    name: "monks",
    says: "five low men droning on ooh, one breath into the next",
    choir: Choir::of(&[Part::BASS], 5, Vowel::Ooh, (0.2, 0.6), true, 0.05, 2.5)
        .manner(Manner::CHANT),
};

/// A man's voice on a tape at five sixths of its speed: his tract as much
/// longer as the sound of it is lower.
const SLOWED: Part = Part {
    long: 0.228,
    ..Part::MEN
};

pub const WITCH_VOICE: ChoirPreset = ChoirPreset {
    name: "witch voice",
    says: "one old voice slowed until it is too big for a man: ooh, half of it breath",
    choir: Choir::of(&[SLOWED], 1, Vowel::Ooh, (0.2, 0.6), true, 0.08, 3.2).manner(Manner {
        swing: 0.7,
        air: 0.12,
        age: 0.6,
        ..Manner::SOLO
    }),
};

pub const PRESETS: &[ChoirPreset] = &[
    CHOIR,
    CHOIR_PADS,
    CHANT,
    DIVA,
    DEEJAY,
    DARK_CHOIR,
    DUB_VOCAL,
    HOWL,
    MONKS,
    WITCH_VOICE,
];
