//! The six moods, in one table: what a beat of each is played on, how
//! fast, in which mode, over which chords, and through what room. The
//! writer ([`super::beat`]) is the same for all six.

use super::harmony::{Chord, HARMONIC_MINOR, NATURAL_MINOR, PHRYGIAN, Pcs};
use super::hook::Shape;
use crate::tower::Scale;
use crate::tower::genre::Sound;
use instruments::Played;
use instruments::node::{band, blown, pad, struck, sung};

/// The scale a hook is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Phrygian,
    Harmonic,
    Natural,
}

impl Mode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Mode::Phrygian => "phrygian",
            Mode::Harmonic => "harmonic minor",
            Mode::Natural => "minor",
        }
    }

    /// Its classes over `key`.
    pub(super) fn scale(self, key: i32) -> Pcs {
        match self {
            Mode::Phrygian => Pcs::of(key, &PHRYGIAN),
            Mode::Harmonic => Pcs::of(key, &HARMONIC_MINOR),
            Mode::Natural => Pcs::of(key, &NATURAL_MINOR),
        }
    }

    /// What a chart calls it.
    pub(super) fn charted(self) -> Scale {
        match self {
            Mode::Phrygian => Scale::Phrygian,
            Mode::Harmonic => Scale::HarmonicMinor,
            Mode::Natural => Scale::Aeolian,
        }
    }

    /// Where its hook's semitone lean comes home, in semitones over the
    /// tonic: the Phrygian flat second falls to the tonic, a minor key's
    /// flat sixth to its fifth. The lean itself is a semitone over it.
    pub(super) fn home(self) -> i32 {
        match self {
            Mode::Phrygian => 0,
            Mode::Harmonic | Mode::Natural => 7,
        }
    }
}

/// What a chord of a progression is, over its root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Colour {
    Min,
    Maj,
    M7,
    M9,
    Maj7,
    /// `maj7#11`.
    Lydian,
    Sus2,
    Sus4,
    /// The Phrygian flat second of the key, whatever the step's root.
    Flat2,
    /// Harmonic minor's dominant seventh of the key, likewise.
    V7,
}

/// One bar of a progression: semitones from the tonic to its root, and
/// its colour.
pub(super) type Step = (i32, Colour);

/// The chord of `step` in `key`.
pub(super) fn chord((over, colour): Step, key: i32) -> Chord {
    let root = key + over;
    match colour {
        Colour::Min => Chord::of(root, &[0, 3, 7]),
        Colour::Maj => Chord::of(root, &[0, 4, 7]),
        Colour::M7 => Chord::of(root, &[0, 3, 7, 10]),
        Colour::M9 => Chord::of(root, &[0, 3, 7, 10, 2]),
        Colour::Maj7 => Chord::of(root, &[0, 4, 7, 11]),
        Colour::Lydian => Chord::of(root, &[0, 4, 7, 11, 6]),
        Colour::Sus2 => Chord::of(root, &[0, 2, 7]),
        Colour::Sus4 => Chord::of(root, &[0, 5, 7]),
        Colour::Flat2 => Chord::of(key + 1, &[0, 4, 7, 11]),
        Colour::V7 => Chord::of(key + 7, &[0, 4, 7, 10]),
    }
}

/// An instrument and whether its notes are played short.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cast {
    pub sound: Sound,
    pub short: bool,
}

const fn cast(sound: Sound) -> Cast {
    Cast {
        sound,
        short: false,
    }
}

const fn short(sound: Sound) -> Cast {
    Cast { sound, short: true }
}

/// One mood: a row of the table.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mood {
    pub name: &'static str,
    pub bpm: (f32, f32),
    pub modes: &'static [Mode],
    /// Its progressions, of four bars or of eight.
    pub turns: &'static [&'static [Step]],
    /// Who may play the hook, and who may answer it at a phrase's end.
    pub lead: &'static [Cast],
    pub reply: &'static [Cast],
    /// The chords under them: held a bar, or stabbed.
    pub bed: Sound,
    pub stabs: bool,
    /// A second hand on the chords, rolled at the bar line.
    pub comp: Option<Sound>,
    /// The shapes its hook may take (one named twice is drawn twice as
    /// often).
    pub hooks: &'static [Shape],
    /// How much of the hook is sent to the echo (0..1), and the room's
    /// seconds.
    pub echo: f32,
    pub room: f32,
    /// The MIDI note the hook is written around.
    pub centre: i32,
    /// How much of a hook note's written length is sounded, and whether
    /// it is doubled an octave up.
    pub gate: f32,
    pub octaves: bool,
}

use Colour::{Flat2, Lydian, M7, M9, Maj, Maj7, Min, Sus2, Sus4, V7};

pub(super) const MOODS: [Mood; 6] = [
    Mood {
        name: "haunted",
        bpm: (134.0, 144.0),
        modes: &[Mode::Phrygian, Mode::Harmonic],
        turns: &[
            &[(0, M9), (1, Flat2), (0, M9), (7, V7)],
            &[(0, M9), (8, Lydian), (1, Flat2), (7, V7)],
            &[
                (0, M9),
                (0, M9),
                (8, Lydian),
                (8, Lydian),
                (5, M9),
                (5, M9),
                (1, Flat2),
                (7, V7),
            ],
        ],
        lead: &[cast(Sound::Grand)],
        reply: &[
            cast(Sound::Bars(&struck::MUSIC_BOX)),
            cast(Sound::Bars(&struck::GLOCKENSPIEL)),
        ],
        bed: Sound::Cloud(&pad::DARK),
        stabs: false,
        comp: None,
        hooks: &[Shape::Lean, Shape::Lean, Shape::Arp, Shape::Bell],
        echo: 0.22,
        room: 2.6,
        centre: 72,
        gate: 1.0,
        octaves: false,
    },
    Mood {
        name: "plugg",
        bpm: (136.0, 148.0),
        modes: &[Mode::Natural],
        turns: &[
            &[(8, Lydian), (7, M7), (0, M9), (0, M9)],
            &[(0, M9), (8, Lydian), (3, Maj7), (10, Sus2)],
            &[
                (8, Lydian),
                (8, Lydian),
                (0, M9),
                (0, M9),
                (5, M9),
                (5, M9),
                (3, Maj7),
                (7, V7),
            ],
        ],
        lead: &[
            cast(Sound::Bars(&struck::EPIANO)),
            cast(Sound::Bars(&struck::VIBES)),
            cast(Sound::Pluck),
        ],
        reply: &[cast(Sound::Bars(&struck::MUSIC_BOX))],
        bed: Sound::Cloud(&pad::AIR_PADS),
        stabs: false,
        comp: Some(Sound::Bars(&struck::EPIANO)),
        hooks: &[Shape::Arp, Shape::Bell, Shape::Lean],
        echo: 0.28,
        room: 1.8,
        centre: 74,
        gate: 1.0,
        octaves: false,
    },
    Mood {
        name: "rage",
        bpm: (146.0, 158.0),
        modes: &[Mode::Natural, Mode::Phrygian],
        turns: &[
            &[(0, Min), (0, M7), (8, Maj7), (10, Sus4)],
            &[(0, M9), (3, Maj7), (8, Lydian), (7, V7)],
        ],
        lead: &[cast(Sound::SawLead), cast(Sound::Tone(band::SAW_LEAD))],
        reply: &[cast(Sound::SawLead), cast(Sound::Tone(band::SAW_PLUCK))],
        bed: Sound::SawPad,
        stabs: true,
        comp: None,
        hooks: &[Shape::Arp, Shape::Lean, Shape::Chant],
        echo: 0.12,
        room: 1.0,
        centre: 69,
        gate: 0.6,
        octaves: true,
    },
    Mood {
        name: "noir",
        bpm: (126.0, 138.0),
        modes: &[Mode::Phrygian, Mode::Harmonic],
        turns: &[
            &[(0, M9), (10, Maj), (8, Maj7), (7, V7)],
            &[(0, M9), (1, Flat2), (0, M9), (7, V7)],
            &[
                (0, M9),
                (0, M9),
                (10, Maj),
                (10, Maj),
                (8, Lydian),
                (8, Lydian),
                (1, Flat2),
                (7, V7),
            ],
        ],
        lead: &[
            cast(Sound::Nylon),
            cast(Sound::Lute(struck::OUD)),
            cast(Sound::Koto),
        ],
        reply: &[
            cast(Sound::Hand(Played::Kora)),
            cast(Sound::Lute(struck::KANUN)),
        ],
        bed: Sound::Cloud(&pad::DARK),
        stabs: false,
        comp: None,
        hooks: &[Shape::Lean, Shape::Arp],
        echo: 0.2,
        room: 2.0,
        centre: 67,
        gate: 1.0,
        octaves: false,
    },
    Mood {
        name: "sacred",
        bpm: (118.0, 132.0),
        modes: &[Mode::Natural, Mode::Harmonic],
        turns: &[
            &[(0, M9), (5, M9), (8, Maj7), (7, V7)],
            &[(0, M9), (8, Lydian), (5, M7), (7, V7)],
            &[
                (0, M9),
                (0, M9),
                (5, M9),
                (5, M9),
                (8, Lydian),
                (8, Lydian),
                (7, V7),
                (7, V7),
            ],
        ],
        lead: &[cast(Sound::Choir(&sung::DARK_CHOIR))],
        reply: &[short(Sound::Violin), short(Sound::Viola)],
        bed: Sound::Choir(&sung::CHOIR_PADS),
        stabs: false,
        comp: None,
        hooks: &[Shape::Chant, Shape::Chant, Shape::Lean],
        echo: 0.15,
        room: 4.5,
        centre: 67,
        gate: 1.0,
        octaves: false,
    },
    Mood {
        name: "cloud",
        bpm: (128.0, 140.0),
        modes: &[Mode::Natural, Mode::Phrygian],
        turns: &[
            &[(0, M9), (3, Maj7), (8, Lydian), (10, Sus2)],
            &[(8, Lydian), (0, M9), (5, M9), (0, M9)],
            &[
                (0, M9),
                (0, M9),
                (8, Lydian),
                (8, Lydian),
                (3, Maj7),
                (3, Maj7),
                (5, M9),
                (1, Flat2),
            ],
        ],
        lead: &[
            cast(Sound::Wood(blown::FLUTE)),
            cast(Sound::Hand(Played::Shakuhachi)),
            cast(Sound::Wood(blown::BANSURI)),
        ],
        reply: &[cast(Sound::Bars(&struck::MUSIC_BOX))],
        bed: Sound::Cloud(&pad::DARK),
        stabs: false,
        comp: None,
        hooks: &[Shape::Chant, Shape::Lean, Shape::Bell, Shape::Arp],
        echo: 0.3,
        room: 3.0,
        centre: 74,
        gate: 1.0,
        octaves: false,
    },
];
