#![doc = include_str!("../README.md")]

/// The sample rate every program renders and plays at, in Hz: the blocks
/// take any rate, and the instruments, the songs and the sound card use this one.
pub const SR: f32 = 44_100.0;

pub mod amp;
pub mod bass808;
mod blown;
pub mod brass;
pub mod cello;
pub mod chorus;
pub mod clavinet;
pub mod combine;
pub mod delay;
pub mod drive;
pub mod drum;
pub mod dust;
pub mod dynamics;
pub mod env;
pub mod filter;
pub mod gate;
pub mod guitar;
pub mod harpsichord;
pub mod instrument;
pub mod kitbody;
pub mod machine;
pub mod master;
pub mod measure;
pub mod modal;
pub mod modulate;
pub mod noise;
pub mod organ;
pub mod osc;
pub mod pan;
pub mod part;
pub mod piano;
pub mod plucked;
pub mod read;
pub mod resample;
pub mod rest;
pub mod restore;
pub mod reverb;
pub mod ring;
pub mod shape;
pub mod smooth;
pub mod space;
pub mod string;
#[allow(dead_code)]
pub mod string_old;
pub mod struck;
pub mod sung;
pub mod tape;
pub mod tines;
pub mod tonewheels;
pub mod truepeak;
mod tube;
pub mod width;
pub mod wind;
pub mod wobble;

pub use amp::{Amp, Cab, Triodes};
pub use bass808::{Bass808, Tone808};
pub use brass::{Brass, Patch as BrassPatch, Turns as BrassTurns};
pub use cello::Bowing;
pub use chorus::{Chorus, Ensemble, Phaser};
pub use clavinet::{Blow as ClavinetBlow, Clavinet, Panel};
pub use combine::{Delayed, Dry, Identity, Late, Mute, Oversampled, Series, Stereo};
pub use delay::Echo;
pub use drive::{Drive, DriveDry};
pub use drum::{Cymbal, Drum, DrumTone, Kick, MEMBRANE, Metal, MetalTone};
pub use dust::Dust;
pub use dynamics::{Compressor, Limiter};
pub use env::Adsr;
pub use filter::{
    Acid, AcidStep, Biquad, DiodeLadder, Formant, KWeighting, Ladder, Mode, OnePole, Svf, SvfMode,
    SvfOut,
};
pub use gate::{Ducker, Follower, Gate};
pub use guitar::{Guitar, Patch as GuitarPatch, Rig, Touch, Voicing};
pub use harpsichord::{
    Harpsichord, Pluck as HarpsichordPluck, Stand as HarpsichordStand, Stops as HarpsichordStops,
};
pub use instrument::{Pad, Supersaw, Wash};
pub use machine::{Clap808, Cowbell808, Cymbal808, Hat808, Kick808, Snare808, Tom808};
pub use machine::{Clap909, Hat909, Kick909, Ride909, Snare909, Tom909};
pub use master::{Clip, Glue, Master, MasterSettings, master};
pub use modal::Modal;
pub use modulate::Vibrato;
pub use noise::{Brown, Pink, White};
pub use organ::{Kind as Pipe, Loft, Organ, Press, Rank, Registration, Stop};
pub use osc::{FmPair, Osc, Phase, Unison, Wave};
pub use pan::equal_power;
pub use part::{Changed, Control, Driven, Frame, Io, Key, Onset, Param, Part, Rate, Table};
pub use piano::{Blow as PianoBlow, Piano, Stand as PianoStand, Touch as Keystroke};
pub use plucked::{Course, Lute, Neck, Picking, Pluck, Plucked};
pub use resample::Resampler;
pub use restore::Restore;
pub use reverb::{Plate, Reverb};
pub use ring::Ring;
pub use shape::{AdaaSoftClip, AdaaTanh, fold, soft};
pub use smooth::{Smoother, coef, glide, lerp};
pub use string::KsString;
pub use struck::{Idiophone, Moves, Stick, Stroke, Struck};
pub use sung::{Choir, Part as VoicePart, Sing, Singers, Vowel};
pub use tape::Tape;
pub use tines::{Press as TinePress, Setup as TineSetup, Tines, Tremolo};
pub use tonewheels::{Drawn as Drawbars, Speaker, Tonewheels};
pub use truepeak::TruePeak;
pub use width::{Crush, Send, Utility, Width, WidthDry};
pub use tube::Breath;
pub use wind::{Bore, Habits, Mouth, Patch as WindPatch, Turns as WindTurns, Wind};
pub use wobble::{Mouth as Wobbling, Patch as WobblePatch, Wobble};

/// The name a note is given as it is played, by which it is bent or
/// let go alone later. Never 0: a note with no name has none.
pub type Tag = std::num::NonZeroU32;

/// A MIDI note number (69 is A 440) as a frequency in Hz; fractions bend.
pub fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// A knob, a level or a stroke's loudness held to 0..1: past the ends is
/// the end, and one that is no number is 0.
pub(crate) fn unit(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// A setting held within `lo` and `hi`; one that is no number is `or`.
pub fn held(x: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if x.is_finite() { x.clamp(lo, hi) } else { or }
}

/// Whether two pitches (Hz) are one note: within a quarter tone of each
/// other. The one rule for which player has a note asked for again.
pub(crate) fn same_note(a: f32, b: f32) -> bool {
    (a / b).ln().abs() <= 0.029
}

/// The furthest a bend or a slide goes, in semitones: an octave.
pub(crate) const FAR: i8 = 12;

/// Where a bend is asked to (semitones from the note), held to [`FAR`]
/// either way: none for one that is no number, which bends nothing.
pub(crate) fn bend(to: f32) -> Option<f32> {
    let far = f32::from(FAR);
    to.is_finite().then(|| to.clamp(-far, far))
}

/// The rate a block is built for: `rate` where it is one (1 Hz to 768
/// kHz, so no buffer sized by it is huge), [`SR`] where it is none (not a
/// number, or not above 0).
pub fn rate(rate: f32) -> f32 {
    if rate.is_finite() && rate > 0.0 {
        rate.clamp(1.0, 768_000.0)
    } else {
        SR
    }
}

/// Tests count allocations inside `assert_no_alloc` scopes.
#[cfg(test)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[cfg(test)]
mod tests;
