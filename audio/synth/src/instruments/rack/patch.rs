//! The instrument library: every patch by the name a song gives it,
//! and the drum words its kits speak.

use super::adsr;
use super::drum::{Hit, hit};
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

const fn noise(mut h: Hit, level: f32, hz: f32, q: f32, decay: f32) -> Hit {
    h.noise = level;
    h.noise_hz = hz;
    h.noise_q = q;
    h.noise_decay = decay;
    h
}

const fn sweep(mut h: Hit, from: f32, t: f32) -> Hit {
    h.sweep = from;
    h.sweep_t = t;
    h
}

const fn ring(mut h: Hit, ratio: f32, index: f32) -> Hit {
    h.fm_ratio = ratio;
    h.fm_index = index;
    h
}

/// A struck head: its second mode with the first.
const fn head(mut h: Hit) -> Hit {
    h.over = 0.3;
    h
}

const fn tuned(mut h: Hit) -> Hit {
    h.tuned = true;
    h
}

const fn bend(mut h: Hit, semis: f32) -> Hit {
    h.bend = semis;
    h
}

const NONE: Hit = hit(1.0, 0.001, 0.0);

/// The one or two hits a word sounds.
pub fn word(id: u8) -> [Hit; 2] {
    let ge = bend(sweep(hit(92.0, 0.75, 1.0), 1.25, 0.012), 5.0);
    let na = noise(
        ring(tuned(hit(1.0, 0.35, 0.7)), 2.0, 0.6),
        0.2,
        4000.0,
        1.0,
        0.01,
    );
    let tin = ring(tuned(hit(1.0, 0.65, 0.7)), 1.0, 0.3);
    let ti = noise(
        ring(hit(780.0, 0.05, 0.3), 2.3, 1.0),
        0.3,
        2500.0,
        1.0,
        0.03,
    );
    let one = |h: Hit| [h, NONE];
    match crate::instruments::KIT_PIECES
        .get(usize::from(id))
        .map_or("", |&(w, _)| w)
    {
        "k" => [
            sweep(hit(54.0, 0.3, 1.2), 4.0, 0.022),
            noise(
                ring(hit(2400.0, 0.012, 0.45), 1.4, 1.5),
                1.1,
                3600.0,
                0.8,
                0.010,
            ),
        ],
        "s" => [
            ring(sweep(hit(195.0, 0.13, 0.78), 1.2, 0.01), 1.6, 0.45),
            noise(hit(330.0, 0.06, 0.26), 0.95, 4000.0, 0.55, 0.16),
        ],
        "g" => [
            ring(hit(195.0, 0.06, 0.24), 1.6, 0.4),
            noise(hit(330.0, 0.035, 0.07), 0.28, 4000.0, 0.55, 0.06),
        ],
        "h" => one(noise(
            ring(hit(6100.0, 0.025, 0.12), 1.48, 6.0),
            0.35,
            10000.0,
            0.5,
            0.03,
        )),
        "o" => one(noise(
            ring(hit(6100.0, 0.25, 0.1), 1.48, 6.0),
            0.35,
            9500.0,
            0.5,
            0.3,
        )),
        "cr" => one(noise(
            ring(hit(520.0, 1.6, 0.18), 2.73, 8.0),
            0.5,
            7000.0,
            0.4,
            1.4,
        )),
        "ch" => one(noise(
            ring(hit(610.0, 1.0, 0.22), 3.31, 10.0),
            0.55,
            5000.0,
            0.5,
            0.9,
        )),
        "t1" => one(noise(
            head(sweep(
                hit(crate::instruments::storm::TOMS[0], 0.35, 0.9),
                1.12,
                0.03,
            )),
            0.1,
            2500.0,
            1.0,
            0.02,
        )),
        "t2" => one(noise(
            head(sweep(
                hit(crate::instruments::storm::TOMS[1], 0.4, 0.9),
                1.12,
                0.03,
            )),
            0.1,
            2200.0,
            1.0,
            0.02,
        )),
        "t3" => one(noise(
            head(sweep(
                hit(crate::instruments::storm::TOMS[2], 0.5, 1.0),
                1.12,
                0.03,
            )),
            0.1,
            2000.0,
            1.0,
            0.02,
        )),
        "boom" => one(bend(sweep(hit(46.0, 1.4, 1.15), 2.6, 0.04), -2.0)),
        "ak" => [
            ring(sweep(hit(64.0, 0.2, 1.1), 2.5, 0.02), 1.5, 0.5),
            noise(hit(1.0, 0.001, 0.0), 0.85, 3400.0, 0.9, 0.010),
        ],
        "as" => [
            // The break's snare: its wires crack above the 808.
            ring(sweep(hit(232.0, 0.14, 0.95), 1.2, 0.01), 1.6, 0.45),
            noise(hit(1.0, 0.001, 0.0), 1.35, 4400.0, 0.6, 0.19),
        ],
        "ag" => [
            ring(hit(232.0, 0.06, 0.2), 1.6, 0.5),
            noise(hit(1.0, 0.001, 0.0), 0.6, 4500.0, 0.7, 0.08),
        ],
        "ar" => one(noise(
            ring(hit(450.0, 0.5, 0.14), 2.4, 5.0),
            0.22,
            9000.0,
            0.6,
            0.3,
        )),
        "timp" => one(ring(sweep(tuned(hit(0.5, 1.3, 1.0)), 1.05, 0.03), 1.5, 0.4)),
        "war" => one(noise(
            head(sweep(hit(72.0, 0.6, 1.1), 1.1, 0.03)),
            0.2,
            900.0,
            1.0,
            0.05,
        )),
        "b" => one(noise(hit(1.0, 0.001, 0.0), 0.5, 4800.0, 1.4, 0.22)),
        "c" => one(ring(hit(1700.0, 0.03, 0.5), 1.6, 2.0)),
        "rd" => one(noise(
            ring(hit(420.0, 0.9, 0.22), 2.42, 4.0),
            0.12,
            8000.0,
            0.7,
            0.5,
        )),
        "cl" => one(noise(hit(1.0, 0.001, 0.0), 0.9, 1500.0, 0.8, 0.09)),
        "sh" => one(noise(hit(1.0, 0.001, 0.0), 0.35, 7000.0, 0.6, 0.06)),
        "dha" => [na, ge],
        "dhin" => [tin, ge],
        "na" => one(na),
        "tin" => one(tin),
        "ta" => one(noise(
            ring(tuned(hit(1.0, 0.25, 0.7)), 3.0, 0.8),
            0.25,
            4500.0,
            1.0,
            0.01,
        )),
        "tun" => one(ring(tuned(hit(1.0, 0.9, 0.8)), 1.0, 0.15)),
        "ge" => one(ge),
        "ke" => one(noise(hit(120.0, 0.06, 0.7), 0.2, 800.0, 1.0, 0.03)),
        "dhi" => [ti, ge],
        "ti" | "te" => one(ti),
        "re" => one(noise(
            ring(hit(900.0, 0.04, 0.25), 2.1, 0.8),
            0.35,
            3000.0,
            1.0,
            0.025,
        )),
        "dum" => one(sweep(hit(84.0, 0.32, 1.0), 1.6, 0.02)),
        "tek" => one(noise(
            ring(hit(700.0, 0.05, 0.4), 1.5, 1.2),
            0.5,
            5000.0,
            1.0,
            0.03,
        )),
        "ka" => one(noise(hit(500.0, 0.04, 0.3), 0.4, 3000.0, 1.0, 0.04)),
        "sl" => one(noise(hit(300.0, 0.06, 0.3), 0.8, 2200.0, 0.6, 0.06)),
        "bom" => one(noise(
            sweep(hit(68.0, 0.36, 1.0), 1.4, 0.02),
            0.1,
            600.0,
            1.0,
            0.04,
        )),
        "tap" => one(noise(hit(160.0, 0.1, 0.5), 0.2, 1200.0, 1.0, 0.03)),
        "rim" => one(noise(hit(900.0, 0.03, 0.3), 0.3, 3000.0, 1.0, 0.02)),
        "dhe" => one(bend(sweep(hit(80.0, 0.25, 1.0), 1.5, 0.05), -3.0)),
        "tak" => one(noise(hit(600.0, 0.03, 0.3), 0.6, 3500.0, 1.0, 0.03)),
        "dung" => one(bend(hit(140.0, 0.35, 0.8), 3.0)),
        "ket" => one(noise(hit(300.0, 0.06, 0.5), 0.2, 2000.0, 1.0, 0.03)),
        _ => [NONE, NONE],
    }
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

/// an Indian drone: a slow buzzing shimmer, blooms and fades.
pub const TANPURA: SynthPreset<Fm> = SynthPreset {
    name: "tanpura",
    family: Family::Jawari,
    kind: Kind::Pad,
    says: "an Indian drone: a slow buzzing shimmer, blooms and fades",
    sound: fm(
        [
            op(1.0, 0.8, adsr(0.01, 9.499136, 0.0, 4.317789)),
            op(1.0, 0.7, adsr(0.01, 5.181347, 0.1, 3.4542313)),
            op(2.0, 1.2, adsr(0.3, 5.181347, 0.3, 3.4542313)),
            op(9.0, 1.6, adsr(0.45, 6.0449047, 0.2, 3.4542313)),
        ],
        Fm::TREE,
        0.25,
        0.22,
    ),
    mono: false,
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
