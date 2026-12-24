//! Independent musical choices. The name is for a listener, never a draw
//! key. The door chooses each player separately from its composition.
use super::{RoleMask, Scale};
use crate::pattern::score::Role;
use synth::instruments::node::{self, Drum};

#[derive(Clone, Copy, Debug)]
pub struct GenreSpec {
    pub name: &'static str,
    pub form: FormSpec,
    pub harmony: HarmonySpec,
    pub rhythm: RhythmSpec,
    pub voices: VoiceSpec,
    pub decay: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct FormSpec {
    pub tempo: (f32, f32),
    /// Inclusive tonic pitch classes.
    pub key: (i32, i32),
    /// Default section blueprint when `archetypes` is empty.
    pub sections: &'static [SectionSpec],
    /// Pool of distinct section blueprints drawn per seed. Empty falls back to `sections`.
    pub archetypes: &'static [&'static [SectionSpec]],
    /// When true, later Hard passes evolve active roles and section proportions vary per seed.
    pub pass_evolution: bool,
    pub target_secs: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SectionSpec {
    pub name: &'static str,
    pub role: Role,
    /// Relative lengths at the written tempo. Every section gets a bar.
    pub bars: u16,
    pub energy: f32,
    pub active: RoleMask,
}

/// How tonal center and mode evolve across sections of a single piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modulation {
    /// Stay in the drawn tonic and scale throughout.
    #[default]
    None,
    /// Shift to the dominant (+7 semitones) on middle/contrasting sections, returning home.
    Dominant,
    /// Lift the final Hard section up a semitone (+1).
    LiftHalfStep,
    /// Lift the final Hard section up a minor third (+3).
    LiftMinorThird,
    /// Pivot to a secondary scale from `HarmonySpec::scales` in Quiet/late sections.
    ModalShift,
    /// Draw a policy from the seed among Dominant, LiftHalfStep, LiftMinorThird, ModalShift.
    Any,
}

impl Modulation {
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "static",
            Self::Dominant => "dominant",
            Self::LiftHalfStep => "lift+1",
            Self::LiftMinorThird => "lift+3",
            Self::ModalShift => "modal-shift",
            Self::Any => "any",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HarmonySpec {
    pub scales: &'static [Scale],
    /// Legacy 4-bar progressions used when `progressions` is empty.
    pub rows: &'static [[i32; 4]],
    /// Variable-length progressions (2..=8 chords) drawn per seed. Empty falls back to `rows`.
    pub progressions: &'static [&'static [i32]],
    /// Successive chord shapes above the root.
    pub shapes: &'static [Shape],
    pub bars_per_chord: u8,
    /// Pool of harmonic rhythms (bars per chord) drawn per seed. Empty falls back to `bars_per_chord`.
    pub rhythm_bars: &'static [u8],
    /// Probability (0..=1) of substituting a borrowed/diatonic contrast chord on reply bars.
    pub borrow: f32,
    /// Sectional tonal/modal evolution policy.
    pub modulation: Modulation,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Degrees(&'static [i32]),
    Semitones(&'static [i32]),
}

/// Drum turnaround vocabulary at phrase boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillStyle {
    None,
    TomRun,
    SnareRush,
    GhostBreak,
    DropOut,
    DoubleKick,
    Cadence,
}

#[derive(Clone, Copy, Debug)]
pub struct RhythmSpec {
    pub grid: u8,
    pub feel: Feel,
    /// When true, answer phrases in Hard sections escalate feel (`Half -> Straight`,
    /// `Straight -> Double`). Keep false for strict half-time or drumless feels.
    pub feel_shift: bool,
    /// Default groove used when `grooves` is empty.
    pub groove: &'static [Pulse],
    /// Pool of distinct groove templates drawn per seed (and varied on later passes).
    pub grooves: &'static [&'static [Pulse]],
    /// Rational microtiming swing range `(lo, hi)` in `0.0..=0.35`.
    pub swing: (f32, f32),
    /// Polymetric kick/cycle lengths in grid steps (e.g. `&[7, 9, 11, 13, 15, 16]`).
    /// Empty uses the bar `grid` directly.
    pub riff_cycles: &'static [u8],
    /// Turnaround fill styles drawn per seed. Empty uses the default alternating fill.
    pub fills: &'static [FillStyle],
    /// Chance of a hat ratchet, and its rate in strokes per beat.
    pub roll: f32,
    pub roll_rate: u8,
    pub fill: f32,
    pub density: &'static [(Role, f32)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    /// No automatic snare backbeat — only groove pulses speak (e.g. orchestral timpani).
    None,
    Half,
    Straight,
    Double,
}

#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    pub drum: Drum,
    /// Bits from the downbeat, one per grid cell. The second mask answers
    /// on odd bars. Snare masks are additional to the feel's backbeat.
    pub masks: [u32; 2],
    pub velocity: f32,
}

/// Orthogonal melodic and riff contour grammar (strictly genre-blind).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Idiom {
    /// Balanced stepwise motion with occasional 3rd/5th leaps and breathing rests.
    #[default]
    Lyric,
    /// A neighbouring tone resolving to a steady anchor.
    Lean,
    /// Hypnotic sparse 2–4 note minor-2nd/minor-3rd/octave ostinato with wide rests.
    Ostinato,
    /// Low-register syncopated palm-mute chug: repeated roots + b2/tritone stabs.
    Chug,
    /// Rapid continuous 16th-note tremolo alternating against a pedal tone + wide leaps.
    Tremolo,
    /// Disciplined stepwise subject with characteristic 4th/5th head leap for imitation.
    Fugue,
    /// Punchy 1-bar aggressive gesture followed by deliberate negative space.
    CallResponse,
    /// Slow, spacious modal chant over open fifths with long held tones.
    ModalDrone,
    /// Sweeping broken-chord cascade spanning wide octaves.
    ArpCascade,
}

impl Idiom {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lyric => "lyric",
            Self::Lean => "lean",
            Self::Ostinato => "ostinato",
            Self::Chug => "chug",
            Self::Tremolo => "tremolo",
            Self::Fugue => "fugue",
            Self::CallResponse => "call-response",
            Self::ModalDrone => "modal-drone",
            Self::ArpCascade => "arp-cascade",
        }
    }
}

/// How the Colour voice dialogues with Lead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Counterpoint {
    #[default]
    Independent,
    /// Imitative canon answering Lead 2 beats later at the fifth (+4 scale degrees).
    CanonFifth,
    /// Answers during Lead's resting bars/beats.
    CallAnswer,
    /// Doubles Lead a diatonic third above.
    ParallelThirds,
    /// Doubles Lead an octave higher on climactic passes.
    OctaveDouble,
    /// Shimmering upper pedal tone with subtle modal turns.
    PedalCounter,
}

#[derive(Clone, Copy, Debug)]
pub struct VoiceSpec {
    pub bass: PartSpec,
    pub chords: PartSpec,
    pub lead: PartSpec,
    pub pad: PartSpec,
    pub colour: PartSpec,
    /// Choices for a two-bar theme, in sixteenths.
    pub lengths: &'static [u8],
    /// Melodic/riff idioms drawn per seed. Empty uses `Idiom::Lyric`.
    pub idioms: &'static [Idiom],
    /// How `colour` answers `lead`.
    pub counterpoint: Counterpoint,
    /// Optional polymetric cycle lengths in sixteenths for pitched riff parts (Bass/Chords).
    pub riff_cycles: &'static [u8],
    /// When true, bass keeps its written pocket mask on answer bars (kick-locked).
    pub lock_bass: bool,
    /// In hard sections, leave new cymbal attacks out of chord rests longer than this.
    pub cymbal_rest: Option<crate::pattern::time::Q>,
    pub riser: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Root,
    Stack,
    Arpeggio,
    Motif,
    /// Leave the last beat of every two-bar call to the answering voice.
    Hook {
        gate: crate::pattern::time::Q,
        octaves: bool,
    },
    /// Strike on the written mask and release after at most an eighth.
    Stabs,
    Sustain,
}

#[derive(Clone, Copy, Debug)]
pub struct PartSpec {
    pub figure: Figure,
    /// Inclusive MIDI range.
    pub range: (u8, u8),
    /// Sixteenth masks, question and reply. Motifs take their own rhythm;
    /// sustains re-articulate only on chord changes or a new section.
    pub masks: [u16; 2],
    pub density: f32,
    pub octave: f32,
    pub short: f32,
    pub accent: f32,
    pub joined: f32,
    pub glide: f32,
}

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
}

const BROSTEP_BASS: Vowel = Vowel {
    fast: 0.5,
    depth: 1.0,
    fold: 0.17,
    throat: 0.28,
    drive_db: 6.0,
    ceiling_hz: 6600.0,
    width: 1.35,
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
];

/// A seat recipe, not a source/target conversion. Typed references keep
/// patches out of the copied spec and permit mixing independent catalogues.
#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Kit(node::KitPreset),
    Tone(node::BandPreset),
    Guitar(&'static node::GuitarPreset),
    Wub(&'static node::WobblePreset),
    Formant(&'static node::WobblePreset, &'static Vowel),
    Cloud(&'static node::PadPreset),
    Lute(node::LutePreset),
    Bars(&'static node::StruckPreset),
    Choir(&'static node::ChoirPreset),
    Grand,
    Pipes,
    PipePad,
    Wheels,
    Acid,
    SawPad,
    SawLead,
    Koto,
    /// A woodwind row (flute, bansuri, ney, clarinet, oboe).
    Wood(node::WoodPreset),
    /// The nylon-string guitar.
    Nylon,
    /// One of the hand-played instruments (kora, shakuhachi, steel pan).
    Hand(synth::instruments::Played),
    Sitar,
    Pluck,
    Violin,
    Viola,
    Cello,
    Upright,
}
