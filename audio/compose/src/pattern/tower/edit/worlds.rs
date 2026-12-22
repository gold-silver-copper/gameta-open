//! Breakcore's worlds as data over one genre: a tempo band, modes, a kit,
//! how it went to tape, and how hard and in which moves the editor works.

use super::EditSpec;
use super::moves::Move::{self, Barrage, Cut, Gate, Nest, Reverse, Roll, Stop, Stutter};
use crate::pattern::score::Chain;
use crate::pattern::tower::Scale::{self, Aeolian, Dorian, HarmonicMinor, Lydian, Major, Phrygian};
use crate::pattern::tower::catalog::BREAKCORE;
use crate::pattern::tower::genre::GenreSpec;
use crate::pattern::tower::tape::TAPE_CHAIN;
use synth::instruments::node::KitPreset;
use synth::instruments::node::kit::{STAGE, TIGHT, TR808, TR909};

/// A world: everything a breakcore song of it changes.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub name: &'static str,
    pub tempo: (f32, f32),
    pub scales: &'static [Scale],
    pub kit: KitPreset,
    pub chain: Chain,
    pub per_bar: f32,
    pub moves: &'static [(Move, f32)],
}

impl World {
    /// The genre and its editing for this world.
    pub fn spec(&self) -> (GenreSpec, EditSpec) {
        let mut g = BREAKCORE;
        g.name = self.name;
        g.form.tempo = self.tempo;
        g.harmony.scales = self.scales;
        let e = EditSpec {
            kit: self.kit,
            chain: self.chain,
            takes: 3,
            per_bar: self.per_bar,
            weights: self.moves,
            quiet: 0.45,
        };
        (g, e)
    }
}

const EVEN: &[(Move, f32)] = &[
    (Stutter, 3.0),
    (Roll, 1.5),
    (Reverse, 1.5),
    (Stop, 0.6),
    (Gate, 1.0),
    (Cut, 0.8),
    (Barrage, 0.5),
    (Nest, 1.0),
];
const VIOLENT: &[(Move, f32)] = &[
    (Stutter, 3.0),
    (Roll, 2.0),
    (Cut, 1.5),
    (Barrage, 1.5),
    (Stop, 0.8),
    (Nest, 1.0),
];
const LYRIC: &[(Move, f32)] = &[
    (Reverse, 3.0),
    (Stutter, 2.0),
    (Gate, 1.5),
    (Nest, 1.5),
    (Stop, 0.5),
    (Cut, 0.3),
];

const WORN: Chain = Chain {
    wear: 0.45,
    tone: 8_000.0,
    drive: 0.4,
    ..TAPE_CHAIN
};
const DRIVEN: Chain = Chain {
    drive: 0.6,
    ratio: 6.0,
    ..TAPE_CHAIN
};
const ROOM: Chain = Chain {
    room: -8.0,
    decay: 1.2,
    size: 0.8,
    ..TAPE_CHAIN
};

const MINOR: &[Scale] = &[Aeolian, HarmonicMinor, Phrygian];
const BRIGHT: &[Scale] = &[Major, Lydian, Dorian];

pub const WORLDS: [World; 10] = [
    World {
        name: "dark",
        tempo: (185.0, 205.0),
        scales: MINOR,
        kit: TIGHT,
        chain: DRIVEN,
        per_bar: 2.5,
        moves: EVEN,
    },
    World {
        name: "witch",
        tempo: (160.0, 176.0),
        scales: MINOR,
        kit: TR808,
        chain: WORN,
        per_bar: 1.8,
        moves: LYRIC,
    },
    World {
        name: "metal",
        tempo: (125.0, 145.0),
        scales: &[Phrygian, Aeolian],
        kit: STAGE,
        chain: DRIVEN,
        per_bar: 2.0,
        moves: VIOLENT,
    },
    World {
        name: "melodic",
        tempo: (185.0, 200.0),
        scales: BRIGHT,
        kit: TIGHT,
        chain: TAPE_CHAIN,
        per_bar: 2.2,
        moves: LYRIC,
    },
    World {
        name: "gaze",
        tempo: (160.0, 180.0),
        scales: &[Major, Lydian],
        kit: STAGE,
        chain: ROOM,
        per_bar: 1.6,
        moves: LYRIC,
    },
    World {
        name: "war",
        tempo: (215.0, 245.0),
        scales: &[Phrygian],
        kit: STAGE,
        chain: DRIVEN,
        per_bar: 3.0,
        moves: VIOLENT,
    },
    World {
        name: "mashcore",
        tempo: (180.0, 200.0),
        scales: BRIGHT,
        kit: TR909,
        chain: TAPE_CHAIN,
        per_bar: 3.2,
        moves: EVEN,
    },
    World {
        name: "lolicore",
        tempo: (190.0, 220.0),
        scales: &[Major, Lydian],
        kit: TR909,
        chain: WORN,
        per_bar: 3.0,
        moves: EVEN,
    },
    World {
        name: "neurofunk",
        tempo: (172.0, 176.0),
        scales: &[Aeolian, Dorian],
        kit: TIGHT,
        chain: DRIVEN,
        per_bar: 2.0,
        moves: EVEN,
    },
    World {
        name: "raggacore",
        tempo: (190.0, 210.0),
        scales: &[Dorian, Aeolian],
        kit: TR909,
        chain: WORN,
        per_bar: 2.6,
        moves: VIOLENT,
    },
];
