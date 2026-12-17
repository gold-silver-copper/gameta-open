//! The pipe organ as nodes, on the voices shape ([`super::voices`]): dsp's
//! ranks of pipes on one wind ([`dsp::Organ`]), a kind a registration so
//! that each has a stop port for each stop it draws: the full organ
//! ([`Pipes`], five), its pads ([`PipePads`], two), its pedal
//! ([`PipePedal`], three). Each voice is an organ sounding one key.
//!
//! **Hit:** a [`Key`]: a pitch and how the key is pressed ([`Press`]: a
//! note, staccato, the swell box opening, the tremulant).
//!
//! **Ownership:** the shape's, a key a note. A key sounds until its `Off`,
//! then its pallet closes and its pipes speak no more. Pitches outside the
//! registration's keys are refused when the song is built.
//!
//! **Ports:** per note `PITCH` (semitones: the wind bent, two at most each
//! way), `GAIN` (dB) and `TIMBRE` (a tilt: -1 dark, 1 bright); for the node
//! `STOP_1` .. : how far each stop of the registration is drawn (0 in, 1
//! out, in the registration's order: a drawbar's share).
//!
//! **Outputs:** one stereo pair.

use super::voices::{Family, Player, Tilt, Voices};
use crate::{Family as Group, Kind as Role};
use dsp::{Press, Registration, Restore};
use song::{Class, Db, Ratio, Semitones, Shape};

/// An organ's row: its name, band role, description and registration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrganPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub registration: Registration,
}

pub const ORGAN: OrganPreset = OrganPreset {
    name: "organ",
    kind: Role::Chords,
    says: "principal pipes at four pitches and a mixture: a chorus",
    registration: Registration::ORGAN,
};
pub const ORGAN_PADS: OrganPreset = OrganPreset {
    name: "organ pads",
    kind: Role::Pad,
    says: "soft pipes for held chords: a stopped flute and a string",
    registration: Registration::PADS,
};
pub const ORGAN_PEDAL: OrganPreset = OrganPreset {
    name: "organ pedal",
    kind: Role::Bass,
    says: "foot keys: deep 16' pipes and a low reed under them",
    registration: Registration::PEDAL,
};

pub const PRESETS: &[OrganPreset] = &[ORGAN, ORGAN_PADS, ORGAN_PEDAL];

impl OrganPreset {
    pub fn named(name: &str) -> Option<&'static OrganPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Pipes
    }
}

/// A key of an organ: a pitch (MIDI) and how it is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub pitch: f32,
    pub press: Press,
}

impl Key {
    pub const fn at(pitch: f32) -> Key {
        Key {
            pitch,
            press: Press::Note,
        }
    }

    pub const fn press(self, press: Press) -> Key {
        Key { press, ..self }
    }
}

/// What a key held until its `Off` is pressed as: longer than any song.
const HELD: u64 = u64::MAX / 4;

macro_rules! organ_kind {
    ($kind:ident, $row:ident, $doc:literal, { $($stops:tt)* }) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $kind {
            pub preset: OrganPreset,
        }

        impl $kind {
            pub fn new() -> $kind {
                $kind { preset: $row }
            }
        }

        impl Default for $kind {
            fn default() -> $kind {
                $kind::new()
            }
        }

        song::kind!($kind {
            hit: Key,
            ports: {
                PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
                GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
                TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
                $($stops)*
            },
            shape: |_| Shape {
                audio_out: 2,
                // (A pallet shut, a pipe and the swell box ringing down.)
                tail: 96_000,
                class: Class::Voice,
                ..Shape::default()
            },
            make: |p, prep| Voices::new(p, prep),
            playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
            plays: |p, k| (p.preset.registration.low..=p.preset.registration.top).contains(&k.pitch),
        });

        impl Family for $kind {
            type Player = OrganPlayer;
            type Room = ();

            fn room(&self, _rate: f32) {}

            fn mono(&self) -> bool {
                false
            }

            fn player(&self, rate: f32, _index: usize) -> OrganPlayer {
                OrganPlayer {
                    organ: dsp::Organ::new(rate, self.preset.registration),
                    tilt: Tilt::new(rate, 1_500.0),
                    pitch: 0.0,
                }
            }

            fn hits(&self, pitch: f32) -> Vec<(&'static str, Key)> {
                keys(pitch)
            }

            fn range(&self) -> (f32, f32) {
                (self.preset.registration.low, self.preset.registration.top)
            }
        }
    };
}

/// The kinds of key press an organ plays.
fn keys(pitch: f32) -> Vec<(&'static str, Key)> {
    let k = Key::at(pitch);
    vec![
        ("note", k),
        ("staccato", k.press(Press::Staccato)),
        ("swell", k.press(Press::Swell)),
        ("tremulant", k.press(Press::Tremulant)),
    ]
}

organ_kind!(Pipes, ORGAN, "The full organ ([`ORGAN`]): five stops.", {
    STOP_1: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_2: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_3: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_4: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_5: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
});

organ_kind!(PipePads, ORGAN_PADS, "The organ's pads ([`ORGAN_PADS`]): two stops.", {
    STOP_1: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_2: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
});

organ_kind!(PipePedal, ORGAN_PEDAL, "The organ's pedal ([`ORGAN_PEDAL`]): three stops.", {
    STOP_1: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_2: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
    STOP_3: Ratio = Block(0.0, 1.0, 1.0) [Timbre],
});

/// One voice of an organ row: an organ sounding one key.
pub struct OrganPlayer {
    organ: dsp::Organ,
    tilt: Tilt,
    pitch: f32,
}

impl Player for OrganPlayer {
    type Hit = Key;

    fn start(&mut self, hit: &Key, _vel: f32, span: u64, elapsed: u64) {
        self.organ
            .play_from(hit.press, dsp::hz(hit.pitch), (HELD, span, elapsed));
    }

    fn release(&mut self) {
        self.organ.let_go();
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            let p = if pitch.is_finite() {
                pitch.clamp(-2.0, 2.0)
            } else {
                0.0
            };
            self.organ.bend(2f32.powf(p / 12.0));
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        self.organ.draw(settings);
    }

    fn run(&mut self) -> [f32; 2] {
        let y = self.organ.run();
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        false
    }

    fn restore(&mut self, made: &OrganPlayer) {
        self.organ.restore(&made.organ);
        self.tilt = made.tilt;
        self.pitch = made.pitch;
    }
}
