//! The storm band's voices as nodes, on the voices shape
//! ([`super::voices`]): [`Band`], its basses (picked, reese), its mono
//! leads (square, saw) and its keys (a saw pluck); and [`Supersaws`],
//! its supersaws (lead, pad), whose
//! detune is a port and whose pad sounds through a string machine's
//! ensemble (the kind's room).
//!
//! **Hit:** a [`Tone`]: a pitch, legato or not.
//!
//! **Ownership:** the shape's. The basses and the leads are mono: a new note
//! takes the player over; legato, the reese and the leads glide
//! there without starting again (the picked bass is picked again: a hand
//! cannot slide a picked note here). The supersaws and the keys are a voice
//! a note, and say no legato: a legato hit is a new note.
//!
//! **Ports:** per note `PITCH` (semitones: every row bends, the picked bass
//! by retuning its string), `GAIN` (dB) and `TIMBRE` (a tilt about 1.2 kHz:
//! -1 dark, 1 bright); for the supersaws' node `SPREAD` (times their detune).
//!
//! **Outputs:** one stereo pair.

use super::shade::{Shade, Turned};
use super::sounds::Draw;
use super::voices::{Family, Player, Tilt, Tone, Voices};
use crate::instruments::storm::{self, BassKind, MonoKind, SupersawKind};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{Osc, Part as _, Restore, Svf, Wave};

/// What a band row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandSound {
    Bass(BassKind),
    Lead(MonoKind),
    Supersaw(SupersawKind),
    Pluck,
}

impl BandSound {
    /// Whether a legato note glides on it without starting again.
    fn slides(self) -> bool {
        matches!(self, BandSound::Bass(BassKind::Reese) | BandSound::Lead(_))
    }

    /// Whether it plays one note at a time.
    fn mono(self) -> bool {
        matches!(self, BandSound::Bass(_) | BandSound::Lead(_))
    }

    /// Seconds a note rings after its `Off`, at most.
    fn tail(self) -> f32 {
        match self {
            BandSound::Bass(_) | BandSound::Lead(_) => 1.0,
            BandSound::Supersaw(_) => 4.0,
            BandSound::Pluck => 0.2,
        }
    }
}

/// A band row: its name, family, band role, description and sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandPreset {
    pub name: &'static str,
    pub family: Group,
    pub kind: Role,
    pub says: &'static str,
    pub sound: BandSound,
}

const fn row(
    name: &'static str,
    family: Group,
    kind: Role,
    says: &'static str,
    sound: BandSound,
) -> BandPreset {
    BandPreset {
        name,
        family,
        kind,
        says,
        sound,
    }
}

pub const PICKED_BASS: BandPreset = row(
    "picked bass",
    Group::Guitar,
    Role::Bass,
    "a picked electric low string, clear enough to follow a riff",
    BandSound::Bass(BassKind::Picked),
);
pub const REESE: BandPreset = row(
    "reese bass",
    Group::Synth,
    Role::Bass,
    "a dark growl of two buzzing tones rubbing, held low",
    BandSound::Bass(BassKind::Reese),
);
pub const SQUARE_LEAD: BandPreset = row(
    "square lead",
    Group::Synth,
    Role::Lead,
    "a hollow chiptune lead with glide and vibrato",
    BandSound::Lead(MonoKind::Square),
);
pub const SAW_LEAD: BandPreset = row(
    "saw lead",
    Group::Synth,
    Role::Lead,
    "a buzzy sawtooth lead, monophonic, with glide and vibrato",
    BandSound::Lead(MonoKind::Saw),
);
pub const SUPERSAW_LEAD: BandPreset = row(
    "supersaw lead",
    Group::Synth,
    Role::Lead,
    "seven detuned saws, bright and wide, quick to speak",
    BandSound::Supersaw(SupersawKind::Lead),
);
pub const SUPERSAW_PAD: BandPreset = row(
    "supersaw pad",
    Group::Synth,
    Role::Pad,
    "seven detuned saws, slow and lush, breathing on top",
    BandSound::Supersaw(SupersawKind::Pad),
);
pub const SAW_PLUCK: BandPreset = row(
    "saw pluck",
    Group::Synth,
    Role::Colour,
    "a buzzy synth note that starts bright and quickly darkens",
    BandSound::Pluck,
);
/// The rows of [`Band`].
pub const PRESETS: &[BandPreset] = &[PICKED_BASS, REESE, SQUARE_LEAD, SAW_LEAD, SAW_PLUCK];

/// The rows of [`Supersaws`].
pub const SUPERSAWS: &[BandPreset] = &[SUPERSAW_LEAD, SUPERSAW_PAD];

impl BandPreset {
    pub fn named(name: &str) -> Option<&'static BandPreset> {
        PRESETS.iter().chain(SUPERSAWS).find(|p| p.name == name)
    }

    fn supersaw(&self) -> bool {
        matches!(self.sound, BandSound::Supersaw(_))
    }

    /// A player of it, voice `index`.
    fn player(&self, seed: u32, rate: f32, index: usize) -> BandPlayer {
        let seed = seed.wrapping_add((index as u32).wrapping_mul(977));
        let voice = match self.sound {
            BandSound::Bass(k) => Voice::Bass(storm::Bass::new(rate, k, seed)),
            BandSound::Lead(k) => Voice::Lead(storm::Mono::new(rate, k)),
            BandSound::Supersaw(k) => Voice::Supersaw(storm::Supersaw::new(rate, k, seed)),
            BandSound::Pluck => Voice::Pluck(Pluck::new(rate)),
        };
        BandPlayer {
            voice,
            tilt: Tilt::new(rate, 1_200.0),
            base: 60.0,
            offset: 0.0,
            pitch: 0.0,
            spread: 1.0,
            supersaw: match self.sound {
                BandSound::Supersaw(k) => storm::Supersaw::new(rate, k, seed).spread(),
                _ => 0.0,
            },
        }
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        let mut hits = vec![("note", Tone::at(pitch))];
        if self.sound.slides() {
            hits.push(("legato", Tone::at(pitch).legato()));
        }
        hits
    }

    fn range(&self) -> (f32, f32) {
        match self.sound {
            BandSound::Bass(_) => (24.0, 60.0),
            BandSound::Lead(_) | BandSound::Supersaw(SupersawKind::Lead) => (48.0, 96.0),
            BandSound::Supersaw(SupersawKind::Pad) => (36.0, 84.0),
            BandSound::Pluck => (36.0, 96.0),
        }
    }
}

/// A band node: a row, its noise and its players' phases from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub preset: BandPreset,
    pub seed: u32,
}

impl Band {
    pub fn new(preset: BandPreset) -> Band {
        Band {
            preset,
            seed: 0xBA4D,
        }
    }

    pub fn named(name: &str) -> Option<Band> {
        BandPreset::named(name).map(|p| Band::new(*p))
    }

    pub fn seed(self, seed: u32) -> Band {
        Band { seed, ..self }
    }
}

/// What is drawn of a row here that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "supersaw pad",
    &[
        Draw::Of(&[
            ("its own", &[("bright", -0.10, 0.20), ("body", -0.20, 0.30)]),
            (
                "hollow",
                &[
                    ("wave", 2.0, 2.0),
                    ("bright", -0.7, -0.2),
                    ("body", 0.0, 0.3),
                ],
            ),
            (
                "glass",
                &[
                    ("wave", 1.0, 1.0),
                    ("octave", 0.6, 1.0),
                    ("bright", -0.1, 0.3),
                ],
            ),
            (
                "reeds",
                &[
                    ("wave", 3.00, 3.00),
                    ("bright", -0.50, -0.10),
                    ("body", -0.90, -0.50),
                ],
            ),
            (
                "singing on ah",
                &[
                    ("sung", 0.7, 1.0),
                    ("bright", -0.3, 0.1),
                    ("body", -0.4, 0.0),
                ],
            ),
            ("humming", &[("sung", -1.0, -0.7), ("bright", -0.9, -0.5)]),
            (
                "wind in it",
                &[("wind", 0.80, 1.00), ("bright", 0.00, 0.40)],
            ),
            (
                "opening and shutting",
                &[
                    ("sway", 0.60, 1.00),
                    ("bite", 0.60, 0.90),
                    ("bright", -0.90, -0.60),
                ],
            ),
            (
                "deep and dark",
                &[("bright", -1.0, -0.8), ("body", 0.4, 0.9)],
            ),
            (
                "high strings",
                &[
                    ("octave", 0.6, 1.0),
                    ("body", -1.0, -0.6),
                    ("bright", -0.3, 0.1),
                ],
            ),
        ]),
        Draw::Word("spread", 0.6, 1.4),
    ],
)];

crate::song::kind!(Band {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |b| Shape {
        audio_out: 2,
        tail: (b.preset.sound.tail() * 96_000.0) as u32,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |b, _| !b.preset.supersaw(),
});

/// The band's supersaws: a row of [`SUPERSAWS`], its players' phases from
/// `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Supersaws {
    pub preset: BandPreset,
    pub seed: u32,
}

impl Supersaws {
    pub fn new(preset: BandPreset) -> Supersaws {
        Supersaws {
            preset,
            seed: 0xBA4D,
        }
    }

    pub fn named(name: &str) -> Option<Supersaws> {
        SUPERSAWS
            .iter()
            .find(|p| p.name == name)
            .map(|p| Supersaws::new(*p))
    }
}

crate::song::kind!(Supersaws {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre]
            as "spread",
        OPEN: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "bright",
        WAVE: Ratio = Block(0.0, 3.0, 0.0) [Timbre]
            as "wave": "what it plays: 0 saws, 1 round and glassy, 2 hollow as a clarinet, 3 thin as a reed",
        OCTAVE: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "octave": "how much of the octave above is heard with it: 0 none, 1 as much as the note",
        AIR: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "wind": "how much breath is blown through it",
        BITE: Ratio = Block(0.0, 1.0, 0.0) [Timbre]
            as "bite",
        BREATH: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "sway": "how far it opens and shuts by itself: -1 not at all, 0 its own, 1 wide",
        CHEST: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "body": "how much of it is low: -1 thin, 0 its own, 1 full",
        VOWEL: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "sung": "how much it sings: -1 on oo, 0 not at all, 1 on ah",
    },
    shape: |b| Shape {
        audio_out: 2,
        // (The ensemble's delays ring a little past the voices.)
        tail: (b.preset.sound.tail() * 96_000.0) as u32 + 9_600,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |b, prep| Voices::new(b, prep),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |b, _| b.preset.supersaw(),
});

impl Family for Supersaws {
    type Player = BandPlayer;
    type Room = Ensembled;

    /// The pad's string-machine ensemble; the lead's none.
    fn room(&self, rate: f32) -> Ensembled {
        Ensembled {
            shade: Shade::new(rate),
            turned: Turned::default(),
            ensemble: matches!(self.preset.sound, BandSound::Supersaw(SupersawKind::Pad))
                .then(|| dsp::Ensemble::new(rate)),
        }
    }

    fn mono(&self) -> bool {
        self.preset.sound.mono()
    }

    fn player(&self, rate: f32, index: usize) -> BandPlayer {
        self.preset.player(self.seed, rate, index)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        self.preset.hits(pitch)
    }

    fn range(&self) -> (f32, f32) {
        self.preset.range()
    }

    fn lasts(&self) -> bool {
        true
    }
}

/// A supersaw's room: the chest and mouth it is turned to, and a string
/// machine's ensemble (none: without).
pub struct Ensembled {
    shade: Shade,
    turned: Turned,
    ensemble: Option<dsp::Ensemble>,
}

impl super::voices::Room for Ensembled {
    fn set(&mut self, settings: &[f32]) {
        self.turned = Turned::of(settings.get(1..).unwrap_or_default());
        self.shade.set(self.turned);
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let x = self.shade.run(x);
        match &mut self.ensemble {
            Some(e) => e.run(x),
            None => x,
        }
    }

    fn restore(&mut self, made: &Ensembled) {
        (self.shade, self.turned) = (made.shade, made.turned);
        if let (Some(e), Some(m)) = (&mut self.ensemble, &made.ensemble) {
            e.restore(m);
        }
    }
}

impl Family for Band {
    type Player = BandPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        self.preset.sound.mono()
    }

    fn player(&self, rate: f32, index: usize) -> BandPlayer {
        self.preset.player(self.seed, rate, index)
    }

    fn legato(&self, hit: &Tone) -> bool {
        hit.legato && self.preset.sound.slides()
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        self.preset.hits(pitch)
    }

    fn range(&self) -> (f32, f32) {
        self.preset.range()
    }

    fn lasts(&self) -> bool {
        !matches!(
            self.preset.sound,
            BandSound::Pluck | BandSound::Bass(BassKind::Picked)
        )
    }
}

/// The saw pluck: a saw through a low-pass that closes, falling away.
#[derive(Clone, Copy, Debug)]
pub struct Pluck {
    rate: f32,
    osc: Osc,
    filter: Svf,
    age: u32,
    vel: f32,
    hz: f32,
    push: f32,
    /// Let go: how far its 25 ms fade has gone (1: not let go).
    fade: f32,
}

impl Pluck {
    fn new(rate: f32) -> Pluck {
        let rate = dsp::rate(rate);
        Pluck {
            rate,
            osc: Osc::new(rate, Wave::Saw),
            filter: Svf::new(rate, 5_500.0, 1.8),
            age: 0,
            vel: 0.0,
            hz: 220.0,
            push: 1.0,
            fade: 1.0,
        }
    }

    fn run(&mut self) -> f32 {
        let t = self.age as f32 / self.rate;
        self.age = self.age.saturating_add(1);
        let cut = 900.0 + 7_500.0 * self.vel * (-t * 4.5).exp();
        self.filter.set(&[cut, 1.8]);
        let y = self.filter.outputs(self.osc.next(self.hz * self.push)).low;
        // (Long held, it is gone, not next to nothing.)
        let y = y * dsp::rest::fallen((-t * 4.0).exp(), 1.0) * self.vel * 1.05 * self.fade;
        if self.fade < 1.0 {
            self.fade = (self.fade - 1.0 / (0.025 * self.rate)).max(0.0);
        }
        y
    }
}

/// One voice of a band row.
#[allow(clippy::large_enum_variant)]
enum Voice {
    Bass(storm::Bass),
    Lead(storm::Mono),
    Supersaw(storm::Supersaw),
    Pluck(Pluck),
}

/// One voice of a band row, with its tilt and its note's pitch.
pub struct BandPlayer {
    voice: Voice,
    tilt: Tilt,
    /// The pitch it was struck at, how far a slide took it from there, and
    /// the note's own offset applied now (semitones).
    base: f32,
    offset: f32,
    pitch: f32,
    /// `SPREAD`, and the supersaw's own spread it scales.
    spread: f32,
    supersaw: f32,
}

/// A stroke's strength, 0..1 (none for no number).
fn unit(vel: f32) -> f32 {
    if vel.is_finite() {
        vel.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The pitches the keys and leads are scaled by (the old rack's levels).
const KEYS: f32 = 0.3;

impl BandPlayer {
    /// Its sounding note at `base + offset + pitch` semitones.
    fn tune(&mut self) {
        let to = self.offset + self.pitch;
        let ratio = 2f32.powf(to / 12.0);
        match &mut self.voice {
            Voice::Bass(b) => {
                b.bend(to, 32);
            }
            Voice::Lead(m) => m.push = ratio,
            Voice::Supersaw(s) => s.push(ratio),
            Voice::Pluck(p) => p.push = ratio,
        }
    }
}

impl Player for BandPlayer {
    type Hit = Tone;

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, elapsed: u64) {
        let pitch = hit.pitch.clamp(0.0, 127.0);
        let vel = unit(vel);
        (self.base, self.offset, self.pitch) = (pitch, 0.0, 0.0);
        let hz = dsp::hz(pitch);
        // (A sustained voice entered late is where it would be by then; a
        // struck one, a pluck or keys, strikes from its start.)
        match &mut self.voice {
            Voice::Bass(b) => {
                b.note(pitch, vel);
                b.enter(elapsed);
            }
            Voice::Lead(m) => {
                m.push = 1.0;
                m.note(pitch, vel, 1.0e6, false);
                m.enter(elapsed);
            }
            Voice::Supersaw(s) => {
                s.push(1.0);
                s.note_on(pitch, vel);
                s.enter(elapsed);
            }
            Voice::Pluck(p) => {
                (p.age, p.vel, p.hz, p.push, p.fade) = (0, vel, hz, 1.0, 1.0);
                p.filter = Svf::new(p.rate, 5_500.0, 1.8);
            }
        }
    }

    fn slide(&mut self, hit: &Tone, vel: f32, span: u64) {
        let pitch = hit.pitch.clamp(0.0, 127.0);
        match &mut self.voice {
            Voice::Bass(b) if !matches!(b.kind(), BassKind::Picked) => {
                b.hold();
                self.offset = pitch - self.base;
                self.tune();
            }
            Voice::Lead(m) => {
                let vel = unit(vel);
                self.base = pitch;
                m.note(pitch, vel, 1.0e6, true);
            }
            _ => self.start(hit, vel, span, 0),
        }
    }

    fn release(&mut self) {
        match &mut self.voice {
            Voice::Bass(b) => b.release(),
            Voice::Lead(m) => m.release(),
            Voice::Supersaw(s) => s.note_off(),
            Voice::Pluck(p) => p.fade = p.fade.min(0.999_9),
        }
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        let pitch = if pitch.is_finite() {
            pitch.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            self.tune();
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        let spread = settings.first().copied().unwrap_or(1.0);
        self.spread = if spread.is_finite() {
            spread.clamp(0.0, 4.0)
        } else {
            1.0
        };
        if let Voice::Supersaw(s) = &mut self.voice {
            s.set_spread(self.supersaw * self.spread);
            s.wash(Turned::of(settings.get(1..).unwrap_or_default()).wash());
        }
    }

    fn run(&mut self) -> [f32; 2] {
        let (l, r) = match &mut self.voice {
            Voice::Bass(b) => b.run(),
            Voice::Lead(m) => {
                let y = m.run();
                (y, y)
            }
            Voice::Supersaw(s) => s.run(),
            Voice::Pluck(p) => {
                let y = p.run() * KEYS;
                (y, y)
            }
        };
        self.tilt.run([l, r])
    }

    fn quiet(&self) -> bool {
        let voice = match &self.voice {
            Voice::Supersaw(s) => s.done(),
            Voice::Pluck(p) => p.fade <= 0.0,
            _ => false,
        };
        voice && self.tilt.quiet()
    }

    fn restore(&mut self, made: &BandPlayer) {
        match (&mut self.voice, &made.voice) {
            (Voice::Bass(a), Voice::Bass(b)) => a.restore(b),
            (Voice::Lead(a), Voice::Lead(b)) => a.restore(b),
            (Voice::Supersaw(a), Voice::Supersaw(b)) => a.restore(b),
            (Voice::Pluck(a), Voice::Pluck(b)) => *a = *b,
            _ => {}
        }
        self.tilt = made.tilt;
        (self.base, self.offset, self.pitch) = (made.base, made.offset, made.pitch);
        (self.spread, self.supersaw) = (made.spread, made.supersaw);
    }
}
