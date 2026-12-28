//! The instrument library: the rack's FM, wavetable, acid and pad patches.

use super::adsr;
use super::fm::{Fm, Op, op};
use super::wavetable::Wave;
use crate::instruments::node::synth::SynthPreset;
use crate::instruments::{Family, Kind};
use dsp::Vibrato;

/// A pad of the rack: its envelope, how open its ladders are (0..1), the
/// saws' detune (cents) and its level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub amp: super::Adsr,
    pub bright: f32,
    pub spread: f32,
    pub gain: f32,
}

/// An acid line: the cutoff (Hz) its envelope starts from, how far the
/// envelope lifts it (0..1); on an accented note, how many octaves
/// further its accent knob opens the filter at the stroke and how many
/// times louder it is; its resonance (0..1), how hard the ladder is
/// driven, its loudness's envelope and its level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acid {
    pub cutoff: f32,
    pub sweep: f32,
    pub accent: f32,
    pub louder: f32,
    pub res: f32,
    pub drive: f32,
    /// How hard what the filter lets out is driven (1: not at all).
    pub burn: f32,
    pub amp: super::Adsr,
    pub gain: f32,
}

const fn fm(ops: [Op; 4], route: ([u8; 4], u8), feedback: f32, gain: f32) -> Fm {
    Fm {
        ops,
        mods: route.0,
        carriers: route.1,
        feedback,
        vibrato: Vibrato {
            rate: 0.0,
            depth: 0.0,
            delay: 0.0,
        },
        glide: 0.0,
        scoop: 0.0,
        gain,
    }
}

const fn beat(mut o: Op, hz: f32) -> Op {
    o.hz = hz;
    o
}

const fn wave(set: u8, amp: super::Adsr, gain: f32) -> Wave {
    Wave {
        set,
        morph: (0.5, 0.5, 0.5),
        lfo: (0.0, 0.0),
        amp,
        cutoff: (30.0, 0.0, 0.1),
        q: 0.9,
        vibrato: Vibrato {
            rate: 0.0,
            depth: 0.0,
            delay: 0.0,
        },
        detune: 0.0,
        glide: 0.0,
        gain,
    }
}

const fn vib(rate: f32, depth: f32, delay: f32) -> Vibrato {
    Vibrato { rate, depth, delay }
}

// ---- The synths' rows ([`crate::instruments::node::synth`]) ----

/// a small reedy mouth instrument, bends up into each note.
pub const HARMONICA: SynthPreset<Fm> = SynthPreset {
    name: "harmonica",
    family: Family::FreeReed,
    kind: Kind::Lead,
    says: "a small reedy mouth instrument, bends up into each note",
    sound: Fm {
        vibrato: vib(5.4, 0.22, 0.45),
        glide: 0.04,
        scoop: 1.2,
        ..fm(
            [
                op(1.0, 0.9, adsr(0.035, 0.5181347, 0.8, 0.2417962)),
                op(1.0, 2.1, adsr(0.03, 0.69084626, 0.75, 0.25906736)),
                op(3.0, 0.7, adsr(0.02, 0.5181347, 0.5, 0.17271157)),
                op(2.0, 0.5, adsr(0.02, 0.8635578, 0.6, 0.17271157)),
            ],
            Fm::STACK,
            0.45,
            0.32,
        )
    },
    mono: true,
};

/// a buzzing Indian string instrument, glides between notes.
pub const SITAR: SynthPreset<Fm> = SynthPreset {
    name: "sitar",
    family: Family::Jawari,
    kind: Kind::Lead,
    says: "a buzzing Indian string instrument, glides between notes",
    sound: Fm {
        glide: 0.12,
        ..fm(
            [
                op(1.0, 0.85, adsr(0.001, 5.52677, 0.0, 1.2089809)),
                op(1.0, 1.1, adsr(0.001, 2.763385, 0.2, 0.8635578)),
                op(3.01, 1.6, adsr(0.002, 1.554404, 0.3, 0.69084626)),
                op(7.0, 1.4, adsr(0.06, 2.0725389, 0.2, 0.69084626)),
            ],
            Fm::TREE,
            0.3,
            0.38,
        )
    },
    mono: true,
};

/// a round synth low end with a hard start, held while pressed.
pub const BASS: SynthPreset<Fm> = SynthPreset {
    name: "bass",
    family: Family::Synth,
    kind: Kind::Bass,
    says: "a round synth low end with a hard start, held while pressed",
    sound: fm(
        [
            op(1.0, 0.9, adsr(0.002, 1.554404, 0.5, 0.20725387)),
            op(1.0, 1.7, adsr(0.001, 0.4317789, 0.3, 0.17271157)),
            op(0.5, 0.4, adsr(0.001, 0.8635578, 0.2, 0.17271157)),
            op(3.0, 0.3, adsr(0.001, 0.08635578, 0.0, 0.08635578)),
        ],
        Fm::STACK,
        0.1,
        0.5,
    ),
    mono: true,
};

/// a big wooden double bass, plucked: a soft thump that fades.
pub const UPRIGHT: SynthPreset<Fm> = SynthPreset {
    name: "upright",
    family: Family::Plucked,
    kind: Kind::Bass,
    says: "a big wooden double bass, plucked: a soft thump that fades",
    sound: fm(
        [
            op(1.0, 0.9, adsr(0.002, 2.5906734, 0.0, 0.25906736)),
            op(1.0, 1.0, adsr(0.001, 0.25906736, 0.05, 0.17271157)),
            op(2.0, 0.15, adsr(0.002, 1.3816925, 0.0, 0.17271157)),
            op(3.0, 0.4, adsr(0.001, 0.06908462, 0.0, 0.05181347)),
        ],
        Fm::PAIRS,
        0.0,
        0.62,
    ),
    mono: true,
};

/// a bright synth note that snaps on and fades with a shimmer.
pub const PLUCK: SynthPreset<Fm> = SynthPreset {
    name: "pluck",
    family: Family::Synth,
    kind: Kind::Colour,
    says: "a bright synth note that snaps on and fades with a shimmer",
    sound: fm(
        [
            op(1.0, 0.8, adsr(0.001, 2.763385, 0.0, 0.5181347)),
            op(3.0, 1.2, adsr(0.001, 0.37996542, 0.0, 0.17271157)),
            beat(op(1.0, 0.55, adsr(0.001, 2.4179618, 0.0, 0.5181347)), 1.4),
            op(3.0, 0.8, adsr(0.001, 0.31088084, 0.0, 0.17271157)),
        ],
        Fm::PAIRS,
        0.0,
        0.38,
    ),
    mono: false,
};

/// a bowed string section, slow attack, wide and warm.
pub const STRINGS: SynthPreset<Wave> = SynthPreset {
    name: "strings",
    family: Family::Bowed,
    kind: Kind::Pad,
    says: "a bowed string section, slow attack, wide and warm",
    sound: Wave {
        morph: (0.15, 0.3, 1.0),
        cutoff: (5.0, 0.0, 0.1),
        vibrato: vib(5.0, 0.08, 0.5),
        detune: 11.0,
        ..wave(0, adsr(0.45, 1.0362694, 0.9, 1.8998272), 0.2)
    },
    mono: false,
};

/// a bright chiming wash: quick to sound, long to fade.
pub const GLASS: SynthPreset<Wave> = SynthPreset {
    name: "glass",
    family: Family::Synth,
    kind: Kind::Pad,
    says: "a bright chiming wash: quick to sound, long to fade",
    sound: Wave {
        morph: (0.8, 0.4, 1.5),
        lfo: (0.2, 0.15),
        detune: 7.0,
        ..wave(1, adsr(0.004, 4.4905005, 0.15, 3.7996545), 1.035)
    },
    mono: false,
};

/// a very low hum with enough edge to hear on small speakers.
pub const SUB: SynthPreset<Wave> = SynthPreset {
    name: "sub",
    family: Family::Synth,
    kind: Kind::Bass,
    says: "a very low hum with enough edge to hear on small speakers",
    sound: Wave {
        morph: (0.5, 0.5, 1.0),
        ..wave(3, adsr(0.01, 0.34542313, 0.9, 0.34542313), 0.68)
    },
    mono: true,
};

/// a very low hum with more buzz on top, held for the note.
pub const SUBBASS: SynthPreset<Wave> = SynthPreset {
    name: "subbass",
    family: Family::Synth,
    kind: Kind::Bass,
    says: "a very low hum with more buzz on top, held for the note",
    sound: Wave {
        morph: (0.8, 0.8, 1.0),
        ..wave(3, adsr(0.01, 0.34542313, 0.9, 0.34542313), 0.55)
    },
    mono: true,
};

/// a squelchy, resonant synth bass that glides between notes.
pub const ACID: SynthPreset<Acid> = SynthPreset {
    name: "acid",
    family: Family::Synth,
    kind: Kind::Bass,
    says: "a squelchy, resonant synth bass that glides between notes",
    sound: Acid {
        cutoff: 800.0,
        sweep: 0.3,
        accent: 1.0,
        louder: 1.9,
        res: 0.75,
        drive: 1.6,
        burn: 1.0,
        amp: adsr(0.002, 0.5181347, 0.6, 0.13816924),
        gain: 1.4,
    },
    mono: true,
};
