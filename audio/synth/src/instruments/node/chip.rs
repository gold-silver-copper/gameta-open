//! The 8-bit console's channels as a node, on the voices shape
//! ([`super::voices`]): its pulse lead and its stepped triangle bass
//! ([`crate::instruments::chip`]). One channel is one voice: mono.
//!
//! **Hit:** a [`Bleep`]: a pitch and its stroke ([`Stroke`]: the pulse's
//! three duties and its three 60 Hz chord arpeggios; the triangle's plain
//! note and its kick drop). A row refuses the other channel's strokes when
//! the song is built.
//!
//! **Ownership:** the shape's, mono: a new note takes the channel over and
//! starts again (a console channel has no slide: the console says no
//! legato). A note sounds until its `Off`; then its gate falls in 4 ms.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (a tilt:
//! -1 dark, 1 bright).
//!
//! **Outputs:** one stereo pair (the channel in the middle).

use super::machine::{Word, group};
use super::trims::PieceTrims;
use super::voices::{Family, Player, Tilt, Voices};
use crate::instruments::KIT_PIECES;
use crate::instruments::chip::{ChipBass, ChipKit, ChipPulse};
use crate::instruments::storm::{Hit, KETTLE, TOMS};
use crate::instruments::{Family as Group, Kind as Role};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{Part as _, Restore, Tag};

/// A console channel's stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// The pulse at a quarter, a half and an eighth of its period.
    Pulse25,
    Pulse50,
    Pulse12,
    /// The pulse cycling a chord's pitches at 60 Hz: major, minor, a fifth
    /// and an octave.
    ArpMajor,
    ArpMinor,
    ArpFifth,
    /// The triangle's plain note, and its rapid kick drop into the note.
    Triangle,
    KickDrop,
}

impl Stroke {
    /// Its number on its channel, and whether it is the pulse's.
    fn number(self) -> (u8, bool) {
        match self {
            Stroke::Pulse25 => (0, true),
            Stroke::Pulse50 => (1, true),
            Stroke::Pulse12 => (2, true),
            Stroke::ArpMajor => (3, true),
            Stroke::ArpMinor => (4, true),
            Stroke::ArpFifth => (5, true),
            Stroke::Triangle => (0, false),
            Stroke::KickDrop => (1, false),
        }
    }
}

/// A note of a console channel: a pitch (MIDI) and its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bleep {
    pub pitch: f32,
    pub stroke: Stroke,
}

/// Which channel a chip row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Pulse,
    Triangle,
}

/// A chip row: its name, band role, description and channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipPreset {
    pub name: &'static str,
    pub kind: Role,
    pub says: &'static str,
    pub channel: Channel,
}

pub const CHIP_PULSE: ChipPreset = ChipPreset {
    name: "chip pulse",
    kind: Role::Lead,
    says: "8-bit pulse wave with 25%, 50% and 12.5% duties, dry",
    channel: Channel::Pulse,
};
pub const TRIANGLE_BASS: ChipPreset = ChipPreset {
    name: "triangle bass",
    kind: Role::Bass,
    says: "a soft, dry 8-bit stepped wave for low lines, on or off",
    channel: Channel::Triangle,
};

pub const PRESETS: &[ChipPreset] = &[CHIP_PULSE, TRIANGLE_BASS];

impl ChipPreset {
    pub fn named(name: &str) -> Option<&'static ChipPreset> {
        PRESETS.iter().find(|p| p.name == name)
    }

    pub fn family(&self) -> Group {
        Group::Synth
    }
}

/// A chip node: a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub preset: ChipPreset,
}

impl Chip {
    pub fn new(preset: ChipPreset) -> Chip {
        Chip { preset }
    }

    pub fn named(name: &str) -> Option<Chip> {
        ChipPreset::named(name).map(|p| Chip::new(*p))
    }
}

/// What a note held until its `Off` is struck as: longer than any song.
const HELD: u64 = u64::MAX / 4;
/// The one name a channel's one note has.
const NOTE: Tag = Tag::MIN;

/// What is drawn of the triangle bass that is hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[(
    "triangle bass",
    &[super::sounds::Draw::Of(&[
        ("its own", &[("bright", -0.20, 0.30)]),
        (
            "driven",
            &[("drive", 13.00, 17.00), ("bright", -0.30, 0.10)],
        ),
        (
            "nearly a square",
            &[("drive", 22.00, 30.00), ("cloth", 0.30, 0.60)],
        ),
        (
            "under cloth",
            &[("cloth", 0.05, 0.10), ("drive", 0.00, 3.00)],
        ),
        (
            "struck from above",
            &[
                ("drop", 12.00, 24.00),
                ("drive", 4.00, 8.00),
                ("bright", -1.00, -0.50),
            ],
        ),
        ("all edge", &[("bright", 0.70, 1.00), ("drive", 3.00, 6.00)]),
        (
            "driven, under cloth",
            &[("drive", 16.00, 22.00), ("cloth", 0.08, 0.14)],
        ),
    ])],
)];

crate::song::kind!(Chip {
    hit: Bleep,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        TOP: Ratio = Block(0.05, 1.0, 1.0) [Timbre]
            as "cloth": "how much of its top gets through what hangs before it: 1 all, 0.05 hardly any",
        DRIVE: Db = Block(0.0, 30.0, 0.0) [Drive] as "drive",
        DROP: Semitones = Block(0.0, 36.0, 0.0) [Pitch]
            as "drop": "how many half steps higher it is struck, to fall onto its note, besides its own",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A gate falling, a filter emptying.)
        tail: 9_600,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| Voices::new(c, prep),
    playable: |b| b.pitch.is_finite() && (0.0..=127.0).contains(&b.pitch),
    plays: |c, b| b.stroke.number().1 == (c.preset.channel == Channel::Pulse),
});

impl Family for Chip {
    type Player = ChipPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> ChipPlayer {
        let voice = match self.preset.channel {
            Channel::Pulse => Console::Pulse(ChipPulse::new(rate)),
            Channel::Triangle => Console::Triangle(ChipBass::new(rate)),
        };
        ChipPlayer {
            voice,
            tilt: Tilt::new(rate, 1_500.0),
            pitch: 0.0,
            rate: dsp::rate(rate),
            turned: [1.0, 0.0, 0.0],
            cloth: dsp::Svf::new(rate, 1_000.0, 0.707),
            hung: (1.0, 0.0),
            hz: 100.0,
            fallen: 0.0,
        }
    }

    /// (The triangle channel is a bass, and played as one.)
    fn turns(&self, word: &str) -> bool {
        matches!(word, "" | "bright") || self.preset.channel == Channel::Triangle
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Bleep)> {
        let strokes: &[(&str, Stroke)] = match self.preset.channel {
            Channel::Pulse => &[
                ("pulse 25", Stroke::Pulse25),
                ("pulse 50", Stroke::Pulse50),
                ("pulse 12", Stroke::Pulse12),
                ("arp maj", Stroke::ArpMajor),
                ("arp min", Stroke::ArpMinor),
                ("arp 5th", Stroke::ArpFifth),
            ],
            Channel::Triangle => &[
                ("triangle", Stroke::Triangle),
                ("kick drop", Stroke::KickDrop),
            ],
        };
        strokes
            .iter()
            .map(|(n, stroke)| {
                (
                    *n,
                    Bleep {
                        pitch,
                        stroke: *stroke,
                    },
                )
            })
            .collect()
    }

    fn range(&self) -> (f32, f32) {
        match self.preset.channel {
            Channel::Pulse => (48.0, 96.0),
            Channel::Triangle => (28.0, 64.0),
        }
    }

    fn lasts(&self) -> bool {
        true
    }
}

/// A console channel.
enum Console {
    Pulse(ChipPulse),
    Triangle(ChipBass),
}

/// How loud the triangle channel is at its loudest, and the seconds a drop takes
/// to fall to a third.
const CHIP: f32 = 0.19;
const DROPS: f32 = 0.03;

/// One console channel, as a player.
pub struct ChipPlayer {
    voice: Console,
    tilt: Tilt,
    pitch: f32,
    rate: f32,
    /// `TOP`, `DRIVE`, `DROP`; the cloth, the note's pitch (Hz), and how much of
    /// its drop is left (1 .. 0).
    turned: [f32; 3],
    cloth: dsp::Svf,
    /// How much of the top gets through now, and how far it is hung (0 .. 1).
    hung: (f32, f32),
    hz: f32,
    fallen: f32,
}

impl Player for ChipPlayer {
    type Hit = Bleep;

    fn start(&mut self, hit: &Bleep, vel: f32, _span: u64, _elapsed: u64) {
        if self.quiet() {
            // (Out of silence it hangs already.)
            let [through, ..] = self.turned;
            self.hung = (through, if through < 1.0 { 1.0 } else { 0.0 });
        }
        self.pitch = 0.0;
        (self.hz, self.fallen) = (dsp::hz(hit.pitch), 1.0);
        let (n, _) = hit.stroke.number();
        match &mut self.voice {
            Console::Pulse(p) => p.strike(hit.pitch, n, vel, HELD, Some(NOTE)),
            Console::Triangle(t) => t.strike(hit.pitch, n, vel, HELD, Some(NOTE)),
        }
    }

    fn slide(&mut self, hit: &Bleep, vel: f32, span: u64) {
        self.start(hit, vel, span, 0);
    }

    fn release(&mut self) {
        match &mut self.voice {
            Console::Pulse(p) => p.let_go(),
            Console::Triangle(t) => t.let_go(),
        }
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            match &mut self.voice {
                Console::Pulse(p) => p.bend(NOTE, pitch, 32),
                Console::Triangle(t) => t.bend(NOTE, pitch, 32),
            }
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        for (t, x) in self.turned.iter_mut().zip(settings) {
            *t = if x.is_finite() { *x } else { *t };
        }
    }

    fn run(&mut self) -> [f32; 2] {
        let y = match &mut self.voice {
            Console::Pulse(p) => p.run(),
            Console::Triangle(t) => {
                let [through, drive, drop] = self.turned;
                if drop > 0.0 && self.fallen > 1e-3 {
                    t.bend(NOTE, self.pitch + drop * self.fallen, 1);
                    self.fallen *= (-1.0 / (DROPS * self.rate)).exp();
                    if self.fallen <= 1e-3 {
                        t.bend(NOTE, self.pitch, 1);
                    }
                }
                let mut y = t.run();
                if drive > 0.0 {
                    // (As loud driven as not: it is squarer, not nearer.)
                    let into = super::gain(drive) / CHIP;
                    let out = CHIP * (0.6 + 0.4 * (-drive / 10.0).exp());
                    y = (y * into).tanh() * out;
                }
                // (Hung and taken down in a moment, and moved as slowly: a step
                // of it would click.)
                let (there, hung) = &mut self.hung;
                let ease = dsp::coef(self.rate, 0.008);
                dsp::glide(there, through, ease);
                dsp::glide(hung, if through < 1.0 { 1.0 } else { 0.0 }, ease);
                if *hung > 0.0 {
                    let hz = (self.hz * 40.0 * *there).clamp(60.0, 0.4 * self.rate);
                    self.cloth.set(&[hz, 0.707]);
                    y += *hung * (self.cloth.outputs(y).low - y);
                }
                y
            }
        };
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        let voice = match &self.voice {
            Console::Pulse(p) => p.quiet(),
            Console::Triangle(t) => t.quiet(),
        };
        voice && self.tilt.quiet()
    }

    fn restore(&mut self, made: &ChipPlayer) {
        match (&mut self.voice, &made.voice) {
            (Console::Pulse(a), Console::Pulse(b)) => a.restore(b),
            (Console::Triangle(a), Console::Triangle(b)) => a.restore(b),
            _ => {}
        }
        self.tilt = made.tilt;
        self.pitch = made.pitch;
        (self.turned, self.cloth, self.hung) = (made.turned, made.cloth, made.hung);
        (self.hz, self.fallen) = (made.hz, made.fallen);
    }
}

/// The console's noise channel as a kit: every drum word it has a burst
/// for ([`chip_drum`]), struck as the drum machine's are ([`Word`]); one
/// burst at a time (a new one replaces the last: mono, the rule), its noise
/// from `seed`.
///
/// **Ports:** per note `GAIN` (dB), `TIMBRE` (a tilt); per group level (dB)
/// and tuning (semitones, from the next stroke) for the five groups its
/// words are in (it has no hand drums); each word's own trim
/// ([`ChipDrums::trim`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipDrums {
    pub seed: u32,
    pub trims: PieceTrims,
}

/// The groups the chip kit's words are in: all but the hands.
const CHIP_GROUPS: usize = 5;

impl ChipDrums {
    pub const fn new() -> ChipDrums {
        ChipDrums {
            seed: 0xC4_1D,
            trims: PieceTrims::NONE,
        }
    }

    /// The same kit with the word `piece` (its word or its name) at `db`
    /// and tuned `semitones`; refused for a word it has no burst for.
    pub fn trim(self, piece: &str, db: f32, semitones: f32) -> Result<ChipDrums, String> {
        let at = super::machine::word_at(piece)
            .filter(|k| u8::try_from(*k).is_ok_and(|w| chip_drum(w, 0.0).is_some()))
            .ok_or_else(|| format!("the chip kit has no \"{piece}\""))?;
        Ok(ChipDrums {
            trims: self.trims.set(at, piece, db, semitones)?,
            ..self
        })
    }
}

impl Default for ChipDrums {
    fn default() -> ChipDrums {
        ChipDrums::new()
    }
}

/// The console's burst for drum word `word` tuned `tune` semitones, and
/// the pitch ratio it is clocked at; none for a word it has no drum for.
pub fn chip_drum(word: u8, tune: f32) -> Option<(Hit, f32)> {
    let name = KIT_PIECES.get(usize::from(word)).map(|&(w, _)| w)?;
    let ratio = 2f32.powf(tune / 12.0);
    let [high, middle, floor] = TOMS;
    Some(match name {
        "k" | "ak" | "boom" => (Hit::Kick, ratio),
        "s" | "as" => (Hit::Snare, ratio),
        "g" | "ag" => (Hit::Ghost, ratio),
        "cl" => (Hit::Clap, ratio),
        "h" | "sh" => (Hit::Hat, ratio),
        "o" => (Hit::OpenHat, ratio),
        "rd" | "ar" => (Hit::Ride, ratio),
        "cr" => (Hit::Crash, ratio),
        "ch" => (Hit::China, ratio),
        "t1" => (Hit::Tom(high * ratio), 1.0),
        "t2" => (Hit::Tom(middle * ratio), 1.0),
        "t3" | "war" => (Hit::Tom(floor * ratio), 1.0),
        "timp" => (Hit::Timpani(KETTLE * ratio), 1.0),
        _ => return None,
    })
}

crate::song::kind!(ChipDrums {
    hit: Word,
    ports: {
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        KICK_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "kick-level",
        SNARE_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "snare-level",
        HATS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "hats-level",
        TOMS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "toms-level",
        CYMBALS_LEVEL: Db = Block(-60.0, 12.0, 0.0) [Gain] as "cymbals-level",
        KICK_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "kick-tune",
        SNARE_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "snare-tune",
        HATS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "hats-tune",
        TOMS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "toms-tune",
        CYMBALS_TUNE: Semitones = Block(-12.0, 12.0, 0.0) [Pitch] as "cymbals-tune",
    },
    shape: |_| Shape {
        audio_out: 2,
        // (Every burst is under 150 ms.)
        tail: 96_000 / 2,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |d, prep| Voices::new(d, prep),
    playable: |w| usize::from(w.word) < KIT_PIECES.len() && w.tune.is_finite() && w.tune.abs() <= 24.0,
    plays: |_, w| chip_drum(w.word, 0.0).is_some(),
});

impl Family for ChipDrums {
    type Player = DrumsPlayer;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        true
    }

    fn player(&self, rate: f32, _index: usize) -> DrumsPlayer {
        DrumsPlayer {
            kit: ChipKit::new(rate, self.seed),
            group: 0,
            levels: [1.0; 6],
            tunes: [0.0; 6],
            tilt: Tilt::new(rate, 2_000.0),
            trims: self.trims,
            piece: 1.0,
        }
    }

    fn hits(&self, _pitch: f32) -> Vec<(&'static str, Word)> {
        KIT_PIECES
            .iter()
            .filter_map(|(w, _)| Word::named(w).map(|h| (*w, h)))
            .filter(|(_, h)| chip_drum(h.word, 0.0).is_some())
            .collect()
    }

    fn range(&self) -> (f32, f32) {
        (60.0, 60.0)
    }

    fn lasts(&self) -> bool {
        false
    }
}

/// The console's noise channel, struck.
pub struct DrumsPlayer {
    kit: ChipKit,
    /// The burst's group, and every group's level (a factor) and tuning
    /// (semitones).
    group: usize,
    levels: [f32; 6],
    tunes: [f32; 6],
    tilt: Tilt,
    /// Every word's own trim, and the struck word's level (a gain).
    trims: PieceTrims,
    piece: f32,
}

impl Player for DrumsPlayer {
    type Hit = Word;

    fn start(&mut self, hit: &Word, vel: f32, _span: u64, _elapsed: u64) {
        self.group = group(hit.word);
        let at = usize::from(hit.word);
        self.piece = self.trims.gain(at);
        let tune = hit.tune
            + self.trims.semitones(at)
            + self.tunes.get(self.group).copied().unwrap_or(0.0);
        if let Some((drum, ratio)) = chip_drum(hit.word, tune.clamp(-24.0, 24.0)) {
            let vel = if vel.is_finite() {
                vel.clamp(0.0, 1.0)
            } else {
                0.0
            };
            self.kit.hit(drum, vel, ratio);
        }
    }

    fn slide(&mut self, hit: &Word, vel: f32, span: u64) {
        self.start(hit, vel, span, 0);
    }

    /// A burst ends by itself: its `Off` ends nothing.
    fn release(&mut self) {}

    fn express(&mut self, _pitch: f32, timbre: f32, _extras: &[f32]) {
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        let given = settings.split_at(settings.len().min(CHIP_GROUPS));
        let into = (&mut self.levels[..], &mut self.tunes[..]);
        super::trims::groups(given, into, |st| st);
    }

    fn run(&mut self) -> [f32; 2] {
        let level = self.levels.get(self.group).copied().unwrap_or(1.0) * self.piece;
        let (l, r) = self.kit.run();
        self.tilt.run([l * level, r * level])
    }

    fn quiet(&self) -> bool {
        !self.kit.sounding() && self.tilt.quiet()
    }

    fn restore(&mut self, made: &DrumsPlayer) {
        self.kit.restore(&made.kit);
        (self.group, self.levels, self.tunes) = (made.group, made.levels, made.tunes);
        (self.tilt, self.trims, self.piece) = (made.tilt, made.trims, made.piece);
    }
}
