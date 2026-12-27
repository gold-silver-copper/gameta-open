//! The sounds a page can name.
use synth::instruments::node;

/// Beat-rate bias, vowel and spectral ceiling of a modulated bass.
#[derive(Clone, Copy, Debug)]
pub struct Vowel {
    pub fast: f32,
    pub depth: f32,
    pub fold: f32,
    pub throat: f32,
    pub drive_db: f32,
    pub ceiling_hz: f32,
    pub width: f32,
    /// When true, fold and throat stay 0 at every heat, speed and reply.
    pub smooth: bool,
}

const BROSTEP_BASS: Vowel = Vowel {
    fast: 0.5,
    depth: 1.0,
    fold: 0.17,
    throat: 0.28,
    drive_db: 6.0,
    ceiling_hz: 6600.0,
    width: 1.35,
    smooth: false,
};

/// How a character of the wobble's ([`node::wobble::CHARACTERS`]) is ridden:
/// opened and shut, all else its own.
pub const OWN: Vowel = Vowel {
    fast: 0.5,
    depth: 1.0,
    fold: 0.0,
    throat: 0.0,
    drive_db: 0.0,
    ceiling_hz: 6600.0,
    width: 1.1,
    smooth: true,
};

/// Named bass sounds, shared by the page reader and its instrument list.
pub const BASSES: &[(&str, Sound)] = &[
    (
        "brostep-bass",
        Sound::Formant(&node::wobble::GROWL, &BROSTEP_BASS),
    ),
    (
        "riddim-bass",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    // A tight pair keeps the fifth from beating through a rate change.
                    ratio: 1.5,
                    detune: 5.0,
                    ..dsp::wobble::Patch::GROWL
                },
                ..node::wobble::GROWL
            },
            &Vowel {
                fast: 0.325,
                depth: 0.88,
                fold: 0.08,
                throat: 0.46,
                drive_db: 4.0,
                ceiling_hz: 4800.0,
                ..BROSTEP_BASS
            },
        ),
    ),
    (
        "tearout-bass",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    feedback: 1.25,
                    ..dsp::wobble::Patch::GROWL
                },
                ..node::wobble::GROWL
            },
            &Vowel {
                fast: 0.75,
                depth: 1.0,
                fold: 0.37,
                throat: 0.12,
                drive_db: 10.0,
                ceiling_hz: 7100.0,
                ..BROSTEP_BASS
            },
        ),
    ),
    (
        "deep-bass",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    sub: 1.05,
                    level: 0.5,
                    makeup: 4.2,
                    ..dsp::wobble::Patch::WOBBLE
                },
                ..node::wobble::WOBBLE
            },
            &Vowel {
                fast: 0.25,
                depth: 0.56,
                fold: -0.12,
                throat: -0.15,
                drive_db: -2.0,
                ceiling_hz: 2300.0,
                width: 0.65,
                smooth: false,
            },
        ),
    ),
    (
        "colorbass-bass",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    detune: 23.0,
                    ..dsp::wobble::Patch::WOBBLE
                },
                ..node::wobble::WOBBLE
            },
            &Vowel {
                fast: 0.5,
                depth: 0.86,
                fold: 0.04,
                throat: 0.21,
                drive_db: 3.0,
                ceiling_hz: 6300.0,
                ..BROSTEP_BASS
            },
        ),
    ),
    (
        "smooth-wobble",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    detune: 12.0,
                    unison: 14.0,
                    noise: 0.01,
                    cutoff: (95.0, 2500.0),
                    resonance: 2.8,
                    talk: 0.0,
                    drive: 2.3,
                    body: 0.45,
                    after: (115.0, 4200.0),
                    after_q: 1.2,
                    open: 1.25,
                    sub: 0.88,
                    warmth: 0.14,
                    level: 0.5,
                    makeup: 3.6,
                    ..dsp::wobble::Patch::WOBBLE
                },
                ..node::wobble::WOBBLE
            },
            &Vowel {
                fast: 0.35,
                depth: 0.90,
                fold: 0.0,
                throat: 0.0,
                drive_db: 1.5,
                ceiling_hz: 6600.0,
                width: 0.95,
                smooth: true,
            },
        ),
    ),
    (
        "smooth-growl",
        Sound::Formant(
            &node::wobble::WobblePreset {
                patch: dsp::wobble::Patch {
                    detune: 28.0,
                    unison: 24.0,
                    noise: 0.025,
                    cutoff: (95.0, 2900.0),
                    resonance: 4.3,
                    talk: 0.0,
                    drive: 3.1,
                    body: 0.45,
                    after: (110.0, 4500.0),
                    after_q: 2.0,
                    open: 1.55,
                    sub: 0.72,
                    warmth: 0.18,
                    level: 0.5,
                    makeup: 2.5,
                    ..dsp::wobble::Patch::WOBBLE
                },
                ..node::wobble::WOBBLE
            },
            &Vowel {
                fast: 0.5,
                depth: 0.96,
                fold: 0.0,
                throat: 0.0,
                drive_db: 2.5,
                ceiling_hz: 6600.0,
                width: 1.3,
                smooth: true,
            },
        ),
    ),
];

/// What a player is hired on.
#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Tone(node::BandPreset),
    /// The 808 as a bass.
    Eight(node::EightPreset),
    Guitar(&'static node::GuitarPreset),
    Wub(&'static node::WobblePreset),
    Formant(&'static node::WobblePreset, &'static Vowel),
    Cloud(&'static node::PadPreset),
    Lute(node::LutePreset),
    Bars(&'static node::StruckPreset),
    Harpsichord,
    Clavinet,
    /// An electric piano.
    Tines(&'static node::TinesPreset),
    Choir(&'static node::ChoirPreset),
    Grand,
    Pipes,
    PipePad,
    Wheels,
    Acid,
    SawPad,
    SawLead,
    /// A woodwind row (flute, bansuri, ney, clarinet, oboe).
    Wood(node::WoodPreset),
    /// One of the hand-played instruments (kora, shakuhachi, steel pan).
    Hand(synth::instruments::Played),
    Sitar,
    Pluck,
    /// A synth of drawn waves (strings, glass).
    Wave(node::WaveSynth),
    /// A synth that is struck (struck reese, struck acid, stab, synth lead).
    Struck(synth::instruments::Model),
    /// A channel of an old console.
    Chip(&'static node::ChipPreset),
    Violin,
    Viola,
    Cello,
    Upright,
    /// Low strings bowed together: a player a line.
    BowedLow,
}
