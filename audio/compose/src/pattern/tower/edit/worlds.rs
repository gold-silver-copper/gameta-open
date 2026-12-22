//! Breakcore's worlds as data over one genre, taken from the old writer's
//! world table and bands: a tempo band, modes, the kits of the takes, how
//! they went to tape, how hard and in which moves the editor works, who
//! plays each seat, and how the bass sits.

use super::EditSpec;
use super::moves::Move::{
    self, Barrage, Cut, Gate, Loop, Nest, Repitch, Reverse, Roll, Smear, Stop, Stutter, Threes,
};
use super::shapes::{
    FALSE_START, GABBER, HALF, LONG_BUILD, SHORT_FUSE, SWITCHES, THREE_PEAKS, TUMBLE, TWO_STEP,
};
use crate::pattern::score::Chain;
use crate::pattern::tower::Scale::{
    self, Aeolian, Dorian, HarmonicMinor, Locrian, Lydian, Major, Phrygian, PhrygianDominant,
};
use crate::pattern::tower::catalog::BREAKCORE;
use crate::pattern::tower::genre::GenreSpec;
use crate::pattern::tower::genre::{Feel, LowPair, PartSpec, Pulse, SectionSpec, Sound};
use crate::pattern::tower::tape::TAPE_CHAIN;
use synth::fx::desk::{DriveBus, Track};
use synth::instruments::Played;
use synth::instruments::node::gabber::{
    BOOM, DISTORTED_PUNCH, GABBER as GABBER_KICK, HARDKICK, PUNCH, SPEEDCORE, TERROR,
};
use synth::instruments::node::kit::{STAGE, TIGHT, TR808, TR909};
use synth::instruments::node::{GabberPreset, KitPreset};
use synth::instruments::node::{band, guitar, pad, struck, sung, wobble};

/// How the bass sits under a world's drops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Low {
    /// Long roots held into the next, diving at the change.
    Held,
    /// A riff locked to the kick.
    Riff,
}

/// A world: everything a breakcore song of it changes.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub name: &'static str,
    pub tempo: (f32, f32),
    pub scales: &'static [Scale],
    /// The kit of each take in turn.
    pub kits: [KitPreset; 3],
    /// The pitched kicks drawn from.
    pub kicks: &'static [&'static GabberPreset],
    /// The take's chain, and its room (dB) and tone (Hz).
    pub chain: Chain,
    pub room: f32,
    pub tone: f32,
    /// How hard the editor works (the old heat).
    pub heat: f32,
    pub moves: &'static [(Move, f32)],
    pub seats: Seats,
    pub low: Low,
    /// Whether a line sings over the drops (war metal crawls without one).
    pub melody: bool,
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
    pub pad: &'static [Sound],
    pub colour: &'static [Sound],
}

const REESE: Sound = Sound::Tone(band::REESE);
const SUB: Sound = Sound::Tone(band::SUB_808);
const PICKED: Sound = Sound::Guitar(&guitar::BASSGTR);
const WUB: Sound = Sound::Wub(&wobble::GROWL);
const SQUARE: Sound = Sound::Tone(band::SQUARE_LEAD);
const HARPSICHORD: Sound = Sound::Tone(band::HARPSICHORD);
const KEYS: Sound = Sound::Tone(band::CLEAN_KEYS);
const THEREMIN: Sound = Sound::Hand(Played::Theremin);
const DARK_PADS: Sound = Sound::Cloud(&pad::DARK_PADS);
const AIR_PADS: Sound = Sound::Cloud(&pad::AIR_PADS);
const CHOIR_PADS: Sound = Sound::Choir(&sung::CHOIR_PADS);
const CHANT: Sound = Sound::Choir(&sung::CHANT);
const WITCH: Sound = Sound::Choir(&sung::WITCH_VOICE);
const WALL: Sound = Sound::Guitar(&guitar::SCOOPED);
const THALL: Sound = Sound::Guitar(&guitar::THALL);
const LEAD_GUITAR: Sound = Sound::Guitar(&guitar::LEAD_GUITAR);
const MUSIC_BOX: Sound = Sound::Bars(&struck::MUSIC_BOX);
const VIBES: Sound = Sound::Bars(&struck::VIBES);
const MARIMBA: Sound = Sound::Bars(&struck::MARIMBA);
const EPIANO: Sound = Sound::Bars(&struck::EPIANO);
const GLOCK: Sound = Sound::Bars(&struck::GLOCKENSPIEL);
const KENONG: Sound = Sound::Bars(&struck::KENONG);
const TAM_TAM: Sound = Sound::Bars(&struck::TAM_TAM);
const GONG: Sound = Sound::Bars(&struck::GONG);
const TEMPLE_BELL: Sound = Sound::Bars(&struck::TEMPLE_BELL);
const BELL: Sound = Sound::Bars(&struck::BELL);
const BOWL: Sound = Sound::Bars(&struck::BOWL);

/// The guitar low pair: one amp, the rests gated, the bass a little up.
const PAIR: LowPair = LowPair {
    amp: DriveBus {
        drive: 0.7,
        crossover: 600.0,
    },
    strip: Track {
        level: -4.0,
        room: Some(-16.0),
        ..Track::LOW
    },
    rhythm_db: 0.0,
    bass_db: 1.9,
    upstroke: 0.7,
    gate: 0xc4c0_c4c0,
    threshold_db: (-96.0, 6.0),
    min_energy: 1.0,
};

impl World {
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
        g.voices.bass = match self.low {
            Low::Held => PartSpec {
                masks: [0x0101, 0x0901],
                short: 0.0,
                octave: 0.0,
                joined: 0.9,
                glide: 0.25,
                density: 1.0,
                ..g.voices.bass
            },
            Low::Riff => PartSpec {
                masks: [0x0545, 0x2445],
                short: 0.35,
                octave: 0.0,
                joined: 0.3,
                glide: 0.0,
                density: 1.0,
                ..g.voices.bass
            },
        };
        g.voices.lock_bass = self.low == Low::Riff;
        if self.low == Low::Riff {
            // both low chairs guitars, gated as one through one amp
            g.band.low_pair = Some(PAIR);
        }
        if !self.melody {
            g.voices.lead.density = 0.0;
        }
        let p = &mut g.band.palette;
        for (seat, sounds) in [
            (&mut p.bass, self.seats.bass),
            (&mut p.chords, self.seats.chords),
            (&mut p.lead, self.seats.lead),
            (&mut p.pad, self.seats.pad),
            (&mut p.colour, self.seats.colour),
        ] {
            if !sounds.is_empty() {
                *seat = sounds;
            }
        }
        let e = EditSpec {
            kit: self.kits[0],
            kits: self.kits,
            kicks: self.kicks,
            chain: Chain {
                room: self.room,
                tone: self.tone,
                ..self.chain
            },
            takes: 3,
            per_bar: 2.4 * self.heat,
            weights: self.moves,
            quiet: 0.45,
            under: 3.5,
            choke: 0.35 + 0.3 * self.heat,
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
    (Threes, 0.8),
    (Loop, 0.6),
    (Repitch, 0.5),
    (Smear, 0.4),
];
const VIOLENT: &[(Move, f32)] = &[
    (Stutter, 3.0),
    (Roll, 2.0),
    (Cut, 1.5),
    (Barrage, 1.5),
    (Stop, 0.8),
    (Nest, 1.0),
    (Threes, 1.0),
    (Loop, 0.8),
];
const LYRIC: &[(Move, f32)] = &[
    (Reverse, 3.0),
    (Stutter, 2.0),
    (Gate, 1.5),
    (Nest, 1.5),
    (Stop, 0.5),
    (Cut, 0.3),
    (Smear, 1.2),
    (Repitch, 0.8),
    (Loop, 0.5),
];

const DRIVEN: Chain = Chain {
    drive: 0.5,
    ratio: 4.0,
    ..TAPE_CHAIN
};
const WORN: Chain = Chain {
    wear: 0.45,
    drive: 0.4,
    ..TAPE_CHAIN
};
const ROOM: Chain = Chain {
    decay: 1.5,
    size: 0.8,
    ..TAPE_CHAIN
};

const DARK_MODES: &[Scale] = &[Phrygian, Phrygian, Locrian, HarmonicMinor, PhrygianDominant];
const LIGHT_MODES: &[Scale] = &[Aeolian, Aeolian, Dorian, Major, Lydian];

pub const WORLDS: [World; 10] = [
    World {
        name: "dark",
        tempo: (185.0, 205.0),
        scales: DARK_MODES,
        kits: [TIGHT, STAGE, TR909],
        kicks: &[&GABBER_KICK, &DISTORTED_PUNCH, &TERROR],
        chain: DRIVEN,
        room: -11.0,
        tone: 13_000.0,
        heat: 1.0,
        moves: EVEN,
        seats: Seats {
            bass: &[REESE, WUB],
            chords: &[DARK_PADS],
            lead: &[Sound::Violin, Sound::Viola, Sound::Cello],
            pad: &[DARK_PADS],
            colour: &[
                TAM_TAM,
                GONG,
                TEMPLE_BELL,
                KENONG,
                HARPSICHORD,
                Sound::Upright,
            ],
        },
        low: Low::Held,
        melody: true,
        forms: &[SWITCHES, FALSE_START],
        grooves: &[GABBER],
        feel: Feel::Straight,
    },
    World {
        name: "witch house",
        tempo: (160.0, 176.0),
        scales: &[Aeolian, Aeolian, Phrygian, Phrygian, HarmonicMinor],
        kits: [TR808, TR808, TR808],
        kicks: &[&BOOM, &PUNCH],
        chain: WORN,
        room: -7.0,
        tone: 6_000.0,
        heat: 0.6,
        moves: LYRIC,
        seats: Seats {
            bass: &[SUB],
            chords: &[DARK_PADS, Sound::Pipes, CHOIR_PADS],
            lead: &[Sound::Glass, Sound::Glass, THEREMIN],
            pad: &[WITCH],
            colour: &[MUSIC_BOX, BELL, TEMPLE_BELL],
        },
        low: Low::Held,
        melody: true,
        forms: &[LONG_BUILD, THREE_PEAKS],
        grooves: &[HALF],
        feel: Feel::Half,
    },
    World {
        name: "metal",
        tempo: (125.0, 145.0),
        scales: &[Phrygian, Locrian, Aeolian],
        kits: [STAGE, TIGHT, STAGE],
        kicks: &[&HARDKICK, &DISTORTED_PUNCH, &GABBER_KICK],
        chain: DRIVEN,
        room: -10.0,
        tone: 10_000.0,
        heat: 0.9,
        moves: VIOLENT,
        seats: Seats {
            bass: &[PICKED],
            chords: &[THALL],
            lead: &[LEAD_GUITAR],
            pad: &[DARK_PADS],
            colour: &[GONG],
        },
        low: Low::Riff,
        melody: true,
        forms: &[SWITCHES, SHORT_FUSE],
        grooves: &[HALF, GABBER],
        feel: Feel::Half,
    },
    World {
        name: "melodic",
        tempo: (185.0, 200.0),
        scales: LIGHT_MODES,
        kits: [TIGHT, TR909, STAGE],
        kicks: &[&BOOM, &PUNCH],
        chain: TAPE_CHAIN,
        room: -12.0,
        tone: 12_000.0,
        heat: 0.8,
        moves: LYRIC,
        seats: Seats {
            bass: &[REESE],
            chords: &[EPIANO, KEYS, Sound::Grand],
            lead: &[MUSIC_BOX, VIBES, EPIANO, SQUARE],
            pad: &[AIR_PADS, AIR_PADS, Sound::Strings],
            colour: &[MARIMBA, BELL, BOWL, GLOCK],
        },
        low: Low::Held,
        melody: true,
        forms: &[THREE_PEAKS, LONG_BUILD],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "blackgaze",
        tempo: (160.0, 180.0),
        scales: &[Major, Lydian],
        kits: [STAGE, STAGE, STAGE],
        kicks: &[&PUNCH, &HARDKICK],
        chain: ROOM,
        room: -7.0,
        tone: 12_000.0,
        heat: 0.7,
        moves: LYRIC,
        seats: Seats {
            bass: &[PICKED],
            chords: &[WALL],
            lead: &[LEAD_GUITAR],
            pad: &[AIR_PADS],
            colour: &[BOWL],
        },
        low: Low::Riff,
        melody: true,
        forms: &[LONG_BUILD],
        grooves: &[HALF],
        feel: Feel::Half,
    },
    World {
        name: "war metal",
        tempo: (215.0, 245.0),
        scales: &[Phrygian, Locrian],
        kits: [STAGE, STAGE, TIGHT],
        kicks: &[&HARDKICK, &DISTORTED_PUNCH, &SPEEDCORE],
        chain: DRIVEN,
        room: -12.0,
        tone: 9_000.0,
        heat: 0.9,
        moves: VIOLENT,
        seats: Seats {
            bass: &[PICKED],
            chords: &[THALL, WALL],
            lead: &[WALL],
            pad: &[DARK_PADS],
            colour: &[TAM_TAM],
        },
        low: Low::Riff,
        melody: false,
        forms: &[SHORT_FUSE, FALSE_START],
        grooves: &[GABBER],
        feel: Feel::Straight,
    },
    World {
        name: "mashcore",
        tempo: (198.0, 215.0),
        scales: DARK_MODES,
        kits: [TIGHT, TR909, STAGE],
        kicks: &[&GABBER_KICK, &SPEEDCORE, &TERROR],
        chain: TAPE_CHAIN,
        room: -14.0,
        tone: 11_500.0,
        heat: 1.35,
        moves: EVEN,
        seats: Seats {
            bass: &[REESE, WUB],
            chords: &[Sound::Pipes],
            lead: &[SQUARE, Sound::Violin],
            pad: &[DARK_PADS],
            colour: &[HARPSICHORD, KENONG, TAM_TAM],
        },
        low: Low::Held,
        melody: true,
        forms: &[],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "lolicore",
        tempo: (202.0, 215.0),
        scales: &[Major, Major, Lydian],
        kits: [TR909, TIGHT, TR909],
        kicks: &[&HARDKICK, &GABBER_KICK],
        chain: WORN,
        room: -13.0,
        tone: 13_000.0,
        heat: 1.18,
        moves: EVEN,
        seats: Seats {
            bass: &[REESE],
            chords: &[EPIANO, KEYS, Sound::Grand],
            lead: &[SQUARE, SQUARE, GLOCK],
            pad: &[AIR_PADS],
            colour: &[MUSIC_BOX, BELL, BOWL],
        },
        low: Low::Held,
        melody: true,
        forms: &[FALSE_START, THREE_PEAKS],
        grooves: &[],
        feel: Feel::Straight,
    },
    World {
        name: "neurofunk",
        tempo: (172.0, 176.0),
        scales: &[Phrygian, Phrygian, Aeolian],
        kits: [TIGHT, TIGHT, TR909],
        kicks: &[&PUNCH, &HARDKICK],
        chain: DRIVEN,
        room: -20.0,
        tone: 14_000.0,
        heat: 0.77,
        moves: EVEN,
        seats: Seats {
            bass: &[WUB, REESE],
            chords: &[DARK_PADS],
            lead: &[Sound::Glass, Sound::Glass, THEREMIN],
            pad: &[DARK_PADS],
            colour: &[KEYS],
        },
        low: Low::Held,
        melody: true,
        forms: &[THREE_PEAKS, SWITCHES],
        grooves: &[TWO_STEP],
        feel: Feel::Straight,
    },
    World {
        name: "raggacore",
        tempo: (185.0, 198.0),
        scales: &[Dorian, Dorian, Aeolian],
        kits: [STAGE, STAGE, TR808],
        kicks: &[&BOOM, &PUNCH],
        chain: WORN,
        room: -10.0,
        tone: 9_500.0,
        heat: 0.95,
        moves: VIOLENT,
        seats: Seats {
            bass: &[SUB],
            chords: &[Sound::Pipes, KEYS],
            lead: &[EPIANO, VIBES],
            pad: &[CHANT],
            colour: &[MARIMBA, BELL],
        },
        low: Low::Held,
        melody: true,
        forms: &[SHORT_FUSE, SWITCHES],
        grooves: &[TUMBLE],
        feel: Feel::Straight,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every instrument the old breakcore writer could play is one some
    /// world can seat.
    #[test]
    fn every_old_preset_is_reachable() {
        let mut seated: Vec<String> = Vec::new();
        for w in &WORLDS {
            let s = w.seats;
            for x in [s.bass, s.chords, s.lead, s.pad, s.colour].concat() {
                seated.push(format!("{x:?}"));
            }
            for k in w.kicks {
                seated.push(format!("{:?}", Sound::Thump(k)));
            }
        }
        let gabbers: [&'static GabberPreset; 7] = [
            &BOOM,
            &DISTORTED_PUNCH,
            &GABBER_KICK,
            &HARDKICK,
            &PUNCH,
            &SPEEDCORE,
            &TERROR,
        ];
        let mut old: Vec<Sound> = gabbers.iter().map(|g| Sound::Thump(g)).collect();
        old.extend([
            SUB,
            Sound::Glass,
            Sound::Strings,
            THEREMIN,
            DARK_PADS,
            AIR_PADS,
            CHOIR_PADS,
            CHANT,
            WITCH,
            KENONG,
            TAM_TAM,
            GONG,
            TEMPLE_BELL,
            BELL,
            BOWL,
            LEAD_GUITAR,
            MUSIC_BOX,
            VIBES,
            MARIMBA,
            EPIANO,
            GLOCK,
            SQUARE,
            HARPSICHORD,
            KEYS,
            Sound::Pipes,
            Sound::Grand,
            Sound::Violin,
            Sound::Viola,
            Sound::Cello,
            Sound::Upright,
        ]);
        for o in old {
            let name = format!("{o:?}");
            assert!(seated.contains(&name), "no world seats {name}");
        }
    }
}
