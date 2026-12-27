//! The coupled bowed-string family as nodes: four physical strings over a
//! bridge on a ~320-mode wood body ([`dsp::cello::Cello`]), in all four
//! sizes — violin, viola, cello, and double bass ([`dsp::cello::Size`]).
//!
//! Two ways to play it, sharing one physical instrument:
//!
//! - **[`Cello`]** (`crate::song::Kind` + `crate::song::Node` + [`Listed`]): note-driven
//!   real-time bowing of one persistent coupled 4-string+body `Cello` (at
//!   2× oversampling). One bow moves across the four strings: unbowed
//!   strings ring sympathetically through the shared bridge, slurs keep
//!   the bow moving without a new bite, and left-hand stops land and lift
//!   smoothly on two finger slots per string.
//! - **[`CellistPart`]** (`crate::song::Kind` + [`CellistNode`]): whole-part
//!   performance planned upfront by [`dsp::cello::Cellist`] from
//!   `&[dsp::cello::Ask]` — DP fingering and position choice, bow-length
//!   budgeting, crossing pre-lean, finger anticipation, and optional
//!   closed-loop [`dsp::cello::Ear`] pitch rehearsal happen off the audio
//!   thread; [`Node::run`] and [`Node::reset`] allocate nothing.
//!
//! **Hit (`Cello`):** a [`Drawn`]: a pitch (MIDI), whether it is slurred
//! on from the note before, how it is bowed ([`Bowing`]: a long stroke,
//! staccato, tremolo, pizzicato, near the bridge, over the fingerboard, a
//! slide), tone weight (`0.3..=2.5`, 1 plain), attack bite (`0..=2`),
//! vibrato (`0..=2`; the player's own where nothing is said), and optional
//! forced string (`0..=3`).
//!
//! **Ownership (`Cello`):** monophonic bow (`mono == true`): one bow at a
//! time. A new note takes over the bow (slurred: same stroke direction, no
//! new bite; detached: bow turns with bite), while the previous string is
//! left to ring naturally on the coupled body. Pitches outside the size's
//! compass are refused at build time.
//!
//! **Ports (`Cello`):** per note `PITCH` (semitones), `GAIN` (dB),
//! `TIMBRE` (-1 dark/tasto .. 1 bright/ponticello), `FORCE` (0.4..2.2 bow
//! weight multiplier), `VIBRATO` (0..4 vibrato depth multiplier).
//!
//! **Outputs:** one stereo pair (the body's two microphones).

use super::sounds::Draw;
use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tilt};
use super::{Listed, Outs, gain};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Seconds, Semitones, Shape,
    What,
};
use dsp::cello::{
    Ask, Bow, Bowing, Cellist as DspCellist, Cello as DspCello, Feel, Hand, Lies, Pluck, Pull,
    STOPS, STRINGS, Size, Stop, Turns,
};
use dsp::{Resampler, Restore};
use std::sync::Arc;

/// Internal oversampling factor for sharp Helmholtz string corners.
const OVER: usize = 2;

/// A coupled bowed-string row: name, role, description, and physical [`Size`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub size: &'static Size,
    /// Nominal microphone gain bringing physical body output to line level.
    pub gain: f32,
    pub habit: Habit,
}

/// How its player plays where a note says nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habit {
    /// How wide the hand rocks a held note (1: the size's full vibrato).
    pub vibrato: f32,
    /// How far under a note the finger starts, sliding up into it
    /// (semitones).
    pub scoop: f32,
    /// The bow's place and weight against the size's own (times).
    pub place: f32,
    pub weight: f32,
}

impl Habit {
    pub const PLAIN: Habit = Habit {
        vibrato: 0.8,
        scoop: 0.0,
        place: 1.0,
        weight: 1.0,
    };
}

pub const VIOLIN: CelloPreset = CelloPreset {
    name: "violin",
    kind: Role::Lead,
    says: "the highest bowed string: it sings, vibrato on held notes",
    size: &Size::VIOLIN,
    gain: 85.0,
    habit: Habit::PLAIN,
};
pub const VIOLA: CelloPreset = CelloPreset {
    name: "viola",
    kind: Role::Lead,
    says: "a bigger violin a fifth lower: warm, dark, a little nasal",
    size: &Size::VIOLA,
    gain: 37.0,
    habit: Habit::PLAIN,
};
pub const CELLO: CelloPreset = CelloPreset {
    name: "cello",
    kind: Role::Lead,
    says: "a big bowed string held between the knees: warm and low",
    size: &Size::CELLO,
    gain: 23.8,
    habit: Habit::PLAIN,
};
pub const BASS: CelloPreset = CelloPreset {
    name: "double bass",
    kind: Role::Bass,
    says: "the largest bowed string: deep, and slow to speak",
    size: &Size::BASS,
    gain: 24.0,
    habit: Habit::PLAIN,
};

/// The violin as a fiddler plays it: the bow nearer the bridge and so
/// pressed harder, no vibrato, the finger sliding up into each note.
pub const FIDDLE: CelloPreset = CelloPreset {
    name: "fiddle",
    says: "a folk violin: bright, no vibrato, scooping up into notes",
    habit: Habit {
        vibrato: 0.0,
        scoop: 0.7,
        place: 0.8,
        weight: 1.0,
    },
    ..VIOLIN
};
/// Low cellos and basses bowed together over the fingerboard, for chords: a
/// player a line ([`CellistPart`]).
pub const BOWED_LOW: CelloPreset = CelloPreset {
    name: "bowed low",
    kind: Role::Pad,
    says: "dark sul-tasto low cellos and basses: deep, warm, no rosin bite",
    size: &Size::LOW,
    gain: 73.0,
    habit: Habit::PLAIN,
};

pub const PRESETS: &[CelloPreset] = &[VIOLIN, VIOLA, CELLO, BASS, FIDDLE];

impl CelloPreset {
    pub fn named(name: &str) -> Option<&'static CelloPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Bowed
    }

    /// Playable MIDI compass derived from the size's open strings and
    /// fingerboard reach.
    pub fn range(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        let hi = self.size.midi(STRINGS - 1) + f32::from(self.size.player.up);
        (lo, hi)
    }

    /// Where a song's part is put: its lowest and highest note (MIDI). It is
    /// played an octave lower rather than over it, though the instrument
    /// reaches further ([`CelloPreset::range`]).
    pub fn sings(&self) -> (f32, f32) {
        let lo = self.size.midi(0);
        (
            lo,
            self.size.midi(STRINGS - 1) + f32::from(self.size.player.sings),
        )
    }

    /// Chooses the physical string (`0..STRINGS`) for `pitch`, respecting
    /// an explicit `asked` string when `pitch` lies on it.
    pub fn string_of(&self, pitch: f32, asked: Option<u8>) -> usize {
        if let Some(s) = asked.map(usize::from).filter(|&s| s < STRINGS) {
            let open = self.size.midi(s);
            if pitch >= open - 0.01 && pitch <= open + f32::from(self.size.player.up) + 0.01 {
                return s;
            }
        }
        let mut chosen = 0;
        for s in 0..STRINGS {
            if self.size.midi(s) <= pitch + 0.01 {
                chosen = s;
            }
        }
        chosen
    }
}

/// A note drawn on a coupled bowed-string instrument ([`Cello`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub pitch: f32,
    pub slur: bool,
    pub bowing: Bowing,
    /// Bow weight scaling: 1.0 plain, <1 airy, >1 pressed (0.3..=2.5).
    pub tone: f32,
    /// Attack bite on detached strokes (0.0..=2.0).
    pub accent: f32,
    /// Vibrato depth (0.0..=2.0); none: the player's own ([`Habit`]).
    pub vibrato: Option<f32>,
    /// Optional forced string index (0 = lowest .. 3 = highest).
    pub string: Option<u8>,
}

impl Drawn {
    /// A plain detached bow stroke at `pitch` (MIDI).
    pub const fn at(pitch: f32) -> Drawn {
        Drawn {
            pitch,
            slur: false,
            bowing: Bowing::Long,
            tone: 1.0,
            accent: 0.0,
            vibrato: None,
            string: None,
        }
    }

    pub const fn bowing(self, bowing: Bowing) -> Drawn {
        Drawn { bowing, ..self }
    }

    pub const fn slurred(self) -> Drawn {
        Drawn { slur: true, ..self }
    }

    pub const fn tone(self, tone: f32) -> Drawn {
        Drawn { tone, ..self }
    }

    pub const fn accent(self, accent: f32) -> Drawn {
        Drawn { accent, ..self }
    }

    pub const fn vibrato(self, vibrato: f32) -> Drawn {
        Drawn {
            vibrato: Some(vibrato),
            ..self
        }
    }

    pub const fn on(self, string: u8) -> Drawn {
        Drawn {
            string: Some(string),
            ..self
        }
    }
}

/// A note-driven coupled bowed-string instrument node (`crate::song::Kind`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cello {
    pub preset: CelloPreset,
    pub seed: u32,
}

impl Cello {
    pub fn new(preset: CelloPreset) -> Cello {
        Cello {
            preset,
            seed: 0xCE11_0001,
        }
    }

    pub fn violin() -> Cello {
        Cello::new(VIOLIN)
    }

    pub fn viola() -> Cello {
        Cello::new(VIOLA)
    }

    #[allow(clippy::self_named_constructors)]
    pub fn cello() -> Cello {
        Cello::new(CELLO)
    }

    pub fn bass() -> Cello {
        Cello::new(BASS)
    }

    pub fn named(name: &str) -> Option<Cello> {
        CelloPreset::named(name).map(|p| Cello::new(*p))
    }

    pub fn seed(self, seed: u32) -> Cello {
        Cello { seed, ..self }
    }
}

/// Six instruments each of them could be. (Which way a box turns the sound is
/// each size's own: what makes one dark is its strings and its bridge. Strings
/// newer than these let go twice a period under a low bow, and so does a bow
/// over the fingerboard: none of them is drawn there.)
type Kind = (&'static str, super::sounds::Line);
const OLD: Kind = (
    "old and dark",
    &[
        ("box", 0.35, 0.5),
        ("age", 0.5, 0.9),
        ("box-bright", -0.6, -0.3),
    ],
);
const BRIGHT: Kind = (
    "small and bright",
    &[
        ("box", -0.5, -0.35),
        ("age", -0.1, 0.0),
        ("box-bright", 0.4, 0.8),
    ],
);
const OPEN: Kind = (
    "big and open",
    &[
        ("box", 0.25, 0.4),
        ("age", -0.1, 0.0),
        ("box-bright", 0.5, 0.8),
    ],
);
const WORN: Kind = (
    "small and worn",
    &[
        ("box", -0.4, -0.25),
        ("age", 0.6, 1.0),
        ("box-bright", -0.3, 0.0),
    ],
);
const GLASSY: Kind = (
    "glassy",
    &[
        ("box", -0.12, 0.0),
        ("bow-place", 0.3, 0.6),
        ("box-bright", 0.3, 0.6),
        ("box-ring", 0.6, 1.2),
    ],
);
const VEILED: Kind = (
    "veiled",
    &[
        ("box", 0.05, 0.18),
        ("box-bright", -1.0, -0.7),
        ("box-ring", -1.2, -0.6),
    ],
);
const KINDS: &[Draw] = &[Draw::Of(&[OLD, BRIGHT, OPEN, WORN, GLASSY, VEILED])];
/// The violin's own: she sings so high that a small bright box with worn strings
/// left the fifth partial bare, a whistle over the note; veiled and dry it does
/// not. (As many kinds, in the same order and by the same first word, or every
/// violin there is would be drawn anew.)
const VIOLIN_WORN: Kind = (
    "small and worn",
    &[
        ("box", -0.4, -0.25),
        ("age", 0.6, 1.0),
        ("box-bright", -1.0, -0.7),
        ("box-ring", -1.2, -0.6),
    ],
);
/// (Glassy by where it is drawn and by its bridge: a box that rings on as well
/// put the fifth partial of an E5 11 dB over the note.)
const VIOLIN_GLASSY: Kind = (
    "glassy",
    &[
        ("box", -0.12, 0.0),
        ("bow-place", 0.4, 0.7),
        ("box-bright", 0.4, 0.7),
        ("box-ring", -1.2, -0.8),
    ],
);
const VIOLIN_KINDS: &[Draw] = &[Draw::Of(&[
    OLD,
    BRIGHT,
    OPEN,
    VIOLIN_WORN,
    VIOLIN_GLASSY,
    VEILED,
])];

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    ("violin", VIOLIN_KINDS),
    ("viola", KINDS),
    ("cello", KINDS),
    ("double bass", KINDS),
    ("bowed low", KINDS),
];

crate::song::kind!(Cello {
    hit: Drawn,
    ports: {
        PITCH: Semitones = Held(-12.0, 12.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        FORCE: Ratio = Held(0.4, 2.2, 1.0) [Drive, Timbre],
        VIBRATO: Ratio = Held(0.0, 4.0, 1.0) [Vibrato],
    },
    shape: |_| Shape {
        audio_out: 2,
        // Coupled strings and body ringing out after the bow lifts.
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| CelloNode::new(c, prep),
    playable: |d| {
        d.pitch.is_finite()
            && (0.0..=127.0).contains(&d.pitch)
            && d.tone.is_finite()
            && (0.3..=2.5).contains(&d.tone)
            && d.accent.is_finite()
            && (0.0..=2.0).contains(&d.accent)
            && d.vibrato.is_none_or(|v| (0.0..=2.0).contains(&v))
    },
    plays: |c, d| {
        let (lo, hi) = c.preset.range();
        (lo..=hi).contains(&d.pitch)
    },
});

impl Listed for Cello {
    fn hits(&self, pitch: f32) -> Vec<(&'static str, Drawn)> {
        let d = Drawn::at(pitch);
        vec![
            ("note", d),
            ("slurred", d.slurred()),
            ("accent", d.accent(1.0)),
            ("airy", d.tone(0.6)),
            ("pressed", d.tone(1.5)),
            ("vibrato", d.vibrato(1.0)),
            ("staccato", d.bowing(Bowing::Staccato)),
            ("tremolo", d.bowing(Bowing::Tremolo)),
            ("pizzicato", d.bowing(Bowing::Pizzicato)),
            ("ponticello", d.bowing(Bowing::Ponticello)),
            ("tasto", d.bowing(Bowing::Tasto)),
            ("slide up", d.bowing(Bowing::Slide(2))),
        ]
    }

    fn range(&self) -> (f32, f32) {
        self.preset.range()
    }

    fn lasts(&self) -> bool {
        true
    }

    fn mono(&self) -> bool {
        true
    }

    fn legato(&self, hit: &Drawn) -> bool {
        hit.slur && matches!(hit.bowing, Bowing::Long | Bowing::Slide(_))
    }

    fn string(&self, hit: &Drawn) -> Option<i32> {
        Some(self.preset.string_of(hit.pitch, hit.string) as i32)
    }

    fn shape_name(&self) -> &'static str {
        "cello: four coupled strings on one body under one bow"
    }
}

/// How hard a finger pulls a string aside to pluck it as hard as can be, on
/// a string of impedance 1 kg/s (N).
const PLUCKS: f32 = 9.0;

/// Active note state held by [`CelloNode`].
#[derive(Clone, Copy)]
struct ActiveNote {
    owner: u64,
    string: usize,
    slot: usize,
    pitch: f32,
    vel: f32,
    tone: f32,
    accent: f32,
    vibrato: f32,
    bowing: Bowing,
    /// How long it is written (seconds; 0 not said).
    span_secs: f32,
    /// Whether the same bow brought it on from the note before.
    joined: bool,
    /// How far under its pitch the finger set out (semitones).
    scoop: f32,
    held_secs: f32,
    bite_secs: f32,
}

/// Real-time finger stop target/current state on one slot.
#[derive(Clone, Copy)]
struct FingerState {
    at: f32,
    target_at: f32,
    firm: f32,
    target_firm: f32,
}

impl FingerState {
    const OFF: FingerState = FingerState {
        at: 0.0,
        target_at: 0.0,
        firm: 0.0,
        target_firm: 0.0,
    };
}

/// One persistent coupled 4-string+body node driven by `crate::song::Note` events.
pub struct CelloNode {
    preset: CelloPreset,
    cello: DspCello,
    made: DspCello,
    down: [Resampler<OVER>; 2],
    tilt: Tilt,
    tilt_made: Tilt,
    rate: f32,
    /// Current bow kinematics (continuous across notes).
    bow_dir: f32,
    bow_speed: f32,
    bow_force: f32,
    bow_place: f32,
    bow_angle: f32,
    bow_along: f32,
    bow_flat: f32,
    /// Left hand fingers (two slots per string for clean transitions).
    fingers: [[FingerState; STOPS]; STRINGS],
    active_slot: [usize; STRINGS],
    /// A finger of the right hand pulling a string aside: which, and where
    /// along it (m from the bridge).
    pluck: Pluck,
    plucked: (usize, f32),
    /// Currently held note (mono bow), plus frozen expression for release.
    active: Option<ActiveNote>,
    /// What the arm feels of the string it draws.
    feel: Feel,
    /// Whether it came in in the middle of its note (a seek), and the bow is
    /// to be found drawing it.
    enters: bool,
    vib_phase: f32,
    expr_pitch: f32,
    expr_gain: f32,
    expr_timbre: f32,
    expr_force: f32,
    expr_vib: f32,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl CelloNode {
    fn new(c: &Cello, prep: Prepare) -> CelloNode {
        let rate = prep.rate as f32;
        let mut cello = DspCello::of(c.preset.size, rate * OVER as f32, c.seed);
        for s in 0..STRINGS {
            cello.retune(s, -c.preset.size.ear.at(s, 0.0));
        }
        let tilt = Tilt::new(rate, 1_500.0);
        let init_place = c.preset.size.player.place * c.preset.size.length;
        let init_along = 0.5 * c.preset.size.player.hair;
        CelloNode {
            preset: c.preset,
            made: cello.clone(),
            cello,
            down: [Resampler::new(), Resampler::new()],
            tilt_made: tilt,
            tilt,
            rate,
            bow_dir: -1.0,
            bow_speed: 0.0,
            bow_force: 0.0,
            bow_place: init_place,
            bow_angle: c.preset.size.on(1.5),
            bow_along: init_along,
            bow_flat: c.preset.size.player.flat,
            fingers: [[FingerState::OFF; STOPS]; STRINGS],
            active_slot: [0; STRINGS],
            pluck: Pluck::NONE,
            plucked: (0, 0.0),
            active: None,
            feel: Feel::NEW,
            enters: false,
            vib_phase: 0.0,
            expr_pitch: 0.0,
            expr_gain: 1.0,
            expr_timbre: 0.0,
            expr_force: 1.0,
            expr_vib: 1.0,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }

    fn reset_player_state(&mut self) {
        self.bow_dir = -1.0;
        self.bow_speed = 0.0;
        self.bow_force = 0.0;
        self.bow_place = self.preset.size.player.place * self.preset.size.length;
        self.bow_angle = self.preset.size.on(1.5);
        self.bow_along = 0.5 * self.preset.size.player.hair;
        self.bow_flat = self.preset.size.player.flat;
        self.fingers = [[FingerState::OFF; STOPS]; STRINGS];
        self.active_slot = [0; STRINGS];
        self.pluck = Pluck::NONE;
        self.active = None;
        self.feel = Feel::NEW;
        self.enters = false;
        self.vib_phase = 0.0;
        self.expr_pitch = 0.0;
        self.expr_gain = 1.0;
        self.expr_timbre = 0.0;
        self.expr_force = 1.0;
        self.expr_vib = 1.0;
    }

    fn read_expr(&mut self, cx: &Run<'_>, occ: Occurrence, at: usize) {
        let p = cx.note_value(occ, Cello::PITCH).at(at);
        self.expr_pitch = if p.is_finite() {
            p.clamp(-12.0, 12.0)
        } else {
            0.0
        };
        self.expr_gain = gain(cx.note_value(occ, Cello::GAIN).at(at));
        let t = cx.note_value(occ, Port::<Cello, Ratio>::new(2)).at(at);
        self.expr_timbre = if t.is_finite() {
            t.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let f = cx.note_value(occ, Cello::FORCE).at(at);
        self.expr_force = if f.is_finite() {
            f.clamp(0.4, 2.2)
        } else {
            1.0
        };
        let v = cx.note_value(occ, Cello::VIBRATO).at(at);
        self.expr_vib = if v.is_finite() {
            v.clamp(0.0, 4.0)
        } else {
            1.0
        };
        self.tilt.set(self.expr_timbre);
    }

    fn start_note(&mut self, hit: &Drawn, velocity: f32, owner: u64, (elapsed, span): (u64, u64)) {
        let size = self.preset.size;
        let string = self.preset.string_of(hit.pitch, hit.string);
        let was_held = self.active.is_some();
        let drawn = |b: Bowing| {
            matches!(
                b,
                Bowing::Long | Bowing::Slide(_) | Bowing::Ponticello | Bowing::Tasto
            )
        };
        let slurred = hit.slur && drawn(hit.bowing) && self.active.is_some_and(|a| drawn(a.bowing));
        if !slurred {
            self.bow_dir = -self.bow_dir;
        }
        // Lift fingers on other strings; leave their strings ringing freely
        // on the shared body.
        for s in 0..STRINGS {
            if s != string
                && let Some(slots) = self.fingers.get_mut(s)
            {
                for f in slots.iter_mut() {
                    f.target_firm = 0.0;
                }
            }
        }
        let open = size.midi(string);
        let scoop = if slurred || elapsed > 0 {
            0.0
        } else {
            self.preset.habit.scoop
        };
        let pitch_now = hit.pitch + self.expr_pitch;
        let stopped = (pitch_now - open) > 0.02;
        let pitch_now = if stopped {
            (pitch_now - scoop).max(open + 0.03)
        } else {
            pitch_now
        };
        let slot = if let Some(prev) = self.active.filter(|a| a.string == string) {
            if stopped {
                if let Some(old) = self
                    .fingers
                    .get_mut(string)
                    .and_then(|sl| sl.get_mut(prev.slot))
                {
                    old.target_firm = 0.0;
                }
                (prev.slot + 1) % STOPS
            } else {
                if let Some(slots) = self.fingers.get_mut(string) {
                    for f in slots.iter_mut() {
                        f.target_firm = 0.0;
                    }
                }
                prev.slot
            }
        } else {
            let cur = self.active_slot.get(string).copied().unwrap_or(0);
            if stopped {
                cur
            } else {
                if let Some(slots) = self.fingers.get_mut(string) {
                    for f in slots.iter_mut() {
                        f.target_firm = 0.0;
                    }
                }
                cur
            }
        };
        if let Some(s) = self.active_slot.get_mut(string) {
            *s = slot;
        }
        // (Whatever else lies on this string is lifted.)
        for (k, f) in self
            .fingers
            .get_mut(string)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if k != slot || !stopped {
                f.target_firm = 0.0;
            }
        }
        if stopped {
            let stop_len = self.place(string, pitch_now);
            if let Some(f) = self.fingers.get_mut(string).and_then(|sl| sl.get_mut(slot)) {
                f.at = stop_len;
                f.target_at = stop_len;
                f.target_firm = 1.0;
                if !was_held || elapsed > 0 {
                    f.firm = 1.0;
                }
            }
        }
        // Snap angle directly when coming from rest so the first note speaks cleanly.
        if !was_held {
            self.bow_angle = size.on(string as f32);
        }
        let held_secs = elapsed as f32 / self.rate.max(1.0);
        self.enters = elapsed > 0;
        if !hit.bowing.mended() {
            self.feel = Feel::NEW;
        }
        let bite_secs = if slurred || elapsed > 0 { 0.0 } else { 0.06 };
        let velocity = velocity.clamp(0.05, 1.25);
        if hit.bowing == Bowing::Pizzicato && elapsed == 0 {
            // (Where a finger plucks: over the end of the fingerboard, a
            // sixth of the length that sounds from the bridge.)
            let sounding = self.cello.sounding(string, dsp::hz(pitch_now));
            self.plucked = (string, 0.17 * sounding * size.length);
            self.pluck = Pluck::new(PLUCKS * self.cello.z(string) * (0.2 + 0.8 * velocity));
        }
        let habit = self.preset.habit;
        self.active = Some(ActiveNote {
            owner,
            string,
            slot,
            pitch: hit.pitch,
            vel: velocity,
            tone: hit.tone.clamp(0.3, 2.5),
            accent: hit.accent.clamp(0.0, 2.0),
            vibrato: hit.vibrato.unwrap_or(habit.vibrato).clamp(0.0, 2.0),
            bowing: hit.bowing,
            span_secs: span as f32 / self.rate.max(1.0),
            joined: slurred,
            scoop,
            held_secs,
            bite_secs,
        });
    }

    /// Where a finger goes on `string` for it to sound `pitch`: where its
    /// player's ear says it does ([`Size::ear`]).
    fn place(&self, string: usize, pitch: f32) -> f32 {
        let size = self.preset.size;
        let off = size.ear.at(string, pitch - size.midi(string));
        self.cello.stop(string, dsp::hz(pitch - 0.01 * off))
    }

    /// A hand laid flat on `string`: what is plucked ends with its note.
    fn damp(&mut self, string: usize) {
        let at = 0.3 * self.cello.stop(string, 0.0);
        if let Some(slots) = self.fingers.get_mut(string) {
            for f in slots.iter_mut() {
                f.at = if f.firm > 0.0 { f.at } else { at };
                f.target_at = f.at;
                f.target_firm = 0.4;
            }
        }
    }

    /// How a note is drawn this far into it: the way the bow goes against
    /// its stroke's (1, or back: -1), and the share of its speed and of its
    /// weight.
    fn arm(&self, note: &ActiveNote) -> (f32, f32) {
        match note.bowing {
            Bowing::Pizzicato => (0.0, 0.0),
            Bowing::Staccato => {
                // (A bigger instrument's short stroke is a longer one.)
                let lasts = 0.08 * (self.preset.size.length / Size::VIOLIN.length).powf(0.45);
                if note.held_secs < lasts {
                    (1.0, 1.0)
                } else if note.held_secs < lasts + 0.03 {
                    (0.0, 1.0)
                } else {
                    (0.0, 0.0)
                }
            }
            Bowing::Tremolo => {
                let turns = Bowing::turns(dsp::hz(note.pitch));
                // (Written stroke by stroke, a note is one stroke.)
                let own = note.span_secs <= 0.0 || note.span_secs * turns > 2.0;
                let part = note.held_secs * turns;
                let way = if own && (part as u32) % 2 == 1 {
                    -1.0
                } else {
                    1.0
                };
                // (Each stroke bites, and is let off: the pulse a tremolo
                // is heard by.)
                (way, 1.0 + 0.5 * (-part.fract() * 4.0).exp())
            }
            _ => (1.0, 1.0),
        }
    }

    /// How far from its written pitch a note is this far into it, by its
    /// own bowing (semitones).
    fn drifts(note: &ActiveNote) -> f32 {
        let scooped = note.scoop * (-note.held_secs / 0.045).exp();
        match note.bowing {
            Bowing::Slide(by) => {
                let over = if note.span_secs > 0.0 {
                    note.span_secs
                } else {
                    1.0
                };
                let s = (note.held_secs / over).clamp(0.0, 1.0);
                f32::from(by.clamp(-Bowing::FAR, Bowing::FAR)) * s * s * (3.0 - 2.0 * s) - scooped
            }
            _ => -scooped,
        }
    }

    fn step_over(&mut self) -> [f32; 2] {
        let over_rate = self.rate * OVER as f32;
        let dt = 1.0 / over_rate;
        let size = self.preset.size;
        let how = &size.player;

        // Compute target bow & finger state from current active note.
        // (What a plain bow would weigh on this note, and how long its string
        // wants the bow to gather speed.)
        let (mut plain, mut rises) = (0.0, 0.0f32);
        let (target_speed, target_force, target_place, target_angle) = if let Some(mut note) =
            self.active
        {
            note.held_secs += dt;
            note.bite_secs = (note.bite_secs - dt).max(0.0);
            let s = note.string;
            let z = self.cello.z(s);
            let open = size.midi(s);
            // Scale velocity gently so soft notes still maintain clean Helmholtz slip.
            let dyn_gain = 0.28 + 0.72 * note.vel.clamp(0.0, 1.2);
            let habit = self.preset.habit;
            let (draw, (way, leans)) = (note.bowing.drawing(how), self.arm(&note));
            let quick = if note.span_secs > 0.0 {
                how.quick(note.span_secs)
            } else {
                1.0
            };
            let drive = how.plain * draw.speed * quick * dyn_gain * (how.even / z).sqrt();
            let timbre_shift = 1.0 - 0.35 * self.expr_timbre;
            // (By the bridge and over the board are places of their own, not
            // a share of where this player is used to draw.)
            let own = if draw.place == 1.0 { habit.place } else { 1.0 };
            let near = (how.place * own * draw.place * dyn_gain.powf(-0.35) * timbre_shift)
                .clamp(0.035, 0.21);
            let pitch_now = (note.pitch + self.expr_pitch + Self::drifts(&note)).max(open);
            let sounding = if pitch_now <= open + 0.02 {
                1.0
            } else {
                2f32.powf(-(pitch_now - open) / 12.0)
            };
            // (`near` is a share of what sounds: the bow goes toward the
            // bridge with the finger, or high up it would be drawn over the
            // middle of the string, where it lets go twice a period.)
            let v = drive * sounding.sqrt() * near;
            self.bow_flat +=
                (how.tilted(dyn_gain, sounding) * draw.flat - self.bow_flat) * (dt / 0.03).min(1.0);
            plain = how.weight * leans * z * v / near;
            rises = how.rises(z, near);
            let base_press = plain * habit.weight * draw.weight * note.tone * self.expr_force;
            let bite_mul = if note.bite_secs > 0.0 {
                let frac = (note.bite_secs / 0.06).clamp(0.0, 1.0);
                1.0 + frac * ((how.bite - 1.0) + 0.3 * note.accent)
            } else {
                1.0
            };
            // Vibrato: grows smoothly once held past 45 ms.
            self.vib_phase = (self.vib_phase + how.rock * dt).fract();
            let vib_amt = note.vibrato * self.expr_vib;
            let vib_cents = if vib_amt > 0.0 && note.held_secs > 0.045 {
                let grown = ((note.held_secs - 0.045) / 0.14).clamp(0.0, 1.0);
                how.wide * vib_amt * grown * (std::f32::consts::TAU * self.vib_phase).sin()
            } else {
                0.0
            };
            let eff_pitch = pitch_now + vib_cents / 100.0;
            if eff_pitch > open + 0.02 {
                let stop_len = self.place(s, eff_pitch);
                if let Some(f) = self.fingers.get_mut(s).and_then(|sl| sl.get_mut(note.slot)) {
                    f.target_at = stop_len;
                    f.target_firm = 1.0;
                }
            } else if let Some(f) = self.fingers.get_mut(s).and_then(|sl| sl.get_mut(note.slot)) {
                f.target_firm = 0.0;
            }
            self.active = Some(note);
            // (The hand that rocks the string rocks the instrument under the
            // bow: a real one's vibrato is heard in its loudness as well.)
            let v = v * (1.0 + 0.08 * vib_cents / how.wide.max(1.0));
            (
                self.bow_dir * way * v,
                base_press * bite_mul,
                near * sounding * size.length,
                size.on(s as f32),
            )
        } else {
            (0.0, 0.0, self.bow_place, self.bow_angle)
        };

        if self.enters {
            self.enters = false;
            (self.bow_speed, self.bow_force) = (target_speed, target_force);
            (self.bow_place, self.bow_angle) = (target_place, target_angle);
            if let Some(a) = self.active.filter(|_| target_force > 0.0) {
                let bow = Bow {
                    speed: target_speed,
                    place: target_place,
                    ..Bow::UP
                };
                let hz = dsp::hz(a.pitch + self.expr_pitch + Self::drifts(&a));
                self.cello.sing(a.string, hz, &bow);
            }
        }

        // Smooth continuous bow actuators (no step discontinuities).
        let speed_tau = match self.active.map(|a| a.bowing) {
            Some(Bowing::Tremolo | Bowing::Staccato) => 0.007,
            // (Held notes are let in, short and accented ones bitten.)
            Some(_) => self
                .active
                .filter(|a| !a.joined && a.held_secs < 0.2)
                .map_or(0.022, |a| {
                    0.4 * how.gathers(a.span_secs, a.accent).max(rises)
                }),
            None => 0.045,
        };
        // (A bow that is still gathering speed presses less: a clean start asks
        // for a weight that goes with the bow's acceleration.)
        let lets_in = self.active.is_some_and(|a| {
            !a.joined && a.held_secs < 0.2 && a.bowing != Bowing::Tremolo && a.bowing.mended()
        });
        let target_force = if lets_in && target_speed != 0.0 {
            // (Nor ever less than catches the string: under half a plain bow's
            // weight it starts letting go twice a period, and goes on so.)
            let eased =
                target_force * (0.45 + 0.55 * (self.bow_speed / target_speed).clamp(0.0, 1.0));
            eased.max(how.catches * plain)
        } else {
            target_force
        };
        let force_tau = if self.active.is_some() { 0.014 } else { 0.025 };
        let place_tau = 0.045;
        let angle_tau = 0.030;
        let alpha = |tau: f32| (dt / tau).min(1.0);
        self.bow_speed += (target_speed - self.bow_speed) * alpha(speed_tau);
        self.bow_force += (target_force - self.bow_force) * alpha(force_tau);
        if self.active.is_none() && self.bow_force < 1e-4 {
            self.bow_force = 0.0;
            self.bow_speed = 0.0;
        }
        self.bow_place += (target_place - self.bow_place) * alpha(place_tau);
        self.bow_angle += (target_angle - self.bow_angle) * alpha(angle_tau);
        self.bow_along =
            (self.bow_along + self.bow_speed * dt).clamp(how.ends, how.hair - how.ends);

        // Smooth left-hand fingers.
        let mut hand = Hand::OFF;
        let land_step = dt / 0.010;
        let lift_step = dt / 0.018;
        let slide_a = alpha(0.008);
        for (s, (slots, stops)) in self.fingers.iter_mut().zip(&mut hand.stops).enumerate() {
            let _ = s;
            for (f, stop) in slots.iter_mut().zip(stops) {
                f.at += (f.target_at - f.at) * slide_a;
                if f.firm < f.target_firm {
                    f.firm = (f.firm + land_step).min(f.target_firm);
                } else if f.firm > f.target_firm {
                    f.firm = (f.firm - lift_step).max(f.target_firm);
                }
                *stop = Stop {
                    at: f.at,
                    firm: f.firm,
                };
            }
        }

        if self.pluck.pulls() {
            let (string, place) = self.plucked;
            let force = self.pluck.step(dt);
            if let Some(p) = hand.pulls.get_mut(string) {
                *p = Pull { place, force };
            }
        }

        let (force, place) = how.leaning(self.bow_force.max(0.0), self.bow_place, self.feel.lean());
        let bow = Bow {
            speed: self.bow_speed,
            force,
            place,
            angle: self.bow_angle,
            along: self.bow_along,
            flat: self.bow_flat,
        };
        let heard = self.cello.run(&bow, &hand);
        if let Some(a) = self
            .active
            .filter(|a| a.bowing != Bowing::Pizzicato && a.bowing.mended())
        {
            let slides = self.cello.felt(a.string).1 != 0.0;
            let period = 1.0 / dsp::hz(a.pitch + self.expr_pitch);
            self.feel.step(slides, period, how.feels.2, dt);
        }
        heard
    }
}

impl Node for CelloNode {
    fn reset(&mut self) {
        self.cello.restore(&self.made);
        for d in &mut self.down {
            d.clear();
        }
        self.tilt = self.tilt_made;
        self.reset_player_state();
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                match e.what {
                    What::On {
                        hit,
                        velocity,
                        elapsed,
                        span,
                    } => {
                        let Some(d) = cx.hit::<Drawn>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        self.read_expr(cx, e.occ, i);
                        self.start_note(d, velocity, e.occ.0, (elapsed, span));
                    }
                    What::Off => {
                        if let Some(a) = self.active.filter(|a| a.owner == e.occ.0) {
                            self.read_expr(cx, e.occ, i);
                            if a.bowing == Bowing::Pizzicato {
                                self.damp(a.string);
                            }
                            self.active = None;
                        }
                    }
                    What::Onset { .. } => {}
                }
            }
            if let Some(a) = self.active {
                self.read_expr(cx, Occurrence(a.owner), i);
            }
            let [l, r] = if self.settled {
                [0.0, 0.0]
            } else {
                for _ in 0..OVER {
                    let heard = self.step_over();
                    self.down[0].push(heard[0]);
                    self.down[1].push(heard[1]);
                }
                let g = self.preset.gain * self.expr_gain;
                let raw = [self.down[0].down() * g, self.down[1].down() * g];
                self.tilt.run(raw)
            };
            if !self.settled {
                let quiet = self.active.is_none()
                    && self.bow_force == 0.0
                    && l.abs() < SETTLE_LEVEL
                    && r.abs() < SETTLE_LEVEL;
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.cello.restore(&self.made);
                    for d in &mut self.down {
                        d.clear();
                    }
                    self.tilt = self.tilt_made;
                    self.reset_player_state();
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

// ---- Whole-part Cellist performance node (ready for tower::Player) ----------

/// A whole-part bowed string performance planned upfront by
/// [`dsp::cello::Cellist`].
///
/// Construct from any `&[Ask]` (planned for violin, viola, cello, or double
/// bass), add it to a `SongBuilder`, and route its stereo pair to a desk
/// strip. All DP fingering, bow budgeting, and optional [`dsp::cello::Ear`]
/// rehearsal happen once in `prepare`; audio-thread stepping and reset
/// allocate nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct CellistPart {
    pub preset: CelloPreset,
    pub asks: Arc<[Ask]>,
    pub seed: u32,
    /// Closed-loop pitch rehearsal passes (0 = unrehearsed, 1..=2 = rehearsed).
    pub rehearse: usize,
    /// What is turned while it is played, known before it is planned.
    pub turns: Turns,
}

impl CellistPart {
    pub fn new(preset: CelloPreset, asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart {
            preset,
            asks: asks.into(),
            seed: 0xCE11_0001,
            rehearse: 0,
            turns: Turns::default(),
        }
    }

    pub fn violin(asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart::new(VIOLIN, asks)
    }

    pub fn viola(asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart::new(VIOLA, asks)
    }

    pub fn cello(asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart::new(CELLO, asks)
    }

    pub fn bass(asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart::new(BASS, asks)
    }

    pub fn seed(mut self, seed: u32) -> CellistPart {
        self.seed = seed;
        self
    }

    pub fn rehearse(mut self, times: usize) -> CellistPart {
        self.rehearse = times;
        self
    }
}

crate::song::kind!(CellistPart {
    hit: (),
    ports: {
        GAIN: Db = Block(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bright",
    },
    planned: {
        "bow-force": Ratio = (0.4, 2.2, 1.0): "how hard the bow leans on the string once the stroke has begun, which is always firm: 1 is the player's own",
        "bow-place": Ratio = (-1.0, 1.0, 0.0): "where it is drawn: -1 over the fingerboard, 1 by the bridge",
        "vibrato": Ratio = (0.0, 4.0, 1.0),
        "mute": Ratio = (0.0, 1.0, 0.0),
        "vibrato-speed": Ratio = (0.5, 1.6, 1.0),
        "unsteady": Ratio = (0.0, 4.0, 1.0),
        "attack": Ratio = (-1.0, 1.0, 0.0),
        "age": Ratio = (-1.0, 1.0, 0.0),
        "box": Ratio = (-0.5, 0.5, 0.0): "the body: -0.5 half an octave smaller, 0.5 as much larger",
        "box-bright": Ratio = (-1.0, 1.0, 0.0): "how its body speaks: -1 veiled, 0 its own way, 1 hard and bright",
        "box-ring": Ratio = (-1.3, 1.3, 0.0): "how long its body rings: -1.3 dry, 0 its own way, 1.3 long",
        "slide": Seconds = (0.0, 2.0, 0.0),
        "string": Ratio = (-1.0, 3.0, -1.0) own 0.0 "the player chooses":
            "the string a note is fingered on, 0 the lowest",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |p, prep| CellistNode::turned(p.preset, prep.rate as f32, p.seed, &p.asks, p.rehearse, &p.turns),
    playable: |_| true,
});

/// Runtime audio node stepping a pre-planned [`dsp::cello::Cellist`] at its
/// size's oversampling ([`Size::over`]: 2× or none) with zero audio-thread
/// allocations.
pub struct CellistNode {
    preset_gain: f32,
    /// Whether it is run at twice the rate.
    over: bool,
    rate: f64,
    cellist: DspCellist,
    made: DspCellist,
    down: [Resampler<OVER>; 2],
    tilt: Tilt,
    tilt_made: Tilt,
    silent: u32,
    settled: bool,
    out: Outs<2>,
}

impl CellistNode {
    /// Plans `asks` upfront on `preset.size` at its own rate (with optional
    /// closed-loop `rehearse` passes) and builds a zero-alloc [`Node`].
    pub fn from_asks(
        preset: CelloPreset,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        rehearse: usize,
    ) -> CellistNode {
        CellistNode::turned(preset, rate, seed, asks, rehearse, &Turns::default())
    }

    /// The same, with what is turned while it is played.
    pub fn turned(
        preset: CelloPreset,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        rehearse: usize,
        turns: &Turns,
    ) -> CellistNode {
        let over_rate = rate * if preset.size.over > 1 { OVER } else { 1 } as f32;
        let (cellist, _) =
            DspCellist::rehearsed_turned(preset.size, over_rate, seed, asks, rehearse, turns);
        let tilt = Tilt::new(rate, 1_500.0);
        CellistNode {
            preset_gain: preset.gain,
            over: preset.size.over > 1,
            rate: f64::from(rate),
            made: cellist.clone(),
            cellist,
            down: [Resampler::new(), Resampler::new()],
            tilt_made: tilt,
            tilt,
            silent: 0,
            settled: true,
            out: Outs::new(),
        }
    }

    /// Planned string/finger/position choices for each note in `asks`.
    pub fn lies(&self) -> &[Lies] {
        self.cellist.lies()
    }

    /// End time of the last planned note in seconds.
    pub fn ends(&self) -> f64 {
        self.cellist.ends()
    }

    /// Underlying coupled physical instrument.
    pub fn cello(&self) -> &DspCello {
        self.cellist.cello()
    }
}

/// A part is one note over all of it: its `On` says how far into the piece
/// it is taken up (a song begun, a seek, a loop's turn).
impl Node for CellistNode {
    fn reset(&mut self) {
        self.cellist.restore(&self.made);
        for d in &mut self.down {
            d.clear();
        }
        self.tilt = self.tilt_made;
        (self.silent, self.settled) = (0, true);
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let level = gain(cx.value(CellistPart::GAIN).at(0));
        let timbre = cx.value(CellistPart::TIMBRE).at(0);
        self.tilt.set(timbre);

        let n = cx.frames();
        let events = cx.events();
        let mut next = 0;
        for i in 0..n {
            while let Some(e) = events.get(next).filter(|e| e.at as usize <= i) {
                next += 1;
                if let What::On { elapsed, .. } = e.what {
                    self.reset();
                    self.cellist.take_up(elapsed as f64 / self.rate);
                    self.settled = self.cellist.lies().is_empty();
                }
            }
            let [l, r] = if self.settled {
                [0.0, 0.0]
            } else {
                let heard = if self.over {
                    for heard in self.cellist.run_pair() {
                        self.down[0].push(heard[0]);
                        self.down[1].push(heard[1]);
                    }
                    [self.down[0].down(), self.down[1].down()]
                } else {
                    self.cellist.run()
                };
                let g = self.preset_gain * level;
                self.tilt.run(heard.map(|x| x * g))
            };
            if !self.settled {
                let quiet =
                    l.abs() < SETTLE_LEVEL && r.abs() < SETTLE_LEVEL && self.cellist.quiet();
                self.silent = if quiet {
                    self.silent.saturating_add(1)
                } else {
                    0
                };
                if self.silent >= SETTLE_FRAMES {
                    self.settled = true;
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
