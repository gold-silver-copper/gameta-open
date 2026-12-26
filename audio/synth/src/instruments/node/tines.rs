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

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL};
use super::{Keyed, Listed, Outs};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use dsp::Restore as _;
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

crate::song::kind!(Tines {
    hit: Keyed,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        HAMMER: Ratio = Strike(0.25, 4.0, 1.0) [Timbre] as "hammer",
        STRIKE: Ratio = Strike(-1.0, 1.0, 0.0) [Timbre] as "strike",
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
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A low tine rings most of a minute with the pedal down.)
        tail: 90 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |t, prep| TinesNode::new(t, prep),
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

    fn polyphony(&self) -> Option<usize> {
        Some(KEYS)
    }

    fn mono(&self) -> bool {
        false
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

/// The node of an electric piano.
#[derive(Debug)]
pub struct TinesNode {
    own: Setup,
    piano: dsp::Tines,
    made: dsp::Tines,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl TinesNode {
    fn new(t: &Tines, prep: Prepare) -> TinesNode {
        let piano = dsp::Tines::new(prep.rate as f32, t.preset.setup, t.seed);
        TinesNode {
            own: t.preset.setup,
            made: piano.clone(),
            piano,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }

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

/// A note's own bend, level (a factor) and brightness at frame `at`.
fn shade(cx: &Run<'_>, occ: Occurrence, at: usize) -> (f32, f32, f32) {
    (
        cx.note_value(occ, Tines::PITCH).at(at),
        super::gain(cx.note_value(occ, Tines::GAIN).at(at)),
        cx.note_value(occ, Tines::TIMBRE).at(at),
    )
}

impl Node for TinesNode {
    fn held(&self) -> Option<&dyn std::fmt::Debug> {
        Some(self)
    }

    fn reset(&mut self) {
        self.piano.restore(&self.made);
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let setup = self.setup(cx);
        self.piano.set(setup);
        self.piano.pedal(cx.value(Tines::PEDAL).at(0));
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On { hit, velocity, .. } => {
                        let Some(k) = cx.hit::<Keyed>(hit) else {
                            continue;
                        };
                        let press = match k.touch {
                            Touch::Staccato => Press::Staccato,
                            Touch::Pedalled => Press::Ring,
                            _ => Press::Note,
                        };
                        let hammer = cx.note_value(e.occ, Tines::HAMMER).at(i);
                        let place = cx.note_value(e.occ, Tines::STRIKE).at(i);
                        let with = (
                            self.own.hammer * hammer,
                            toward(self.own.strike, place, dsp::tines::PLACES),
                        );
                        let owner = Some(e.occ.0);
                        if self.piano.play_with(press, k.pitch, velocity, owner, with) {
                            self.piano.express_one(e.occ.0, shade(cx, e.occ, i));
                            self.settled = false;
                        }
                    }
                    What::Off => {
                        // (Its values on its last frame are its release's.)
                        self.piano.express_one(e.occ.0, shade(cx, e.occ, i));
                        self.piano.let_go(e.occ.0);
                    }
                    What::Onset { .. } => {}
                }
            }
            self.piano.express(|owner| shade(cx, Occurrence(owner), i));
            let (l, r) = if self.settled {
                (0.0, 0.0)
            } else {
                self.piano.run()
            };
            if !self.settled {
                let quiet = self.piano.quiet() && l.abs() < SETTLE_LEVEL && r.abs() < SETTLE_LEVEL;
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.piano.restore(&self.made);
                    self.piano.set(setup);
                    (self.silent, self.settled) = (0, true);
                }
            }
            self.out.put(0, i, l);
            self.out.put(1, i, r);
        }
        self.out.send(cx);
        if self.settled {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}
