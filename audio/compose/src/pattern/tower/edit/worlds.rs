//! Breakcore's worlds as data over one genre: a tempo band, modes, a kit,
//! how it went to tape, and how hard and in which moves the editor works.

use super::EditSpec;
use super::moves::Move::{self, Barrage, Cut, Gate, Nest, Reverse, Roll, Stop, Stutter};
use super::shapes::{
    FALSE_START, GABBER, HALF, LONG_BUILD, SHORT_FUSE, SWITCHES, THREE_PEAKS, TUMBLE, TWO_STEP,
};
use crate::pattern::score::Chain;
use crate::pattern::tower::Scale::{self, Aeolian, Dorian, HarmonicMinor, Lydian, Major, Phrygian};
use crate::pattern::tower::catalog::BREAKCORE;
use crate::pattern::tower::genre::GenreSpec;
use crate::pattern::tower::genre::{Feel, PartSpec, Pulse, SectionSpec, Sound};
use crate::pattern::tower::tape::TAPE_CHAIN;
use synth::instruments::node::KitPreset;
use synth::instruments::node::kit::{STAGE, TIGHT, TR808, TR909};
use synth::instruments::node::{band, guitar, pad, wobble};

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
    /// The bass, chords and lead seats drawn from.
    pub seats: Seats,
    /// Forms and grooves drawn from; empty keeps the genre's.
    pub forms: &'static [&'static [SectionSpec]],
    pub grooves: &'static [&'static [Pulse]],
    pub feel: Feel,
}

/// Sounds for the pitched seats; empty keeps the genre's.
#[derive(Clone, Copy, Debug)]
pub struct Seats {
    pub bass: &'static [Sound],
    pub chords: &'static [Sound],
    pub lead: &'static [Sound],
}

const fn seats(bass: &'static [Sound], chords: &'static [Sound], lead: &'static [Sound]) -> Seats {
    Seats { bass, chords, lead }
}

const REESE: Sound = Sound::Tone(band::REESE);
const WUB: Sound = Sound::Wub(&wobble::GROWL);
const GUITAR: Sound = Sound::Guitar(&guitar::SCOOPED);
const MURK: Sound = Sound::Cloud(&pad::DARK);

const KITS: [KitPreset; 4] = [TIGHT, STAGE, TR909, TR808];

impl World {
    /// The world's kit for the first take, the next kits round for the rest.
    fn kits(&self) -> [KitPreset; 3] {
        let at = KITS
            .iter()
            .position(|k| k.name == self.kit.name)
            .unwrap_or(0);
        let nth = |i: usize| KITS.get((at + i) % KITS.len()).copied().unwrap_or(self.kit);
        [nth(0), nth(1), nth(2)]
    }

    /// The genre and its editing for this world.
    pub fn spec(&self) -> (GenreSpec, EditSpec) {
        let mut g = BREAKCORE;
        g.name = self.name;
        g.form.tempo = self.tempo;
        g.harmony.scales = self.scales;
        if !self.forms.is_empty() {
            g.form.archetypes = self.forms;
        }
        if !self.grooves.is_empty() {
            g.rhythm.grooves = self.grooves;
        }
        g.rhythm.feel = self.feel;
        // the bottom: long held roots that dive into the next
        g.voices.bass = PartSpec {
            masks: [0x0101, 0x0901],
            short: 0.0,
            octave: 0.0,
            joined: 0.9,
            glide: 0.25,
            density: 1.0,
            ..g.voices.bass
        };
        let p = &mut g.band.palette;
        for (seat, sounds) in [
            (&mut p.bass, self.seats.bass),
            (&mut p.chords, self.seats.chords),
            (&mut p.lead, self.seats.lead),
        ] {
            if !sounds.is_empty() {
                *seat = sounds;
            }
        }
        let e = EditSpec {
            kit: self.kit,
            kits: self.kits(),
            chain: self.chain,
            takes: 3,
            per_bar: self.per_bar,
            weights: self.moves,
            quiet: 0.45,
            under: 3.5,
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
        seats: seats(&[WUB], &[Sound::Cello], &[Sound::Violin]),
        forms: &[SWITCHES, FALSE_START],
        grooves: &[GABBER],
        feel: Feel::Straight,
    },
    World {
        name: "witch",
        tempo: (160.0, 176.0),
        scales: MINOR,
        kit: TR808,
        chain: WORN,
        per_bar: 1.8,
        moves: LYRIC,
        seats: seats(&[REESE], &[MURK], &[Sound::Pluck]),
        forms: &[LONG_BUILD, THREE_PEAKS],
        grooves: &[HALF],
        feel: Feel::Half,
    },
    World {
        name: "metal",
        tempo: (125.0, 145.0),
        scales: &[Phrygian, Aeolian],
        kit: STAGE,
        chain: DRIVEN,
        per_bar: 2.0,
        moves: VIOLENT,
        seats: seats(&[REESE], &[GUITAR], &[Sound::SawLead]),
        forms: &[SWITCHES, SHORT_FUSE],
        grooves: &[HALF, GABBER],
        feel: Feel::Half,
    },
    World {
        name: "melodic",
        tempo: (185.0, 200.0),
        scales: BRIGHT,
        kit: TIGHT,
        chain: TAPE_CHAIN,
        per_bar: 2.2,
        moves: LYRIC,
        seats: seats(&[REESE], &[Sound::Grand], &[Sound::Wheels]),
        forms: &[THREE_PEAKS, LONG_BUILD],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "gaze",
        tempo: (160.0, 180.0),
        scales: &[Major, Lydian],
        kit: STAGE,
        chain: ROOM,
        per_bar: 1.6,
        moves: LYRIC,
        seats: seats(&[REESE], &[GUITAR], &[Sound::SawLead]),
        forms: &[LONG_BUILD],
        grooves: &[HALF],
        feel: Feel::Half,
    },
    World {
        name: "war",
        tempo: (215.0, 245.0),
        scales: &[Phrygian],
        kit: STAGE,
        chain: DRIVEN,
        per_bar: 3.0,
        moves: VIOLENT,
        seats: seats(&[Sound::Acid], &[GUITAR], &[Sound::Violin]),
        forms: &[SHORT_FUSE, FALSE_START],
        grooves: &[GABBER],
        feel: Feel::Straight,
    },
    World {
        name: "mashcore",
        tempo: (180.0, 200.0),
        scales: BRIGHT,
        kit: TR909,
        chain: TAPE_CHAIN,
        per_bar: 3.2,
        moves: EVEN,
        seats: seats(&[WUB], &[Sound::Grand], &[Sound::Pluck]),
        forms: &[],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "lolicore",
        tempo: (190.0, 220.0),
        scales: &[Major, Lydian],
        kit: TR909,
        chain: WORN,
        per_bar: 3.0,
        moves: EVEN,
        seats: seats(&[Sound::Acid], &[Sound::Grand], &[Sound::Pluck]),
        forms: &[FALSE_START, THREE_PEAKS],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "neurofunk",
        tempo: (172.0, 176.0),
        scales: &[Aeolian, Dorian],
        kit: TIGHT,
        chain: DRIVEN,
        per_bar: 2.0,
        moves: EVEN,
        seats: seats(&[WUB, REESE], &[WUB], &[Sound::SawLead]),
        forms: &[THREE_PEAKS, SWITCHES],
        grooves: &[TWO_STEP],
        feel: Feel::Straight,
    },
    World {
        name: "raggacore",
        tempo: (190.0, 210.0),
        scales: &[Dorian, Aeolian],
        kit: TR909,
        chain: WORN,
        per_bar: 2.6,
        moves: VIOLENT,
        seats: seats(&[REESE], &[Sound::Wheels], &[Sound::Pluck]),
        forms: &[SHORT_FUSE, SWITCHES],
        grooves: &[TUMBLE],
        feel: Feel::Straight,
    },
];
