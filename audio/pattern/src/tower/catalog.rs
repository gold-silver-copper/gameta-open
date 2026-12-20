//! Seven sets of choices, not seven composers. Masks read right to left:
//! the low bit strikes the downbeat. Each pair is a call and an answer.
use super::genre::{
    BandSpec, Feel, Figure::*, FormSpec, GenreSpec, HarmonySpec, Palette, PartSpec, Pulse,
    RhythmSpec, SectionSpec, Shape::*, Sound::*, VoiceSpec,
};
use super::tape::{ChopSpec, TapePlayer, breakcore_chopped};
use super::{
    Band, KitPlayer, ListedPlayer, PadPlayer, RoleMask, Scale::*, electric, electronic, plain_desk,
};
use crate::score::{
    Role::{self, *},
    Strip,
};
use fx::desk::Track;
use instruments::{
    Kind::*,
    node::{
        self,
        Drum::{self, *},
        band, bowed, guitar, kit, pad, struck, sung, wobble,
    },
};

const FULL: RoleMask = RoleMask::ALL;
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const TRIO: RoleMask = RoleMask::NONE.with(Bass).with(Lead).with(Chords);
const RIFF: RoleMask = RoleMask::NONE.with(Bass).with(Drums).with(Chords);
const TIME: f32 = crate::settings::Length::USUAL as f32;
const SPACE: &[(Role, f32)] = &[(Open, 0.35), (Quiet, 0.42), (Lift, 0.7), (Close, 0.45)];
const MARCH: &[(Role, f32)] = &[(Open, 0.6), (Quiet, 0.55), (Lift, 0.85), (Close, 0.5)];
const fn section(
    name: &'static str,
    role: Role,
    bars: u16,
    energy: f32,
    active: RoleMask,
) -> SectionSpec {
    SectionSpec {
        name,
        role,
        bars,
        energy,
        active,
    }
}
const fn lane(drum: Drum, call: u32, answer: u32, velocity: f32) -> Pulse {
    Pulse {
        drum,
        masks: [call, answer],
        velocity,
    }
}
const ROOT: PartSpec = PartSpec {
    figure: Root,
    range: (26, 49),
    masks: [0x1111, 0x1151],
    density: 1.0,
    octave: 0.08,
    short: 0.0,
    accent: 0.42,
    joined: 0.2,
    glide: 0.0,
};
const KEYS: PartSpec = PartSpec {
    figure: Stack,
    range: (46, 69),
    masks: [0x0101, 0x0141],
    density: 0.85,
    short: 0.18,
    joined: 0.0,
    octave: 0.0,
    ..ROOT
};
const THEME: PartSpec = PartSpec {
    figure: Motif,
    range: (61, 84),
    density: 0.89,
    joined: 0.48,
    accent: 0.3,
    ..ROOT
};
const HELD: PartSpec = PartSpec {
    figure: Sustain,
    range: (48, 71),
    octave: 0.0,
    joined: 0.0,
    ..ROOT
};
const SPARK: PartSpec = PartSpec {
    figure: Arpeggio,
    range: (68, 91),
    masks: [0x0440, 0x4004],
    density: 0.58,
    short: 0.42,
    joined: 0.0,
    ..ROOT
};

// Drums and the low chair define each family. A bowed answer, a
// struck counterline or a different bed changes the rest of the band.
const MACHINE: Palette = Palette {
    name: "machine",
    drums: &[Kit(kit::TR808), Kit(kit::TR909)],
    bass: &[Tone(band::SUB_808), Tone(band::REESE), Acid],
    chords: &[Grand, Bars(&struck::EPIANO), Tone(band::HARPSICHORD)],
    lead: &[Pluck, Acid, SawLead, Violin],
    pad: &[Cloud(&pad::WARM), SawPad, Choir(&sung::CHOIR_PADS)],
    colour: &[Bars(&struck::MUSIC_BOX), Bars(&struck::BELL), Koto, Sitar],
};
const SUBS: Palette = Palette {
    name: "sub pressure",
    drums: &[Kit(kit::TR909), Kit(kit::TR808)],
    bass: &[Wub(&wobble::GROWL), Wub(&wobble::WOBBLE)],
    chords: &[
        Wub(&wobble::GROWL),
        Bars(&struck::EPIANO),
        Tone(band::CLEAN_KEYS),
    ],
    lead: &[SawLead, Acid, Pluck, Tone(band::SQUARE_LEAD)],
    pad: &[Cloud(&pad::DARK), SawPad, Choir(&sung::DUB_VOCAL)],
    colour: &[Koto, Bars(&struck::VIBES), Sitar, Tone(band::SAW_PLUCK)],
};
const HEAVY: Palette = Palette {
    name: "low strings",
    drums: &[Kit(kit::TIGHT), Kit(kit::STAGE)],
    bass: &[
        Guitar(&guitar::BASSGTR),
        Tone(band::PICKED_BASS),
        Tone(band::REESE),
    ],
    chords: &[
        Guitar(&guitar::THALL),
        Guitar(&guitar::DJENT),
        Guitar(&guitar::SLUDGE),
    ],
    lead: &[
        Guitar(&guitar::LEAD),
        Guitar(&guitar::PICKED_LEAD),
        Cello,
        Viola,
    ],
    pad: &[Cloud(&pad::DARK), PipePad, Choir(&sung::DARK_CHOIR)],
    colour: &[
        Bars(&struck::BELL),
        Lute(struck::OUD),
        Bars(&struck::MARIMBA),
        Koto,
    ],
};
const KEYS_AND_STRINGS: Palette = Palette {
    name: "keys and strings",
    drums: &[Kit(kit::STAGE), Kit(kit::TIGHT)],
    bass: &[Upright, Tone(band::PICKED_BASS), Cello],
    chords: &[Tone(band::HARPSICHORD), Grand, Pipes],
    lead: &[Violin, Viola, Lute(struck::OUD), Tone(band::HARPSICHORD)],
    pad: &[PipePad, Choir(&sung::CHOIR_PADS), Cloud(&pad::WARM)],
    colour: &[
        Bars(&struck::GLOCKENSPIEL),
        Lute(struck::KANUN),
        Bars(&struck::MARIMBA),
        Koto,
    ],
};
const CUT_UP: Palette = Palette {
    name: "cut reel",
    drums: &[
        Reel(kit::TIGHT, CUTS),
        Reel(
            kit::STAGE,
            ChopSpec {
                density: 0.87,
                stutter_rate: 0.6,
                ..CUTS
            },
        ),
    ],
    bass: &[Tone(band::REESE), Wub(&wobble::GROWL), Acid],
    chords: &[Wub(&wobble::GROWL), Wheels, Grand, Guitar(&guitar::SCOOPED)],
    lead: &[SawLead, Violin, Pluck, Tone(band::SAW_LEAD)],
    ..MACHINE
};

pub const TRAP: GenreSpec = GenreSpec {
    name: "trap",
    form: FormSpec {
        tempo: (130.0, 160.0),
        key: (3, 10),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 4, 0.3, AIR),
            section("verse", Hard, 16, 0.84, FULL),
            section("hook", Hard, 8, 0.96, RIFF.with(Colour)),
            section("breakdown", Quiet, 8, 0.42, AIR.with(Drums)),
            section("pickup", Lift, 2, 0.78, FULL),
            section("return", Hard, 16, 1.0, FULL),
            section("outro", Close, 4, 0.35, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian],
        rows: &[[0, 0, 5, 6], [0, 2, 5, 4], [0, 1, 0, 6]],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x0441, 0x2041, 0.98),
            lane(Clap, 0x0100, 0x0100, 0.83),
            lane(Hat, 0x5555, 0x5d55, 0.62),
            lane(OpenHat, 0, 0x0400, 0.57),
            lane(Cowbell, 0x0400, 0x0040, 0.43),
        ],
        roll: 0.48,
        roll_rate: 12,
        fill: 0.4,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0441, 0x2041],
            glide: 0.38,
            octave: 0.17,
            ..ROOT
        },
        chords: PartSpec {
            density: 0.58,
            masks: [1, 0x0041],
            ..KEYS
        },
        lead: PartSpec {
            density: 0.45,
            ..THEME
        },
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 6, 8, 8],
        riser: true,
    },
    band: BandSpec {
        palette: MACHINE,
        players: bells,
        decay: 1.55,
        drive: 0.24,
    },
};

pub const DUBSTEP: GenreSpec = GenreSpec {
    name: "dubstep",
    form: FormSpec {
        tempo: (138.0, 150.0),
        key: (2, 7),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 8, 0.35, AIR.with(Drums)),
            section("build", Lift, 8, 0.82, FULL),
            section("gap", Gap, 1, 0.0, RoleMask::NONE),
            section("drop", Hard, 24, 0.94, FULL),
            section("breakdown", Quiet, 12, 0.43, AIR),
            section("build", Lift, 8, 0.86, FULL),
            section("gap", Gap, 1, 0.0, RoleMask::NONE),
            section("drop", Hard, 24, 1.0, FULL),
            section("outro", Close, 8, 0.37, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian],
        rows: &[[0, 5, 3, 0], [0, 0, 6, 5]],
        shapes: &[Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 2,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x401, 0x481, 1.0),
            lane(Hat, 0x5555, 0x1555, 0.6),
            lane(OpenHat, 0, 0x4000, 0.64),
            lane(Crash, 1, 0, 0.77),
        ],
        roll: 0.08,
        roll_rate: 8,
        fill: 0.9,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x1101, 0x4511],
            range: (24, 47),
            joined: 0.82,
            glide: 0.26,
            octave: 0.2,
            ..ROOT
        },
        chords: PartSpec {
            figure: Stack,
            range: (43, 66),
            masks: [0x0440, 0x4044],
            short: 0.23,
            density: 0.82,
            glide: 0.08,
            joined: 0.25,
            ..ROOT
        },
        lead: THEME,
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 4, 8, 8],
        riser: true,
    },
    band: BandSpec {
        palette: SUBS,
        players: electronic,
        decay: 3.5,
        drive: 0.36,
    },
};

const CHUG: PartSpec = PartSpec {
    masks: [0x498b, 0x9165],
    short: 0.88,
    accent: 0.67,
    octave: 0.0,
    joined: 0.0,
    ..ROOT
};
pub const THALL: GenreSpec = GenreSpec {
    name: "thall",
    form: FormSpec {
        tempo: (85.0, 135.0),
        key: (3, 7),
        target_secs: TIME,
        sections: &[
            section("pickup", Open, 2, 0.55, RIFF),
            section("riff", Hard, 8, 0.95, RIFF.with(Lead)),
            section("void", Quiet, 4, 0.35, AIR),
            section("climb", Lift, 2, 0.76, FULL),
            section("breakdown", Hard, 8, 1.0, FULL),
            section("riff", Hard, 8, 0.95, RIFF),
            section("end", Close, 2, 0.55, TRIO),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Phrygian, Locrian, Chromatic],
        rows: &[[0, 0, 1, 0], [0, 1, 0, 3]],
        shapes: &[Semitones(&[0, 7]), Semitones(&[0, 1])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        groove: &[
            lane(Kick, 0x498b, 0x9165, 1.0),
            lane(China, 0x0111, 0x0101, 0.78),
            lane(Ghost, 0x40, 0x2000, 0.45),
            lane(FloorTom, 0, 0x4000, 0.71),
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.74,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: CHUG,
        chords: PartSpec {
            figure: Stack,
            range: (27, 50),
            glide: 0.09,
            ..CHUG
        },
        lead: PartSpec {
            density: 0.38,
            glide: 0.45,
            range: (68, 91),
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.2,
            ..SPARK
        },
        lengths: &[3, 4, 6, 8],
        riser: true,
    },
    band: BandSpec {
        palette: HEAVY,
        players: electric,
        decay: 1.15,
        drive: 0.33,
    },
};

fn bells() -> Band {
    let keys = |role, name| ListedPlayer {
        role,
        name,
        recipe: node::Grand::new(),
        pitch: None,
    };
    Band::with_desk("bells and sub", plain_desk())
        .seat(
            KitPlayer::new(kit::TR808, 1),
            Strip::plain(Track {
                level: -4.0,
                ..Track::LOW
            }),
        )
        .seat(
            ListedPlayer {
                role: Bass,
                name: "808",
                recipe: node::Band::new(band::SUB_808),
                pitch: Some(node::Band::PITCH),
            },
            Strip::plain(Track {
                level: -3.0,
                ..Track::LOW
            }),
        )
        .seat(
            keys(Chords, "piano"),
            Strip::plain(Track {
                level: -6.0,
                room: Some(-14.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            keys(Lead, "keys"),
            Strip::plain(Track {
                level: -5.0,
                room: Some(-12.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "pad",
                setting: pad::WARM.pad,
            },
            Strip::plain(Track {
                level: -10.0,
                room: Some(-10.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            ListedPlayer {
                role: Colour,
                name: "music box",
                recipe: node::Bars::new(struck::MUSIC_BOX),
                pitch: None,
            },
            Strip::plain(Track {
                level: -9.0,
                room: Some(-11.0),
                ..Track::PLAIN
            }),
        )
}

// Older colours share a keyboard, a drum room and a high bell. Either
// continuous strings or a square lead can sit over the harpsichord.
fn chamber() -> Band {
    let keys = |role, name, preset| ListedPlayer {
        role,
        name,
        recipe: node::Band::new(preset),
        pitch: Some(node::Band::PITCH),
    };
    Band::with_desk("chamber", plain_desk())
        .seat(
            KitPlayer::new(kit::STAGE, 0),
            Strip::plain(Track {
                level: -6.0,
                ..Track::LOW
            }),
        )
        .seat(
            keys(Bass, "continuo", band::PICKED_BASS),
            Strip::plain(Track::LOW),
        )
        .seat(
            keys(Chords, "plucked keys", band::HARPSICHORD),
            Strip::plain(Track {
                level: -7.0,
                room: Some(-14.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "strings",
                setting: pad::DARK.pad,
            },
            Strip::plain(Track {
                level: -10.0,
                room: Some(-9.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            ListedPlayer {
                role: Colour,
                name: "bell",
                recipe: node::Bars::new(struck::BELL),
                pitch: None,
            },
            Strip::plain(Track {
                level: -12.0,
                room: Some(-8.0),
                ..Track::PLAIN
            }),
        )
}
fn court() -> Band {
    chamber().seat(
        ListedPlayer {
            role: Lead,
            name: "violin",
            recipe: node::Strings::new(bowed::VIOLIN),
            pitch: Some(node::Strings::PITCH),
        },
        Strip::plain(Track {
            level: -5.0,
            room: Some(-11.0),
            ..Track::PLAIN
        }),
    )
}
fn castle() -> Band {
    chamber().seat(
        ListedPlayer {
            role: Lead,
            name: "square",
            recipe: node::Band::new(band::SQUARE_LEAD),
            pitch: Some(node::Band::PITCH),
        },
        Strip::plain(Track {
            level: -7.0,
            room: Some(-9.0),
            ..Track::PLAIN
        }),
    )
}

pub const DUNGEON_SYNTH: GenreSpec = GenreSpec {
    name: "dungeon synth",
    form: FormSpec {
        tempo: (70.0, 100.0),
        key: (0, 11),
        target_secs: TIME,
        sections: &[
            section("threshold", Open, 4, 0.3, AIR),
            section("theme", Quiet, 8, 0.55, TRIO.with(Pad)),
            section("march", Hard, 8, 0.8, FULL),
            section("interlude", Quiet, 4, 0.35, AIR),
            section("theme", Quiet, 8, 0.65, TRIO.with(Pad)),
            section("procession", Lift, 2, 0.73, FULL),
            section("march", Hard, 8, 0.9, FULL),
            section("outro", Close, 4, 0.3, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, Phrygian],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4], [0, 2, 3, 4]],
        shapes: &[Degrees(&[0, 2, 4])],
        bars_per_chord: 2,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::Straight,
        groove: &[
            lane(Timpani, 0x11, 0x51, 0.88),
            lane(FloorTom, 0x04, 0x44, 0.73),
            lane(Ride, 0x55, 0x55, 0.52),
        ],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.45,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x101, 0x1101],
            range: (32, 55),
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            density: 1.0,
            ..KEYS
        },
        lead: PartSpec {
            range: (58, 81),
            joined: 0.74,
            ..THEME
        },
        pad: HELD,
        colour: SPARK,
        lengths: &[4, 4, 8, 8, 6, 12],
        riser: true,
    },
    band: BandSpec {
        palette: Palette {
            name: "keep",
            chords: &[Tone(band::HARPSICHORD), Wheels, Lute(struck::OUD)],
            lead: &[Tone(band::SQUARE_LEAD), Viola, Pluck, Sitar],
            ..KEYS_AND_STRINGS
        },
        players: castle,
        decay: 3.4,
        drive: 0.07,
    },
};

pub const BLACK_METAL: GenreSpec = GenreSpec {
    name: "black metal",
    form: FormSpec {
        tempo: (145.0, 180.0),
        key: (1, 9),
        target_secs: TIME,
        sections: &[
            section("intro", Open, 4, 0.45, AIR),
            section("verse", Hard, 16, 0.8, RIFF.with(Lead)),
            section("chorus", Hard, 16, 1.0, FULL),
            section("open", Quiet, 8, 0.35, AIR.with(Bass)),
            section("rally", Lift, 4, 0.77, FULL),
            section("verse", Hard, 16, 0.85, RIFF.with(Lead)),
            section("chorus", Hard, 16, 1.0, FULL),
            section("outro", Close, 4, 0.5, AIR),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, HarmonicMinor],
        rows: &[[0, 5, 6, 4], [0, 2, 5, 4], [0, 6, 5, 6], [0, 3, 5, 4]],
        shapes: &[Degrees(&[0, 4]), Degrees(&[0, 2])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 32,
        feel: Feel::Double,
        groove: &[
            lane(Kick, 0x11111111, 0x15111111, 0.97),
            lane(Crash, 0x01010101, 0x01000100, 0.8),
            lane(Ride, 0x10101010, 0x11111111, 0.63),
            lane(Snare, 0x22222222, 0x22222222, 0.77),
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.74,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x5555, 0x5555],
            ..ROOT
        },
        chords: PartSpec {
            figure: Stack,
            masks: [0xffff, 0xefff],
            density: 1.0,
            joined: 0.92,
            short: 0.0,
            range: (40, 63),
            ..KEYS
        },
        lead: PartSpec {
            density: 1.0,
            joined: 0.75,
            ..THEME
        },
        pad: PartSpec {
            range: (60, 83),
            ..HELD
        },
        colour: SPARK,
        lengths: &[4, 4, 8, 8, 6],
        riser: true,
    },
    band: BandSpec {
        palette: Palette {
            name: "frost",
            chords: &[
                Guitar(&guitar::SCOOPED),
                Guitar(&guitar::BARITONE),
                Guitar(&guitar::GUITAR),
            ],
            lead: &[
                Guitar(&guitar::LEAD),
                Violin,
                Guitar(&guitar::PICKED_LEAD),
                Wheels,
            ],
            ..HEAVY
        },
        players: electric,
        decay: 2.6,
        drive: 0.34,
    },
};

pub const BAROQUE: GenreSpec = GenreSpec {
    name: "baroque",
    form: FormSpec {
        tempo: (95.0, 130.0),
        key: (0, 11),
        target_secs: TIME,
        sections: &[
            section("ritornello", Hard, 8, 0.8, FULL),
            section("episode", Quiet, 8, 0.5, TRIO),
            section("ritornello", Hard, 8, 0.85, FULL),
            section("episode", Quiet, 8, 0.55, TRIO.with(Pad)),
            section("sequence", Lift, 2, 0.77, FULL),
            section("ritornello", Hard, 8, 1.0, FULL),
            section("cadence", Close, 2, 0.7, FULL),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Major, HarmonicMinor, Dorian],
        rows: &[[0, 3, 4, 0], [0, 5, 1, 4], [0, 4, 5, 3], [0, 1, 4, 0]],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::Straight,
        groove: &[lane(Timpani, 1, 0x11, 0.73), lane(Ghost, 0x20, 0x22, 0.41)],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.14,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            figure: Arpeggio,
            masks: [0x1111, 0x5111],
            range: (36, 59),
            octave: 0.0,
            ..ROOT
        },
        chords: PartSpec {
            masks: [0x1111, 0x1151],
            density: 1.0,
            short: 0.32,
            ..KEYS
        },
        lead: PartSpec {
            density: 1.0,
            joined: 0.62,
            range: (62, 85),
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.4,
            ..SPARK
        },
        lengths: &[2, 2, 2, 4, 4],
        riser: true,
    },
    band: BandSpec {
        palette: KEYS_AND_STRINGS,
        players: court,
        decay: 1.8,
        drive: 0.04,
    },
};

// The library of house bands has seed-free constructors. Fix only the
// editor's hand; its source strokes and section energies come from the plan.
fn chopped() -> Band {
    breakcore_chopped(1)
}

pub type BandEntry = (&'static str, fn() -> Band);
pub const ALL_BANDS: [BandEntry; 5] = [
    ("electric", electric),
    ("electronic", electronic),
    ("eight_oh_eight", super::eight_oh_eight),
    ("chamber", super::cello::chamber),
    ("breakcore_chopped", chopped),
];

fn with_riser(band: Band) -> Band {
    band.seat(
        ListedPlayer {
            name: "noise",
            role: Colour,
            recipe: node::Riser::new(node::riser::NOISE),
            pitch: Some(node::Riser::PITCH),
        },
        Strip::plain(Track {
            level: -13.0,
            room: Some(-10.0),
            ..Track::PLAIN
        }),
    )
}

fn reel(kit: node::KitPreset, spec: ChopSpec) -> Band {
    with_riser(Band::with_desk("cut reel", plain_desk()).seat(
        TapePlayer::new(kit, spec),
        Strip::plain(Track {
            level: -4.0,
            ..Track::LOW
        }),
    ))
    .listed(
        Bass,
        "sub",
        node::Band::new(band::SUB_808),
        Some(node::Band::PITCH),
    )
    .pad(Pad, "wash", pad::AIR_PADS.pad)
    .listed(
        Colour,
        "chimes",
        node::Bars::new(struck::GLOCKENSPIEL),
        None,
    )
}

const CUTS: ChopSpec = ChopSpec::new(1);

pub const BREAKCORE: GenreSpec = GenreSpec {
    name: "breakcore",
    form: FormSpec {
        tempo: (165.0, 195.0),
        key: (0, 11),
        target_secs: TIME,
        sections: &[
            section("mislead", Open, 8, 0.42, AIR.with(Drums)),
            section("rise", Lift, 8, 0.8, FULL),
            section("drop", Hard, 24, 0.95, FULL),
            section("switch", Hard, 12, 0.88, RIFF.with(Lead)),
            section("breakdown", Quiet, 12, 0.38, AIR.with(Bass)),
            section("build", Lift, 8, 0.85, FULL),
            section("hole", Gap, 1, 0.0, RoleMask::NONE),
            section("finale", Hard, 24, 1.0, FULL),
            section("unwind", Close, 8, 0.48, AIR.with(Drums)),
        ],
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, HarmonicMinor],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4]],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
    },
    // The reel has a backbeat, displaced kick, ghost pickup and hat
    // answers before the editor starts cutting it into eighths.
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Straight,
        groove: &[
            lane(Kick, 0x0545, 0x2445, 1.0),
            lane(Ghost, 0x4408, 0x0248, 0.49),
            lane(Hat, 0x5555, 0x1555, 0.67),
            lane(OpenHat, 0x0000, 0x4000, 0.77),
            lane(Crash, 0x0001, 0, 0.66),
            lane(Snare, 0x0080, 0x8000, 0.83),
        ],
        roll: 0.17,
        roll_rate: 8,
        fill: 0.72,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0541, 0x2441],
            glide: 0.12,
            joined: 0.6,
            ..ROOT
        },
        chords: PartSpec {
            masks: [0x0411, 0x1041],
            short: 0.54,
            range: (37, 60),
            ..KEYS
        },
        lead: PartSpec {
            density: 0.82,
            joined: 0.66,
            ..THEME
        },
        pad: HELD,
        colour: SPARK,
        lengths: &[2, 3, 3, 4, 4, 6, 8],
        riser: true,
    },
    band: BandSpec {
        palette: CUT_UP,
        players: || with_riser(chopped()),
        decay: 2.6,
        drive: 0.3,
    },
};

pub const BREAKCORE_DARK: GenreSpec = GenreSpec {
    name: "dark breakcore",
    harmony: HarmonySpec {
        scales: &[Locrian, Phrygian, PhrygianDominant],
        rows: &[[0, 1, 0, 4], [0, 5, 1, 0]],
        shapes: &[Degrees(&[0, 1, 4]), Degrees(&[0, 2, 6])],
        bars_per_chord: 2,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            range: (25, 48),
            masks: [0x0101, 0x2141],
            glide: 0.38,
            ..ROOT
        },
        lead: PartSpec {
            range: (49, 72),
            density: 0.52,
            ..THEME
        },
        colour: PartSpec {
            density: 0.28,
            ..SPARK
        },
        ..BREAKCORE.voices
    },
    band: BandSpec {
        palette: Palette {
            name: "dark reel",
            pad: &[PipePad, Choir(&sung::DARK_CHOIR), Cloud(&pad::DARK)],
            ..CUT_UP
        },
        players: || with_riser(breakcore_chopped(2)),
        decay: 3.6,
        drive: 0.42,
    },
    ..BREAKCORE
};

pub const BREAKCORE_METAL: GenreSpec = GenreSpec {
    name: "metal breakcore",
    harmony: THALL.harmony,
    voices: VoiceSpec {
        riser: true,
        lead: PartSpec {
            glide: 0.24,
            density: 0.77,
            ..THEME
        },
        ..THALL.voices
    },
    band: BandSpec {
        palette: Palette {
            name: "metal reel",
            drums: CUT_UP.drums,
            ..HEAVY
        },
        players: || {
            reel(
                kit::TIGHT,
                ChopSpec {
                    density: 0.93,
                    stutter_rate: 0.7,
                    reverse_rate: 0.1,
                    ..CUTS
                },
            )
            .guitar(
                Chords,
                "wall",
                node::Guitar::with(node::guitar::THALL.patch).tuned(26.0),
                2,
            )
            .guitar(
                Lead,
                "scream",
                node::Guitar::with(node::guitar::LEAD.patch),
                1,
            )
        },
        decay: 1.4,
        drive: 0.35,
    },
    ..BREAKCORE
};

pub const BREAKCORE_MELODIC: GenreSpec = GenreSpec {
    name: "melodic breakcore",
    harmony: HarmonySpec {
        scales: &[Major, Dorian, Lydian],
        rows: &[[0, 4, 5, 3], [0, 2, 3, 4]],
        ..BREAKCORE.harmony
    },
    voices: VoiceSpec {
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            density: 1.0,
            ..KEYS
        },
        lead: PartSpec {
            density: 1.0,
            joined: 0.72,
            ..THEME
        },
        lengths: &[2, 2, 4, 4, 6],
        ..BREAKCORE.voices
    },
    band: BandSpec {
        palette: Palette {
            name: "melodic reel",
            drums: CUT_UP.drums,
            ..KEYS_AND_STRINGS
        },
        players: || {
            reel(
                kit::STAGE,
                ChopSpec {
                    density: 0.58,
                    reverse_rate: 0.34,
                    stop_rate: 0.08,
                    ..CUTS
                },
            )
            .listed(Chords, "piano", node::Grand::new(), None)
            .listed(
                Lead,
                "violin",
                node::Strings::new(bowed::VIOLIN),
                Some(node::Strings::PITCH),
            )
        },
        decay: 2.9,
        drive: 0.15,
    },
    ..BREAKCORE
};

pub const ALL_GENRES: [&GenreSpec; 7] = [
    &TRAP,
    &DUBSTEP,
    &THALL,
    &DUNGEON_SYNTH,
    &BLACK_METAL,
    &BAROQUE,
    &BREAKCORE,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::Line;
    use crate::tower::Arrangement;
    use crate::tower::compose::{arrange, compose, plan};
    use crate::tower::matrix::tests::check;

    const HYBRIDS: [GenreSpec; 3] = [
        GenreSpec {
            rhythm: THALL.rhythm,
            harmony: TRAP.harmony,
            band: DUBSTEP.band,
            ..THALL
        },
        GenreSpec {
            rhythm: TRAP.rhythm,
            band: TRAP.band,
            ..BAROQUE
        },
        GenreSpec {
            voices: THALL.voices,
            band: DUBSTEP.band,
            ..BLACK_METAL
        },
    ];

    #[test]
    fn default_players() {
        for spec in ALL_GENRES {
            check(spec, spec.band.build_seeded(1), 1, "own", Some(26.0));
        }
    }

    #[test]
    fn breakcore_worlds() {
        for spec in [BREAKCORE_DARK, BREAKCORE_METAL, BREAKCORE_MELODIC] {
            check(&spec, spec.band.build(), 1, "world", Some(26.0));
        }
    }

    #[test]
    fn invented_bands() {
        for spec in HYBRIDS {
            check(&spec, spec.band.build_seeded(2), 2, "hybrid", Some(26.0));
        }
    }

    #[test]
    fn duration_rounds_once_and_names_have_no_effect() {
        for spec in ALL_GENRES {
            for seed in 1..=6 {
                for target in [Some(90.0), None, Some(360.0)] {
                    let p = plan(spec, seed, target).unwrap();
                    let bars =
                        f64::from(target.unwrap_or(spec.form.target_secs)) * p.bpm.get() / 240.0;
                    assert!((p.end.to_f64() - bars).abs() <= 0.5);
                }
            }
            let renamed = GenreSpec {
                name: "unheard",
                ..*spec
            };
            assert_eq!(
                compose(spec, 5, None).unwrap(),
                compose(&renamed, 5, None).unwrap()
            );
        }
    }

    fn kit_line(a: &Arrangement) -> &Line {
        &a.tracks.iter().find(|t| t.role == Drums).unwrap().music
    }
    fn histogram(a: &Arrangement) -> [usize; 12] {
        let mut bins = [0; 12];
        for t in &a.tracks {
            if let Line::Notes(_, voices) = &t.music {
                for n in voices.iter().flatten() {
                    bins[n.v.pitch as usize % 12] += 1;
                }
            }
        }
        bins
    }

    #[test]
    fn swaps_move_the_donors_factor_not_another_random_stream() {
        let form = GenreSpec {
            form: BAROQUE.form,
            ..TRAP
        };
        let [harmonic, classical, metal] = HYBRIDS;
        let mut changes = [0; 3];
        for seed in 1..=6 {
            let make = |spec: &GenreSpec| compose(spec, seed, None).unwrap();
            let a = make(&BAROQUE);
            let b = make(&form);
            let c = make(&TRAP);
            assert_eq!(a.plan.bpm, b.plan.bpm);
            assert_eq!(a.plan.sections, b.plan.sections);
            assert_ne!(b.plan.sections, c.plan.sections);
            assert_ne!(b.plan.bpm, c.plan.bpm);
            let swapped = make(&classical);
            assert_eq!(swapped.plan, a.plan);
            // Donor evaluated on the recipient's form: entire stroke
            // streams, including roll rates, must agree, not just density.
            let control = arrange(&TRAP, &a.plan, seed).unwrap();
            assert_eq!(kit_line(&swapped), kit_line(&control));
            assert_ne!(kit_line(&swapped), kit_line(&a));
            assert_ne!(kit_line(&swapped).count(), kit_line(&a).count());
            assert_eq!(histogram(&swapped), histogram(&a));
            changes[0] += 1;
            let old = make(&THALL);
            let h = make(&harmonic);
            assert_eq!(old.plan.sections, h.plan.sections);
            assert_eq!(kit_line(&old), kit_line(&h));
            assert_eq!(h.plan.scale, c.plan.scale);
            let mask = c.plan.scale.pitch_classes(h.plan.key);
            let bins = histogram(&h);
            assert!(
                bins.iter()
                    .enumerate()
                    .all(|(i, &count)| count == 0 || mask & (1 << i) != 0)
            );
            assert_ne!(histogram(&old), bins);
            changes[1] += 1;
            let m = make(&metal);
            let original = make(&BLACK_METAL);
            assert_eq!(m.plan.sections, original.plan.sections);
            assert_eq!(m.plan.chords, original.plan.chords);
            assert_eq!(kit_line(&m), kit_line(&original));
            assert_ne!(m.tracks, original.tracks);
            changes[2] += 1;
        }
        println!("donor rhythm, harmony, voices: {changes:?}; form follows donor on every seed");
    }
}
