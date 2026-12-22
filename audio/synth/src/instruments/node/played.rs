//! The instruments of [`crate::instruments::played`] as nodes, on the voices shape
//! ([`super::voices`]): each note its own engine (a struck pan's modes, a
//! plucked string, a bow, a breath, an operator...), all of them through
//! the instrument's body (its room: a shell's resonances, the accordion's
//! bellows, the Hammond's leslie).
//!
//! - [`Hands`]: eleven of them, by their [`Played`] row: the steel pan,
//!   tubular bells, kora, koto and clavinet ring on (a voice a note); the
//!   accordion holds its keys; the erhu, shakuhachi, theremin, talkbox and
//!   FM bass play one note at a time.
//! - [`Tonewheels`]: the Hammond, whose drawbars and leslie switch are its
//!   ports.
//!
//! **Hit:** a [`Tone`] (MIDI pitch, legato or not), refused at build
//! outside the instrument's range. A legato tone on a one-at-a-time
//! instrument slurs onto the sounding note (the erhu's finger slides, the
//! theremin glides); on the others it takes over the latest held note.
//!
//! **Ownership:** the shape's: a voice a note from the song's pool, or the
//! one voice of a mono instrument (a new note takes it over, the rule).
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB), `TIMBRE` (a tilt);
//! the Hammond's nine drawbars (0..8, from the next sample) and its leslie
//! switch (0 slow .. 1 fast: where the rotors are sent; they take their
//! time getting there).
//!
//! **Outputs:** one stereo pair.

use super::voices::{Art, Family, Player, Room, Tilt, Tone, Voices};
use crate::instruments::played::{Air, Body, Engine, JAZZ, Played, Sounder};
use dsp::Restore as _;
use crate::song::{Class, Db, Ratio, Semitones, Shape};

/// The rows of [`Hands`]: every instrument made in [`crate::instruments::played`] but
/// the Hammond (which is [`Tonewheels`]).
pub const HANDS: [Played; 13] = [
    Played::SteelPan,
    Played::TubularBells,
    Played::Kora,
    Played::Koto,
    Played::Clavinet,
    Played::Accordion,
    Played::MasterAccordion,
    Played::Bandoneon,
    Played::Erhu,
    Played::Shakuhachi,
    Played::Theremin,
    Played::Talkbox,
    Played::FmBass,
];

/// One of the instruments made in [`crate::instruments::played`], its noise from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hands {
    pub played: Played,
    pub seed: u32,
}

impl Hands {
    pub fn new(played: Played) -> Hands {
        Hands {
            played,
            seed: 0x91A7,
        }
    }

    pub fn named(name: &str) -> Option<Hands> {
        HANDS
            .iter()
            .find(|p| p.name() == name)
            .map(|p| Hands::new(*p))
    }
}

/// Whether `tone` is a note `played` has.
fn reaches(played: Played, tone: &Tone) -> bool {
    let (lo, hi) = played.range();
    (lo..=hi).contains(&tone.pitch)
}

/// Whether it does something with `tone`'s articulation: plain, or legato (a
/// slur where it plays one at a time, the latest held handed on where it
/// plays many).
fn arts(tone: &Tone) -> bool {
    matches!(tone.art, Art::Plain | Art::Legato)
}

crate::song::kind!(Hands {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (Tubular bells ring longest: 15 s for their lowest tube.)
        tail: 20 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |h, prep| Voices::new(h, prep),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |h, t| reaches(h.played, t),
    arts: |_, t| arts(t),
});

impl Family for Hands {
    type Player = HandsPlayer;
    type Room = Shelled;

    fn room(&self, rate: f32) -> Shelled {
        Shelled(self.played.body(rate))
    }

    fn mono(&self) -> bool {
        self.played.mono()
    }

    /// A struck instrument's string (bar, note area) is its pitch.
    fn string(&self, hit: &Tone) -> Option<i32> {
        self.played
            .struck()
            .then(|| (hit.pitch * 100.0).round() as i32)
    }

    fn player(&self, rate: f32, index: usize) -> HandsPlayer {
        HandsPlayer::new(self.played, rate, self.seed, index)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        let mut hits = vec![("note", Tone::at(pitch))];
        if self.played.mono() {
            hits.push(("slurred", Tone::at(pitch).legato()));
        }
        hits
    }

    fn range(&self) -> (f32, f32) {
        self.played.range()
    }
}

/// The Hammond: tonewheels through a leslie, its noise from `seed`. As
/// made, drawn to jazz's 888000000, the leslie slow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonewheels {
    pub seed: u32,
}

impl Tonewheels {
    pub const fn new() -> Tonewheels {
        Tonewheels { seed: 0xB3_0B }
    }
}

impl Default for Tonewheels {
    fn default() -> Tonewheels {
        Tonewheels::new()
    }
}

crate::song::kind!(Tonewheels {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre],
        BAR_16: Ratio = Block(0.0, 8.0, 8.0) [Timbre],
        BAR_5_1_3: Ratio = Block(0.0, 8.0, 8.0) [Timbre],
        BAR_8: Ratio = Block(0.0, 8.0, 8.0) [Timbre],
        BAR_4: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        BAR_2_2_3: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        BAR_2: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        BAR_1_3_5: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        BAR_1_1_3: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        BAR_1: Ratio = Block(0.0, 8.0, 0.0) [Timbre],
        LESLIE: Ratio = Block(0.0, 1.0, 0.0) [Vibrato],
        AUTO: Ratio = Block(0.0, 1.0, 0.0) [Vibrato],
    },
    shape: |_| Shape {
        audio_out: 2,
        // (A key's release and the leslie's travel.)
        tail: 2 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |t, prep| Voices::new(t, prep),
    playable: |t| t.pitch.is_finite() && (0.0..=127.0).contains(&t.pitch),
    plays: |_, t| reaches(Played::Hammond, t),
    arts: |_, t| arts(t),
});

impl Family for Tonewheels {
    type Player = HandsPlayer;
    type Room = Shelled;

    fn room(&self, rate: f32) -> Shelled {
        Shelled(Played::Hammond.body(rate))
    }

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> HandsPlayer {
        HandsPlayer::new(Played::Hammond, rate, self.seed, index)
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![("note", Tone::at(pitch))]
    }

    fn range(&self) -> (f32, f32) {
        Played::Hammond.range()
    }
}

/// An instrument's body as the shape's room: its voices' sum in (one
/// side: they are the same), two sides out. The Hammond's tenth node value
/// is its leslie's switch, its eleventh the automatic mode (0 the switch, 1
/// fast once three keys have been held half a second).
pub struct Shelled(Body);

impl Room for Shelled {
    fn set(&mut self, settings: &[f32]) {
        if let Some(speed) = settings.get(JAZZ.len()) {
            let auto = settings.get(JAZZ.len() + 1).is_some_and(|a| *a >= 0.5);
            self.0.switch(*speed, auto);
        }
    }

    fn run(&mut self, x: [f32; 2], held: usize) -> [f32; 2] {
        let (l, r) = self.0.run(0.5 * (x[0] + x[1]), held);
        [l, r]
    }

    fn restore(&mut self, made: &Shelled) {
        self.0.restore(&made.0);
    }
}

/// One note of one of them: its engine, in its own air.
pub struct HandsPlayer {
    engine: Sounder,
    air: Air,
    /// The instrument's level, and its range (a note's pitch is kept in
    /// it, give or take two octaves of bend).
    level: f32,
    range: (f32, f32),
    /// Whether no other key was down when this note was struck.
    alone: bool,
    pitch: f32,
    tilt: Tilt,
}

impl HandsPlayer {
    fn new(played: Played, rate: f32, seed: u32, index: usize) -> HandsPlayer {
        let seed = seed.wrapping_add((index as u32).wrapping_mul(7_919));
        let mut air = Air::new(rate, seed);
        let (engine, level) = played.engine(&mut air);
        HandsPlayer {
            engine,
            air,
            level,
            range: played.range(),
            alone: true,
            pitch: 0.0,
            tilt: Tilt::new(rate, 1_500.0),
        }
    }

    /// `tone`'s pitch in Hz and `vel` as the engines take it.
    fn hz_loud(&self, tone: &Tone, vel: f32) -> (f32, f32) {
        let (lo, hi) = self.range;
        let pitch = if tone.pitch.is_finite() {
            tone.pitch.clamp(lo, hi)
        } else {
            lo
        };
        let loud = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (dsp::hz(pitch).clamp(20.0, 9_000.0), loud)
    }
}

impl Player for HandsPlayer {
    type Hit = Tone;

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, elapsed: u64) {
        let (hz, loud) = self.hz_loud(hit, vel);
        self.engine.start(hz, loud, self.alone, &mut self.air);
        self.engine.enter(elapsed, &self.air);
    }

    fn slide(&mut self, hit: &Tone, vel: f32, _span: u64) {
        let (hz, loud) = self.hz_loud(hit, vel);
        self.engine.glide(hz, loud, &mut self.air);
    }

    fn release(&mut self) {
        self.engine.stop(&self.air);
    }

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        if pitch.to_bits() != self.pitch.to_bits() {
            self.pitch = pitch;
            let p = if pitch.is_finite() {
                pitch.clamp(-24.0, 24.0)
            } else {
                0.0
            };
            self.air.bend = 2f32.powf(p / 12.0);
        }
        self.tilt.set(timbre);
    }

    fn set(&mut self, settings: &[f32]) {
        self.engine.draw(settings.get(..JAZZ.len()).unwrap_or(&[]));
    }

    fn run(&mut self) -> [f32; 2] {
        let y = if self.engine.sounding() {
            self.engine.run(&mut self.air) * self.level
        } else {
            0.0
        };
        self.tilt.run([y, y])
    }

    fn quiet(&self) -> bool {
        !self.engine.sounding() && self.tilt.quiet()
    }

    fn restore(&mut self, made: &HandsPlayer) {
        self.engine.restore(&made.engine);
        self.air.restore(&made.air);
        (self.level, self.range, self.alone) = (made.level, made.range, made.alone);
        (self.pitch, self.tilt) = (made.pitch, made.tilt);
    }

    fn joins(&mut self, held: usize) {
        self.alone = held == 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B3: an accordion is one register: every voice of a chord has the
    /// same reeds.
    #[test]
    fn b3_every_voice_of_an_accordion_has_its_register() {
        let reeds = |index| {
            format!(
                "{:?}",
                HandsPlayer::new(Played::Accordion, 48_000.0, 0x91A7, index).engine
            )
        };
        let first = reeds(0);
        for index in 1..8 {
            assert_eq!(reeds(index), first, "voice {index}");
        }
    }
}
