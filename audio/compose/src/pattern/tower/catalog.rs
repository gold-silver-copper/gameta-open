//! Seven sets of musical choices, not seven composers. Masks read right to
//! left: the low bit strikes the downbeat. Each pair is a call and an answer.
//! Every capability — form archetypes, groove pools, polymeter, idioms,
//! counterpoint, modulation, and production lenses — is pure data.
use super::genre::{
    BandSpec, Counterpoint, Feel, Figure::*, FillStyle, FormSpec, GenreSpec, HarmonySpec, Idiom,
    Modulation, Palette, PartSpec, Pocket, ProductionLens, Pulse, RhythmSpec, SectionSpec,
    Shape::*, Sound::*, VoiceSpec,
};
use super::tape::{ChopSpec, breakcore_chopped};
use super::{
    Band, KitPlayer, ListedPlayer, PadPlayer, RoleMask, Scale::*, electric, electronic, plain_desk,
};
use crate::pattern::score::{
    Role::{self, *},
    Strip,
};
use synth::fx::desk::Track;
use synth::instruments::{
    Kind::*,
    node::{
        self,
        Drum::{self, *},
        band, bowed, guitar, kit, pad, struck, sung, tines, wobble,
    },
};

const FULL: RoleMask = RoleMask::ALL;
const AIR: RoleMask = RoleMask::NONE.with(Pad).with(Lead).with(Colour);
const AIR_KEYS: RoleMask = AIR.with(Chords);
const TRIO: RoleMask = RoleMask::NONE.with(Bass).with(Lead).with(Chords);
const QUARTET: RoleMask = TRIO.with(Colour);
const RIFF: RoleMask = RoleMask::NONE.with(Bass).with(Drums).with(Chords);
const POCKET: RoleMask = RoleMask::NONE.with(Drums).with(Bass).with(Lead);
const TIME: f32 = 170.0;
const SPACE: &[(Role, f32)] = &[(Open, 0.35), (Quiet, 0.42), (Lift, 0.7), (Close, 0.45)];
const MARCH: &[(Role, f32)] = &[(Open, 0.6), (Quiet, 0.55), (Lift, 0.85), (Close, 0.5)];
const COURT_DENSITY: &[(Role, f32)] = &[(Open, 0.35), (Quiet, 0.0), (Lift, 0.5), (Close, 0.55)];

pub(in crate::pattern) const fn section(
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
    octave: 0.0,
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

// Drums and the low chair define each family. Authentic palettes keep
// idiomatic clarity instead of clashing unrelated timbres.
const MACHINE: Palette = Palette {
    name: "machine",
    drums: &[Kit(kit::TR808), Kit(kit::TR909)],
    bass: &[Tone(band::SUB_808), Tone(band::REESE), Acid],
    chords: &[Grand, Tines(&tines::EPIANO), Tines(&tines::CLEAN_KEYS)],
    lead: &[Pluck, SawLead, Tone(band::SAW_LEAD), Violin],
    pad: &[
        Cloud(&pad::WARM),
        Cloud(&pad::DARK),
        SawPad,
        Choir(&sung::CHOIR_PADS),
    ],
    colour: &[
        Bars(&struck::BELL),
        Bars(&struck::MUSIC_BOX),
        Bars(&struck::VIBES),
        Tone(band::SAW_PLUCK),
    ],
};
const SUBS: Palette = Palette {
    name: "sub pressure",
    drums: &[Kit(kit::TR909), Kit(kit::TR808)],
    bass: &[Wub(&wobble::GROWL), Wub(&wobble::WOBBLE)],
    chords: &[Tines(&tines::EPIANO), Tines(&tines::CLEAN_KEYS), Grand],
    lead: &[
        SawLead,
        Tone(band::SAW_LEAD),
        Pluck,
        Tone(band::SQUARE_LEAD),
    ],
    pad: &[Cloud(&pad::DARK), SawPad, Choir(&sung::DUB_VOCAL)],
    colour: &[
        Bars(&struck::VIBES),
        Bars(&struck::BELL),
        Tone(band::SAW_PLUCK),
        Bars(&struck::MUSIC_BOX),
    ],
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
    chords: &[Harpsichord, Grand, Pipes],
    lead: &[Violin, Viola, Lute(struck::OUD), Harpsichord],
    pad: &[PipePad, Choir(&sung::CHOIR_PADS), Cloud(&pad::WARM)],
    colour: &[
        Bars(&struck::GLOCKENSPIEL),
        Lute(struck::KANUN),
        Bars(&struck::MARIMBA),
        Koto,
    ],
};
/// Period-authentic chamber & court ensemble for Baroque (zero glockenspiel/koto clutter).
const COURT_PALETTE: Palette = Palette {
    name: "baroque court",
    drums: &[Kit(kit::STAGE)],
    bass: &[Cello, Upright, Tone(band::PICKED_BASS)],
    chords: &[Harpsichord, Grand, Pipes],
    lead: &[Violin, Viola, Harpsichord, Lute(struck::OUD)],
    pad: &[PipePad, Choir(&sung::CHOIR_PADS), Cloud(&pad::WARM)],
    colour: &[Viola, Violin, Lute(struck::OUD), Lute(struck::KANUN)],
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

// --- TRAP ---
const TRAP_SEC_CLASSIC: &[SectionSpec] = &[
    section("intro", Open, 4, 0.32, AIR_KEYS),
    section("verse", Hard, 16, 0.86, POCKET.with(Pad)),
    section("hook", Hard, 8, 0.96, FULL),
    section("breakdown", Quiet, 8, 0.40, AIR_KEYS.with(Drums)),
    section("pickup", Lift, 2, 0.78, FULL),
    section("return", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.34, AIR),
];
const TRAP_SEC_DIRECT: &[SectionSpec] = &[
    section("intro", Open, 2, 0.38, AIR_KEYS),
    section("hook", Hard, 12, 0.95, FULL),
    section("verse", Hard, 16, 0.84, POCKET.with(Chords)),
    section("bridge", Quiet, 6, 0.42, AIR),
    section("pickup", Lift, 2, 0.80, FULL),
    section("finale", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.32, AIR),
];
const TRAP_SEC_BOUNCE: &[SectionSpec] = &[
    section("intro", Open, 4, 0.30, AIR),
    section("verse", Hard, 12, 0.85, POCKET.with(Pad)),
    section("hook", Hard, 8, 0.96, FULL),
    section("verse", Hard, 12, 0.88, POCKET.with(Colour)),
    section("breakdown", Quiet, 6, 0.40, AIR_KEYS),
    section("hook", Hard, 12, 1.0, FULL),
    section("outro", Close, 4, 0.34, AIR),
];
const TRAP_SEC_SLOWBURN: &[SectionSpec] = &[
    section("intro", Open, 6, 0.30, AIR_KEYS),
    section("lift", Lift, 2, 0.72, AIR_KEYS.with(Drums)),
    section("verse", Hard, 16, 0.88, POCKET.with(Chords)),
    section("breakdown", Quiet, 8, 0.38, AIR),
    section("return", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.32, AIR),
];
const TRAP_GROOVE_ATL: &[Pulse] = &[
    lane(Kick, 0x0441, 0x2041, 0.98),
    lane(Clap, 0x0100, 0x0100, 0.84),
    lane(Hat, 0x5555, 0x5d55, 0.56),
    lane(OpenHat, 0, 0x0400, 0.52),
];
const TRAP_GROOVE_DARK: &[Pulse] = &[
    lane(Kick, 0x0809, 0x4009, 0.98),
    lane(Clap, 0x0100, 0x0100, 0.86),
    lane(Hat, 0x5555, 0x7555, 0.54),
    lane(OpenHat, 0x0040, 0x0400, 0.48),
];
const TRAP_GROOVE_DRILL: &[Pulse] = &[
    lane(Kick, 0x0821, 0x0881, 0.98),
    lane(Clap, 0x0100, 0x0100, 0.84),
    lane(Snare, 0x4000, 0x4000, 0.82),
    lane(Hat, 0x5555, 0x55d5, 0.54),
    lane(OpenHat, 0, 0x0400, 0.48),
];
const TRAP_GROOVE_BOUNCE: &[Pulse] = &[
    lane(Kick, 0x2201, 0x0841, 0.96),
    lane(Clap, 0x0100, 0x0100, 0.82),
    lane(Hat, 0x5555, 0x5d55, 0.52),
    lane(OpenHat, 0x0040, 0x0400, 0.46),
    lane(Cowbell, 0x0400, 0x0040, 0.38),
];

const TRAP_GROOVE_SLOW: &[Pulse] = &[
    lane(Kick, 0x0001, 0x0101, 1.0),
    lane(Clap, 0x0100, 0x0100, 0.84),
    lane(Hat, 0x5555, 0x4555, 0.5),
];

pub(super) const ATLANTA: Pocket = Pocket {
    tempo: (134.0, 148.0),
    swing: (0.0, 0.0),
    groove: TRAP_GROOVE_ATL,
    strikes: [0x1441, 0x3041],
    drums: &[Kit(kit::TR808)],
    bass: &[Tone(band::EIGHT_SPINZ)],
};
pub(super) const DRILL: Pocket = Pocket {
    tempo: (138.0, 146.0),
    swing: (0.0, 0.0),
    groove: TRAP_GROOVE_DRILL,
    strikes: [0x0821, 0x2881],
    drums: &[Kit(kit::TR909)],
    bass: &[Tone(band::EIGHT_GLIDE)],
};
pub(super) const MEMPHIS: Pocket = Pocket {
    tempo: (122.0, 134.0),
    swing: (0.3, 0.35),
    groove: TRAP_GROOVE_DARK,
    strikes: [0x0909, 0x4909],
    drums: &[Kit(kit::TR808)],
    bass: &[Tone(band::EIGHT_ZAY)],
};
pub(super) const RAGE: Pocket = Pocket {
    tempo: (144.0, 158.0),
    swing: (0.0, 0.0),
    groove: TRAP_GROOVE_BOUNCE,
    strikes: [0x2341, 0x4949],
    drums: &[Kit(kit::TR909)],
    bass: &[Tone(band::EIGHT_BLOWN)],
};
pub(super) const HOUSTON: Pocket = Pocket {
    tempo: (108.0, 120.0),
    swing: (0.1, 0.2),
    groove: TRAP_GROOVE_SLOW,
    strikes: [0x0001, 0x0101],
    drums: &[Kit(kit::TR808)],
    bass: &[Tone(band::EIGHT_SCREW)],
};

pub const TRAP: GenreSpec = GenreSpec {
    name: "trap",
    form: FormSpec {
        tempo: (126.0, 162.0),
        key: (0, 11),
        target_secs: TIME,
        sections: TRAP_SEC_CLASSIC,
        archetypes: &[
            TRAP_SEC_CLASSIC,
            TRAP_SEC_DIRECT,
            TRAP_SEC_BOUNCE,
            TRAP_SEC_SLOWBURN,
        ],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, HarmonicMinor, Dorian],
        rows: &[[0, 0, 5, 6], [0, 2, 5, 4], [0, 1, 0, 6]],
        progressions: &[
            &[0, 5],
            &[0, 1],
            &[0, 0, 5, 6],
            &[0, 5, 3, 4],
            &[0, 1, 0, 6],
            &[0, 2, 5, 4],
            &[0, 5, 6, 4, 0, 5, 3, 4],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.22,
        // Keep Modulation::None on base TRAP so diatonic donor-swap law holds.
        modulation: Modulation::None,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        feel_shift: false,
        groove: TRAP_GROOVE_ATL,
        grooves: &[
            TRAP_GROOVE_ATL,
            TRAP_GROOVE_DARK,
            TRAP_GROOVE_DRILL,
            TRAP_GROOVE_BOUNCE,
        ],
        swing: (0.0, 0.14),
        riff_cycles: &[],
        fills: &[
            FillStyle::DropOut,
            FillStyle::SnareRush,
            FillStyle::GhostBreak,
        ],
        roll: 0.48,
        roll_rate: 12,
        fill: 0.35,
        density: SPACE,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0441, 0x2041],
            range: (28, 46),
            glide: 0.16,
            octave: 0.18,
            ..ROOT
        },
        chords: PartSpec {
            density: 0.48,
            masks: [0x0001, 0x0001],
            short: 0.10,
            ..KEYS
        },
        lead: PartSpec {
            figure: Hook {
                gate: crate::pattern::time::Q::ratio::<4, 5>(),
                octaves: false,
            },
            density: 0.72,
            joined: 0.55,
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.42,
            masks: [0x0400, 0x0040],
            ..SPARK
        },
        lengths: &[3, 4, 6, 8],
        idioms: &[Idiom::Ostinato, Idiom::CallResponse, Idiom::Lyric],
        counterpoint: Counterpoint::CallAnswer,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: true,
        riser: true,
    },
    band: BandSpec {
        pockets: &[ATLANTA, DRILL, MEMPHIS, RAGE, HOUSTON],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 1.6,
        palette: Palette {
            bass: &[
                Tone(band::EIGHT_SPINZ),
                Tone(band::EIGHT_GLIDE),
                Tone(band::EIGHT_ZAY),
                Tone(band::EIGHT_BLOWN),
                Tone(band::EIGHT_SCREW),
            ],
            ..MACHINE
        },
        players: bells,
        decay: 1.55,
        drive: 0.24,
        decay_range: (0.85, 2.6),
        drive_range: (0.14, 0.42),
        production: &[
            ProductionLens::ClubSlam,
            ProductionLens::ModernClean,
            ProductionLens::WarmTape,
            ProductionLens::LoFiSampler,
        ],
    },
};

// --- DUBSTEP ---
pub(super) const fn dub_arc(drop: RoleMask) -> [SectionSpec; 9] {
    [
        section("intro", Open, 8, 0.35, AIR_KEYS.with(Drums)),
        section("build", Lift, 8, 0.82, FULL),
        section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
        section("drop", Hard, 24, 0.94, drop),
        section("breakdown", Quiet, 12, 0.43, AIR),
        section("build", Lift, 8, 0.86, FULL),
        section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
        section("drop", Hard, 24, 1.0, drop),
        section("outro", Close, 8, 0.37, AIR),
    ]
}
const DUB_SEC_DUAL: &[SectionSpec] = &dub_arc(FULL);
const DUB_SEC_HEAVY: &[SectionSpec] = &[
    section("intro", Open, 6, 0.36, AIR_KEYS),
    section("build", Lift, 6, 0.84, FULL),
    section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
    section("drop", Hard, 16, 0.95, FULL),
    section("switch", Hard, 12, 0.98, FULL),
    section("breakdown", Quiet, 8, 0.40, AIR_KEYS),
    section("build", Lift, 6, 0.88, FULL),
    section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
    section("drop", Hard, 20, 1.0, FULL),
    section("outro", Close, 6, 0.35, AIR),
];
const DUB_SEC_DEEP: &[SectionSpec] = &[
    section("intro", Open, 8, 0.32, AIR_KEYS.with(Drums)),
    section("build", Lift, 4, 0.78, FULL),
    section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
    section("drop", Hard, 20, 0.90, FULL),
    section("breakdown", Quiet, 10, 0.38, AIR_KEYS),
    section("build", Lift, 4, 0.84, FULL),
    section("gap", Gap, 1, 0.0, RoleMask::NONE.with(Drums)),
    section("drop", Hard, 20, 0.98, FULL),
    section("outro", Close, 8, 0.34, AIR),
];
pub(super) const DUB_GROOVE_BRO: &[Pulse] = &[
    lane(Kick, 0x0401, 0x0481, 1.0),
    lane(Clap, 0x0100, 0x0100, 0.78),
    lane(Hat, 0x5555, 0x1555, 0.44),
    lane(OpenHat, 0, 0x4000, 0.42),
    lane(Crash, 1, 0, 0.56),
];
pub(super) const DUB_GROOVE_RIDDIM: &[Pulse] = &[
    lane(Kick, 0x0101, 0x0101, 1.0),
    lane(Clap, 0x0100, 0x0100, 0.86),
    lane(Hat, 0x5555, 0x5555, 0.44),
    lane(Crash, 1, 0, 0.52),
];
pub(super) const DUB_GROOVE_TEAROUT: &[Pulse] = &[
    lane(Kick, 0x0421, 0x2481, 1.0),
    lane(Clap, 0x0100, 0x0100, 0.86),
    lane(Hat, 0x5555, 0x5d55, 0.46),
    lane(Crash, 0x0101, 0x0001, 0.55),
];
pub(super) const DUB_GROOVE_DEEP: &[Pulse] = &[
    lane(Kick, 0x0001, 0x0401, 0.98),
    lane(Ghost, 0x4040, 0x2040, 0.42),
    lane(Hat, 0x4444, 0x4544, 0.38),
    lane(OpenHat, 0, 0x1000, 0.36),
];

pub const DUBSTEP: GenreSpec = GenreSpec {
    name: "dubstep",
    form: FormSpec {
        tempo: (136.0, 154.0),
        key: (2, 7),
        target_secs: TIME,
        sections: DUB_SEC_DUAL,
        archetypes: &[DUB_SEC_DUAL, DUB_SEC_HEAVY, DUB_SEC_DEEP],
        pass_evolution: false,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, Locrian, Dorian],
        rows: &[[0, 5, 3, 0], [0, 0, 6, 5]],
        progressions: &[
            &[0, 1],
            &[0, 5, 3, 0],
            &[0, 0, 6, 5],
            &[0, 1, 0, 6],
            &[0, 5, 6, 4],
            &[0, 3, 5, 6],
        ],
        shapes: &[Degrees(&[0, 2, 4, 6]), Degrees(&[0, 2, 4])],
        bars_per_chord: 2,
        rhythm_bars: &[1, 2],
        borrow: 0.2,
        modulation: Modulation::None,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        feel_shift: false,
        groove: DUB_GROOVE_BRO,
        grooves: &[
            DUB_GROOVE_BRO,
            DUB_GROOVE_RIDDIM,
            DUB_GROOVE_TEAROUT,
            DUB_GROOVE_DEEP,
        ],
        swing: (0.0, 0.08),
        riff_cycles: &[],
        fills: &[
            FillStyle::DropOut,
            FillStyle::SnareRush,
            FillStyle::DoubleKick,
        ],
        roll: 0.08,
        roll_rate: 8,
        fill: 0.55,
        density: &[
            (Open, 0.35),
            (Quiet, 0.42),
            (Lift, 0.7),
            (Hard, 0.76),
            (Close, 0.45),
        ],
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x1101, 0x1011],
            range: (24, 47),
            density: 0.78,
            short: 0.2,
            joined: 0.35,
            glide: 0.12,
            octave: 0.16,
            ..ROOT
        },
        chords: PartSpec {
            figure: Stack,
            range: (46, 67),
            masks: [0x0001, 0x0400],
            short: 0.16,
            density: 0.65,
            glide: 0.0,
            joined: 0.25,
            ..ROOT
        },
        lead: PartSpec {
            density: 0.94,
            accent: 0.85,
            ..THEME
        },
        pad: PartSpec {
            density: 0.65,
            ..HELD
        },
        colour: PartSpec {
            density: 0.42,
            ..SPARK
        },
        lengths: &[4, 4, 8, 8],
        idioms: &[Idiom::CallResponse, Idiom::Ostinato, Idiom::ArpCascade],
        counterpoint: Counterpoint::CallAnswer,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: true,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 1.25,
        palette: SUBS,
        players: electronic,
        decay: 3.0,
        drive: 0.36,
        decay_range: (3.0, 4.0),
        drive_range: (0.30, 0.46),
        production: &[
            ProductionLens::ClubSlam,
            ProductionLens::ModernClean,
            ProductionLens::RawRoom,
            ProductionLens::Cathedral,
            ProductionLens::WarmTape,
        ],
    },
};

// --- THALL ---
const THALL_SEC_CLASSIC: &[SectionSpec] = &[
    section("pickup", Open, 2, 0.55, RIFF),
    section("riff", Hard, 8, 0.95, RIFF.with(Lead)),
    section("void", Quiet, 4, 0.35, AIR),
    section("climb", Lift, 2, 0.76, FULL),
    section("breakdown", Hard, 8, 1.0, RIFF),
    section("riff", Hard, 8, 0.95, RIFF),
    section("end", Close, 2, 0.55, TRIO),
];
const THALL_SEC_VOIDFIRST: &[SectionSpec] = &[
    section("void", Open, 4, 0.34, AIR),
    section("climb", Lift, 2, 0.78, AIR.with(Drums).with(Bass)),
    section("riff", Hard, 10, 0.96, RIFF.with(Lead)),
    section("abyss", Quiet, 4, 0.36, AIR.with(Chords)),
    section("breakdown", Hard, 10, 1.0, RIFF),
    section("end", Close, 2, 0.52, TRIO),
];
const THALL_SEC_ASSAULT: &[SectionSpec] = &[
    section("pickup", Open, 2, 0.62, RIFF),
    section("riff", Hard, 10, 0.96, RIFF),
    section("slam", Hard, 8, 1.0, FULL),
    section("void", Quiet, 4, 0.32, AIR),
    section("riff", Hard, 10, 0.98, RIFF.with(Lead).with(Colour)),
    section("end", Close, 2, 0.55, TRIO),
];
const THALL_GROOVE_STOMP: &[Pulse] = &[
    lane(Kick, 0x498b, 0x9165, 1.0),
    lane(China, 0x0111, 0x0101, 0.78),
    lane(Ghost, 0x0040, 0x2000, 0.45),
    lane(FloorTom, 0, 0x4000, 0.71),
];
const THALL_GROOVE_POLY: &[Pulse] = &[
    lane(Kick, 0x2529, 0x494b, 1.0),
    lane(China, 0x1111, 0x1111, 0.76),
    lane(Ghost, 0x0408, 0x0840, 0.44),
    lane(Crash, 0x0001, 0x0000, 0.72),
];
const THALL_GROOVE_DOOM: &[Pulse] = &[
    lane(Kick, 0x0409, 0x2009, 1.0),
    lane(Ride, 0x1111, 0x1111, 0.64),
    lane(China, 0x0001, 0x0100, 0.78),
    lane(FloorTom, 0x4000, 0x8000, 0.74),
];
const THALL_GROOVE_DOUBLE: &[Pulse] = &[
    lane(Kick, 0x5555, 0x5d55, 0.98),
    lane(China, 0x0101, 0x1101, 0.80),
    lane(Ghost, 0x0040, 0x0400, 0.42),
];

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
        tempo: (78.0, 142.0),
        key: (0, 11),
        target_secs: TIME,
        sections: THALL_SEC_CLASSIC,
        archetypes: &[THALL_SEC_CLASSIC, THALL_SEC_VOIDFIRST, THALL_SEC_ASSAULT],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Phrygian, Locrian, Chromatic, HarmonicMinor],
        rows: &[[0, 0, 1, 0], [0, 1, 0, 3]],
        progressions: &[
            &[0, 1],
            &[0, 0, 1, 0],
            &[0, 1, 0, 3],
            &[0, 1, 4, 1],
            &[0, 0, 6, 1],
            &[0, 3, 1, 0, 0, 1, 5, 1],
        ],
        shapes: &[Semitones(&[0, 7]), Semitones(&[0, 1]), Semitones(&[0, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.25,
        modulation: Modulation::ModalShift,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        feel_shift: true,
        groove: THALL_GROOVE_STOMP,
        grooves: &[
            THALL_GROOVE_STOMP,
            THALL_GROOVE_POLY,
            THALL_GROOVE_DOOM,
            THALL_GROOVE_DOUBLE,
        ],
        swing: (0.05, 0.10),
        riff_cycles: &[7, 9, 11, 13, 15, 16],
        fills: &[
            FillStyle::DoubleKick,
            FillStyle::DropOut,
            FillStyle::TomRun,
            FillStyle::GhostBreak,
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
            glide: 0.14,
            ..CHUG
        },
        lead: PartSpec {
            density: 0.48,
            glide: 0.30,
            range: (68, 91),
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.28,
            ..SPARK
        },
        lengths: &[3, 4, 6, 8],
        idioms: &[Idiom::Chug, Idiom::Ostinato, Idiom::ModalDrone],
        counterpoint: Counterpoint::PedalCounter,
        riff_cycles: &[7, 9, 11, 13, 16],
        cymbal_rest: Some(crate::pattern::time::Q::ratio::<1, 8>()),
        lock_bass: true,
        riser: true,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: Some(super::genre::LowPair {
            amp: synth::fx::desk::DriveBus {
                drive: 0.7,
                crossover: 600.0,
            },
            strip: Track {
                level: -4.0,
                room: Some(-16.0),
                ..Track::LOW
            },
            rhythm_db: 0.0,
            bass_db: 1.9,
            upstroke: 0.7,
            gate: 0xc4c0_c4c0,
            threshold_db: (-96.0, 6.0),
            min_energy: 1.0,
        }),
        loudness_lu: -1.1,
        palette: Palette {
            bass: &[Guitar(&guitar::BASSGTR)],
            lead: &[
                Guitar(&guitar::LEAD),
                Guitar(&guitar::PICKED_LEAD),
                Violin,
                Viola,
            ],
            colour: &[
                Bars(&struck::BELL),
                Bars(&struck::MARIMBA),
                Bars(&struck::VIBES),
                Bars(&struck::GLOCKENSPIEL),
            ],
            ..HEAVY
        },
        players: electric,
        decay: 1.15,
        drive: 0.33,
        decay_range: (0.65, 2.8),
        drive_range: (0.24, 0.54),
        production: &[
            ProductionLens::ModernClean,
            ProductionLens::RawRoom,
            ProductionLens::Cathedral,
            ProductionLens::IntimateDry,
            ProductionLens::ClubSlam,
        ],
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

// Older colours share a keyboard, orchestral timpani room and a chamber counter-voice.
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
                level: -9.0,
                room: Some(-12.0),
                ..Track::LOW
            }),
        )
        .seat(
            keys(Bass, "continuo", band::PICKED_BASS),
            Strip::plain(Track {
                level: -4.0,
                room: Some(-14.0),
                ..Track::LOW
            }),
        )
        .seat(
            ListedPlayer {
                role: Chords,
                name: "plucked keys",
                recipe: node::Harpsichord::new(),
                pitch: Some(node::Harpsichord::PITCH),
            },
            Strip::plain(Track {
                level: -6.5,
                room: Some(-12.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            PadPlayer {
                role: Pad,
                name: "strings",
                setting: pad::WARM.pad,
            },
            Strip::plain(Track {
                level: -11.0,
                room: Some(-9.0),
                ..Track::PLAIN
            }),
        )
        .seat(
            ListedPlayer {
                role: Colour,
                name: "viola",
                recipe: node::Strings::new(bowed::VIOLA),
                pitch: Some(node::Strings::PITCH),
            },
            Strip::plain(Track {
                level: -7.5,
                room: Some(-10.0),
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
            room: Some(-10.0),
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

// --- DUNGEON SYNTH ---
const DS_SEC_MARCH: &[SectionSpec] = &[
    section("threshold", Open, 4, 0.30, AIR),
    section("theme", Quiet, 8, 0.55, TRIO.with(Pad)),
    section("march", Hard, 8, 0.82, FULL),
    section("interlude", Quiet, 4, 0.36, AIR),
    section("procession", Lift, 2, 0.73, FULL),
    section("march", Hard, 8, 0.92, FULL),
    section("outro", Close, 4, 0.30, AIR),
];
const DS_SEC_BALLAD: &[SectionSpec] = &[
    section("mist", Open, 4, 0.30, AIR),
    section("ballad", Hard, 10, 0.76, QUARTET.with(Pad).with(Drums)),
    section("hearth", Quiet, 6, 0.45, AIR_KEYS),
    section("ballad", Hard, 10, 0.88, FULL),
    section("outro", Close, 4, 0.30, AIR),
];
const DS_SEC_KEEP: &[SectionSpec] = &[
    section("gate", Open, 2, 0.34, AIR_KEYS),
    section("keep", Hard, 8, 0.82, FULL),
    section("crypt", Quiet, 6, 0.40, AIR),
    section("climb", Lift, 2, 0.74, FULL),
    section("citadel", Hard, 10, 0.94, FULL),
    section("dusk", Close, 4, 0.32, AIR),
];
const DS_GROOVE_MARCH: &[Pulse] = &[
    lane(Timpani, 0x11, 0x51, 0.82),
    lane(FloorTom, 0x04, 0x44, 0.68),
    lane(Ride, 0x55, 0x55, 0.44),
];
const DS_GROOVE_TOLL: &[Pulse] = &[
    lane(Timpani, 0x01, 0x11, 0.78),
    lane(FloorTom, 0x10, 0x50, 0.62),
];
const DS_GROOVE_PROCESSION: &[Pulse] = &[
    lane(Timpani, 0x11, 0x15, 0.80),
    lane(FloorTom, 0x44, 0x44, 0.64),
    lane(Ride, 0x11, 0x51, 0.40),
];

pub const DUNGEON_SYNTH: GenreSpec = GenreSpec {
    name: "dungeon synth",
    form: FormSpec {
        tempo: (64.0, 108.0),
        key: (0, 11),
        target_secs: TIME,
        sections: DS_SEC_MARCH,
        archetypes: &[DS_SEC_MARCH, DS_SEC_BALLAD, DS_SEC_KEEP],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, Phrygian, Lydian, Major],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4], [0, 2, 3, 4]],
        progressions: &[
            &[0, 5, 2, 6],
            &[0, 3, 4, 0],
            &[0, 6, 5, 4],
            &[0, 2, 3, 4],
            &[0, 6, 5, 6],
            &[0, 5, 6, 3, 0, 4, 5, 0],
            &[0, 3, 6, 2, 5, 1, 4, 0],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 4])],
        bars_per_chord: 2,
        rhythm_bars: &[1, 2, 4],
        borrow: 0.28,
        modulation: Modulation::Any,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::None,
        feel_shift: false,
        groove: DS_GROOVE_MARCH,
        grooves: &[DS_GROOVE_MARCH, DS_GROOVE_TOLL, DS_GROOVE_PROCESSION],
        swing: (0.0, 0.12),
        riff_cycles: &[],
        fills: &[FillStyle::Cadence, FillStyle::None, FillStyle::TomRun],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.35,
        density: MARCH,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            masks: [0x0101, 0x1101],
            range: (32, 55),
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            density: 0.94,
            ..KEYS
        },
        lead: PartSpec {
            range: (58, 81),
            joined: 0.74,
            ..THEME
        },
        pad: HELD,
        colour: PartSpec {
            density: 0.55,
            ..SPARK
        },
        lengths: &[4, 6, 8, 12],
        idioms: &[
            Idiom::ModalDrone,
            Idiom::Lyric,
            Idiom::ArpCascade,
            Idiom::Fugue,
        ],
        counterpoint: Counterpoint::CanonFifth,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 2.5,
        palette: Palette {
            name: "keep",
            chords: &[Harpsichord, Wheels, Lute(struck::OUD), Pipes],
            lead: &[Tone(band::SQUARE_LEAD), Viola, Pluck, Violin],
            ..KEYS_AND_STRINGS
        },
        players: castle,
        decay: 3.4,
        drive: 0.07,
        decay_range: (1.8, 6.2),
        drive_range: (0.02, 0.24),
        production: &[
            ProductionLens::Cathedral,
            ProductionLens::WarmTape,
            ProductionLens::LoFiSampler,
            ProductionLens::IntimateDry,
        ],
    },
};

// --- BLACK METAL ---
const BM_SEC_CLASSIC: &[SectionSpec] = &[
    section("intro", Open, 4, 0.45, AIR),
    section("verse", Hard, 16, 0.84, RIFF.with(Lead)),
    section("chorus", Hard, 16, 1.0, FULL),
    section("open", Quiet, 8, 0.36, AIR.with(Bass)),
    section("rally", Lift, 4, 0.77, FULL),
    section("verse", Hard, 16, 0.88, RIFF.with(Lead)),
    section("chorus", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.48, AIR),
];
const BM_SEC_ATMOS: &[SectionSpec] = &[
    section("frost", Open, 8, 0.38, AIR_KEYS),
    section("storm", Hard, 20, 0.92, FULL),
    section("clearing", Quiet, 10, 0.36, AIR.with(Bass)),
    section("ascent", Lift, 4, 0.80, FULL),
    section("blizzard", Hard, 24, 1.0, FULL),
    section("ash", Close, 8, 0.42, AIR),
];
const BM_SEC_RAW: &[SectionSpec] = &[
    section("intro", Open, 2, 0.55, RIFF),
    section("assault", Hard, 16, 0.94, RIFF.with(Lead)),
    section("chorus", Hard, 12, 1.0, FULL),
    section("dirge", Quiet, 6, 0.42, AIR.with(Bass)),
    section("assault", Hard, 16, 1.0, FULL),
    section("outro", Close, 4, 0.50, RIFF),
];
const BM_SEC_TRIPTYCH: &[SectionSpec] = &[
    section("prelude", Open, 6, 0.40, AIR_KEYS),
    section("part1", Hard, 16, 0.90, FULL),
    section("interlude", Quiet, 8, 0.34, AIR),
    section("part2", Hard, 16, 0.96, RIFF.with(Lead).with(Colour)),
    section("finale", Hard, 16, 1.0, FULL),
    section("coda", Close, 6, 0.42, AIR),
];
// Five contrasting black-metal grooves so songs don't share one identical blast!
const BM_GROOVE_BLAST: &[Pulse] = &[
    lane(Kick, 0x1111_1111, 0x1511_1111, 0.97),
    lane(Crash, 0x0101_0101, 0x0100_0100, 0.78),
    lane(Ride, 0x1010_1010, 0x1111_1111, 0.62),
    lane(Snare, 0x2222_2222, 0x2222_2222, 0.76),
];
const BM_GROOVE_DBEAT: &[Pulse] = &[
    lane(Kick, 0x0105_0105, 0x1105_0105, 0.98),
    lane(Crash, 0x0101_0101, 0x0101_0101, 0.80),
    lane(Snare, 0x0010_0010, 0x1010_0010, 0.88),
    lane(FloorTom, 0x0000_0000, 0x4000_0000, 0.72),
];
const BM_GROOVE_DOOM_STOMP: &[Pulse] = &[
    lane(Kick, 0x0001_0001, 0x0101_0001, 0.98),
    lane(Ride, 0x0101_0101, 0x0101_0101, 0.66),
    lane(Crash, 0x0000_0001, 0x0001_0000, 0.80),
    lane(FloorTom, 0x0000_0100, 0x0100_0100, 0.74),
];
const BM_GROOVE_GALLOP: &[Pulse] = &[
    lane(Kick, 0x1151_1151, 0x5151_1151, 0.97),
    lane(Ride, 0x1111_1111, 0x1111_1111, 0.64),
    lane(Crash, 0x0001_0001, 0x0100_0001, 0.78),
    lane(Snare, 0x0100_0100, 0x0100_0100, 0.84),
];
const BM_GROOVE_FROST: &[Pulse] = &[
    lane(Kick, 0x5555_5555, 0x5555_5555, 0.94),
    lane(Crash, 0x0001_0001, 0x0001_0101, 0.76),
    lane(Snare, 0x0010_0010, 0x0110_0010, 0.82),
    lane(Ride, 0x0101_0101, 0x1101_0101, 0.58),
];

pub const BLACK_METAL: GenreSpec = GenreSpec {
    name: "black metal",
    form: FormSpec {
        tempo: (118.0, 192.0),
        key: (0, 11),
        target_secs: TIME,
        sections: BM_SEC_CLASSIC,
        archetypes: &[BM_SEC_CLASSIC, BM_SEC_ATMOS, BM_SEC_RAW, BM_SEC_TRIPTYCH],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Phrygian, HarmonicMinor, Dorian, Lydian, Locrian],
        rows: &[[0, 5, 6, 4], [0, 2, 5, 4], [0, 6, 5, 6], [0, 3, 5, 4]],
        progressions: &[
            &[0, 5, 6, 4],
            &[0, 2, 5, 4],
            &[0, 6, 5, 6],
            &[0, 3, 5, 4],
            &[0, 1, 5, 6],
            &[0, 5, 2, 6],
            &[0, 4, 5, 3],
            &[0, 6, 3, 5, 0, 6, 4, 5],
            &[0, 1, 0, 6, 0, 5, 1, 0],
        ],
        shapes: &[Degrees(&[0, 4]), Degrees(&[0, 2, 4]), Degrees(&[0, 2])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.28,
        modulation: Modulation::ModalShift,
    },
    rhythm: RhythmSpec {
        grid: 32,
        feel: Feel::Double,
        feel_shift: true,
        groove: BM_GROOVE_BLAST,
        grooves: &[
            BM_GROOVE_BLAST,
            BM_GROOVE_DBEAT,
            BM_GROOVE_DOOM_STOMP,
            BM_GROOVE_GALLOP,
            BM_GROOVE_FROST,
        ],
        swing: (0.0, 0.04),
        riff_cycles: &[],
        fills: &[
            FillStyle::DoubleKick,
            FillStyle::TomRun,
            FillStyle::SnareRush,
            FillStyle::DropOut,
        ],
        roll: 0.0,
        roll_rate: 8,
        fill: 0.65,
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
            density: 0.92,
            joined: 0.78,
            ..THEME
        },
        pad: PartSpec {
            range: (60, 83),
            ..HELD
        },
        colour: PartSpec {
            density: 0.45,
            ..SPARK
        },
        lengths: &[2, 4, 6, 8],
        idioms: &[
            Idiom::Tremolo,
            Idiom::ModalDrone,
            Idiom::Lyric,
            Idiom::Fugue,
            Idiom::Chug,
        ],
        counterpoint: Counterpoint::OctaveDouble,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 0.0,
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
        decay_range: (1.2, 5.2),
        drive_range: (0.24, 0.62),
        production: &[
            ProductionLens::RawRoom,
            ProductionLens::Cathedral,
            ProductionLens::LoFiSampler,
            ProductionLens::WarmTape,
            ProductionLens::ModernClean,
        ],
    },
};

// --- BAROQUE ---
// Authentic Baroque forms with terraced dynamics (forte ritornello vs piano episode).
const BAR_SEC_RITORNELLO: &[SectionSpec] = &[
    section("ritornello", Hard, 8, 0.90, FULL),
    section("episode", Quiet, 8, 0.36, QUARTET),
    section("ritornello", Hard, 8, 0.94, FULL),
    section("episode", Quiet, 8, 0.38, TRIO.with(Pad)),
    section("sequence", Lift, 2, 0.74, QUARTET.with(Pad)),
    section("ritornello", Hard, 8, 1.00, FULL),
    section("cadence", Close, 2, 0.56, QUARTET.with(Pad)),
];
const BAR_SEC_FUGUE: &[SectionSpec] = &[
    section("subject", Open, 4, 0.36, TRIO),
    section("exposition", Hard, 8, 0.90, FULL),
    section("episode", Quiet, 8, 0.38, QUARTET),
    section("stretto", Hard, 10, 0.96, FULL),
    section("episode", Quiet, 6, 0.38, TRIO.with(Pad)),
    section("finale", Hard, 8, 1.00, FULL),
    section("cadence", Close, 2, 0.58, QUARTET.with(Pad)),
];
const BAR_SEC_SUITE: &[SectionSpec] = &[
    section("prelude", Open, 4, 0.36, AIR_KEYS),
    section("allemande", Hard, 12, 0.90, FULL),
    section("sarabande", Quiet, 8, 0.36, QUARTET.with(Pad)),
    section("gigue", Hard, 12, 0.98, FULL),
    section("cadence", Close, 4, 0.54, QUARTET.with(Pad)),
];
const BAR_SEC_PASSACAGLIA: &[SectionSpec] = &[
    section("ground", Open, 4, 0.36, TRIO),
    section("var1", Hard, 8, 0.88, QUARTET.with(Drums)),
    section("var2", Quiet, 8, 0.38, TRIO.with(Pad)),
    section("var3", Hard, 8, 0.94, FULL),
    section("var4", Hard, 8, 1.00, FULL),
    section("cadence", Close, 4, 0.56, QUARTET.with(Pad)),
];
// Subtle orchestral timpani on strong cadential beats only (zero snare/rock kit).
const BAR_GROOVE_TIMPANI: &[Pulse] = &[lane(Timpani, 0x01, 0x11, 0.36)];
const BAR_GROOVE_CEREMONIAL: &[Pulse] = &[lane(Timpani, 0x11, 0x15, 0.40)];
const BAR_GROOVE_MARCH: &[Pulse] = &[lane(Timpani, 0x01, 0x51, 0.38)];

pub const BAROQUE: GenreSpec = GenreSpec {
    name: "baroque",
    form: FormSpec {
        tempo: (76.0, 134.0),
        key: (0, 11),
        target_secs: TIME,
        sections: BAR_SEC_RITORNELLO,
        archetypes: &[
            BAR_SEC_RITORNELLO,
            BAR_SEC_FUGUE,
            BAR_SEC_SUITE,
            BAR_SEC_PASSACAGLIA,
        ],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[HarmonicMinor, Major, Dorian, Aeolian],
        rows: &[[0, 3, 4, 0], [0, 5, 1, 4], [0, 4, 5, 3], [0, 1, 4, 0]],
        progressions: &[
            &[0, 3, 4, 0],
            &[0, 6, 5, 4],
            &[0, 5, 1, 4],
            &[0, 3, 6, 2, 5, 1, 4, 0],
            &[0, 4, 5, 2, 3, 0, 3, 4],
            &[0, 4, 5, 3, 0, 3, 4, 0],
            &[0, 4, 0, 3, 4, 0],
            &[0, 1, 4, 0, 5, 1, 4, 0],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.14,
        modulation: Modulation::Dominant,
    },
    rhythm: RhythmSpec {
        grid: 8,
        feel: Feel::None,
        feel_shift: false,
        groove: BAR_GROOVE_TIMPANI,
        grooves: &[BAR_GROOVE_TIMPANI, BAR_GROOVE_CEREMONIAL, BAR_GROOVE_MARCH],
        swing: (0.0, 0.08),
        riff_cycles: &[],
        fills: &[FillStyle::None, FillStyle::Cadence],
        roll: 0.0,
        roll_rate: 4,
        fill: 0.18,
        density: COURT_DENSITY,
    },
    voices: VoiceSpec {
        bass: PartSpec {
            figure: Arpeggio,
            masks: [0x1111, 0x5111],
            range: (36, 55),
            octave: 0.0,
            short: 0.08,
            joined: 0.55,
            ..ROOT
        },
        chords: PartSpec {
            figure: Arpeggio,
            masks: [0x5555, 0x5155],
            range: (48, 69),
            density: 0.92,
            short: 0.16,
            joined: 0.35,
            ..KEYS
        },
        lead: PartSpec {
            density: 0.95,
            joined: 0.72,
            range: (62, 81),
            ..THEME
        },
        pad: PartSpec {
            range: (48, 67),
            density: 0.85,
            ..HELD
        },
        colour: PartSpec {
            range: (48, 69),
            density: 0.85,
            joined: 0.65,
            short: 0.12,
            ..SPARK
        },
        lengths: &[2, 2, 4, 4],
        idioms: &[Idiom::Fugue, Idiom::ArpCascade, Idiom::Lyric],
        counterpoint: Counterpoint::CanonFifth,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: false,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 5.0,
        palette: COURT_PALETTE,
        players: court,
        decay: 1.9,
        drive: 0.02,
        decay_range: (1.0, 3.8),
        drive_range: (0.0, 0.06),
        production: &[
            ProductionLens::Cathedral,
            ProductionLens::IntimateDry,
            ProductionLens::ModernClean,
        ],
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

const CUTS: ChopSpec = ChopSpec::new(1);

// --- BREAKCORE ---
const BC_SEC_CLASSIC: &[SectionSpec] = &[
    section("mislead", Open, 8, 0.42, AIR.with(Drums)),
    section("rise", Lift, 8, 0.80, FULL),
    section("drop", Hard, 24, 0.95, FULL),
    section("switch", Hard, 12, 0.88, RIFF.with(Lead)),
    section("breakdown", Quiet, 12, 0.38, AIR.with(Bass)),
    section("build", Lift, 8, 0.85, FULL),
    section("hole", Gap, 1, 0.0, RoleMask::NONE),
    section("finale", Hard, 24, 1.0, FULL),
    section("unwind", Close, 8, 0.48, AIR.with(Drums)),
];
const BC_SEC_CHAOS: &[SectionSpec] = &[
    section("intro", Open, 4, 0.45, AIR_KEYS),
    section("drop", Hard, 20, 0.96, FULL),
    section("hole", Gap, 1, 0.0, RoleMask::NONE),
    section("switch", Hard, 16, 0.92, RIFF.with(Lead)),
    section("breakdown", Quiet, 10, 0.36, AIR),
    section("build", Lift, 6, 0.86, FULL),
    section("finale", Hard, 24, 1.0, FULL),
    section("unwind", Close, 6, 0.44, AIR),
];
const BC_SEC_JUNGLE: &[SectionSpec] = &[
    section("mislead", Open, 10, 0.40, AIR_KEYS.with(Drums)),
    section("rise", Lift, 6, 0.78, FULL),
    section("drop", Hard, 20, 0.92, FULL),
    section("breakdown", Quiet, 10, 0.38, AIR.with(Bass)),
    section("drop", Hard, 20, 0.98, FULL),
    section("unwind", Close, 8, 0.46, AIR.with(Drums)),
];
const BC_GROOVE_AMEN: &[Pulse] = &[
    lane(Kick, 0x0545, 0x2445, 1.0),
    lane(Ghost, 0x4408, 0x0248, 0.49),
    lane(Hat, 0x5555, 0x1555, 0.67),
    lane(OpenHat, 0x0000, 0x4000, 0.77),
    lane(Crash, 0x0001, 0, 0.66),
    lane(Snare, 0x0080, 0x8000, 0.83),
];
const BC_GROOVE_JUNGLE: &[Pulse] = &[
    lane(Kick, 0x0405, 0x2041, 1.0),
    lane(Ghost, 0x2440, 0x4220, 0.52),
    lane(Hat, 0x5555, 0x5d55, 0.64),
    lane(OpenHat, 0x0400, 0x0040, 0.72),
    lane(Snare, 0x0010, 0x4010, 0.86),
];
const BC_GROOVE_DRILL: &[Pulse] = &[
    lane(Kick, 0x4925, 0x2549, 1.0),
    lane(Ghost, 0x1248, 0x8421, 0.48),
    lane(Hat, 0x7777, 0x5d75, 0.62),
    lane(Snare, 0x0100, 0x2100, 0.88),
    lane(Crash, 0x0001, 0x0100, 0.68),
];

pub const BREAKCORE: GenreSpec = GenreSpec {
    name: "breakcore",
    form: FormSpec {
        tempo: (162.0, 204.0),
        key: (0, 11),
        target_secs: TIME,
        sections: BC_SEC_CLASSIC,
        archetypes: &[BC_SEC_CLASSIC, BC_SEC_CHAOS, BC_SEC_JUNGLE],
        pass_evolution: true,
    },
    harmony: HarmonySpec {
        scales: &[Aeolian, Dorian, HarmonicMinor, Phrygian, Major, Lydian],
        rows: &[[0, 5, 2, 6], [0, 3, 4, 0], [0, 6, 5, 4]],
        progressions: &[
            &[0, 5, 2, 6],
            &[0, 3, 4, 0],
            &[0, 6, 5, 4],
            &[0, 1, 0, 6],
            &[0, 4, 5, 3],
            &[0, 2, 5, 4, 0, 3, 4, 0],
        ],
        shapes: &[Degrees(&[0, 2, 4]), Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 1,
        rhythm_bars: &[1, 2],
        borrow: 0.28,
        modulation: Modulation::Any,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Straight,
        feel_shift: true,
        groove: BC_GROOVE_AMEN,
        grooves: &[BC_GROOVE_AMEN, BC_GROOVE_JUNGLE, BC_GROOVE_DRILL],
        swing: (0.0, 0.16),
        riff_cycles: &[],
        fills: &[
            FillStyle::SnareRush,
            FillStyle::GhostBreak,
            FillStyle::DropOut,
            FillStyle::DoubleKick,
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
        idioms: &[
            Idiom::ArpCascade,
            Idiom::CallResponse,
            Idiom::Ostinato,
            Idiom::Fugue,
            Idiom::Tremolo,
        ],
        counterpoint: Counterpoint::CallAnswer,
        riff_cycles: &[],
        cymbal_rest: None,
        lock_bass: false,
        riser: true,
    },
    band: BandSpec {
        pockets: &[],
        lead_echo_db: None,
        room_secs: None,
        low_pair: None,
        loudness_lu: 0.0,
        palette: CUT_UP,
        players: || with_riser(chopped()),
        decay: 2.6,
        drive: 0.30,
        decay_range: (0.85, 3.8),
        drive_range: (0.18, 0.56),
        production: &[
            ProductionLens::ClubSlam,
            ProductionLens::LoFiSampler,
            ProductionLens::WarmTape,
            ProductionLens::RawRoom,
            ProductionLens::ModernClean,
        ],
    },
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
    use crate::pattern::line::Line;
    use crate::pattern::tower::Arrangement;
    use crate::pattern::tower::compose::{arrange, compose, plan};
    use crate::pattern::tower::tests::check;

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
    fn breakcore_with_its_authored_band() {
        check(
            &BREAKCORE,
            BREAKCORE.band.build_seeded(0),
            1,
            "house",
            Some(26.0),
        );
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
        // Compare the rhythm streams before the intentional kit/chord
        // coupling: a harmony or voicing swap may open a different rest.
        // The drummer's response to those rests has its own direct law.
        let uncoupled = |mut spec: GenreSpec| {
            spec.voices.cymbal_rest = None;
            spec
        };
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
            assert_eq!(
                kit_line(&make(&uncoupled(THALL))),
                kit_line(&make(&uncoupled(harmonic)))
            );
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
            assert_eq!(
                kit_line(&make(&uncoupled(metal))),
                kit_line(&make(&uncoupled(BLACK_METAL)))
            );
            assert_ne!(m.tracks, original.tracks);
            changes[2] += 1;
        }
        println!("donor rhythm, harmony, voices: {changes:?}; form follows donor on every seed");
    }
}
