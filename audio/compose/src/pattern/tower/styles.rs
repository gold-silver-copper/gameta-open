//! Public subgenre / dialect registry built purely from composable [`StyleLens`]
//! transformations over the 7 parent genres in [`super::catalog`].

use super::Scale::*;
use super::catalog::{BAROQUE, BLACK_METAL, BREAKCORE, DUBSTEP, DUNGEON_SYNTH, THALL, TRAP};
use super::genre::{Counterpoint, Feel, FillStyle, GenreSpec, Idiom, Modulation, ProductionLens};
use super::genre::{Palette, PartSpec, Pulse, Shape, Sound::*, VoiceSpec};
use super::lens::{HybridMode, StyleLens};
use crate::pattern::draw::Draw;
use synth::instruments::node::Drum;
use synth::instruments::{
    Kind, Played,
    node::{band, blown, guitar, kit, pad, struck, sung, tines, wobble},
};

pub struct GenreStyles {
    pub genre: &'static str,
    pub base: &'static GenreSpec,
    pub styles: &'static [StyleLens],
}

// Semitone colours stay fixed when a style swaps scale or root.
const MINOR: Shape = Shape::Semitones(&[0, 3, 7]);
const M7: Shape = Shape::Semitones(&[0, 3, 7, 10]);
const M9: Shape = Shape::Semitones(&[0, 3, 7, 10, 2]);
const MAJ7: Shape = Shape::Semitones(&[0, 4, 7, 11]);
const LYDIAN: Shape = Shape::Semitones(&[0, 4, 7, 11, 6]);
const SUS2: Shape = Shape::Semitones(&[0, 2, 7]);
const SUS4: Shape = Shape::Semitones(&[0, 5, 7]);
const V7: Shape = Shape::Semitones(&[0, 4, 7, 10]);

const TRAP_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "haunted",
        progressions: Some(&[&[0, 1, 0, 4], &[0, 5, 1, 4]]),
        shapes: Some(&[M9, MAJ7, M9, V7]),
        idioms: Some(&[Idiom::Lean, Idiom::Lean, Idiom::ArpCascade, Idiom::Ostinato]),
        lead_range: Some((62, 82)),
        echo_db: Some(-13.2),
        room_secs: Some(2.6),
        scales: Some(&[Phrygian, HarmonicMinor]),
        palette: Some(Palette {
            lead: &[Grand, Choir(&sung::CHOIR), Cello],
            colour: &[Bars(&struck::MUSIC_BOX), Bars(&struck::GLOCKENSPIEL)],
            pad: &[Cloud(&pad::DARK)],
            ..TRAP.band.palette
        }),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "plugg",
        progressions: Some(&[&[5, 4, 0, 0], &[0, 5, 2, 6]]),
        shapes: Some(&[LYDIAN, M7, M9, M9]),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Ostinato, Idiom::Lean]),
        lead_range: Some((64, 84)),
        echo_db: Some(-10.8),
        room_secs: Some(1.8),
        scales: Some(&[Aeolian]),
        palette: Some(Palette {
            lead: &[
                Tines(&tines::EPIANO),
                Bars(&struck::VIBES),
                Wood(blown::FLUTE),
            ],
            chords: &[Tines(&tines::EPIANO)],
            colour: &[Bars(&struck::MUSIC_BOX)],
            pad: &[Cloud(&pad::AIR_PADS)],
            ..TRAP.band.palette
        }),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "noir",
        progressions: Some(&[&[0, 6, 5, 4], &[0, 1, 0, 4]]),
        shapes: Some(&[M9, MAJ7, MAJ7, V7]),
        idioms: Some(&[Idiom::Lean, Idiom::ArpCascade]),
        lead_range: Some((57, 77)),
        echo_db: Some(-14.0),
        room_secs: Some(2.0),
        scales: Some(&[Phrygian, HarmonicMinor]),
        palette: Some(Palette {
            lead: &[Lute(struck::NYLON), Lute(struck::OUD), Violin],
            colour: &[Lute(struck::KORA), Lute(struck::KANUN)],
            ..TRAP.band.palette
        }),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "sacred",
        progressions: Some(&[&[0, 3, 5, 4], &[0, 5, 3, 4]]),
        shapes: Some(&[M9, M9, MAJ7, V7]),
        idioms: Some(&[Idiom::ModalDrone, Idiom::ModalDrone, Idiom::Lean]),
        lead_range: Some((57, 77)),
        echo_db: Some(-16.0),
        room_secs: Some(4.5),
        scales: Some(&[Aeolian, HarmonicMinor]),
        palette: Some(Palette {
            lead: &[Choir(&sung::DARK_CHOIR)],
            colour: &[Violin, Viola],
            pad: &[Choir(&sung::CHOIR_PADS)],
            ..TRAP.band.palette
        }),
        production: Some(&[ProductionLens::Cathedral]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "atlanta",
        pocket: Some(&super::catalog::ATLANTA),
        idioms: Some(&[Idiom::Ostinato, Idiom::CallResponse]),
        production: Some(&[ProductionLens::ClubSlam, ProductionLens::ModernClean]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "ukdrill",
        pocket: Some(&super::catalog::DRILL),
        scales: Some(&[Phrygian, HarmonicMinor]),
        idioms: Some(&[Idiom::Ostinato, Idiom::Chug]),
        production: Some(&[ProductionLens::ClubSlam, ProductionLens::RawRoom]),
        drive_delta: 0.08,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "phonk",
        pocket: Some(&super::catalog::MEMPHIS),
        scales: Some(&[Phrygian, Aeolian]),
        idioms: Some(&[Idiom::Ostinato, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::LoFiSampler, ProductionLens::WarmTape]),
        drive_delta: 0.14,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "pluggnb",
        pocket: Some(&super::catalog::ATLANTA),
        scales: Some(&[Major, Lydian, Dorian]),
        idioms: Some(&[Idiom::Lyric, Idiom::ArpCascade]),
        counterpoint: Some(Counterpoint::ParallelThirds),
        production: Some(&[ProductionLens::ModernClean, ProductionLens::WarmTape]),
        decay_scale: 1.35,
        drive_delta: -0.10,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "rage",
        hook: Some(super::genre::Figure::Hook {
            gate: crate::pattern::time::Q::ratio::<3, 5>(),
            octaves: true,
        }),
        stabs: Some([0x0041; 2]),
        progressions: Some(&[&[0, 0, 5, 6], &[0, 2, 5, 4]]),
        shapes: Some(&[MINOR, M7, MAJ7, SUS4]),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Lean, Idiom::ModalDrone]),
        lead_range: Some((59, 79)),
        echo_db: Some(-17.2),
        room_secs: Some(1.0),
        palette: Some(Palette {
            lead: &[SawLead, Tone(band::SAW_LEAD)],
            colour: &[SawLead, Tone(band::SAW_PLUCK)],
            pad: &[SawPad],
            ..TRAP.band.palette
        }),
        scales: Some(&[Aeolian, Phrygian]),
        production: Some(&[ProductionLens::ClubSlam]),
        drive_delta: 0.18,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "cloud",
        progressions: Some(&[&[0, 2, 5, 6], &[5, 0, 3, 0]]),
        shapes: Some(&[M9, MAJ7, LYDIAN, SUS2]),
        idioms: Some(&[
            Idiom::ModalDrone,
            Idiom::Lean,
            Idiom::Ostinato,
            Idiom::ArpCascade,
        ]),
        lead_range: Some((64, 84)),
        echo_db: Some(-10.0),
        room_secs: Some(3.0),
        palette: Some(Palette {
            lead: &[
                Wood(blown::FLUTE),
                Hand(Played::Shakuhachi),
                Wood(blown::BANSURI),
            ],
            colour: &[Bars(&struck::MUSIC_BOX)],
            pad: &[Cloud(&pad::DARK)],
            ..TRAP.band.palette
        }),
        scales: Some(&[Aeolian, Phrygian]),
        swing: Some((0.05, 0.14)),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::WarmTape]),
        drive_delta: -0.08,
        ..StyleLens::IDENTITY
    },
];

const BUILD_PAD: pad::PadPreset = pad::PadPreset {
    name: "build pad",
    pad: pad::Setting {
        amp: pad::adsr(2.0, 1.2, 0.85, 0.06),
        bright: 0.13,
        spread: 24.0,
        ..pad::DARK.pad
    },
    ..pad::DARK
};

const BROSTEP_BASS: super::genre::Vowel = super::genre::Vowel {
    fast: 0.5,
    depth: 1.0,
    fold: 0.17,
    throat: 0.28,
    drive_db: 6.0,
    ceiling_hz: 6600.0,
    width: 1.35,
    smooth: false,
};
const DUB_BASS: super::genre::PartSpec = super::genre::PartSpec {
    glide: 0.0,
    octave: 0.2,
    accent: 0.45,
    ..DUBSTEP.voices.bass
};
const DROP: super::RoleMask = super::RoleMask::NONE
    .with(Kind::Drums)
    .with(Kind::Bass)
    .with(Kind::Chords)
    .with(Kind::Lead);
const DUB_VOICES: VoiceSpec = VoiceSpec {
    bass: DUB_BASS,
    chords: PartSpec {
        range: (46, 69),
        density: 0.78,
        ..DUBSTEP.voices.chords
    },
    lead: PartSpec {
        density: 0.75,
        ..DUBSTEP.voices.lead
    },
    pad: PartSpec {
        range: (48, 71),
        density: 1.0,
        ..DUBSTEP.voices.pad
    },
    colour: PartSpec {
        density: 0.55,
        ..DUBSTEP.voices.colour
    },
    riser: false,
    ..DUBSTEP.voices
};
const BROSTEP: StyleLens = StyleLens {
    name: "brostep",
    tempo: Some((138.0, 150.0)),
    scales: Some(&[Aeolian, Phrygian]),
    progressions: Some(&[&[0, 5, 3, 0], &[0, 0, 6, 5], &[0, 1, 0, 6], &[0, 5, 6, 4]]),
    shapes: Some(&[Shape::Degrees(&[0, 2, 4, 6])]),
    rhythm_bars: Some(&[2]),
    borrow: Some(0.15),
    grooves: Some(&[super::catalog::DUB_GROOVE_BRO]),
    archetypes: Some(&[&super::catalog::dub_arc(DROP)]),
    swing: Some((0.0, 0.0)),
    fill: Some(0.55),
    voices: Some(&DUB_VOICES),
    idioms: Some(&[Idiom::CallResponse, Idiom::Ostinato]),
    production: Some(&[ProductionLens::ModernClean]),
    palette: Some(Palette {
        bass: &[Formant(&wobble::GROWL, &BROSTEP_BASS)],
        pad: &[Cloud(&BUILD_PAD), SawPad, Choir(&sung::DUB_VOCAL)],
        ..DUBSTEP.band.palette
    }),
    ..StyleLens::IDENTITY
};
const DUBSTEP_STYLES: &[StyleLens] = &[
    BROSTEP,
    StyleLens {
        fill: Some(0.35),
        name: "riddim",
        tempo: Some((140.0, 145.0)),
        grooves: Some(&[super::catalog::DUB_GROOVE_RIDDIM]),
        voices: Some(&VoiceSpec {
            bass: PartSpec {
                masks: [0x1111, 0x1111],
                short: 0.65,
                glide: 0.12,
                ..DUB_BASS
            },
            ..DUB_VOICES
        }),
        palette: Some(Palette {
            bass: &[Formant(
                &wobble::WobblePreset {
                    patch: dsp::wobble::Patch {
                        // A tight pair keeps the fifth from beating through a rate change.
                        ratio: 1.5,
                        detune: 5.0,
                        ..dsp::wobble::Patch::GROWL
                    },
                    ..wobble::GROWL
                },
                &super::genre::Vowel {
                    fast: 0.325,
                    depth: 0.88,
                    fold: 0.08,
                    throat: 0.46,
                    drive_db: 4.0,
                    ceiling_hz: 4800.0,
                    ..BROSTEP_BASS
                },
            )],
            pad: &[Cloud(&BUILD_PAD), SawPad, Choir(&sung::DUB_VOCAL)],
            ..DUBSTEP.band.palette
        }),
        ..BROSTEP
    },
    StyleLens {
        fill: Some(0.8),
        name: "tearout",
        tempo: Some((150.0, 158.0)),
        scales: Some(&[Phrygian]),
        progressions: Some(&[&[0, 1, 0, 6], &[0, 0, 1, 5]]),
        grooves: Some(&[super::catalog::DUB_GROOVE_TEAROUT]),
        voices: Some(&VoiceSpec {
            bass: PartSpec {
                masks: [0x1111, 0x1111],
                short: 0.45,
                glide: 0.45,
                octave: 0.3,
                ..DUB_BASS
            },
            ..DUB_VOICES
        }),
        palette: Some(Palette {
            drums: &[Kit(kit::TR909)],
            lead: &[SawLead, Tone(band::SAW_LEAD), Tone(band::SQUARE_LEAD)],
            pad: &[Cloud(&BUILD_PAD), Choir(&sung::DARK_CHOIR), SawPad],
            bass: &[Formant(
                &wobble::WobblePreset {
                    patch: dsp::wobble::Patch {
                        feedback: 1.25,
                        ..dsp::wobble::Patch::GROWL
                    },
                    ..wobble::GROWL
                },
                &super::genre::Vowel {
                    fast: 0.75,
                    depth: 1.0,
                    fold: 0.37,
                    throat: 0.12,
                    drive_db: 10.0,
                    ceiling_hz: 7100.0,
                    ..BROSTEP_BASS
                },
            )],
            ..DUBSTEP.band.palette
        }),
        ..BROSTEP
    },
    StyleLens {
        fill: Some(0.25),
        name: "deep",
        tempo: Some((134.0, 140.0)),
        grooves: Some(&[super::catalog::DUB_GROOVE_DEEP]),
        roll: Some(0.0),
        drive_delta: -0.13,
        voices: Some(&VoiceSpec {
            bass: PartSpec {
                masks: [0x0101, 0x1101],
                short: 0.0,
                glide: 0.15,
                octave: 0.1,
                ..DUB_BASS
            },
            chords: PartSpec {
                density: 0.52,
                ..DUB_VOICES.chords
            },
            lead: PartSpec {
                density: 0.50,
                ..DUB_VOICES.lead
            },
            ..DUB_VOICES
        }),
        palette: Some(Palette {
            lead: &[Pluck, SawLead, Violin],
            pad: &[
                Cloud(&BUILD_PAD),
                Choir(&sung::DUB_VOCAL),
                Cloud(&pad::WARM),
            ],
            colour: &[
                Bars(&struck::VIBES),
                Bars(&struck::MARIMBA),
                Bars(&struck::BELL),
            ],
            bass: &[Formant(
                &wobble::WobblePreset {
                    patch: dsp::wobble::Patch {
                        sub: 1.05,
                        ..dsp::wobble::Patch::WOBBLE
                    },
                    ..wobble::WOBBLE
                },
                &super::genre::Vowel {
                    fast: 0.25,
                    depth: 0.56,
                    fold: -0.12,
                    throat: -0.15,
                    drive_db: -2.0,
                    ceiling_hz: 2300.0,
                    width: 0.65,
                    smooth: false,
                },
            )],
            ..DUBSTEP.band.palette
        }),
        ..BROSTEP
    },
    StyleLens {
        archetypes: Some(&[&super::catalog::dub_arc(DROP.with(Kind::Pad))]),
        name: "colorbass",
        tempo: Some((146.0, 150.0)),
        scales: Some(&[Aeolian]),
        progressions: Some(&[&[0, 5, 2, 6], &[0, 3, 5, 4]]),
        voices: Some(&VoiceSpec {
            bass: PartSpec {
                masks: [0x1111, 0x1111],
                short: 0.15,
                glide: 0.3,
                ..DUB_BASS
            },
            chords: PartSpec {
                density: 0.90,
                ..DUB_VOICES.chords
            },
            colour: PartSpec {
                density: 0.72,
                ..DUB_VOICES.colour
            },
            ..DUB_VOICES
        }),
        palette: Some(Palette {
            lead: &[SawLead, Pluck, Violin, Tone(band::SAW_LEAD)],
            pad: &[Cloud(&pad::WARM), Choir(&sung::CHOIR_PADS), SawPad],
            colour: &[
                Bars(&struck::VIBES),
                Bars(&struck::MUSIC_BOX),
                Bars(&struck::GLOCKENSPIEL),
                Tone(band::SAW_PLUCK),
            ],
            bass: &[Formant(
                &wobble::WobblePreset {
                    patch: dsp::wobble::Patch {
                        detune: 23.0,
                        ..dsp::wobble::Patch::WOBBLE
                    },
                    ..wobble::WOBBLE
                },
                &super::genre::Vowel {
                    fast: 0.5,
                    depth: 0.86,
                    fold: 0.04,
                    throat: 0.21,
                    drive_db: 3.0,
                    ceiling_hz: 6300.0,
                    ..BROSTEP_BASS
                },
            )],
            ..DUBSTEP.band.palette
        }),
        ..BROSTEP
    },
    StyleLens {
        by_name: true,
        name: "futuregarage",
        palette: Some(Palette {
            lead: &[Acid, Pluck, SawLead],
            ..DUBSTEP.band.palette
        }),
        tempo: Some((128.0, 138.0)),
        scales: Some(&[Dorian, Aeolian]),
        swing: Some((0.18, 0.30)),
        idioms: Some(&[Idiom::Lyric, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::WarmTape, ProductionLens::LoFiSampler]),
        decay_scale: 1.5,
        drive_delta: -0.12,
        ..StyleLens::IDENTITY
    },
];

const fn hit(drum: Drum, masks: [u32; 2], velocity: f32) -> Pulse {
    Pulse {
        drum,
        masks,
        velocity,
    }
}
const DEATHCORE_GROOVE: &[Pulse] = &[
    hit(Drum::Kick, [0x0505, 0x2141], 1.0),
    hit(Drum::China, [0x0101; 2], 0.86),
];
const MELODEATH_GROOVE: &[Pulse] = &[
    hit(Drum::Kick, [0x1111; 2], 0.95),
    hit(Drum::Ride, [0x5555; 2], 0.7),
];
const DOOM_GROOVE: &[Pulse] = &[
    hit(Drum::Kick, [1, 0x401], 1.0),
    hit(Drum::China, [0x0101; 2], 0.76),
];

const THALL_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "thall",
        palette: Some(Palette {
            chords: &[Guitar(&guitar::THALL)],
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
            ..THALL.band.palette
        }),
        idioms: Some(&[Idiom::Chug, Idiom::ModalDrone]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "black",
        palette: Some(Palette {
            chords: &[Guitar(&guitar::SCOOPED)],
            ..THALL.band.palette
        }),
        tempo: Some((145.0, 175.0)),
        feel: Some(Feel::Double),
        idioms: Some(&[Idiom::Tremolo, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::RawRoom]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "deathcore",
        palette: Some(Palette {
            chords: &[Guitar(&guitar::DJENT)],
            ..THALL.band.palette
        }),
        tempo: Some((132.0, 158.0)),
        feel: Some(Feel::Double),
        fills: Some(&[FillStyle::DoubleKick, FillStyle::DropOut, FillStyle::TomRun]),
        idioms: Some(&[Idiom::Chug, Idiom::Tremolo]),
        production: Some(&[ProductionLens::ClubSlam, ProductionLens::ModernClean]),
        drive_delta: 0.12,
        shapes: Some(&[Shape::Semitones(&[0, 6, 7])]),
        scales: Some(&[Locrian, Phrygian]),
        grooves: Some(&[DEATHCORE_GROOVE]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "melodeath",
        palette: Some(Palette {
            chords: &[Guitar(&guitar::GUITAR)],
            ..THALL.band.palette
        }),
        tempo: Some((162.0, 188.0)),
        scales: Some(&[Aeolian, HarmonicMinor]),
        feel: Some(Feel::Straight),
        modulation: Some(Modulation::ModalShift),
        idioms: Some(&[Idiom::Tremolo, Idiom::ArpCascade]),
        counterpoint: Some(Counterpoint::ParallelThirds),
        production: Some(&[ProductionLens::ModernClean]),
        progressions: Some(&[&[0, 5, 6, 4], &[0, 3, 5, 6]]),
        shapes: Some(&[Shape::Degrees(&[0, 2, 4])]),
        grooves: Some(&[MELODEATH_GROOVE]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "doom",
        palette: Some(Palette {
            chords: &[Guitar(&guitar::SLUDGE)],
            lead: &[PipePad, PipePad, Guitar(&guitar::LEAD)],
            pad: &[PipePad, Cloud(&pad::DARK_PADS)],
            ..THALL.band.palette
        }),
        tempo: Some((64.0, 78.0)),
        feel: Some(Feel::Half),
        idioms: Some(&[Idiom::ModalDrone, Idiom::Chug]),
        decay_scale: 1.9,
        rhythm_bars: Some(&[2]),
        shapes: Some(&[Shape::Semitones(&[0, 7])]),
        grooves: Some(&[DOOM_GROOVE]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "ambient-thall",
        tempo: Some((88.0, 118.0)),
        riff_cycles: Some(&[7, 9, 11, 13]),
        voice_cycles: Some(&[7, 9, 11, 13]),
        idioms: Some(&[Idiom::Chug, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::ModernClean]),
        decay_scale: 1.6,
        by_name: true,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "polymetric",
        tempo: Some((105.0, 134.0)),
        riff_cycles: Some(&[5, 7, 9, 11, 13, 15]),
        voice_cycles: Some(&[5, 7, 9, 11, 13]),
        idioms: Some(&[Idiom::Chug, Idiom::Ostinato]),
        production: Some(&[ProductionLens::IntimateDry, ProductionLens::ModernClean]),
        decay_scale: 0.75,
        by_name: true,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "doom-thall",
        tempo: Some((68.0, 88.0)),
        scales: Some(&[Phrygian, Locrian]),
        feel: Some(Feel::Half),
        idioms: Some(&[Idiom::ModalDrone, Idiom::Chug]),
        production: Some(&[ProductionLens::RawRoom, ProductionLens::Cathedral]),
        decay_scale: 1.9,
        drive_delta: 0.14,
        by_name: true,
        ..StyleLens::IDENTITY
    },
];

const DUNGEON_SYNTH_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "medieval",
        tempo: Some((72.0, 96.0)),
        scales: Some(&[Dorian, Aeolian]),
        modulation: Some(Modulation::ModalShift),
        idioms: Some(&[Idiom::ModalDrone, Idiom::Lyric]),
        counterpoint: Some(Counterpoint::CanonFifth),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::WarmTape]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "winter",
        tempo: Some((62.0, 84.0)),
        scales: Some(&[Aeolian, Phrygian, Lydian]),
        idioms: Some(&[Idiom::ModalDrone, Idiom::ArpCascade]),
        production: Some(&[ProductionLens::Cathedral]),
        decay_scale: 1.75,
        drive_delta: -0.04,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "comfy",
        tempo: Some((82.0, 106.0)),
        scales: Some(&[Major, Lydian, Pentatonic]),
        swing: Some((0.06, 0.16)),
        idioms: Some(&[Idiom::Lyric, Idiom::ArpCascade]),
        counterpoint: Some(Counterpoint::ParallelThirds),
        production: Some(&[ProductionLens::WarmTape, ProductionLens::IntimateDry]),
        decay_scale: 0.72,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "kosmische",
        tempo: Some((96.0, 122.0)),
        scales: Some(&[Dorian, Lydian, Phrygian]),
        riff_cycles: Some(&[12, 14, 16]),
        voice_cycles: Some(&[6, 8, 12, 14]),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Ostinato]),
        production: Some(&[ProductionLens::WarmTape, ProductionLens::ModernClean]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "crypt",
        tempo: Some((58.0, 78.0)),
        scales: Some(&[Phrygian, Locrian, HarmonicMinor]),
        idioms: Some(&[Idiom::ModalDrone, Idiom::Chug]),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::LoFiSampler]),
        decay_scale: 1.9,
        drive_delta: 0.10,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "chiptune",
        tempo: Some((104.0, 132.0)),
        scales: Some(&[Aeolian, HarmonicMinor, Major]),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Fugue]),
        counterpoint: Some(Counterpoint::CallAnswer),
        production: Some(&[ProductionLens::LoFiSampler, ProductionLens::IntimateDry]),
        decay_scale: 0.45,
        ..StyleLens::IDENTITY
    },
];

const BLACK_METAL_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "atmospheric",
        tempo: Some((135.0, 168.0)),
        scales: Some(&[Aeolian, Dorian, Phrygian]),
        modulation: Some(Modulation::ModalShift),
        idioms: Some(&[Idiom::Tremolo, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::RawRoom]),
        decay_scale: 1.55,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "raw-lofi",
        tempo: Some((158.0, 192.0)),
        scales: Some(&[Phrygian, Locrian, HarmonicMinor]),
        idioms: Some(&[Idiom::Tremolo, Idiom::Chug]),
        production: Some(&[ProductionLens::RawRoom, ProductionLens::LoFiSampler]),
        drive_delta: 0.18,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "symphonic",
        tempo: Some((140.0, 172.0)),
        scales: Some(&[HarmonicMinor, Aeolian]),
        modulation: Some(Modulation::Dominant),
        idioms: Some(&[Idiom::Tremolo, Idiom::Fugue, Idiom::ArpCascade]),
        counterpoint: Some(Counterpoint::CanonFifth),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::ModernClean]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "dsbm",
        tempo: Some((96.0, 128.0)),
        scales: Some(&[Aeolian, Phrygian]),
        feel: Some(Feel::Half),
        idioms: Some(&[Idiom::ModalDrone, Idiom::Lyric, Idiom::Tremolo]),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::RawRoom]),
        decay_scale: 1.85,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "blackgaze",
        tempo: Some((128.0, 156.0)),
        scales: Some(&[Major, Lydian, Dorian]),
        modulation: Some(Modulation::LiftMinorThird),
        idioms: Some(&[Idiom::Tremolo, Idiom::Lyric]),
        counterpoint: Some(Counterpoint::OctaveDouble),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::WarmTape]),
        decay_scale: 1.7,
        drive_delta: -0.06,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "warmetal",
        tempo: Some((175.0, 210.0)),
        scales: Some(&[Locrian, Chromatic, Phrygian]),
        fills: Some(&[FillStyle::DoubleKick, FillStyle::SnareRush]),
        idioms: Some(&[Idiom::Chug, Idiom::Tremolo]),
        production: Some(&[ProductionLens::RawRoom, ProductionLens::ClubSlam]),
        drive_delta: 0.22,
        ..StyleLens::IDENTITY
    },
];

const BAROQUE_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "fugue",
        tempo: Some((96.0, 122.0)),
        scales: Some(&[HarmonicMinor, Major, Dorian]),
        modulation: Some(Modulation::Dominant),
        idioms: Some(&[Idiom::Fugue]),
        counterpoint: Some(Counterpoint::CanonFifth),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::IntimateDry]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "concerto",
        tempo: Some((114.0, 140.0)),
        scales: Some(&[Major, HarmonicMinor]),
        modulation: Some(Modulation::Dominant),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Fugue]),
        counterpoint: Some(Counterpoint::CallAnswer),
        production: Some(&[ProductionLens::ModernClean, ProductionLens::Cathedral]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "toccata",
        tempo: Some((124.0, 148.0)),
        scales: Some(&[HarmonicMinor, PhrygianDominant, Dorian]),
        modulation: Some(Modulation::ModalShift),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Tremolo]),
        counterpoint: Some(Counterpoint::OctaveDouble),
        production: Some(&[ProductionLens::Cathedral]),
        decay_scale: 1.5,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "sarabande",
        tempo: Some((66.0, 88.0)),
        scales: Some(&[HarmonicMinor, Dorian, Aeolian]),
        swing: Some((0.08, 0.18)),
        riff_cycles: Some(&[12]),
        voice_cycles: Some(&[12]),
        idioms: Some(&[Idiom::Lyric, Idiom::ModalDrone]),
        counterpoint: Some(Counterpoint::ParallelThirds),
        production: Some(&[ProductionLens::IntimateDry, ProductionLens::WarmTape]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "galant",
        tempo: Some((106.0, 128.0)),
        scales: Some(&[Major, Lydian]),
        swing: Some((0.04, 0.12)),
        modulation: Some(Modulation::Dominant),
        idioms: Some(&[Idiom::Lyric, Idiom::CallResponse]),
        counterpoint: Some(Counterpoint::ParallelThirds),
        production: Some(&[ProductionLens::IntimateDry, ProductionLens::ModernClean]),
        ..StyleLens::IDENTITY
    },
];

const BREAKCORE_STYLES: &[StyleLens] = &[
    StyleLens {
        name: "dark",
        scales: Some(&[Phrygian, Locrian, PhrygianDominant]),
        idioms: Some(&[Idiom::Ostinato, Idiom::Chug]),
        production: Some(&[ProductionLens::RawRoom, ProductionLens::ClubSlam]),
        drive_delta: 0.12,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "jungle",
        tempo: Some((162.0, 176.0)),
        scales: Some(&[Dorian, Aeolian]),
        swing: Some((0.08, 0.18)),
        idioms: Some(&[Idiom::CallResponse, Idiom::ModalDrone]),
        production: Some(&[ProductionLens::WarmTape, ProductionLens::LoFiSampler]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "mashcore",
        tempo: Some((185.0, 212.0)),
        scales: Some(&[Major, HarmonicMinor, Aeolian]),
        modulation: Some(Modulation::LiftHalfStep),
        idioms: Some(&[Idiom::ArpCascade, Idiom::CallResponse]),
        production: Some(&[ProductionLens::ClubSlam]),
        drive_delta: 0.18,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "lolicore",
        tempo: Some((180.0, 204.0)),
        scales: Some(&[Major, Lydian]),
        modulation: Some(Modulation::LiftMinorThird),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Lyric]),
        counterpoint: Some(Counterpoint::OctaveDouble),
        production: Some(&[ProductionLens::ModernClean, ProductionLens::ClubSlam]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "neurofunk",
        tempo: Some((170.0, 178.0)),
        scales: Some(&[Phrygian, Chromatic, Locrian]),
        idioms: Some(&[Idiom::CallResponse, Idiom::Chug]),
        production: Some(&[ProductionLens::ClubSlam, ProductionLens::IntimateDry]),
        decay_scale: 0.65,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "raggacore",
        tempo: Some((172.0, 188.0)),
        scales: Some(&[Aeolian, Dorian]),
        swing: Some((0.12, 0.24)),
        idioms: Some(&[Idiom::Ostinato, Idiom::CallResponse]),
        production: Some(&[ProductionLens::LoFiSampler, ProductionLens::WarmTape]),
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "blackgaze",
        tempo: Some((166.0, 184.0)),
        scales: Some(&[Major, Lydian, Dorian]),
        idioms: Some(&[Idiom::Tremolo, Idiom::Lyric]),
        production: Some(&[ProductionLens::Cathedral, ProductionLens::WarmTape]),
        decay_scale: 1.6,
        ..StyleLens::IDENTITY
    },
    StyleLens {
        name: "idm-drill",
        tempo: Some((158.0, 182.0)),
        riff_cycles: Some(&[7, 9, 11, 13, 15]),
        voice_cycles: Some(&[7, 9, 11, 13]),
        idioms: Some(&[Idiom::ArpCascade, Idiom::Fugue]),
        counterpoint: Some(Counterpoint::CanonFifth),
        production: Some(&[ProductionLens::IntimateDry, ProductionLens::ModernClean]),
        ..StyleLens::IDENTITY
    },
];

pub const REGISTRY: &[GenreStyles] = &[
    GenreStyles {
        genre: "trap",
        base: &TRAP,
        styles: TRAP_STYLES,
    },
    GenreStyles {
        genre: "dubstep",
        base: &DUBSTEP,
        styles: DUBSTEP_STYLES,
    },
    GenreStyles {
        genre: "thall",
        base: &THALL,
        styles: THALL_STYLES,
    },
    GenreStyles {
        genre: "dungeon synth",
        base: &DUNGEON_SYNTH,
        styles: DUNGEON_SYNTH_STYLES,
    },
    GenreStyles {
        genre: "black metal",
        base: &BLACK_METAL,
        styles: BLACK_METAL_STYLES,
    },
    GenreStyles {
        genre: "baroque",
        base: &BAROQUE,
        styles: BAROQUE_STYLES,
    },
    GenreStyles {
        genre: "breakcore",
        base: &BREAKCORE,
        styles: BREAKCORE_STYLES,
    },
];

fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace('-', " ")
}

/// Finds the registry entry for a parent genre (accepting hyphenated or spaced names).
impl GenreStyles {
    /// Which style song `number` draws: any but those reached by name only.
    pub fn drawn(&self, number: u64) -> Option<usize> {
        let mut eligible = (self.styles.iter().enumerate()).filter(|(_, lens)| !lens.by_name);
        let count = (eligible.clone().count() as u64).max(1);
        let choice = Draw(number).stream("style") % count;
        eligible.nth(choice as usize).map(|(index, _)| index)
    }
}

pub fn genre_entry(name: &str) -> Option<&'static GenreStyles> {
    let want = normalize_name(name);
    REGISTRY.iter().find(|e| normalize_name(e.genre) == want)
}

/// Resolves a parent genre + optional subgenre style + optional cross-genre hybrid
/// + optional production lens override into a ready-to-compose [`GenreSpec`].
pub fn resolve(
    genre: &str,
    style: Option<&str>,
    hybrid_genre: Option<&str>,
    hybrid_mode: HybridMode,
    production: Option<ProductionLens>,
    seed: u64,
) -> Option<GenreSpec> {
    let entry = genre_entry(genre)?;
    let mut spec = *entry.base;
    if let Some(style_name) = style {
        let want = style_name.trim();
        if !want.is_empty() && want != "auto" && want != "default" {
            let lens = entry
                .styles
                .iter()
                .find(|l| l.name.eq_ignore_ascii_case(want))?;
            spec = spec.apply(lens);
        } else if want == "auto"
            && let Some(lens) = entry.drawn(seed).and_then(|i| entry.styles.get(i))
        {
            spec = spec.apply(lens);
        }
    }
    if hybrid_mode != HybridMode::None
        && let Some(other_name) = hybrid_genre
        && let Some(other) = genre_entry(other_name)
    {
        spec = GenreSpec::hybrid(&spec, other.base, hybrid_mode, seed);
    }
    if let Some(prod) = production {
        let slice: &'static [ProductionLens] = match prod {
            ProductionLens::ModernClean => &[ProductionLens::ModernClean],
            ProductionLens::WarmTape => &[ProductionLens::WarmTape],
            ProductionLens::RawRoom => &[ProductionLens::RawRoom],
            ProductionLens::Cathedral => &[ProductionLens::Cathedral],
            ProductionLens::LoFiSampler => &[ProductionLens::LoFiSampler],
            ProductionLens::ClubSlam => &[ProductionLens::ClubSlam],
            ProductionLens::IntimateDry => &[ProductionLens::IntimateDry],
        };
        spec.band.production = slice;
    }
    Some(spec)
}
