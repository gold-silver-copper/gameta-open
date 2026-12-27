//! The guitar family as a node: the electric and acoustic guitars and the
//! bass guitar, each a preset of dsp's modelled guitar ([`dsp::Guitar`]).
//!
//! **Hit:** a [`Pick`]: a pitch, the hands' [`Touch`] (picked,
//! harmonic, up, tremolo, muted) and whether it is played legato.
//!
//! **Ownership:** a note is a string (a string a take), and the strings are
//! the one table of who owns what: a note's `Off` and its own values reach
//! the strings its occurrence owns, and nothing else. Pitch decides which
//! string a note takes, never which note a command reaches. On a tuned
//! instrument the hand chooses among the courses that reach the note,
//! re-picking a repeated pitch and otherwise preferring a free course.
//! Taking a held string at a different pitch counts a steal. An unstrung
//! keyboard part has the polyphony of the song. A preset that chokes ([`dsp::GuitarPatch`]
//! `choke`) stops every string held when a new note is struck, as one
//! fretting hand on a riff. A legato note on a preset that glides slides the
//! latest held string to its pitch and takes it: the string is the new
//! note's, and the old note's `Off` and values no longer reach it. Without
//! glide a pickup guitar hammers on or pulls off instead. Notes
//! struck on one frame strum: a downstroke from the lowest to the highest
//! string, an upstroke the other way, `strum` seconds apart, whatever order
//! they were written in (every note of the frame, however many). A string is
//! held until its note's `Off`; a note
//! written shorter than the preset's `palm` is palm-muted (the span is the
//! hint).
//!
//! **Ports:** per note `PITCH` (semitones, a bend of its own beside any
//! touch) and `GAIN` (dB); for the node `BRIGHT` (added to the preset's
//! brightness), `RING` (times the preset's ring), `DRIVE` (dB into its amp),
//! its amp's `HOLLOW`, `TIGHT`, `CAB` and `MIC`, and how it is set up:
//! `PICKUP` and `AGE`. What the hands do, per
//! note: `PALM`, `VIBRATO`, `FEEDBACK` while it is held, `PICK_PLACE` and
//! `PICK_HARDNESS` as it is struck, and `SLIDE`, the seconds a legato note
//! takes to its pitch (0 hammered, under 0 as the preset has it).
//!
//! **Outputs:** two, a take a side, each through an amp and cab of its own
//! ([`dsp::Rig`]) set to the preset's voicing. A preset of one take is the
//! same on both sides, and one amp plays it.

use crate::instruments::Kind;
use dsp::{GuitarPatch, Part as _, Restore, Touch, Voicing};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Plain, Prepare, Ratio, Run, Seconds,
    Semitones, Shape, Value, What,
};

use super::sounds::Draw::{self, Word};
use super::{Outs, Step, gain, steps};

/// A guitar's preset: its name, band role and description, and the
/// guitar it is ([`GuitarPatch`]; its voicing is its amp and cab).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuitarPreset {
    pub name: &'static str,
    pub kind: Kind,
    pub says: &'static str,
    pub patch: GuitarPatch,
}

impl GuitarPreset {
    /// Whether there is anything on it that `word` turns: an amp.
    pub fn turns(&self, word: &str) -> bool {
        match word {
            "drive" | "hollow" | "tight" | "cab" | "mic" => self.patch.voicing.is_some(),
            _ => true,
        }
    }
}

/// A single-take string patch through `voicing` (none: clean); each note
/// rings its own length, as its note is held.
const fn strung(voicing: Option<Voicing>, gain: f32) -> GuitarPatch {
    GuitarPatch {
        voicing,
        palm: 0.0,
        double: 0.0,
        strum: 0.003,
        choke: false,
        gain,
        ..GuitarPatch::RHYTHM
    }
}

/// Rhythm guitars: tight and bright.
pub const GUITAR: GuitarPreset = GuitarPreset {
    name: "guitar",
    kind: Kind::Chords,
    says: "distorted strings, tight and bright: the plain riff sound",
    patch: GuitarPatch {
        touch: 46.0,
        bright: 0.55,
        ring: 8.0,
        palm: 0.2,
        mute: 1100.0,
        ..strung(Some(Voicing::RHYTHM), 0.9)
    },
};

/// The chug guitars: heard by a pickup (a pick is a pulse, a note
/// shorter than `palm` is muted by a hand on the string as hard as
/// `mute` says, a stopped chug is stopped), a rig each.
/// Thall: an 8-string's low end kept through a saturated amp.
pub const THALL: GuitarPreset = GuitarPreset {
    name: "thall",
    kind: Kind::Chords,
    says: "a very low eight-string through an amp pushed hard",
    patch: GuitarPatch {
        touch: 87.0,
        bright: 0.9,
        ring: 9.0,
        palm: 0.22,
        mute: 1500.0,
        ..strung(Some(Voicing::HEAVY), 1.0)
    },
};

/// An 8-string, tight and huge: each track is two takes, and a new
/// stroke stops the last, so a chug ends where it is written.
pub const EIGHT_STRING: GuitarPreset = GuitarPreset {
    name: "eight string",
    kind: Kind::Chords,
    says: "low and huge, double-tracked left and right, chugs stop dead",
    patch: GuitarPatch {
        touch: 54.0,
        bright: 0.55,
        ring: 9.0,
        palm: 0.22,
        double: 4.0,
        late: 0.003,
        choke: true,
        ..strung(Some(Voicing::LOW), 1.0)
    },
};

/// A baritone, tight and huge: two takes, scooped, and a new stroke
/// stops the last. ("eight string" above is the same idea, voiced
/// another way; it stays because black metal's guitar, which was liked,
/// draws it.)
pub const BARITONE: GuitarPreset = GuitarPreset {
    name: "baritone",
    says: "a low guitar, double-tracked, scooped mids, cut short",
    patch: GuitarPatch {
        touch: 75.0,
        bright: 0.8,
        mute: 600.0,
        voicing: Some(Voicing::WIDE),
        ..EIGHT_STRING.patch
    },
    ..EIGHT_STRING
};

/// Djent: a light palm, mids forward, no boom.
pub const DJENT: GuitarPreset = GuitarPreset {
    name: "djent",
    kind: Kind::Chords,
    says: "a lightly muted chug, nasal and forward, with no boom",
    patch: GuitarPatch {
        touch: 67.0,
        bright: 0.85,
        ring: 8.0,
        palm: 0.22,
        mute: 800.0,
        choke: true,
        ..strung(Some(Voicing::TIGHT), 1.0)
    },
};

/// Sludge: a heavy hand, a dark string, a loose amp flat out.
pub const SLUDGE: GuitarPreset = GuitarPreset {
    name: "sludge",
    kind: Kind::Chords,
    says: "a heavy hand on dark strings, a loose amp turned right up",
    patch: GuitarPatch {
        touch: 81.0,
        bright: 0.6,
        ring: 11.0,
        palm: 0.22,
        mute: 350.0,
        ..strung(Some(Voicing::LOOSE), 1.0)
    },
};

/// Scooped: lows and highs, the mids out.
pub const SCOOPED: GuitarPreset = GuitarPreset {
    name: "scooped",
    kind: Kind::Chords,
    says: "lows and highs with the middle taken out: a hollow roar",
    patch: GuitarPatch {
        touch: 76.0,
        bright: 0.85,
        ring: 8.0,
        palm: 0.2,
        mute: 600.0,
        ..strung(Some(Voicing::SCOOPED), 1.0)
    },
};

pub const LEAD: GuitarPreset = GuitarPreset {
    name: "lead",
    kind: Kind::Lead,
    says: "a singing distorted guitar: long sustain and vibrato",
    patch: GuitarPatch {
        touch: 55.0,
        bright: 0.72,
        ring: 10.0,
        vibrato: (5.5, 0.35),
        glide: 0.05,
        // (Nearer the neck, on strings that have been played: warm, not shrill.)
        place: 0.12,
        wear: 4.0,
        ..strung(Some(Voicing::LEAD), 0.59)
    },
};

/// The same lead picked harder and brighter: black metal's tremolo lead.
/// ("lead" stays beside it because thall's lead, which was liked, draws
/// it.)
pub const PICKED_LEAD: GuitarPreset = GuitarPreset {
    name: "picked lead",
    says: "a sharper singing guitar, every stroke of the pick heard",
    patch: GuitarPatch {
        bright: 0.85,
        ..LEAD.patch
    },
    ..LEAD
};

/// The lead guitar: one string in the middle (a new note stops the last),
/// a hard note bent up into from under it, a vibrato that comes in as a
/// note is held: black metal's lead.
pub const LEAD_GUITAR: GuitarPreset = GuitarPreset {
    name: "lead guitar",
    says: "one singing string: hard notes scooped up into, vibrato as it holds",
    patch: GuitarPatch {
        bright: 0.8,
        vibrato: (5.5, 0.25),
        glide: 0.033,
        choke: true,
        scoop: true,
        single: true,
        // (The old row's: vibrato from a quarter second, full a third on.)
        vibrato_in: (0.25, 0.33),
        ..LEAD.patch
    },
    ..LEAD
};

/// Two clean takes, a few cents apart.
pub const CLEAN: GuitarPreset = GuitarPreset {
    name: "clean",
    kind: Kind::Lead,
    says: "an undistorted guitar, double-tracked a little apart, soft",
    patch: GuitarPatch {
        bright: 0.6,
        // (Between the two pickups, its strings losing their top as real
        // ones do.)
        place: 0.16,
        wear: 5.0,
        touch: 20.0,
        ring: 6.0,
        double: 9.0,
        vibrato: (5.0, 0.15),
        glide: 0.04,
        // (No amp after it: as loud raw as the rows through one.)
        ..strung(None, 1.8)
    },
};

/// A bass through a bass amp's clean channel (its low end kept: the
/// doom's floor), picked, as its pickup hears it: round played
/// softly, growling at 1.5 to 4 kHz played hard.
pub const BASSGTR: GuitarPreset = GuitarPreset {
    name: "bassgtr",
    kind: Kind::Bass,
    says: "a picked electric bass, full, its amp growling when dug in",
    patch: GuitarPatch {
        bright: 0.5,
        place: 0.14,
        // (Let go at once: thall's bass is heard by its clank.)
        slip: 0.0,
        // (As one real bass rings: its lows 7 dB a second, 53 at 2.5 kHz.)
        wear: 8.0,
        ring: 9.0,
        palm: 0.15,
        mute: 1200.0,
        ..strung(Some(Voicing::BASS), 0.86)
    },
};

pub const PRESETS: &[GuitarPreset] = &[
    GUITAR,
    THALL,
    EIGHT_STRING,
    BARITONE,
    DJENT,
    SLUDGE,
    SCOOPED,
    LEAD,
    PICKED_LEAD,
    LEAD_GUITAR,
    CLEAN,
    BASSGTR,
];

/// The leads as a player's hand plays them ([`GuitarPatch::hand`]): a little
/// slower and never twice the same.
pub const PLAYED: &[GuitarPreset] = &[
    by_hand(LEAD),
    by_hand(PICKED_LEAD),
    by_hand(LEAD_GUITAR),
    by_hand(CLEAN),
];

const fn by_hand(lead: GuitarPreset) -> GuitarPreset {
    let (hz, wide) = lead.patch.vibrato;
    GuitarPreset {
        patch: GuitarPatch {
            hand: 1.0,
            vibrato: (0.88 * hz, 1.2 * wide),
            ..lead.patch
        },
        ..lead
    }
}

/// The note a guitar is asked to play: a pitch (MIDI, fractional for
/// microtones) played with `touch`, legato or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub pitch: f32,
    pub touch: Touch,
    pub legato: bool,
}

impl Pick {
    /// A pitch picked (a downstroke), not legato.
    pub fn at(pitch: f32) -> Pick {
        Pick {
            pitch,
            touch: Touch::Picked,
            legato: false,
        }
    }

    pub fn touch(self, touch: Touch) -> Pick {
        Pick { touch, ..self }
    }

    pub fn legato(self) -> Pick {
        Pick {
            legato: true,
            ..self
        }
    }
}

/// The lowest note the guitars are strung for (Hz): their strings hold a
/// bend down from there.
const LOWEST: f32 = 28.0;
/// Frames a string keeps sounding after its note is let go (its hand's stop,
/// [`dsp::Guitar::release`]), at the highest rate a song is made at: what
/// the pool is sized over.
const TAIL: u32 = 24_000;

/// A guitar node: its patch (a catalogue row's, [`GuitarPreset::patch`], or
/// one written for a song), how it is strung, and its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guitar {
    pub patch: GuitarPatch,
    /// Its lowest open string (Hz): no written note is under it (one is
    /// refused at `build`), a harmonic too low to touch there goes to the
    /// string an octave under, and a fall can go some way under it.
    pub lowest: f32,
    /// Physical courses. `None` is a keyboard part without a fixed neck;
    /// tuning it chooses the standard bank unless given an explicit count.
    pub strings: Option<u16>,
    /// What its strings' noise and its player's timing are drawn from.
    pub seed: u32,
}

impl Guitar {
    pub fn with(patch: GuitarPatch) -> Guitar {
        Guitar {
            patch,
            lowest: LOWEST,
            strings: None,
            seed: 0x5EED,
        }
    }

    /// How many takes it plays at once: two where it is doubled, a side each;
    /// one is the same on both sides, to the bit.
    pub fn takes(&self) -> usize {
        if self.patch.double != 0.0 && !self.patch.single { 2 } else { 1 }
    }

    /// Strung with its lowest open string at MIDI note `lowest` (a drop
    /// tuning, a seven or eight-string: 30 is an eight-string's F#).
    pub fn tuned(self, lowest: f32) -> Guitar {
        Guitar {
            lowest: dsp::hz(lowest),
            strings: self.strings.or(Some(dsp::guitar::STRINGS as u16)),
            ..self
        }
    }

    /// With `n` strings (none: refused at `build`).
    pub fn strings(self, n: u16) -> Guitar {
        Guitar {
            strings: Some(n),
            ..self
        }
    }

    /// Can these simultaneous pitches (MIDI, any order) sound on distinct
    /// courses within 24 frets? This is a range check, not a guarantee of
    /// hand span. Repeated pitches are re-picks, not extra courses. Assign
    /// from low to high: taking the lowest feasible course cannot strand a
    /// higher pitch that could have used it. For score writers, off thread.
    pub fn can_play_chord(&self, pitches: &[f32]) -> bool {
        if pitches.iter().any(|p| !(0.0..=127.0).contains(p) || dsp::hz(*p) < self.lowest) {
            return false;
        }
        let mut notes = pitches.to_vec();
        notes.sort_unstable_by(f32::total_cmp);
        notes.dedup();
        if self.patch.single && notes.len() > 1 {
            return false;
        }
        let Some(strings) = self.strings.map(usize::from) else {
            return true;
        };
        let mut courses = (0..strings).map(|i| dsp::guitar::open_hz(self.lowest, strings, i));
        notes.into_iter().all(|note| {
            let hz = dsp::hz(note);
            courses.find(|open| hz <= 4.0001 * open).is_some_and(|open| hz >= 0.99999 * open)
        })
    }

    /// Whether it plays `pick` as written: it has strings, a patch of one
    /// course has no second take, and the note is on its strings (at or over its lowest).
    fn plays_as_written(&self, pick: &Pick) -> bool {
        let p = self.patch;
        let one_course = !p.single || p.double == 0.0;
        one_course && self.strings != Some(0) && dsp::hz(pick.pitch) >= self.lowest
    }

    pub fn seed(self, seed: u32) -> Guitar {
        Guitar { seed, ..self }
    }
}

/// Kinds of one electric guitar, a line each: where on `cab`, `mic`, `pickup`,
/// `age`, `hollow` and `tight` it stands (what is drawn is that or a little off
/// it). Each was found among some hundreds played and measured: first those a
/// listener would want (a riff's 140 to 340 Hz no more than 6 dB over its 340 to
/// 800, or it is wool; a lead's 2.2 to 3.6 kHz 10 dB and more under the whole, or
/// it squeaks), and of them the ones furthest apart.
macro_rules! kinds {
    ($($name:literal $cab:literal $mic:literal $pickup:literal $age:literal $hollow:literal $tight:literal;)*) => {
        Draw::Of(&[$(($name, &[
            ("cab", $cab - 0.08, $cab + 0.08),
            ("mic", $mic - 0.08, $mic + 0.08),
            ("pickup", $pickup - 0.08, $pickup + 0.08),
            ("age", $age - 0.08, $age + 0.08),
            ("hollow", $hollow - 0.08, $hollow + 0.08),
            ("tight", $tight - 0.08, $tight + 0.08),
        ])),*])
    };
}

const GUITARS: Draw = kinds! {
    "an old box, close, by the bridge"          -0.38  0.66 -0.54  0.04 -0.25  0.21;
    "a small box from its edge, all middle"      0.87 -0.75  0.10  0.20 -0.90  0.68;
    "a small box, loose"                         0.67 -0.03 -0.03  0.02 -0.46 -0.54;
    "close and dry"                              0.36  0.65 -0.37  0.37 -0.62  0.76;
    "old strings, tight"                         0.31 -0.26 -0.18  0.76 -0.06  0.74;
    "a big old box, all middle"                 -0.84 -0.43 -0.34  0.59 -0.76 -0.08;
};
/// (Baritone and djent.)
const DOWNTUNED: Draw = kinds! {
    "its own"                                    0.0   0.0   0.0   0.0   0.0   0.0;
    "a small box, old strings, tight"            0.64 -0.18  0.05  0.45  0.38  0.50;
    "a big old box, all middle"                 -0.81 -0.71  0.03  0.42 -0.90 -0.14;
    "a small box from its edge, all middle"      0.87 -0.75  0.10  0.20 -0.90  0.68;
    "a big old box, all middle, tight"          -0.78 -0.08 -0.07  0.15 -0.90  0.78;
    "a small box, old strings, loose"            0.86 -0.28  0.22  0.79 -0.78 -0.69;
    "close and dry"                              0.36  0.65 -0.37  0.37 -0.62  0.76;
};
/// (Eight string and scooped: with little middle of their own they are wool
/// before any other, so there is less to choose from.)
const DEEP: Draw = kinds! {
    "a small box, old strings, loose"            0.83 -0.12 -0.28  0.68 -0.85 -0.26;
    "a big old box, close and loose"            -0.87  0.50 -0.25  0.08 -0.76 -0.52;
    "close and dry"                              0.36  0.65 -0.37  0.37 -0.62  0.76;
    "a big box, close, all middle"              -0.58  0.37 -0.48  0.46 -0.90  0.68;
    "a small box by the bridge, tight"           0.89 -0.08 -0.58  0.63 -0.31  0.60;
    "a small box, close"                         0.63  0.60 -0.41  0.50 -0.57  0.15;
};
/// (Its mic is close already: no closer, or it squeaks.)
const THALLS: Draw = kinds! {
    "its own"                                    0.0  -0.08  0.0   0.0   0.0   0.0;
    "a big old box, all middle, tight"          -0.78 -0.44 -0.07  0.15 -0.90  0.78;
    "a small box from its edge, old strings"     0.84 -0.88 -0.12  0.57  0.51 -0.38;
    "a big old box, by the bridge"              -0.71 -0.85 -0.35  0.14 -0.53 -0.39;
    "a big old box, hollow"                     -0.82 -0.48 -0.29  0.52  0.59 -0.48;
    "a small box, by the neck, tight"            0.68 -0.61  0.55  0.50  0.44  0.66;
    "a small box, all middle, tight"             0.72 -0.08  0.35  0.18 -0.42  0.73;
};
const SLUDGES: Draw = kinds! {
    "its own"                                    0.0   0.0   0.0   0.0   0.0   0.0;
    "a small box, old strings, loose"            0.74 -0.37  0.11  0.65 -0.51 -0.34;
    "a small box from its edge, all middle"      0.87 -0.75  0.10  0.20 -0.90  0.68;
    "a big old box, close and loose"            -0.87  0.50 -0.10  0.11 -0.67 -0.49;
    "a big old box from its edge, all middle"   -0.88 -0.63  0.03  0.64 -0.90  0.12;
    "a small box, close, old strings"            0.82  0.69 -0.31  0.64 -0.71 -0.20;
};
/// (Counted from a lead that is all middle out of a small box already.)
const LEADS: &[Draw] = &[
    kinds! {
        "its own"                                0.0   0.0   0.0   0.0   0.0   0.0;
        "less middle, loose"                    -0.18 -0.42  0.19 -0.19  0.65 -0.71;
        "by the neck, hollow and loose"         -0.45 -0.25  0.90  0.40  0.82 -0.57;
        "from the cone's edge, tight"            0.08 -0.87  0.05 -0.12  0.08  0.75;
        "a bigger box from its edge"            -0.40 -0.90  0.65  0.38  0.54 -0.30;
        "old strings by the neck"               -0.01 -0.74  0.76  0.64  0.08 -0.25;
    },
    Word("drive", -3.0, 3.0),
];

/// A bass guitar's: who plays it, on what strings, into what. (Its box only gets
/// bigger: a small one has no bottom.)
const BASSES: Draw = Draw::Of(&[
    ("a pick on new strings, the amp torn", &[
        ("drive", 5.0, 8.0), ("cab", -0.2, 0.2), ("mic", 0.2, 0.5), ("pickup", -0.4, 0.0), ("age", -1.0, -0.6),
        ("pick-hardness", 0.3, 0.8), ("pick-place", -0.5, -0.1), ("hollow", 0.4, 0.8),
    ]),
    ("fingers on old strings, clean", &[
        ("drive", -8.0, -5.0), ("cab", -0.7, -0.4), ("mic", -0.6, -0.2), ("pickup", 0.4, 0.7), ("age", 0.3, 0.6),
        ("pick-hardness", -1.0, -0.7), ("pick-place", 0.4, 0.8), ("hollow", -0.2, 0.2),
    ]),
    ("fingers by the bridge, growling", &[
        ("drive", 4.0, 7.0), ("cab", -1.0, -0.7), ("mic", 0.5, 0.9), ("pickup", -0.4, -0.1), ("age", -0.3, 0.2),
        ("pick-hardness", -0.8, -0.5), ("pick-place", -0.6, -0.2), ("hollow", -0.4, 0.0),
    ]),
    ("a pick on new strings, clean", &[
        ("drive", -9.0, -5.0), ("cab", 0.0, 0.3), ("mic", -0.2, 0.2), ("pickup", 0.2, 0.6), ("age", -1.0, -0.7),
        ("pick-hardness", 0.3, 0.8), ("pick-place", 0.2, 0.5), ("hollow", 0.4, 0.8),
    ]),
    ("a pick on old strings, a big box pushed hard", &[
        ("drive", 6.0, 10.0), ("cab", -1.0, -0.7), ("mic", -1.0, -0.6), ("pickup", 0.5, 1.0), ("age", 0.4, 0.8),
        ("pick-hardness", 0.0, 0.4), ("pick-place", 0.0, 0.4), ("hollow", 0.2, 0.6),
    ]),
    ("a pick by the bridge, all middle", &[
        ("drive", 1.0, 4.0), ("cab", 0.1, 0.3), ("mic", -1.0, -0.7), ("pickup", -0.4, -0.1), ("age", 0.4, 0.7),
        ("pick-hardness", 0.6, 1.0), ("pick-place", -1.0, -0.6), ("hollow", -0.8, -0.5),
    ]),
]);

/// With no amp it is all in the hands, the strings and the pickup. (No hard pick
/// by the bridge: it is spiky.)
const CLEANS: Draw = Draw::Of(&[
    ("its own", &[
        ("bright", -0.05, 0.05), ("pickup", -0.05, 0.1), ("age", -0.05, 0.1), ("pick-hardness", -0.1, 0.05), ("pick-place", -0.05, 0.1),
    ]),
    ("felt on old strings, by the neck", &[
        ("bright", -0.2, -0.1), ("pickup", 0.4, 0.6), ("age", 0.4, 0.7), ("pick-hardness", -0.8, -0.5), ("pick-place", 0.0, 0.2),
    ]),
    ("fingers halfway along, dark", &[
        ("bright", -0.25, -0.2), ("pickup", 0.55, 0.75), ("age", 0.4, 0.55), ("pick-hardness", -0.6, -0.4), ("pick-place", 0.85, 1.0),
    ]),
    ("fingers on new strings", &[
        ("bright", 0.0, 0.05), ("pickup", -0.2, -0.1), ("age", -0.5, -0.4), ("pick-hardness", -0.85, -0.7), ("pick-place", -0.25, -0.1),
    ]),
    ("a pick over the neck", &[
        ("bright", 0.05, 0.1), ("pickup", 0.45, 0.65), ("age", 0.5, 0.65), ("pick-hardness", 0.05, 0.2), ("pick-place", 0.45, 0.65),
    ]),
    ("fingers over the neck, heard by the bridge", &[
        ("bright", -0.12, -0.04), ("pickup", -0.55, -0.45), ("age", -0.4, -0.3), ("pick-hardness", -0.55, -0.4), ("pick-place", 0.75, 0.9),
    ]),
]);

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    ("guitar", &[GUITARS, Word("drive", -6.0, 6.0)]),
    ("thall", &[THALLS]),
    ("eight string", &[DEEP]),
    ("baritone", &[DOWNTUNED]),
    ("djent", &[DOWNTUNED]),
    ("sludge", &[SLUDGES]),
    ("scooped", &[DEEP]),
    ("lead", LEADS),
    ("picked lead", LEADS),
    ("lead guitar", LEADS),
    ("clean", &[CLEANS]),
    ("bassgtr", &[BASSES]),
];

crate::song::kind!(Guitar {
    hit: Pick,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        BRIGHT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
        RING: Ratio = Block(0.1, 4.0, 1.0) [Decay] as "ring",
        PALM: Ratio = Held(-1.0, 1.0, -1.0) [Timbre, Decay] as "palm"
            own 0.0 "a short note is muted, a long one is not":
            "how much of the palm lies on the strings: 0 none, 1 all its weight",
        PICK_PLACE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "pick-place":
            "where the pick strikes: -1 by the bridge, thin, 0 its own, 1 over the neck, round",
        PICK_HARDNESS: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "pick-hardness":
            "how hard the pick is: -1 felt, 0 its own, 1 metal",
        SLIDE: Seconds = Strike(-1.0, 2.0, -1.0) [Pitch] as "slide" own 0.0 "every note is picked",
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        FEEDBACK: Ratio = Held(0.0, 1.0, 0.0) [Drive] as "feedback":
            "how near the amp the strings are: 0 none of it gets back, 1 they sing on by themselves",
        DRIVE: Db = Block(-24.0, 12.0, 0.0) [Drive] as "drive",
        HOLLOW: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "hollow":
            "how much of the middle its amp takes out: -1 all middle, 0 its own, 1 hollow",
        TIGHT: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "tight":
            "its low end: -1 loose and slow, 0 its own, 1 hard and dry",
        CAB: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "cab":
            "the box its speaker is in: -1 big, old and low, 0 its own, 1 small and hard",
        MIC: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "mic":
            "where the speaker is heard from: -1 off its edge, dark, 0 its own, 1 close on its centre",
        PICKUP: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "pickup":
            "where the pickup sits: -1 by the bridge, thin, 0 its own, 1 by the neck, round",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
    },
    shape: |g| Shape {
        audio_out: 2,
        latency: g.patch.voicing.map_or(0, |_| <dsp::Rig as dsp::Part>::LATENCY as u32),
        tail: TAIL,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |g, prep| GuitarNode::new(g, prep),
    playable: |p| p.pitch.is_finite() && (0.0..=127.0).contains(&p.pitch),
    plays: |g, p| g.plays_as_written(p),
});

struct GuitarNode {
    guitar: dsp::Guitar,
    /// The guitar as made: what a reset puts it back to.
    made: dsp::Guitar,
    /// An amp and cab a take; none for a clean guitar.
    amps: Vec<dsp::Rig>,
    /// What the page has turned: the guitar's words, then its amp's.
    voiced: [f32; 4],
    amped: [f32; 5],
    voicing: Option<Voicing>,
    /// Which strings' values move within a stretch without events.
    moves: Vec<bool>,
    out: Outs<2>,
}

/// What is done to string `k` for its note `owner`, `i` frames into the slice.
/// Whether it stands still all through the slice.
fn hands(cx: &Run<'_>, guitar: &mut dsp::Guitar, k: usize, owner: u64, i: usize) -> bool {
    let occ = Occurrence(owner);
    let mut still = true;
    let mut held = |v: Value<'_>| {
        still &= matches!(v, Value::One(Plain::Static(_)));
        v.at(i)
    };
    let pitch = held(cx.note_value(occ, Guitar::PITCH));
    let level = gain(held(cx.note_value(occ, Guitar::GAIN)));
    let palm = held(cx.note_value(occ, Guitar::PALM));
    let vibrato = held(cx.note_value(occ, Guitar::VIBRATO));
    let feedback = held(cx.note_value(occ, Guitar::FEEDBACK));
    guitar.express_string(k, pitch, level);
    guitar.handle_string(k, palm, vibrato, feedback);
    still
}

/// What a guitar's own words are when nothing is said: bright, ring, pickup, age.
const OWN: [f32; 4] = [0.0, 1.0, 0.0, 0.0];

impl GuitarNode {
    /// Its amps set as `words` say ([`Voicing::turned`]).
    fn amp(&mut self, words: [f32; 5]) {
        self.amped = words;
        let [drive, words @ ..] = words;
        if let Some(v) = self.voicing {
            let values = v.turned(words, drive);
            self.amps.iter_mut().for_each(|a| a.set(&values));
        }
    }

    fn new(g: &Guitar, prep: Prepare) -> GuitarNode {
        let rate = prep.rate as f32;
        // (As many strings as it is given; none given, the song's pool, all
        // of it: then the written notes never steal.)
        let strings = match g.strings {
            Some(n) => usize::from(n),
            None => prep.pool.max(1),
        };
        let guitar = dsp::Guitar::for_node(rate, g.patch, g.lowest, g.seed, strings);
        let guitar = if g.strings.is_none() { guitar.as_keys() } else { guitar };
        GuitarNode {
            made: guitar.clone(),
            amps: g.patch.voicing.map_or(Vec::new(), |v| vec![dsp::guitar::rig(rate, v); g.takes()]),
            moves: vec![false; guitar.strings_total()],
            guitar,
            voiced: OWN,
            amped: [0.0; 5],
            voicing: g.patch.voicing,
            out: Outs::new(),
        }
    }
}

impl Node for GuitarNode {
    fn reset(&mut self) {
        self.guitar.restore(&self.made);
        self.amps.iter_mut().for_each(dsp::Part::reset);
        self.voiced = OWN;
        self.amp([0.0; 5]);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let voiced = [Guitar::BRIGHT, Guitar::RING, Guitar::PICKUP, Guitar::AGE]
            .map(|port| cx.value(port).at(0));
        if voiced.map(f32::to_bits) != self.voiced.map(f32::to_bits) {
            self.voiced = voiced;
            let [bright, ring, set_up @ ..] = voiced;
            self.guitar.voice(bright, ring);
            self.guitar.set_up(set_up);
        }
        let drive = cx.value(Guitar::DRIVE).at(0);
        let [hollow, tight, cab, mic] = [Guitar::HOLLOW, Guitar::TIGHT, Guitar::CAB, Guitar::MIC]
            .map(|port| cx.value(port).at(0));
        let amped = [drive, hollow, tight, cab, mic];
        if amped.map(f32::to_bits) != self.amped.map(f32::to_bits) {
            self.amp(amped);
        }
        self.guitar.drive(gain(drive));
        let GuitarNode {
            guitar, amps, out, moves, ..
        } = self;
        steps(cx, |step| match step {
            Step::Frames(a, b) => {
                // (Each string its owner's values: the strings are the one
                // table of who holds what, and between two events nobody
                // takes one. What stands still is said once.)
                let mut any = false;
                for (k, moves) in moves.iter_mut().enumerate() {
                    *moves = guitar
                        .held_by(k)
                        .is_some_and(|owner| !hands(cx, guitar, k, owner, a));
                    any |= *moves;
                }
                for i in a..b {
                    if any {
                        for (k, _) in moves.iter().enumerate().filter(|m| *m.1) {
                            if let Some(owner) = guitar.held_by(k) {
                                hands(cx, guitar, k, owner, i);
                            }
                        }
                    }
                    let [l, r] = match (amps.as_mut_slice(), guitar.run_takes()) {
                        ([one], [l, _]) => [one.run(l); 2],
                        ([a, b], [l, r]) => [a.run(l), b.run(r)],
                        (_, dry) => dry,
                    };
                    out.put(0, i, l);
                    out.put(1, i, r);
                }
            }
            Step::Event(e) => match e.what {
                What::On {
                    hit,
                    velocity,
                    span,
                    elapsed,
                } => {
                    let Some(p) = cx.hit::<Pick>(hit) else {
                        return;
                    };
                    let span = if span == 0 { u64::MAX / 4 } else { span };
                    let hz = dsp::hz(p.pitch);
                    guitar.hold_pick(dsp::guitar::Pick {
                        place: cx.note_value(e.occ, Guitar::PICK_PLACE).at(e.at as usize),
                        hardness: cx.note_value(e.occ, Guitar::PICK_HARDNESS).at(e.at as usize),
                        slide: cx.note_value(e.occ, Guitar::SLIDE).at(e.at as usize),
                    });
                    // (A late entry, after a seek, enters as the note is by
                    // now: no onset played again.)
                    guitar.start(e.occ.0, p.touch, (hz, velocity), span, p.legato, elapsed);
                }
                What::Off => {
                    guitar.release(e.occ.0);
                }
                What::Onset { .. } => {}
            },
        });
        for _ in 0..self.guitar.steals() {
            cx.steal();
        }
        self.out.send(cx);
        if self.guitar.quiet() && self.amps.iter().all(dsp::Part::quiet) {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

#[test]
fn a_cluster_has_to_fit_on_distinct_courses() {
    for n in [6, 7, 8] {
        let g = Guitar::with(THALL.patch).strings(n).tuned(30.0);
        assert!(!g.can_play_chord(&[30.0, 31.0]));
        assert!(!g.can_play_chord(&[30.0, 37.0, 42.0, 43.0]));
        assert!(g.can_play_chord(&[35.0, 34.0]));
        assert!(g.can_play_chord(&[42.0, 37.0, 31.0]));
        assert!(g.can_play_chord(&[30.0, 37.0, 43.0]));
    }
}
