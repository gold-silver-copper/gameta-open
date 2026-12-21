//! Five dubstep sub-styles expressed as `GenreSpec` variations of
//! [`crate::tower::catalog::DUBSTEP`] and composed through the tower pipeline.
use crate::draw::{Group, Takes};
use crate::form::{Line, Placed};
use crate::score::{
    GroupStrip, KitStrips, Mouth, Out, Part, Pump, Role, Score, Strip, Struck, Vel,
};
use crate::settings::{self, Kind as SettingKind, Length, Settings, Spec, Unit, Value, choice, number, unit};
use crate::time::{Q, Refused, Span};
use crate::tower::catalog::DUBSTEP;
use crate::tower::compose;
use crate::line::Line as Music;
use crate::tower::genre::{
    BandSpec, Counterpoint, Feel, Figure, FillStyle, FormSpec, GenreSpec, HarmonySpec, Idiom,
    Modulation, Palette, PartSpec, Pulse, RhythmSpec, SectionSpec, Shape, Sound::*, VoiceSpec,
};
use crate::tower::{Arrangement, Plan, RoleMask, Scale};
use fx::desk::{Bell, Bus as Send, Track};
use instruments::Kind;
use instruments::node::{Drum, band, kit, pad, struck, sung, wobble};
use seed::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DubGroup {
    /// The key and the bass's figures and wub rates.
    Bass,
    /// The tempo and the sections' lengths.
    Form,
    /// The kit's own figures.
    Drums,
    /// The room, the throw, the master's drive.
    Mix,
}

impl Group for DubGroup {
    const ALL: &'static [DubGroup] = &[
        DubGroup::Bass,
        DubGroup::Form,
        DubGroup::Drums,
        DubGroup::Mix,
    ];
    fn name(self) -> &'static str {
        match self {
            DubGroup::Bass => "bass",
            DubGroup::Form => "form",
            DubGroup::Drums => "drums",
            DubGroup::Mix => "mix",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Brostep,
    Riddim,
    Tearout,
    Deep,
    Colorbass,
}
const STYLES: &[Style] = &[
    Style::Brostep,
    Style::Riddim,
    Style::Tearout,
    Style::Deep,
    Style::Colorbass,
];

#[derive(Clone, Debug, PartialEq)]
pub struct DubSettings {
    pub style: Style,
    /// How busy the bass's figures are.
    pub talk: Unit,
    /// How fast the drop's wub tends to be.
    pub speed: Unit,
    pub length: Length,
}

impl Default for DubSettings {
    fn default() -> DubSettings {
        DubSettings {
            style: Style::Brostep,
            talk: Unit::half(),
            speed: Unit::half(),
            length: Length::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DubField {
    Style,
    Talk,
    Speed,
    Length,
}

impl Settings for DubSettings {
    type Field = DubField;
    const FIELDS: &'static [(DubField, Spec)] = &[
        (
            DubField::Style,
            Spec {
                path: "dubstep.style",
                group: "form",
                says: "tempo, phrasing and sound of the band",
                kind: SettingKind::Choice {
                    names: &["brostep", "riddim", "tearout", "deep", "colorbass"],
                },
            },
        ),
        (
            DubField::Talk,
            unit("dubstep.talk", "bass", "how busy the bass's figures are"),
        ),
        (
            DubField::Speed,
            unit("dubstep.speed", "bass", "how fast the drop's wub tends to move"),
        ),
        (DubField::Length, settings::length("dubstep.length")),
    ];
    fn get(&self, f: DubField) -> Value {
        match f {
            DubField::Style => Value::Choice(self.style as usize),
            DubField::Talk => Value::Number(self.talk.get()),
            DubField::Speed => Value::Number(self.speed.get()),
            DubField::Length => Value::Number(self.length.seconds()),
        }
    }
    fn set(&mut self, f: DubField, v: Value) -> Result<(), Refused> {
        match f {
            DubField::Style => self.style = choice(v, STYLES)?,
            DubField::Talk => self.talk = number(v)?,
            DubField::Speed => self.speed = number(v)?,
            DubField::Length => self.length = settings::seconds(v)?,
        }
        Ok(())
    }
}

/// The edge an automated value steps over where a section hands it on, and
/// a 512th of a beat.
const EDGE: Q = Q::ratio::<1, 2048>();
const TICK: Q = Q::ratio::<1, 2048>();

const BUILD_PAD: pad::Setting = pad::Setting {
    amp: pad::adsr(2.0, 1.2, 0.85, 0.06),
    bright: 0.13,
    spread: 24.0,
    ..pad::DARK.pad
};

const AIR: RoleMask = RoleMask::NONE
    .with(Kind::Pad)
    .with(Kind::Lead)
    .with(Kind::Colour);
const AIR_KEYS: RoleMask = AIR.with(Kind::Chords);
const AIR_DRUMS: RoleMask = AIR_KEYS.with(Kind::Drums);
const BUILD_MASK: RoleMask = RoleMask::ALL;
/// A breakdown: the chords, the tunes and the bass held shut under them.
const BREAK_MASK: RoleMask = AIR_KEYS.with(Kind::Bass);
const DROP_MASK: RoleMask = RoleMask::NONE
    .with(Kind::Drums)
    .with(Kind::Bass)
    .with(Kind::Chords)
    .with(Kind::Lead);
const DROP_COLOR: RoleMask = RoleMask::NONE
    .with(Kind::Drums)
    .with(Kind::Bass)
    .with(Kind::Chords)
    .with(Kind::Lead)
    .with(Kind::Pad);

const fn sec(name: &'static str, role: Role, bars: u16, energy: f32, active: RoleMask) -> SectionSpec {
    SectionSpec { name, role, bars, energy, active }
}
const fn lane(drum: Drum, call: u32, answer: u32, velocity: f32) -> Pulse {
    Pulse { drum, masks: [call, answer], velocity }
}

const SECTIONS_1: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_MASK),
    sec("outro", Role::Close, 4, 0.35, AIR),
];
const SECTIONS_2: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.94, DROP_MASK),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.86, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_MASK),
    sec("outro", Role::Close, 8, 0.37, AIR),
];
const SECTIONS_3: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.92, DROP_MASK),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.86, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.96, DROP_MASK),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.88, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_MASK),
    sec("outro", Role::Close, 8, 0.37, AIR),
];
const COLOR_1: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_COLOR),
    sec("outro", Role::Close, 4, 0.35, AIR),
];
const COLOR_2: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.94, DROP_COLOR),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.86, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_COLOR),
    sec("outro", Role::Close, 8, 0.37, AIR),
];
const COLOR_3: &[SectionSpec] = &[
    sec("intro", Role::Open, 8, 0.35, AIR_DRUMS),
    sec("build", Role::Lift, 8, 0.82, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.92, DROP_COLOR),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.86, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 0.96, DROP_COLOR),
    sec("breakdown", Role::Quiet, 12, 0.43, BREAK_MASK),
    sec("build", Role::Lift, 8, 0.88, BUILD_MASK),
    sec("gap", Role::Gap, 1, 0.0, RoleMask::NONE),
    sec("drop", Role::Hard, 24, 1.0, DROP_COLOR),
    sec("outro", Role::Close, 8, 0.37, AIR),
];

/// All bass masks sit on quarter-note beat boundaries (`0x1111` subset) so
/// every onset after a rest is algebraically aligned to a quarter cycle.
const BASS_BASE: PartSpec = PartSpec {
    figure: Figure::Root,
    range: (24, 47),
    masks: [0x1101, 0x1011],
    density: 0.78,
    octave: 0.2,
    short: 0.2,
    accent: 0.45,
    joined: 0.35,
    glide: 0.0,
};
const PAD_BASE: PartSpec = PartSpec {
    figure: Figure::Sustain,
    range: (48, 71),
    density: 1.0,
    ..DUBSTEP.voices.pad
};
const CHORDS_BASE: PartSpec = PartSpec {
    range: (46, 69),
    density: 0.78,
    ..DUBSTEP.voices.chords
};
const LEAD_BASE: PartSpec = PartSpec {
    density: 0.75,
    ..DUBSTEP.voices.lead
};
const COLOUR_BASE: PartSpec = PartSpec {
    density: 0.55,
    ..DUBSTEP.voices.colour
};

// Seeded dubstep palettes: machine kits only (no KitAir), wobble bass as the
// sole `Part::Wobble` (so whole-cycle mouth shaping owns every wobble part),
// and varied chord, lead, pad and colour chairs per seed.
const BROSTEP_PALETTE: Palette = Palette {
    name: "brostep",
    drums: &[Kit(kit::TR909), Kit(kit::TR808)],
    bass: &[Wub(&wobble::GROWL), Wub(&wobble::WOBBLE)],
    chords: &[Bars(&struck::EPIANO), Tone(band::CLEAN_KEYS), Grand],
    lead: &[SawLead, Tone(band::SAW_LEAD), Pluck, Tone(band::SQUARE_LEAD)],
    pad: &[Cloud(&pad::DARK), SawPad, Choir(&sung::DUB_VOCAL)],
    colour: &[Bars(&struck::VIBES), Bars(&struck::BELL), Bars(&struck::MUSIC_BOX), Tone(band::SAW_PLUCK)],
};
const RIDDIM_PALETTE: Palette = Palette {
    name: "riddim",
    bass: &[Wub(&wobble::WOBBLE), Wub(&wobble::GROWL)],
    chords: &[Tone(band::CLEAN_KEYS), Bars(&struck::EPIANO), Grand],
    lead: &[Tone(band::SAW_LEAD), Tone(band::SQUARE_LEAD), Pluck, SawLead],
    ..BROSTEP_PALETTE
};
const TEAROUT_PALETTE: Palette = Palette {
    name: "tearout",
    drums: &[Kit(kit::TR909)],
    bass: &[Wub(&wobble::GROWL)],
    chords: &[Grand, Tone(band::CLEAN_KEYS), Bars(&struck::EPIANO)],
    lead: &[SawLead, Tone(band::SAW_LEAD), Tone(band::SQUARE_LEAD)],
    pad: &[Cloud(&pad::DARK), Choir(&sung::DARK_CHOIR), SawPad],
    ..BROSTEP_PALETTE
};
const DEEP_PALETTE: Palette = Palette {
    name: "deep",
    drums: &[Kit(kit::TR808), Kit(kit::TR909)],
    bass: &[Wub(&wobble::WOBBLE)],
    chords: &[Bars(&struck::EPIANO), Tone(band::CLEAN_KEYS), Grand],
    lead: &[Pluck, SawLead, Violin],
    pad: &[Cloud(&pad::DARK), Choir(&sung::DUB_VOCAL), Cloud(&pad::WARM)],
    colour: &[Bars(&struck::VIBES), Bars(&struck::MARIMBA), Bars(&struck::BELL)],
};
const COLORBASS_PALETTE: Palette = Palette {
    name: "colorbass",
    chords: &[Bars(&struck::EPIANO), Grand, Tone(band::CLEAN_KEYS)],
    lead: &[SawLead, Pluck, Violin, Tone(band::SAW_LEAD)],
    pad: &[Cloud(&pad::WARM), Choir(&sung::CHOIR_PADS), SawPad],
    colour: &[Bars(&struck::VIBES), Bars(&struck::MUSIC_BOX), Bars(&struck::GLOCKENSPIEL), Tone(band::SAW_PLUCK)],
    ..BROSTEP_PALETTE
};

const BROSTEP: GenreSpec = GenreSpec {
    name: "brostep",
    form: FormSpec {
        tempo: (138.0, 150.0),
        key: (2, 7),
        sections: SECTIONS_2,
        archetypes: &[],
        pass_evolution: false,
        ..DUBSTEP.form
    },
    harmony: HarmonySpec {
        scales: &[Scale::Aeolian, Scale::Phrygian],
        rows: &[[0, 5, 3, 0], [0, 0, 6, 5]],
        progressions: &[&[0, 5, 3, 0], &[0, 0, 6, 5], &[0, 1, 0, 6], &[0, 5, 6, 4]],
        shapes: &[Shape::Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 2,
        rhythm_bars: &[2],
        borrow: 0.15,
        modulation: Modulation::None,
    },
    rhythm: RhythmSpec {
        grid: 16,
        feel: Feel::Half,
        feel_shift: false,
        groove: &[
            lane(Drum::Kick, 0x0401, 0x0481, 1.0),
            lane(Drum::Clap, 0x0100, 0x0100, 0.78),
            lane(Drum::Hat, 0x5555, 0x1555, 0.42),
            lane(Drum::OpenHat, 0, 0x4000, 0.38),
            lane(Drum::Crash, 1, 0, 0.5),
        ],
        grooves: &[],
        swing: (0.0, 0.0),
        riff_cycles: &[],
        fills: &[FillStyle::DropOut, FillStyle::SnareRush, FillStyle::DoubleKick],
        roll: 0.08,
        roll_rate: 8,
        fill: 0.55,
        ..DUBSTEP.rhythm
    },
    voices: VoiceSpec {
        bass: BASS_BASE,
        chords: CHORDS_BASE,
        lead: LEAD_BASE,
        pad: PAD_BASE,
        colour: COLOUR_BASE,
        idioms: &[Idiom::CallResponse, Idiom::Ostinato],
        counterpoint: Counterpoint::CallAnswer,
        riff_cycles: &[],
        lock_bass: false,
        riser: false,
        ..DUBSTEP.voices
    },
    band: BandSpec { palette: BROSTEP_PALETTE, ..DUBSTEP.band },
};

const RIDDIM: GenreSpec = GenreSpec {
    name: "riddim",
    form: FormSpec { tempo: (140.0, 145.0), ..BROSTEP.form },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0101, 0x0101, 1.0),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5555, 0.42),
            lane(Drum::Crash, 1, 0, 0.48),
        ],
        fill: 0.35,
        ..BROSTEP.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x1111, 0x1111], short: 0.65, glide: 0.12, ..BASS_BASE },
        ..BROSTEP.voices
    },
    band: BandSpec { palette: RIDDIM_PALETTE, ..BROSTEP.band },
    ..BROSTEP
};

const TEAROUT: GenreSpec = GenreSpec {
    name: "tearout",
    form: FormSpec { tempo: (150.0, 158.0), ..BROSTEP.form },
    harmony: HarmonySpec {
        scales: &[Scale::Phrygian],
        rows: &[[0, 1, 0, 6], [0, 0, 1, 5]],
        progressions: &[&[0, 1, 0, 6], &[0, 0, 1, 5]],
        ..BROSTEP.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0421, 0x2481, 1.0),
            lane(Drum::Clap, 0x0100, 0x0100, 0.85),
            lane(Drum::Hat, 0x5555, 0x5d55, 0.42),
            lane(Drum::Crash, 1, 0, 0.5),
        ],
        fill: 0.8,
        ..BROSTEP.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x1111, 0x1111], short: 0.45, glide: 0.45, octave: 0.3, ..BASS_BASE },
        ..BROSTEP.voices
    },
    band: BandSpec { palette: TEAROUT_PALETTE, ..BROSTEP.band },
};

const DEEP: GenreSpec = GenreSpec {
    name: "deep",
    form: FormSpec { tempo: (134.0, 140.0), ..BROSTEP.form },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0401, 0x0081, 0.98),
            lane(Drum::Hat, 0x1111, 0x1511, 0.38),
            lane(Drum::OpenHat, 0, 0x4000, 0.35),
        ],
        roll: 0.0,
        fill: 0.25,
        ..BROSTEP.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x0101, 0x1101], short: 0.0, glide: 0.15, octave: 0.1, ..BASS_BASE },
        chords: PartSpec { density: 0.52, ..CHORDS_BASE },
        lead: PartSpec { density: 0.50, ..LEAD_BASE },
        ..BROSTEP.voices
    },
    band: BandSpec { palette: DEEP_PALETTE, ..BROSTEP.band },
    ..BROSTEP
};

const COLORBASS: GenreSpec = GenreSpec {
    name: "colorbass",
    form: FormSpec { tempo: (146.0, 150.0), sections: COLOR_2, ..BROSTEP.form },
    harmony: HarmonySpec {
        scales: &[Scale::Aeolian],
        rows: &[[0, 5, 2, 6], [0, 3, 5, 4]],
        progressions: &[&[0, 5, 2, 6], &[0, 3, 5, 4]],
        shapes: &[Shape::Degrees(&[0, 2, 4, 6])],
        bars_per_chord: 2,
        ..BROSTEP.harmony
    },
    rhythm: RhythmSpec {
        groove: &[
            lane(Drum::Kick, 0x0401, 0x0481, 1.0),
            lane(Drum::Clap, 0x0100, 0x0100, 0.82),
            lane(Drum::Hat, 0x5555, 0x5555, 0.42),
            lane(Drum::OpenHat, 0, 0x4000, 0.38),
            lane(Drum::Crash, 1, 0, 0.48),
        ],
        ..BROSTEP.rhythm
    },
    voices: VoiceSpec {
        bass: PartSpec { masks: [0x1111, 0x1111], short: 0.15, glide: 0.3, ..BASS_BASE },
        chords: PartSpec { density: 0.90, ..CHORDS_BASE },
        colour: PartSpec { density: 0.72, ..COLOUR_BASE },
        ..BROSTEP.voices
    },
    band: BandSpec { palette: COLORBASS_PALETTE, ..BROSTEP.band },
};

/// The sounds that answer the bass in a drop, each the wobble's one model
/// set another way: a bank, as a dubstep bass is, and no second synth.
mod bank {
    use dsp::wobble::Patch;
    use instruments::node::wobble::WobblePreset;

    /// A buzz through a throat that says "yoy": the vowel does the moving.
    pub(super) const YOY: WobblePreset = WobblePreset {
        name: "yoy bass",
        says: "a buzz through a throat that says yoy as its mouth moves",
        patch: Patch {
            blend: 0.2,
            index: (0.2, 1.5),
            noise: 0.0,
            sub: 0.85,
            cutoff: (220.0, 5200.0),
            resonance: 1.2,
            throat: 0.9,
            formants: ((280.0, 560.0), (2250.0, 880.0)),
            talk: 1.0,
            drive: 4.0,
            fold: 0.2,
            ..Patch::GROWL
        },
    };
    /// A sine bent hard by another at twice its pitch, folded: metal.
    pub(super) const METAL: WobblePreset = WobblePreset {
        name: "metal bass",
        says: "a modulated sine at twice its pitch, fed back and folded: metallic",
        patch: Patch {
            blend: 1.0,
            ratio: 2.0,
            feedback: 1.2,
            index: (0.5, 6.0),
            noise: 0.0,
            sub: 0.85,
            cutoff: (260.0, 9000.0),
            throat: 0.15,
            drive: 4.5,
            fold: 0.6,
            ..Patch::GROWL
        },
    };
    /// Wide detuned sawtooths beating, dark, barely opening: a reese.
    pub(super) const REESE: WobblePreset = WobblePreset {
        name: "reese wub",
        says: "wide detuned sawtooths beating under a filter that barely opens",
        patch: Patch {
            detune: 28.0,
            unison: 30.0,
            noise: 0.0,
            sub: 0.85,
            cutoff: (150.0, 1900.0),
            resonance: 1.0,
            drive: 2.0,
            open: 0.6,
            ..Patch::WOBBLE
        },
    };
    /// An octave up and resonant, its fold wide open: a screech.
    pub(super) const SCREECH: WobblePreset = WobblePreset {
        name: "screech bass",
        says: "an octave up, resonant and folded hard: it screams as it opens",
        patch: Patch {
            octave: 2.0,
            blend: 0.8,
            feedback: 1.4,
            index: (1.0, 5.0),
            noise: 0.0,
            sub: 0.85,
            cutoff: (600.0, 11_000.0),
            resonance: 2.5,
            throat: 0.5,
            formants: ((600.0, 1100.0), (1500.0, 2900.0)),
            fold: 0.7,
            ..Patch::GROWL
        },
    };
}

impl Style {
    /// The two sounds that answer its bass, and how long one sound speaks
    /// before the other answers.
    fn answers(self) -> ([wobble::WobblePreset; 2], Q) {
        let half = Q::ratio::<1, 2>();
        match self {
            Self::Brostep => ([bank::YOY, bank::METAL], half),
            Self::Riddim => ([bank::METAL, bank::YOY], Q::BAR),
            Self::Tearout => ([bank::SCREECH, bank::METAL], half),
            Self::Deep => ([bank::REESE, bank::YOY], Q::bars(2)),
            Self::Colorbass => ([bank::YOY, bank::REESE], Q::BAR),
        }
    }

    /// Depth, fold, throat, drive (dB), strip ceiling (Hz).
    fn voice(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::Brostep => (1.0, 0.17, 0.28, 6.0, 6600.0),
            Self::Riddim => (0.88, 0.08, 0.46, 4.0, 4800.0),
            Self::Tearout => (1.0, 0.37, 0.12, 10.0, 7100.0),
            Self::Deep => (0.56, -0.12, -0.15, -2.0, 2300.0),
            Self::Colorbass => (0.86, 0.04, 0.21, 3.0, 6300.0),
        }
    }

    fn preset(self) -> wobble::WobblePreset {
        let mut preset = match self {
            Self::Deep | Self::Colorbass => wobble::WOBBLE,
            _ => wobble::GROWL,
        };
        preset.patch.noise = 0.0;
        match self {
            Self::Deep => preset.patch.sub = 1.05,
            Self::Riddim => preset.patch.ratio = 1.5,
            Self::Tearout => preset.patch.feedback = 1.25,
            Self::Colorbass => preset.patch.detune = 23.0,
            Self::Brostep => {}
        }
        preset
    }

    fn spec(self, seconds: f64) -> GenreSpec {
        let mut spec = match self {
            Self::Brostep => BROSTEP,
            Self::Riddim => RIDDIM,
            Self::Tearout => TEAROUT,
            Self::Deep => DEEP,
            Self::Colorbass => COLORBASS,
        };
        let color = self == Self::Colorbass;
        spec.form.sections = match seconds {
            x if x < 120.0 => if color { COLOR_1 } else { SECTIONS_1 },
            x if x < 260.0 => if color { COLOR_2 } else { SECTIONS_2 },
            _ => if color { COLOR_3 } else { SECTIONS_3 },
        };
        spec
    }
}

fn group_seed(t: &Takes<DubGroup>, g: DubGroup) -> u64 {
    seed::mix(t.seed, seed::mix(seed::from_text(g.name()), u64::from(t.take(g))))
}

/// Phase-locked wub periods: every value divides `1/4` bar evenly, so beat
/// transitions and beat-aligned notes after rests always meet a shut mouth.
const QUARTER: Q = Q::ratio::<1, 4>();
const EIGHTH: Q = Q::ratio::<1, 8>();
const TRIPLET: Q = Q::ratio::<1, 12>();
const SIXTEENTH: Q = Q::ratio::<1, 16>();

fn pick_rate(style: Style, speed: f64, rng: &mut Rng) -> Q {
    let fast = match style {
        Style::Tearout => (speed + 0.25).clamp(0.0, 1.0),
        Style::Deep => (speed * 0.5).clamp(0.0, 1.0),
        Style::Riddim => (speed * 0.65).clamp(0.0, 1.0),
        _ => speed,
    };
    let x = f64::from(rng.unit());
    if x < 0.2 + 0.35 * (1.0 - fast) {
        QUARTER
    } else if x < 0.55 + 0.15 * (1.0 - fast) {
        EIGHTH
    } else if x < 0.82 {
        TRIPLET
    } else {
        SIXTEENTH
    }
}

/// Move the vowel and drive together at beat boundaries, easing into 16ths
/// from shut so no rate change jumps the mids.
fn articulate(
    style: Style,
    start: Q,
    changes: &[(Q, Q)],
    mut lines: [&mut Line; 4],
) -> Result<(), Refused> {
    let (depth, fold, throat, drive, _) = style.voice();
    let mut last = None;
    let mut prev_period = None;
    for &(at, period) in changes {
        let accent = if period == QUARTER {
            -0.75
        } else if period == EIGHTH {
            -0.15
        } else if period == TRIPLET {
            0.45
        } else {
            1.0
        };
        let reply = if at.minus(start)?.floor() % 2 == 1 { 1.0 } else { -1.0 };
        let target = [
            depth - 0.08 * (1.0 - accent),
            fold + 0.075 * accent + 0.05 * reply,
            throat - 0.16 * accent + 0.13 * reply,
            drive + 1.5 * accent,
        ];
        let quicken = prev_period.is_some_and(|p| period < p && period <= TRIPLET);
        for (i, (line, (previous, v))) in lines
            .iter_mut()
            .zip(last.unwrap_or(target).into_iter().zip(target))
            .enumerate()
        {
            if last.is_some() {
                line.to(at, previous)?;
            }
            if quicken && i == 0 {
                line.reach(at, 0.0, EDGE)?;
                line.to(at.plus(Q::ratio::<1, 32>())?, v)?;
            } else {
                line.reach(at, v, Q::ratio::<1, 32>())?;
            }
        }
        last = Some(target);
        prev_period = Some(period);
    }
    Ok(())
}

/// Build the phase-locked mouth LFO, timbre curves, desk automation, and gap
/// breath directly from the tower `Plan`.
fn shape_dubstep(
    plan: &Plan,
    style: Style,
    speed: f64,
    bass_seed: u64,
    decay: f32,
) -> Result<Shaped, Refused> {
    let ceiling = style.voice().4;
    let mut periods = vec![(Q::ZERO, QUARTER)];
    let (mut depth, mut fold, mut throat, mut drive) =
        (Line::new(), Line::new(), Line::new(), Line::new());
    let (mut filter, mut level, mut swell, mut throw) =
        (Line::new(), Line::new(), Line::new(), Line::new());
    let (mut room_return, mut room_decay, mut echo_return) =
        (Line::new(), Line::new(), Line::new());
    swell.to(Q::ZERO, -60.0)?;
    throw.to(Q::ZERO, -60.0)?;
    room_return.to(Q::ZERO, 0.0)?;
    room_decay.to(Q::ZERO, decay)?;
    let mut gaps = Vec::new();
    let mut drop_pass = 0i64;

    let hold = |line: &mut Line, span: Span, v: f32| -> Result<(), Refused> {
        line.reach(span.from(), v, EDGE)?;
        line.to(span.to().minus(EDGE)?, v)
    };
    let ramp = |line: &mut Line, span: Span, a: f32, b: f32| -> Result<(), Refused> {
        line.reach(span.from(), a, EDGE)?;
        line.to(span.to().minus(EDGE)?, b)
    };

    for s in &plan.sections {
        let start = s.span.from();
        match s.role {
            Role::Open | Role::Quiet | Role::Close => {
                if s.role == Role::Close {
                    ramp(&mut filter, s.span, 1100.0, 250.0)?;
                    ramp(&mut level, s.span, -3.5, -24.0)?;
                } else if s.role == Role::Open {
                    ramp(&mut filter, s.span, 500.0, 2600.0)?;
                    ramp(&mut level, s.span, -3.0, -2.0)?;
                } else {
                    // (A breakdown is the song's other half, not a hole
                    // in it: open, and only a little under the drop.)
                    ramp(&mut filter, s.span, 2200.0, 8000.0)?;
                    ramp(&mut level, s.span, 2.5, 3.5)?;
                }
                if start != Q::ZERO {
                    periods.push((start, QUARTER));
                }
                hold(&mut depth, s.span, 0.0)?;
                hold(&mut fold, s.span, 0.0)?;
                hold(&mut throat, s.span, -0.2)?;
                hold(&mut drive, s.span, 0.0)?;
            }
            Role::Lift => {
                ramp(&mut filter, s.span, 1100.0, ceiling)?;
                ramp(&mut level, s.span, -9.8, -8.4)?;
                ramp(&mut swell, s.span, -30.0, -6.0)?;
                ramp(&mut depth, s.span, 0.0, 0.85)?;
                ramp(&mut fold, s.span, 0.0, 0.15)?;
                ramp(&mut throat, s.span, -0.2, 0.25)?;
                ramp(&mut drive, s.span, 0.0, 6.0)?;

                // Monotonically quicken across the build, landing at 1/16 on the
                // last half bar. Every boundary sits on a quarter-note beat.
                let last = s.span.to().minus(Q::ratio::<1, 2>())?;
                let beats_before = last.minus(start)?.times(4)?.floor();
                let mut at = start;
                let cuts = [beats_before / 2, beats_before / 4, beats_before - beats_before / 2 - beats_before / 4];
                for (period, count) in [QUARTER, EIGHTH, TRIPLET].into_iter().zip(cuts) {
                    if count > 0 {
                        periods.push((at, period));
                        at = at.plus(QUARTER.times(count)?)?;
                    }
                }
                periods.push((last, SIXTEENTH));
            }
            Role::Gap => {
                gaps.push(s.span);
                periods.push((start, QUARTER));
                hold(&mut depth, s.span, 0.0)?;
                swell.reach(start, -60.0, EDGE)?;
                throw.to(start.minus(TICK)?.minus(TICK)?, -60.0)?;
                throw.to(start, 0.0)?;
                let q4 = start.plus(Q::sixteenths(4))?.min(s.span.to().minus(TICK)?);
                throw.to(q4, 0.0)?;
                throw.to(q4.plus(TICK)?, -60.0)?;
                let q1 = start.plus(Q::sixteenths(1))?;
                room_return.to(q1, 0.0)?;
                room_return.to(q1.plus(TICK)?, -96.0)?;
                room_return.to(s.span.to().minus(TICK)?, -96.0)?;
                room_return.to(s.span.to(), 0.0)?;
                room_decay.to(q1, decay)?;
                room_decay.to(q1.plus(TICK)?, 0.1)?;
                room_decay.to(s.span.to().minus(TICK)?, 0.1)?;
                room_decay.to(s.span.to(), decay)?;
                echo_return.to(start, 0.0)?;
                let q5 = start.plus(Q::sixteenths(5))?.min(s.span.to().minus(Q::sixteenths(2))?);
                echo_return.to(q5, 0.0)?;
                echo_return.to(q5.plus(Q::sixteenths(1))?, -96.0)?;
                level.to(s.span.to().minus(Q::ratio::<1, 32>())?, -5.4)?;
            }
            Role::Hard => {
                hold(&mut level, s.span, 0.6 + drop_pass as f32 * 0.75)?;
                hold(&mut filter, s.span, ceiling)?;
                let first = periods.len();
                let from_bar = start.floor();
                let to_bar = s.span.to().floor();
                for b in from_bar..to_bar {
                    let mut rng = Rng::stream(bass_seed, seed::from_text("wub"), b as u64);
                    let mut bar_rates = [QUARTER; 4];
                    for slot in &mut bar_rates {
                        *slot = pick_rate(style, speed, &mut rng);
                    }
                    // Anchor the drop downbeat on a fat quarter-note wub matching the gap's rate,
                    // and guarantee genuine wub rate motion inside every drop bar.
                    let [r0, r1, r2, r3] = &mut bar_rates;
                    if b == from_bar {
                        *r0 = QUARTER;
                    }
                    if *r0 == *r1 && *r1 == *r2 && *r2 == *r3 {
                        *r2 = if *r0 == QUARTER { EIGHTH } else { QUARTER };
                    }
                    for (beat, rate) in bar_rates.into_iter().enumerate() {
                        periods.push((Q::bars(b).plus(QUARTER.times(beat as i64)?)?, rate));
                    }
                }
                articulate(
                    style,
                    start,
                    periods.get(first..).unwrap_or_default(),
                    [&mut depth, &mut fold, &mut throat, &mut drive],
                )?;
                drop_pass += 1;
            }
        }
    }

    Ok(Shaped {
        mouth: Mouth { periods, depth },
        fold,
        throat,
        drive,
        filter,
        level,
        swell,
        throw,
        room_return,
        room_decay,
        echo_return,
        gaps,
    })
}

struct Shaped {
    mouth: Mouth,
    fold: Line,
    throat: Line,
    drive: Line,
    filter: Line,
    level: Line,
    swell: Line,
    throw: Line,
    room_return: Line,
    room_decay: Line,
    echo_return: Line,
    gaps: Vec<Span>,
}

/// Write a dubstep arrangement from independently redrawable takes via the tower.
pub fn dubstep(t: &Takes<DubGroup>, set: &DubSettings) -> Result<Score<DubGroup>, Refused> {
    use DubGroup::{Bass, Drums, Form, Mix};
    let style = set.style;
    let mut spec = style.spec(set.length.seconds());
    spec.voices.bass.density = set.talk.lerp(0.62, 0.94) as f32;

    let form_seed = group_seed(t, Form);
    let bass_seed = group_seed(t, Bass);
    let drums_seed = group_seed(t, Drums);
    let mix_seed = group_seed(t, Mix);

    let form_plan = compose::plan(&spec, form_seed, Some(set.length.seconds() as f32))?;
    let bpm_f = form_plan.bpm.get() as f32;
    let exact_secs = form_plan.end.to_f64() as f32 * 240.0 / bpm_f;
    let mut harm_spec = spec;
    harm_spec.form.tempo = (bpm_f, bpm_f);
    let harm_plan = compose::plan(&harm_spec, bass_seed, Some(exact_secs))?;
    let plan = Plan::new(
        form_plan.bpm,
        harm_plan.key,
        harm_plan.scale,
        form_plan.end,
        form_plan.sections,
        harm_plan.chords,
        harm_plan.motif,
    )?;

    let mut tracks = Vec::new();
    if let Some(track) = compose::arrange(&spec, &plan, drums_seed)?
        .tracks
        .into_iter()
        .find(|tr| tr.role == Kind::Drums)
    {
        tracks.push(track);
    }
    tracks.extend(
        compose::arrange(&spec, &plan, bass_seed)?
            .tracks
            .into_iter()
            .filter(|tr| tr.role != Kind::Drums),
    );
    let mut mix_rng = Rng::stream(mix_seed, seed::from_text("mix"), 0);
    let decay = mix_rng.range(3.0, 4.0);
    let drive_amt = if style == Style::Deep {
        0.25
    } else {
        mix_rng.range(0.30, 0.46)
    };
    let snare_tune = Rng::stream(drums_seed, seed::from_text("snare"), 0).range(-3.0, -1.5);
    let shaped = shape_dubstep(&plan, style, set.speed.get(), bass_seed, decay)?;

    let overlaps_gap = |at: Q, len: Q| {
        shaped.gaps.iter().any(|g| {
            at < g.to() && at.plus(len).is_ok_and(|end| end > g.from())
        })
    };
    for track in &mut tracks {
        let is_bass = track.role == Kind::Bass;
        match &mut track.music {
            Music::Notes(_, voices) => {
                for voice in voices {
                    voice.retain(|n| !overlaps_gap(n.at, n.len));
                    if is_bass {
                        // Keep every bass onset on a quarter-note beat so every
                        // note after a rest starts on a whole mouth cycle.
                        voice.retain(|n| n.at.over(QUARTER).is_ok_and(|q| q.den() == 1));
                    }
                }
            }
            Music::Drums(notes) => notes.retain(|n| !overlaps_gap(n.at, n.len)),
            Music::Sweeps(notes) => notes.retain(|n| !overlaps_gap(n.at, n.len)),
        }
    }
    let arr = Arrangement { plan: plan.clone(), tracks };

    let mut band = spec.band.build_seeded(mix_seed | 1);
    band.desk.master.drive = drive_amt;
    band.desk.space.decay = decay;
    band.desk.space.echo = (45.0 / plan.bpm.get()) as f32;
    band.desk.space.feedback = 0.25;
    band.desk.room_low_cut = Some(240.0);
    band.desk.room_return = shaped.room_return;
    band.desk.room_decay = shaped.room_decay;
    band.desk.echo_return = shaped.echo_return;
    band.desk.level = shaped.level;
    let (performed, _) = band.perform(&arr)?;

    let mut chart = performed.chart.clone();
    // Publish tonic in the bass octave (D1..G1) for downstream controls and analysis.
    chart.key = 24 + plan.key;
    let mut score = Score::new(chart, &[Bass, Form, Mix]);
    score.drew("style", spec.name.to_owned());

    let mut kit_id = None;
    for (name, _, part) in performed.parts() {
        match (*name, part) {
            ("kit", Part::Kit(k)) => {
                let mut kit = (**k).clone();
                kit.notes.retain(|n| !overlaps_gap(n.at, n.len));
                for n in &mut kit.notes {
                    if n.v.drum == Drum::Snare {
                        n.v.tune = snare_tune;
                    }
                }
                // One snare + clap crack thrown into the echo at the start of every gap.
                for g in &shaped.gaps {
                    kit.notes.push(Placed {
                        at: g.from(),
                        len: Q::sixteenths(1),
                        v: Struck { drum: Drum::Snare, vel: Vel::pct::<100>(), tune: snare_tune, roll: None },
                    });
                    kit.notes.push(Placed {
                        at: g.from(),
                        len: Q::sixteenths(1),
                        v: Struck { drum: Drum::Clap, vel: Vel::pct::<85>(), tune: 0.0, roll: None },
                    });
                }
                kit.notes.sort_by_key(|n| n.at);
                let plain = |level, room| GroupStrip::plain(Track { level, room, ..Track::PLAIN });
                kit.groups = KitStrips {
                    kick: GroupStrip::plain(Track {
                        level: -0.5,
                        crossover: 150.0,
                        ..Track::LOW
                    }),
                    snare: GroupStrip {
                        track: Track {
                            level: 0.0,
                            room: Some(-14.0),
                            ..Track::PLAIN
                        },
                        rides: vec![(Send::Echo, shaped.throw.clone())],
                    },
                    hands: plain(-5.0, Some(-16.0)),
                    hats: plain(-9.0, Some(-18.0)),
                    toms: plain(-5.0, Some(-14.0)),
                    cymbals: plain(-8.0, Some(-10.0)),
                };
                kit_id = Some(score.kit("kit", &[Form, Drums, Mix], kit)?);
            }
            ("bass", Part::Wobble(w)) => {
                let mut wob = w.clone();
                wob.preset = style.preset();
                wob.notes.retain(|n| !overlaps_gap(n.at, n.len));
                // In a drop the bass trades phrases with its bank: every
                // other phrase is answered by another sound, a second one
                // from the drop's middle on, the two changing places in
                // each drop after the first.
                let (sounds, trade) = style.answers();
                let mut answers: [Vec<_>; 2] = [Vec::new(), Vec::new()];
                let mut said = Vec::with_capacity(wob.notes.len());
                for n in wob.notes.drain(..) {
                    let drop = (plan.sections.iter())
                        .filter(|s| s.role == Role::Hard)
                        .position(|s| s.span.holds(n.at));
                    let spoken = drop.and_then(|pass| {
                        let span = plan
                            .sections
                            .iter()
                            .filter(|s| s.role == Role::Hard)
                            .nth(pass)?
                            .span;
                        let into = n.at.minus(span.from()).ok()?;
                        let phrase = into.over(trade).ok()?.floor();
                        let late = into.times(2).ok()? >= span.len().ok()?;
                        (phrase % 2 == 1).then_some((usize::from(late) + pass) % 2)
                    });
                    match spoken.and_then(|which| answers.get_mut(which)) {
                        Some(answer) => answer.push(n),
                        None => said.push(n),
                    }
                }
                // (Under a breakdown the bass is a floor, not a voice.)
                for n in &mut said {
                    let quiet = |s: &crate::tower::PlannedSection| {
                        s.role == Role::Quiet && s.span.holds(n.at)
                    };
                    if plan.sections.iter().any(quiet) {
                        n.v.gain = -7.0;
                    }
                }
                wob.notes = said;
                wob.mouth = Some(shaped.mouth.clone());
                wob.fold = shaped.fold.clone();
                wob.throat = shaped.throat.clone();
                wob.drive = shaped.drive.clone();
                wob.out = Out::Strip(Strip {
                    track: Track {
                        level: -2.0,
                        width: if style == Style::Deep { 0.65 } else { 1.35 },
                        crossover: 150.0,
                        bell: Some(Bell { hz: 310.0, q: 0.95, db: -1.8 }),
                        ..Track::LOW
                    },
                    // (Deep enough that the kick speaks, no deeper: the sub is
                    // the drop's weight.)
                    pump: kit_id.map(|by| Pump { by, depth: 0.7, release: 0.07 }),
                    rides: Vec::new(),
                    silent: shaped.gaps.clone(),
                    lowpass: shaped.filter.clone(),
                    highpass: Line::new(),
                    crush: None,
                });
                let voices = ["bass 2", "bass 3"].into_iter().zip(sounds).zip(answers);
                let answered: Vec<_> = voices
                    .map(|((name, preset), notes)| {
                        let mut answer = wob.clone();
                        (answer.preset, answer.notes) = (preset, notes);
                        (name, answer)
                    })
                    .collect();
                score.wobble("bass", &[Bass, Form, Mix], wob)?;
                for (name, answer) in answered {
                    score.wobble(name, &[Bass, Form, Mix], answer)?;
                }
            }
            (other, part) => {
                let mut cloned = part.clone();
                let mut hp = Line::new();
                hp.to(Q::ZERO, 185.0)?;
                let (level, rides) = match other {
                    "pad" => (-8.5, vec![(Send::Room, shaped.swell.clone())]),
                    "chords" => (-9.5, Vec::new()),
                    "lead" => (-10.0, Vec::new()),
                    _ => (-11.0, Vec::new()),
                };
                let strip = Strip {
                    track: Track {
                        level,
                        crossover: 185.0,
                        room: if other == "pad" { None } else { Some(-14.0) },
                        ..Track::LOW
                    },
                    pump: kit_id.map(|by| Pump { by, depth: 0.45, release: 0.07 }),
                    rides,
                    silent: shaped.gaps.clone(),
                    lowpass: shaped.filter.clone(),
                    highpass: hp,
                    crush: None,
                };
                match &mut cloned {
                    Part::Pads(p) => {
                        if other == "pad" && style != Style::Colorbass {
                            p.setting = BUILD_PAD;
                        }
                        p.out = Out::Strip(strip);
                    }
                    Part::Voiced { out, .. } => *out = Out::Strip(strip),
                    Part::Guitars(g) => g.out = Out::Strip(strip),
                    Part::Wobble(w) => w.out = Out::Strip(strip),
                    Part::Kit(_) | Part::Tape { .. } => {}
                }
                score.push::<Part>(other, &[Bass, Form, Mix], cloned)?;
            }
        }
    }
    Ok(score)
}
