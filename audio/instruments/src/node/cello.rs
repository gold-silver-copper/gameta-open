//! The coupled bowed-string family as nodes: four physical strings over a
//! bridge on a ~320-mode wood body ([`dsp::cello::Cello`]), in all four
//! sizes — violin, viola, cello, and double bass ([`dsp::cello::Size`]).
//!
//! Two ways to play it, sharing one physical instrument:
//!
//! - **[`Cello`]** (`song::Kind` + `song::Node` + [`Listed`]): note-driven
//!   real-time bowing of one persistent coupled 4-string+body `Cello` (at
//!   2× oversampling). One bow moves across the four strings: unbowed
//!   strings ring sympathetically through the shared bridge, slurs keep
//!   the bow moving without a new bite, and left-hand stops land and lift
//!   smoothly on two finger slots per string.
//! - **[`CellistPart`]** (`song::Kind` + [`CellistNode`]): whole-part
//!   performance planned upfront by [`dsp::cello::Cellist`] from
//!   `&[dsp::cello::Ask]` — DP fingering and position choice, bow-length
//!   budgeting, crossing pre-lean, finger anticipation, and optional
//!   closed-loop [`dsp::cello::Ear`] pitch rehearsal happen off the audio
//!   thread; [`Node::run`] and [`Node::reset`] allocate nothing.
//!
//! **Hit (`Cello`):** a [`Drawn`]: a pitch (MIDI), whether it is slurred
//! on from the note before, tone weight (`0.3..=2.5`, 1 plain), attack
//! bite (`0..=2`), vibrato (`0..=2`), optional forced string (`0..=3`),
//! and what the bow hand does ([`Stroke`]: the bow drawn, a finger
//! plucking, [`Drawn::pizzicato`], or the bow shaken at its tip for as
//! long as the note is held, [`Drawn::tremolo`]: the arm's own tremolo,
//! thirteen strokes a second and fewer on low notes; a tremolo written
//! stroke by stroke is a row of short notes, each bowed the other way to
//! the last as every note is; or a short stroke that stops on the string,
//! [`Drawn::staccato`], as short however long it is held), and where the
//! bow is drawn ([`Drawn::ponticello`] near the bridge, [`Drawn::tasto`]
//! over the fingerboard: the bow's place and nothing else, where the
//! `TIMBRE` port moves the place a little and tilts the sound as well). A
//! plucked note has no warning of its
//! start, so its string is free a little after it: the time a finger
//! takes to draw it aside and let go ([`Pizzicato::time`]: a period and a
//! half of the instrument's lowest string, 8 ms on a violin, 36 ms on a
//! bass).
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

use super::voices::{SETTLE_FRAMES, SETTLE_LEVEL, Tilt};
use super::{Listed, Outs, gain};
use crate::{Family as Group, Kind as Role};
use dsp::cello::{
    Ask, Bow, Cello as DspCello, Cellist as DspCellist, Hand, Lies, PONTICELLO, Pizzicato, STOPS, STRINGS, Size,
    Staccato, Stop, Stroke, TASTO, Tremolo, placed,
};
use dsp::{Resampler, Restore};
use song::{
    Activity, Class, Db, Node, Occurrence, Port, Prepare, Ratio, Run, Semitones, Shape, What,
};
use std::sync::Arc;

/// Internal oversampling factor for sharp Helmholtz string corners.
const OVER: usize = 2;

/// A coupled bowed-string row: name, role, description, and physical [`Size`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CelloPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub size: Size,
    /// Nominal microphone gain bringing physical body output to line level.
    pub gain: f32,
}

pub const VIOLIN: CelloPreset = CelloPreset {
    name: "solo violin",
    kind: Role::Lead,
    says: "four coupled strings on a violin body under a physical rosin bow",
    size: Size::VIOLIN,
    gain: 100.0,
};
pub const VIOLA: CelloPreset = CelloPreset {
    name: "solo viola",
    kind: Role::Lead,
    says: "four coupled strings on a viola body: warm, dark, resonant",
    size: Size::VIOLA,
    gain: 30.0,
};
pub const CELLO: CelloPreset = CelloPreset {
    name: "solo cello",
    kind: Role::Lead,
    says: "four coupled strings on a cello body with sympathetic open strings",
    size: Size::CELLO,
    gain: 35.0,
};
pub const BASS: CelloPreset = CelloPreset {
    name: "solo bass",
    kind: Role::Bass,
    says: "four coupled strings on a double bass body: deep and weighty",
    size: Size::BASS,
    gain: 24.0,
};

pub const PRESETS: &[CelloPreset] = &[VIOLIN, VIOLA, CELLO, BASS];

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
    /// Bow weight scaling: 1.0 plain, <1 airy, >1 pressed (0.3..=2.5).
    pub tone: f32,
    /// Attack bite on detached strokes (0.0..=2.0).
    pub accent: f32,
    /// Vibrato depth (0.0..=2.0).
    pub vibrato: f32,
    /// Optional forced string index (0 = lowest .. 3 = highest).
    pub string: Option<u8>,
    /// What the bow hand does: draws the bow, plucks, or shakes the bow.
    pub how: Stroke,
    /// Where the bow is drawn, as a share of where the player draws a
    /// plain note (1 plain; [`dsp::cello::Ask::place`]).
    pub place: f32,
}

impl Drawn {
    /// A plain detached bow stroke at `pitch` (MIDI).
    pub const fn at(pitch: f32) -> Drawn {
        Drawn {
            pitch,
            slur: false,
            tone: 1.0,
            accent: 0.0,
            vibrato: 0.0,
            string: None,
            how: Stroke::Drawn,
            place: 1.0,
        }
    }

    /// The bow drawn near the bridge (sul ponticello), slower, with the
    /// same weight.
    pub const fn ponticello(self) -> Drawn {
        Drawn {
            place: PONTICELLO,
            ..self
        }
    }

    /// The bow drawn out over the fingerboard (sul tasto), faster, with
    /// the same weight.
    pub const fn tasto(self) -> Drawn {
        Drawn {
            place: TASTO,
            ..self
        }
    }

    /// Plucked with a finger, no bow: louder with its velocity and its
    /// accent, and ringing for as long as the string does.
    pub const fn pizzicato(self) -> Drawn {
        Drawn {
            how: Stroke::Plucked,
            ..self
        }
    }

    /// A short stroke: the bow bites, moves a moment and stops on the
    /// string, which the still hair then holds. As short however long
    /// the note is held.
    pub const fn staccato(self) -> Drawn {
        Drawn {
            how: Stroke::Short,
            ..self
        }
    }

    /// The bow shaken at its tip for as long as the note is held: the
    /// arm's own tremolo.
    pub const fn tremolo(self) -> Drawn {
        Drawn {
            how: Stroke::Shaken,
            ..self
        }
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
        Drawn { vibrato, ..self }
    }

    pub const fn on(self, string: u8) -> Drawn {
        Drawn {
            string: Some(string),
            ..self
        }
    }
}

/// A note-driven coupled bowed-string instrument node (`song::Kind`).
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

song::kind!(Cello {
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
            && d.vibrato.is_finite()
            && (0.0..=2.0).contains(&d.vibrato)
            && (0.1..=4.0).contains(&d.place)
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
            ("pizzicato", d.pizzicato()),
            ("tremolo", d.tremolo()),
            ("staccato", d.staccato()),
            ("ponticello", d.ponticello()),
            ("tasto", d.tasto()),
        ]
    }

    fn range(&self) -> (f32, f32) {
        self.preset.range()
    }

    fn mono(&self) -> bool {
        true
    }

    fn legato(&self, hit: &Drawn) -> bool {
        hit.slur && hit.how == Stroke::Drawn
    }

    fn string(&self, hit: &Drawn) -> Option<i32> {
        Some(self.preset.string_of(hit.pitch, hit.string) as i32)
    }

    fn shape_name(&self) -> &'static str {
        "cello: four coupled strings on one body under one bow"
    }
}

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
    how: Stroke,
    place: f32,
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

/// One persistent coupled 4-string+body node driven by `song::Note` events.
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
    /// Left hand fingers (two slots per string for clean transitions).
    fingers: [[FingerState; STOPS]; STRINGS],
    active_slot: [usize; STRINGS],
    /// Currently held note (mono bow), plus frozen expression for release.
    active: Option<ActiveNote>,
    /// A pizzicato under way, and how long since its finger touched the
    /// string (seconds).
    pluck: Option<(Pizzicato, f32)>,
    /// The arm's tremolo under way, and how long it has gone on (seconds).
    shake: Option<(Tremolo, f32)>,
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
        let cello = DspCello::of(&c.preset.size, rate * OVER as f32, c.seed);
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
            fingers: [[FingerState::OFF; STOPS]; STRINGS],
            active_slot: [0; STRINGS],
            active: None,
            pluck: None,
            shake: None,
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
        self.fingers = [[FingerState::OFF; STOPS]; STRINGS];
        self.active_slot = [0; STRINGS];
        self.active = None;
        self.pluck = None;
        self.shake = None;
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

    fn start_note(&mut self, hit: &Drawn, velocity: f32, owner: u64, elapsed: u64) {
        let size = &self.preset.size;
        let string = self.preset.string_of(hit.pitch, hit.string);
        let was_held = self.active.is_some();
        let plucked = hit.how == Stroke::Plucked;
        let slurred = hit.slur && was_held && hit.how == Stroke::Drawn;
        // (An arm that is shaking the bow goes on shaking it for another
        // shaken note: that is no new stroke.)
        let shaking = hit.how == Stroke::Shaken && self.shake.is_some();
        if !slurred && !plucked && !shaking {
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
        let pitch_now = hit.pitch + self.expr_pitch;
        let stopped = (pitch_now - open) > 0.02;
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
        if stopped {
            let stop_len = self.cello.stop(string, dsp::hz(pitch_now));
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
        let bite_secs = if slurred || plucked || elapsed > 0 { 0.0 } else { 0.06 };
        let vel = velocity.clamp(0.05, 1.25);
        if plucked && elapsed == 0 {
            // (As loud as a bowed note of its velocity is, an accent 3 dB
            // more.)
            let loud = 20.0 * (0.28 + 0.72 * vel).log10() + 3.0 * hit.accent.clamp(0.0, 2.0);
            let sounding = if stopped { 2f32.powf(-(pitch_now - open) / 12.0) } else { 1.0 };
            self.pluck = Some((Pizzicato::of(size, string, sounding, loud, Pizzicato::time(size)), 0.0));
        }
        // (A shaken bow comes down near its tip, where it is in the air;
        // on the string already, it is shaken where it is.)
        if !shaking {
            self.shake = (hit.how == Stroke::Shaken).then(|| (Tremolo::of(dsp::hz(pitch_now)), held_secs));
            if self.shake.is_some() && self.bow_force == 0.0 {
                self.bow_along = Tremolo::along(size);
            }
        }
        self.active = Some(ActiveNote {
            owner,
            string,
            slot,
            pitch: hit.pitch,
            vel,
            tone: hit.tone.clamp(0.3, 2.5),
            accent: hit.accent.clamp(0.0, 2.0),
            vibrato: hit.vibrato.clamp(0.0, 2.0),
            how: hit.how,
            place: hit.place,
            held_secs,
            bite_secs,
        });
    }

    fn step_over(&mut self) -> [f32; 2] {
        let over_rate = self.rate * OVER as f32;
        let dt = 1.0 / over_rate;
        let size = &self.preset.size;
        let how = &size.player;

        // (A short stroke's bow has gone its time and stops on the string.)
        let mut halts = false;
        // Compute target bow & finger state from current active note.
        let (target_speed, target_force, target_place, target_angle) =
            if let Some(mut note) = self.active {
                note.held_secs += dt;
                note.bite_secs = (note.bite_secs - dt).max(0.0);
                let s = note.string;
                let z = self.cello.z(s);
                let open = size.midi(s);
                // Scale velocity gently so soft notes still maintain clean Helmholtz slip.
                let dyn_gain = 0.28 + 0.72 * note.vel.clamp(0.0, 1.2);
                let drive = how.plain * dyn_gain * (how.even / z).sqrt();
                let timbre_shift = 1.0 - 0.35 * self.expr_timbre;
                let near = placed((how.place * dyn_gain.powf(-0.35) * timbre_shift).clamp(0.045, 0.20), note.place);
                let v = drive * near;
                let pitch_now = note.pitch + self.expr_pitch;
                let sounding = if pitch_now <= open + 0.02 {
                    1.0
                } else {
                    2f32.powf(-(pitch_now - open) / 12.0)
                };
                let base_press =
                    how.weight * note.tone * self.expr_force * z * v * sounding / near;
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
                    let stop_len = self.cello.stop(s, dsp::hz(eff_pitch));
                    if let Some(f) = self.fingers.get_mut(s).and_then(|sl| sl.get_mut(note.slot)) {
                        f.target_at = stop_len;
                        f.target_firm = 1.0;
                    }
                } else if let Some(f) = self.fingers.get_mut(s).and_then(|sl| sl.get_mut(note.slot))
                {
                    f.target_firm = 0.0;
                }
                self.active = Some(note);
                halts = note.how == Stroke::Short
                    && note.held_secs >= Staccato::of(dsp::hz(pitch_now), f32::MAX).goes;
                if note.how == Stroke::Plucked {
                    // (No bow: it is off the strings, where it was.)
                    (0.0, 0.0, self.bow_place, self.bow_angle)
                } else {
                    (
                        if halts { 0.0 } else { self.bow_dir * v },
                        base_press * bite_mul,
                        near * size.length,
                        size.on(s as f32),
                    )
                }
            } else {
                (0.0, 0.0, self.bow_place, self.bow_angle)
            };

        // Smooth continuous bow actuators (no step discontinuities).
        let speed_tau = if halts {
            0.008
        } else if self.active.is_some() {
            0.022
        } else {
            0.045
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
            self.shake = None;
        }
        if halts && self.bow_speed.abs() < 1e-4 {
            self.bow_speed = 0.0;
        }
        self.bow_place += (target_place - self.bow_place) * alpha(place_tau);
        self.bow_angle += (target_angle - self.bow_angle) * alpha(angle_tau);
        // The arm's tremolo: the bow goes back and forth at the speed it
        // would be drawn at, for as long as it is on the string.
        let speed = match self.shake {
            Some((shake, t)) => {
                self.shake = Some((shake, t + dt));
                self.bow_speed * shake.way(t)
            }
            None => self.bow_speed,
        };
        self.bow_along = (self.bow_along + speed * dt).clamp(how.ends, how.hair - how.ends);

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

        if let Some((gesture, t)) = self.pluck {
            hand.pluck = gesture.finger(t);
            self.pluck = (t + dt < gesture.takes()).then_some((gesture, t + dt));
        }

        let bow = Bow {
            speed,
            force: self.bow_force.max(0.0),
            place: self.bow_place,
            angle: self.bow_angle,
            along: self.bow_along,
            flat: 1.0,
        };
        self.cello.run(&bow, &hand)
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
                        ..
                    } => {
                        let Some(d) = cx.hit::<Drawn>(hit) else {
                            continue;
                        };
                        self.settled = false;
                        self.read_expr(cx, e.occ, i);
                        self.start_note(d, velocity, e.occ.0, elapsed);
                    }
                    What::Off => {
                        if let Some(a) = self.active.filter(|a| a.owner == e.occ.0) {
                            let _ = a;
                            self.read_expr(cx, e.occ, i);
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
                    && self.pluck.is_none()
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
}

impl CellistPart {
    pub fn new(preset: CelloPreset, asks: impl Into<Arc<[Ask]>>) -> CellistPart {
        CellistPart {
            preset,
            asks: asks.into(),
            seed: 0xCE11_0001,
            rehearse: 0,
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

song::kind!(CellistPart {
    hit: (),
    ports: {
        GAIN: Db = Block(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 8 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |p, prep| CellistNode::from_asks(p.preset, prep.rate as f32, p.seed, &p.asks, p.rehearse),
    playable: |_| true,
});

/// Runtime audio node stepping a pre-planned [`dsp::cello::Cellist`] at 2×
/// oversampling with zero audio-thread allocations.
pub struct CellistNode {
    preset_gain: f32,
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
    /// Plans `asks` upfront on `preset.size` at `rate * 2` (with optional
    /// closed-loop `rehearse` passes) and builds a zero-alloc [`Node`].
    pub fn from_asks(
        preset: CelloPreset,
        rate: f32,
        seed: u32,
        asks: &[Ask],
        rehearse: usize,
    ) -> CellistNode {
        let over_rate = rate * OVER as f32;
        let cellist = if rehearse > 0 {
            DspCellist::rehearsed_of(&preset.size, over_rate, seed, asks, rehearse).0
        } else {
            DspCellist::of(&preset.size, over_rate, seed, asks)
        };
        let tilt = Tilt::new(rate, 1_500.0);
        let empty = asks.is_empty();
        CellistNode {
            preset_gain: preset.gain,
            made: cellist.clone(),
            cellist,
            down: [Resampler::new(), Resampler::new()],
            tilt_made: tilt,
            tilt,
            silent: 0,
            settled: empty,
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

impl Node for CellistNode {
    fn reset(&mut self) {
        self.cellist.restore(&self.made);
        for d in &mut self.down {
            d.clear();
        }
        self.tilt = self.tilt_made;
        self.silent = 0;
        self.settled = self.cellist.lies().is_empty();
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let level = gain(cx.value(CellistPart::GAIN).at(0));
        let timbre = cx.value(CellistPart::TIMBRE).at(0);
        self.tilt.set(timbre);

        let n = cx.frames();
        for i in 0..n {
            let [l, r] = if self.settled {
                [0.0, 0.0]
            } else {
                let pair = self.cellist.run_pair();
                for heard in pair {
                    self.down[0].push(heard[0]);
                    self.down[1].push(heard[1]);
                }
                let g = self.preset_gain * level;
                let raw = [self.down[0].down() * g, self.down[1].down() * g];
                self.tilt.run(raw)
            };
            if !self.settled {
                let quiet = l.abs() < SETTLE_LEVEL
                    && r.abs() < SETTLE_LEVEL
                    && self.cellist.quiet();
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
