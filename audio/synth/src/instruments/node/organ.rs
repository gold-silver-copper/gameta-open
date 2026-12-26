//! The pipe organ as nodes: one persistent [`dsp::Organ`] per node — ranks
//! of pipes sharing one wind chest, one tremulant, and one swell box — a
//! kind per registration so each exposes a stop port per stop it draws:
//! the full organ ([`Pipes`], five), its pads ([`PipePads`], two), and its
//! pedal ([`PipePedal`], three).
//!
//! **Hit:** a [`Key`]: a pitch and how the key is pressed ([`Press`]: a
//! note, staccato, the swell box opening, the tremulant).
//!
//! **Ownership:** a key is its occurrence's. A key sounds until its `Off`,
//! then its pallet closes and its pipes speak no more while other held keys
//! continue on the same wind chest. Notes past the song's pool steal the
//! oldest held key (counted). Pitches outside the registration's keys are
//! refused when the song is built.
//!
//! **Ports:** per note `PITCH` (semitones: two at most each way), `GAIN`
//! (dB) and `TIMBRE` (a tilt: -1 dark, 1 bright); for the node a port a stop,
//! by its name: how far it is drawn (0 in, 1 out, in the registration's
//! order); and what is set for the whole organ ([`Loft`]): `SWELL`, `TREMOLO`,
//! `TREMOLO_SPEED`, `CHIFF`, `SAG`, `AIR`, `KNOCK`.
//!
//! **Outputs:** one stereo pair.

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Listed, Outs, gain};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::{Loft, Press, Registration, Restore};

/// An organ's row: its name, band role, description and registration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrganPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub registration: Registration,
}

use crate::instruments::{Family as Group, Kind as Role};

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

/// The port of a registration's first stop.
const FIRST_STOP: u16 = 10;
/// Maximum stop ports across organ registrations.
const MAX_STOPS: usize = 8;

/// The four ways a key is pressed, at `pitch`.
fn keys(pitch: f32) -> Vec<(&'static str, Key)> {
    let k = Key::at(pitch);
    vec![
        ("note", k),
        ("staccato", k.press(Press::Staccato)),
        ("swell", k.press(Press::Swell)),
        ("tremulant", k.press(Press::Tremulant)),
    ]
}

macro_rules! organ_kind {
    ($kind:ident, $row:ident, $stops_n:literal, $doc:literal, { $($stops:tt)* }) => {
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

        crate::song::kind!($kind {
            hit: Key,
            ports: {
                PITCH: Semitones = Held(-2.0, 2.0, 0.0) [Pitch],
                GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
                TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
                SWELL: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "swell": "the box the pipes stand in: 0 shut, 1 open",
                TREMOLO: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "tremolo",
                TREMOLO_SPEED: Ratio = Block(0.1, 4.0, 1.0) [Timbre] as "tremolo-speed",
                CHIFF: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "chiff": "how rough each pipe's first breath is, times its own",
                SAG: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "sag": "how far a full chord takes the wind down, times its own",
                AIR: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "air",
                KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
                $($stops)*
            },
            shape: |_| Shape {
                audio_out: 2,
                // (A pallet shut, a pipe and the swell box ringing down.)
                tail: 96_000,
                class: Class::Voice,
                ..Shape::default()
            },
            make: |p, prep| PipesNode::<$kind>::new(p.preset.registration, $stops_n, prep),
            playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
            plays: |p, k| (p.preset.registration.low..=p.preset.registration.top).contains(&k.pitch),
        });

        impl Listed for $kind {
            fn hits(&self, pitch: f32) -> Vec<(&'static str, Key)> {
                keys(pitch)
            }

            fn range(&self) -> (f32, f32) {
                (self.preset.registration.low, self.preset.registration.top)
            }

            fn mono(&self) -> bool {
                false
            }

            fn shape_name(&self) -> &'static str {
                "pipes: ranks on one wind, a stop a drawbar"
            }
        }
    };
}

organ_kind!(Pipes, ORGAN, 8, "The full organ ([`ORGAN`]): eight stops, five of them drawn.", {
    EIGHT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
    FOUR: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "four": "what sounds an octave up: 0 in, 1 drawn",
    TWO: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "two": "what sounds two octaves up: 0 in, 1 drawn",
    QUINT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "quint": "pipes two octaves and a fifth up: 0 in, 1 drawn",
    ONE: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "one": "what sounds three octaves up: 0 in, 1 drawn",
    FLUTE: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "flute": "a stopped flute at the written pitch: 0 in, 1 drawn",
    SIXTEEN: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "sixteen": "what sounds an octave down: 0 in, 1 drawn",
    TRUMPET: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "trumpet": "a reed at the written pitch: 0 in, 1 drawn",
});

organ_kind!(PipePads, ORGAN_PADS, 2, "The organ's pads ([`ORGAN_PADS`]): two stops.", {
    FLUTE: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "flute": "a stopped flute at the written pitch: 0 in, 1 drawn",
    GAMBA: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "gamba": "narrow pipes at the written pitch, keen as strings: 0 in, 1 drawn",
});

organ_kind!(PipePedal, ORGAN_PEDAL, 3, "The organ's pedal ([`ORGAN_PEDAL`]): three stops.", {
    SIXTEEN: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "sixteen": "what sounds an octave down: 0 in, 1 drawn",
    EIGHT: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "eight": "what sounds at the written pitch: 0 in, 1 drawn",
    REED: Ratio = Block(0.0, 1.0, 1.0) [Timbre] as "reed": "a deep reed under them: 0 in, 1 drawn",
});

/// One persistent pipe organ node for any registration kind `K`.
#[derive(Debug)]
pub struct PipesNode<K> {
    organ: dsp::Organ,
    made: dsp::Organ,
    stops_count: usize,
    stops: [f32; MAX_STOPS],
    stops_applied: bool,
    silent: u32,
    settled: bool,
    out: Outs<2>,
    _kind: std::marker::PhantomData<K>,
}

impl<K> PipesNode<K> {
    fn new(registration: Registration, stops_count: usize, prep: Prepare) -> PipesNode<K> {
        let organ = dsp::Organ::keyed(prep.rate as f32, registration, prep.pool);
        PipesNode {
            made: organ.clone(),
            organ,
            stops_count: stops_count.min(MAX_STOPS),
            stops: [1.0; MAX_STOPS],
            stops_applied: false,
            silent: 0,
            settled: true,
            out: Outs::new(),
            _kind: std::marker::PhantomData,
        }
    }
}

/// A note's own pitch offset (semitones), linear gain, and timbre tilt at frame `at`.
fn shade<K>(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    let pitch = cx.note_value(occ, Port::<K, Semitones>::new(0)).at(at);
    let level = gain(cx.note_value(occ, Port::<K, Db>::new(1)).at(at));
    let timbre = cx.note_value(occ, Port::<K, Ratio>::new(2)).at(at);
    (pitch, level, timbre)
}

impl<K: Send + std::fmt::Debug + 'static> Node for PipesNode<K> {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.organ.restore(&self.made);
        self.stops = [1.0; MAX_STOPS];
        self.stops_applied = false;
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let at = |port: u16| cx.value(Port::<K, Ratio>::new(port)).at(0);
        self.organ.loft(Loft {
            swell: at(3),
            tremulant: at(4),
            speed: at(5),
            chiff: at(6),
            sag: at(7),
            air: at(8),
            knock: at(9),
        });
        // Read block-rate stop drawbars (after the organ's own ports).
        let mut next_stops = [1.0f32; MAX_STOPS];
        let mut changed = !self.stops_applied;
        for (idx, dst) in next_stops.iter_mut().take(self.stops_count).enumerate() {
            let v = cx
                .value(Port::<K, Ratio>::new(FIRST_STOP + idx as u16))
                .at(0);
            *dst = v;
            if self
                .stops
                .get(idx)
                .is_none_or(|old| old.to_bits() != v.to_bits())
            {
                changed = true;
            }
        }
        if changed {
            self.stops = next_stops;
            self.stops_applied = true;
            self.organ
                .draw(self.stops.get(..self.stops_count).unwrap_or(&[]));
        }

        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On {
                        hit, span, elapsed, ..
                    } => {
                        let Some(k) = cx.hit::<Key>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        let (pitch, level, timbre) = shade::<K>(cx, e.occ, i);
                        self.organ.play_owned(
                            k.press,
                            dsp::hz(k.pitch),
                            (HELD, span, elapsed),
                            Some(e.occ.0),
                            (level, timbre, pitch),
                        );
                    }
                    What::Off => {
                        // Freeze the note's release expression on its Off frame.
                        let (pitch, level, timbre) = shade::<K>(cx, e.occ, i);
                        self.organ.express_note(e.occ.0, pitch, level, timbre);
                        self.organ.release_note(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            self.organ
                .express_held(|owner| shade::<K>(cx, Occurrence(owner), i));
            let y = if self.settled { 0.0 } else { self.organ.run() };
            if !self.settled {
                let quiet = y.abs() < SETTLE_LEVEL && self.organ.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.organ.restore(&self.made);
                    self.organ
                        .draw(self.stops.get(..self.stops_count).unwrap_or(&[]));
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, y);
            self.out.put(1, i, y);
        }
        let steals = self.organ.steals();
        for _ in 0..steals {
            cx.steal();
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
