//! Independent musical choices. The name is for a listener, never a draw
//! key. Every fragment is Copy so a new style is a struct update.
use super::{Band, RoleMask, Scale};
use crate::score::Role;
use instruments::node::{self, Drum};

#[derive(Clone, Copy, Debug)]
pub struct GenreSpec {
    pub name: &'static str,
    pub form: FormSpec,
    pub harmony: HarmonySpec,
    pub rhythm: RhythmSpec,
    pub voices: VoiceSpec,
    pub band: BandSpec,
}

#[derive(Clone, Copy, Debug)]
pub struct FormSpec {
    pub tempo: (f32, f32),
    /// Inclusive tonic pitch classes.
    pub key: (i32, i32),
    pub sections: &'static [SectionSpec],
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

#[derive(Clone, Copy, Debug)]
pub struct HarmonySpec {
    pub scales: &'static [Scale],
    pub rows: &'static [[i32; 4]],
    /// Successive chord shapes above the root.
    pub shapes: &'static [Shape],
    pub bars_per_chord: u8,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Degrees(&'static [i32]),
    Semitones(&'static [i32]),
}

#[derive(Clone, Copy, Debug)]
pub struct RhythmSpec {
    pub grid: u8,
    pub feel: Feel,
    pub groove: &'static [Pulse],
    /// Chance of a hat ratchet, and its rate in strokes per beat.
    pub roll: f32,
    pub roll_rate: u8,
    pub fill: f32,
    pub density: &'static [(Role, f32)],
}

#[derive(Clone, Copy, Debug)]
pub enum Feel {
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

#[derive(Clone, Copy, Debug)]
pub struct VoiceSpec {
    pub bass: PartSpec,
    pub chords: PartSpec,
    pub lead: PartSpec,
    pub pad: PartSpec,
    pub colour: PartSpec,
    /// Choices for a two-bar theme, in sixteenths.
    pub lengths: &'static [u8],
    pub riser: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Figure {
    Root,
    Stack,
    Arpeggio,
    Motif,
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

/// A seat recipe, not a source/target conversion. Typed references keep
/// patches out of the copied spec and permit mixing independent catalogues.
#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Kit(node::KitPreset),
    Reel(node::KitPreset, super::tape::ChopSpec),
    Tone(node::BandPreset),
    Guitar(&'static node::GuitarPreset),
    Wub(&'static node::WobblePreset),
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
    Sitar,
    Pluck,
    Violin,
    Viola,
    Cello,
    Upright,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub name: &'static str,
    pub drums: &'static [Sound],
    pub bass: &'static [Sound],
    pub chords: &'static [Sound],
    pub lead: &'static [Sound],
    pub pad: &'static [Sound],
    pub colour: &'static [Sound],
}

#[derive(Clone, Copy, Debug)]
pub struct BandSpec {
    /// The authored house line-up, also available via build().
    pub players: fn() -> Band,
    pub palette: Palette,
    pub decay: f32,
    pub drive: f32,
}

impl BandSpec {
    pub fn build(&self) -> Band {
        self.build_seeded(0)
    }

    pub fn build_seeded(&self, seed: u64) -> Band {
        let mut band = if seed == 0 {
            (self.players)()
        } else {
            self.palette.draw(seed)
        };
        band.desk.space.decay = self.decay;
        band.desk.master.drive = self.drive;
        band
    }
}
