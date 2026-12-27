//! The electric piano ([`dsp::Tines`]) as a node: one instrument, its keys,
//! pedal, preamplifier and tremolo shared by all its notes. One model with
//! three settings: [`EPIANO`], [`CLEAN_KEYS`], [`WORN_KEYS`].
//!
//! **Hit:** a [`Keyed`] note: a MIDI pitch on its keys ([`dsp::tines::RANGE`],
//! refused at build outside it) and how the key is played ([`Touch`]: a note,
//! staccato, or with the pedal down). It has no una corda: refused.
//!
//! **Ownership:** a key holds its note's occurrence. A note's `Off` lets its
//! key up and its damper falls as far as the pedal lets it; a key struck again
//! is its last note's, and the one before it changes nothing more.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (-1 dark
//! .. 1 bright); read at each stroke `HAMMER` and `STRIKE`; for the whole piano
//! its `PEDAL` (between up and down the dampers brush the tines) and what its
//! technician sets, each from the row's own.
//!
//! **Outputs:** one stereo pair, swung across by the tremolo.

use super::sounds::Draw;
use super::whole::{Instrument, On, Whole, shade};
use super::{Keyed, Listed};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Occurrence, Port, Ratio, Run, Semitones, Shape};
use dsp::piano::Touch;
use dsp::tines::{KEYS, Press, RANGE, Setup};

/// An electric piano's row: its name, band role, description and setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TinesPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub setup: Setup,
}

pub const EPIANO: TinesPreset = TinesPreset {
    name: "epiano",
    kind: Role::Chords,
    says: "electric piano: struck tines that bark played hard, tremolo",
    setup: Setup::STAGE,
};
/// Its pickups drawn back and its tremolo nearly off: a tine near a sine.
pub const CLEAN_KEYS: TinesPreset = TinesPreset {
    name: "clean keys",
    kind: Role::Chords,
    says: "a clean electric piano: pickups drawn back, round, hardly any tremolo",
    setup: Setup {
        hammer: 0.8,
        close: 0.35,
        age: 0.1,
        depth: 0.08,
        level: -3.8,
        ..Setup::STAGE
    },
};
/// Soft old rubber, tines and tuning drifted, the top turned down, a slow
/// tremolo.
pub const WORN_KEYS: TinesPreset = TinesPreset {
    name: "worn keys",
    kind: Role::Chords,
    says: "a worn dark electric piano: soft hammers, drifted tuning, slow tremolo",
    setup: Setup {
        hammer: 0.5,
        close: 0.6,
        voicing: 1.3,
        knock: 1.6,
        age: 0.7,
        bass: 2.0,
        treble: -9.0,
        rate: 2.8,
        depth: 0.35,
        level: 9.8,
        ..Setup::STAGE
    },
};

pub const PRESETS: &[TinesPreset] = &[EPIANO, CLEAN_KEYS, WORN_KEYS];

impl TinesPreset {
    pub fn named(name: &str) -> Option<&'static TinesPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Keys
    }
}

/// An electric piano: a row, its keys' small differences from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tines {
    pub preset: TinesPreset,
    pub seed: u32,
}

impl Tines {
    pub const fn new(preset: TinesPreset) -> Tines {
        Tines {
            preset,
            seed: 0x71_9E,
        }
    }

    pub fn named(name: &str) -> Option<Tines> {
        TinesPreset::named(name).map(|p| Tines::new(*p))
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "epiano",
        &[
            Draw::Of(&[
                (
                    "as it was made",
                    &[("hammer", 0.95, 1.1), ("trim", 0.0, 0.0)],
                ),
                (
                    "far from its pickups, swinging",
                    &[
                        ("near", 0.4, 0.6),
                        ("hammer", 0.65, 0.9),
                        ("treble", -4.0, -1.0),
                        ("tremolo", 0.3, 0.5),
                        ("trim", 2.3, 2.3),
                    ],
                ),
                (
                    "all bell",
                    &[
                        ("chime", 1.5, 2.5),
                        ("voicing", 0.15, 0.4),
                        ("hammer", 1.2, 1.5),
                        ("treble", 1.0, 4.0),
                        ("trim", 2.2, 2.2),
                    ],
                ),
                (
                    "barking",
                    &[
                        ("near", 1.5, 1.75),
                        ("hammer", 1.0, 1.1),
                        ("trim", -1.1, -1.1),
                    ],
                ),
                (
                    "torn by its amplifier",
                    &[
                        ("drive", 26.0, 34.0),
                        ("near", 1.1, 1.4),
                        ("bass", -4.0, -1.0),
                        ("trim", 0.7, 0.7),
                    ],
                ),
                (
                    "thin and swinging",
                    &[
                        ("voicing", 2.0, 2.8),
                        ("strike", -0.8, -0.4),
                        ("treble", 2.0, 5.0),
                        ("tremolo", 0.2, 0.4),
                        ("trim", 1.1, 1.1),
                    ],
                ),
                (
                    "short and knocking",
                    &[
                        ("ring", 0.35, 0.45),
                        ("hammer", 1.2, 1.3),
                        ("knock", 1.5, 2.5),
                        ("trim", 2.4, 2.4),
                    ],
                ),
                (
                    "old and round",
                    &[
                        ("age", 0.5, 0.8),
                        ("knock", 2.0, 3.0),
                        ("voicing", 0.5, 0.7),
                        ("bass", 6.0, 10.0),
                        ("chime", 0.2, 0.5),
                        ("trim", -0.4, -0.4),
                    ],
                ),
            ]),
            Draw::Word("tremolo-speed", 0.7, 1.3),
        ],
    ),
    (
        "clean keys",
        &[
            Draw::Of(&[
                (
                    "as they were made",
                    &[("hammer", 0.95, 1.1), ("trim", 0.0, 0.0)],
                ),
                (
                    "glass bells",
                    &[
                        ("voicing", 0.15, 0.35),
                        ("hammer", 1.15, 1.3),
                        ("treble", 1.0, 4.0),
                        ("chime", 1.2, 2.0),
                        ("trim", 1.5, 1.5),
                    ],
                ),
                (
                    "soft and round, swinging",
                    &[
                        ("hammer", 0.48, 0.6),
                        ("treble", -10.0, -6.0),
                        ("chime", 0.1, 0.3),
                        ("tremolo", 0.2, 0.4),
                        ("trim", 3.0, 3.0),
                    ],
                ),
                (
                    "close to the pickups",
                    &[("near", 1.9, 2.4), ("trim", -1.6, -1.6)],
                ),
                (
                    "thin",
                    &[
                        ("voicing", 2.3, 2.8),
                        ("strike", -1.0, -0.6),
                        ("treble", 4.0, 8.0),
                        ("hammer", 1.35, 1.6),
                        ("trim", 2.2, 2.2),
                    ],
                ),
                (
                    "short and snappy",
                    &[
                        ("ring", 0.38, 0.48),
                        ("knock", 1.5, 2.5),
                        ("treble", 6.0, 10.0),
                        ("hammer", 1.35, 1.55),
                        ("trim", 1.1, 1.1),
                    ],
                ),
                (
                    "deep",
                    &[
                        ("bass", 5.0, 7.5),
                        ("strike", 0.3, 0.7),
                        ("chime", 0.1, 0.4),
                        ("trim", -3.5, -3.5),
                    ],
                ),
                (
                    "torn by their amplifier",
                    &[
                        ("drive", 25.0, 31.0),
                        ("near", 1.3, 1.6),
                        ("bass", -3.0, 0.0),
                        ("trim", -1.0, -1.0),
                    ],
                ),
            ]),
            Draw::Word("tremolo-speed", 0.6, 1.2),
        ],
    ),
    (
        "worn keys",
        &[
            Draw::Of(&[
                (
                    "as they were made",
                    &[("hammer", 0.95, 1.1), ("trim", 0.0, 0.0)],
                ),
                (
                    "dark",
                    &[
                        ("hammer", 0.65, 0.75),
                        ("treble", -4.0, 0.0),
                        ("trim", 0.7, 0.7),
                    ],
                ),
                ("barking", &[("near", 1.6, 2.2), ("trim", -0.9, -0.9)]),
                (
                    "torn by their amplifier",
                    &[
                        ("drive", 25.0, 32.0),
                        ("treble", 2.0, 6.0),
                        ("near", 1.2, 1.5),
                        ("trim", -1.4, -1.4),
                    ],
                ),
                (
                    "bells left in them",
                    &[
                        ("voicing", 0.2, 0.5),
                        ("hammer", 1.4, 1.8),
                        ("trim", -1.2, -1.2),
                    ],
                ),
                (
                    "thin",
                    &[
                        ("voicing", 2.0, 2.6),
                        ("strike", -0.7, -0.3),
                        ("hammer", 1.4, 1.7),
                        ("trim", 1.4, 1.4),
                    ],
                ),
                (
                    "short and knocking",
                    &[
                        ("ring", 0.38, 0.48),
                        ("hammer", 1.25, 1.45),
                        ("knock", 1.5, 2.5),
                        ("treble", 6.0, 10.0),
                        ("trim", 1.4, 1.4),
                    ],
                ),
                (
                    "deep and hollow",
                    &[
                        ("bass", 4.0, 8.0),
                        ("voicing", 0.1, 0.25),
                        ("chime", 0.0, 0.3),
                        ("hammer", 0.85, 0.95),
                        ("trim", 1.7, 1.7),
                    ],
                ),
            ]),
            Draw::Word("tremolo-speed", 0.7, 1.4),
        ],
    ),
];

crate::song::kind!(Tines {
    hit: Keyed,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        HAMMER: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "hammer",
        STRIKE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "strike",
        CHIME: Ratio = Strike(0.0, 4.0, 1.0) [Timbre] as "chime": "how much bell is in a stroke, times its own",
        PEDAL: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "pedal",
        PICKUP: Ratio = Block(0.25, 4.0, 1.0) [Timbre] as "near": "how near the pickups stand, times their own: far is round, near barks",
        VOICING: Ratio = Block(0.0, 3.0, 1.0) [Timbre] as "voicing": "how far off their pickups the tines rest, times their own: 0 is hollow, 3 thin",
        RING: Ratio = Block(0.05, 2.0, 1.0) [Timbre] as "ring",
        RELEASE: Ratio = Block(0.25, 16.0, 1.0) [Timbre] as "release",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
        DRIVE: Db = Block(0.0, 36.0, 0.0) [Drive] as "drive",
        BASS: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "bass": "how much bottom its amplifier gives, from its own",
        TREBLE: Db = Block(-18.0, 18.0, 0.0) [Timbre] as "treble": "how much top its amplifier gives, from its own",
        TREMOLO: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "tremolo" own 0.0 "it swings as its maker set it",
        TREMOLO_SPEED: Ratio = Block(0.1, 4.0, 1.0) [Timbre] as "tremolo-speed",
        TRIM: Db = Block(-60.0, 12.0, 0.0) [Gain] as "trim",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A low tine rings most of a minute with the pedal down.)
        tail: 90 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |t, prep| {
        let own = t.preset.setup;
        let piano = dsp::Tines::new(prep.rate as f32, own, t.seed);
        Whole::new(Stage { piano, own }, prep.pool)
    },
    playable: |k| k.pitch.is_finite() && (0.0..=127.0).contains(&k.pitch),
    plays: |_, k| (RANGE.0..=RANGE.1).contains(&k.pitch) && k.touch != Touch::UnaCorda,
});

impl Listed for Tines {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Keyed)> {
        let at = |touch| Keyed { pitch, touch };
        vec![
            ("note", at(Touch::Note)),
            ("pedalled", at(Touch::Pedalled)),
            ("staccato", at(Touch::Staccato)),
        ]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn lasts(&self) -> bool {
        false
    }

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn shape_name(&self) -> &'static str {
        "tines: keys before pickups, a pedal and a tremolo over them"
    }
}

/// `own`, moved `by` (-1 .. 1) of the way to one end of `lo`..`hi` or the
/// other.
fn toward(own: f32, by: f32, (lo, hi): (f32, f32)) -> f32 {
    if by >= 0.0 {
        own + (hi - own) * by
    } else {
        own + (own - lo) * by
    }
}

dsp::restored! {
    /// An electric piano and the row's own setup, which the ports turn.
    #[derive(Clone)]
    struct Stage {
        piano: dsp::Tines,
        own: Setup,
    }
}

impl Stage {
    /// The row's own setting, turned as the ports are.
    fn setup(&self, cx: &Run<'_>) -> Setup {
        let at = |port: Port<Tines, Ratio>| cx.value(port).at(0);
        let db = |port: Port<Tines, Db>| cx.value(port).at(0);
        let own = self.own;
        let depth = at(Tines::TREMOLO);
        Setup {
            close: own.close * at(Tines::PICKUP),
            voicing: own.voicing * at(Tines::VOICING),
            ring: own.ring * at(Tines::RING),
            damper: own.damper * at(Tines::RELEASE),
            knock: own.knock * at(Tines::KNOCK),
            age: toward(own.age, at(Tines::AGE), (0.0, 1.0)),
            drive: own.drive + db(Tines::DRIVE),
            bass: own.bass + db(Tines::BASS),
            treble: own.treble + db(Tines::TREBLE),
            depth: if depth < 0.0 { own.depth } else { depth },
            rate: own.rate * at(Tines::TREMOLO_SPEED),
            ..own
        }
        .held()
    }
}

impl Instrument for Stage {
    type Hit = Keyed;

    /// (After its amplifier, which a note's own level drives.)
    fn trim(&self, cx: &Run<'_>) -> f32 {
        super::gain(cx.value(Tines::TRIM).at(0))
    }

    fn most(&self) -> usize {
        KEYS
    }

    fn key(&self, hit: &Self::Hit) -> Option<i32> {
        Some(hit.pitch.round() as i32)
    }

    fn turn(&mut self, cx: &Run<'_>) {
        self.piano.set(self.setup(cx));
        self.piano.pedal(cx.value(Tines::PEDAL).at(0));
    }

    fn strike(&mut self, cx: &Run<'_>, hit: &Keyed, on: On) {
        let press = match hit.touch {
            Touch::Staccato => Press::Staccato,
            Touch::Pedalled => Press::Ring,
            _ => Press::Note,
        };
        let at = |port: Port<Tines, Ratio>| cx.note_value(on.occ, port).at(on.at);
        let with = (
            self.own.hammer * at(Tines::HAMMER),
            toward(self.own.strike, at(Tines::STRIKE), dsp::tines::PLACES),
            self.own.chime * at(Tines::CHIME),
        );
        let owner = Some(on.occ.0);
        self.piano
            .play_with(press, hit.pitch, on.velocity, owner, with);
    }

    fn release(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        self.piano.express_one(occ.0, shade::<Tines>(cx, occ, at));
        self.piano.let_go(occ.0);
    }

    fn hold(&mut self, cx: &Run<'_>, at: usize) {
        self.piano
            .express(|owner| shade::<Tines>(cx, Occurrence(owner), at));
    }

    fn frame(&mut self) -> (f32, f32) {
        self.piano.run()
    }

    fn silent(&self) -> bool {
        self.piano.quiet()
    }
}
