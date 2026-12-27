//! The instruments of [`crate::instruments::played`] as nodes, on the voices shape
//! ([`super::voices`]): each note its own engine (a struck pan's modes, a
//! plucked string, a bow, a breath, an operator...), all of them through
//! the instrument's body (its room: a shell's resonances, the accordion's
//! bellows).
//!
//! - [`Hands`]: twelve of them, by their [`Played`] row: the steel pan,
//!   tubular bells, kora and koto ring on (a voice a note); the
//!   accordion holds its keys; the erhu, shakuhachi, theremin, talkbox and
//!   FM bass play one note at a time.
//!
//! **Hit:** a [`Tone`] (MIDI pitch, legato or not), refused at build
//! outside the instrument's range. A legato tone on a one-at-a-time
//! instrument slurs onto the sounding note (the erhu's finger slides, the
//! theremin glides); on the others it takes over the latest held note.
//!
//! **Ownership:** the shape's: a voice a note from the song's pool, or the
//! one voice of a mono instrument (a new note takes it over, the rule).
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB), `TIMBRE` (a tilt); of
//! the rest each row has what its instrument has ([`Played::turns`]).
//!
//! **Outputs:** one stereo pair.

use super::voices::{Family, Player, Room, Tilt, Tone, Voices};
use crate::instruments::played::{Air, Body, Engine, Played, Sounder, Turned};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::Restore as _;

/// The rows of [`Hands`]: every instrument made in [`crate::instruments::played`].
pub const HANDS: [Played; 12] = [
    Played::SteelPan,
    Played::TubularBells,
    Played::Kora,
    Played::Koto,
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

crate::song::kind!(Hands {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        HAMMER: Ratio = Block(0.25, 4.0, 1.0) [Timbre] as "hammer",
        STRIKE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "strike",
        KNOCK: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "knock",
        RING: Ratio = Block(0.25, 3.0, 1.0) [Timbre] as "ring",
        BLOOM: Ratio = Block(0.0, 2.5, 1.0) [Timbre] as "bloom": "how far the octave and the twelfth tuned into it come up after the stroke, times their own",
        SPREAD: Ratio = Block(0.0, 4.0, 1.0) [Timbre] as "spread",
        AGE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "age",
        ATTACK: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "attack",
        SIXTEEN: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "sixteen" own 0.0 "it is drawn as its maker has it": "what sounds an octave down: 0 in, 1 drawn",
        EIGHT: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "eight" own 0.0 "it is drawn as its maker has it": "what sounds at the written pitch: 0 in, 1 drawn",
        FOUR: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "four" own 0.0 "it is drawn as its maker has it": "what sounds an octave up: 0 in, 1 drawn",
        MUSETTE: Ratio = Block(-1.0, 1.0, -1.0) [Timbre] as "musette" own 0.0 "they are drawn as its maker has them": "two reeds more, tuned a little either side: 0 in, 1 drawn",
        SLOT: Ratio = Block(0.2, 1.6, 1.0) [Timbre] as "slot": "how wide the slot is that a reed swings in, times its own: narrow is thin and sharp",
        CHAMBER: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "chamber": "the chamber its reeds speak into: -1 open and bright, 0 its own, 1 shut and dark",
        UNSTEADY: Ratio = Block(0.0, 6.0, 1.0) [Timbre] as "unsteady",
        TREMOLO: Ratio = Block(0.0, 1.0, 0.0) [Timbre] as "tremolo",
        TREMOLO_SPEED: Ratio = Block(0.1, 4.0, 1.0) [Timbre] as "tremolo-speed",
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

    fn legato(&self, hit: &Tone) -> bool {
        hit.legato
    }

    fn turns(&self, word: &str) -> bool {
        self.played.turns(word)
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

/// An instrument's body as the shape's room: its voices' sum in (one
/// side: they are the same), two sides out.
pub struct Shelled(Body);

impl Room for Shelled {
    fn set(&mut self, settings: &[f32]) {
        self.0.set(&turned(settings));
    }

    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let (l, r) = self.0.run(0.5 * (x[0] + x[1]));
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

/// The node's values, in the order of its ports.
fn turned(settings: &[f32]) -> Turned {
    let &[
        hammer,
        strike,
        knock,
        ring,
        bloom,
        spread,
        age,
        attack,
        sixteen,
        eight,
        four,
        musette,
        slot,
        chamber,
        unsteady,
        tremolo,
        tremolo_speed,
    ] = settings
    else {
        return Turned::PLAIN;
    };
    Turned {
        hammer,
        strike,
        knock,
        ring,
        bloom,
        spread,
        age,
        attack,
        sixteen,
        eight,
        four,
        musette,
        slot,
        chamber,
        unsteady,
        tremolo,
        tremolo_speed,
    }
}

impl Player for HandsPlayer {
    type Hit = Tone;

    fn set(&mut self, settings: &[f32]) {
        self.air.turned = turned(settings);
    }

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, elapsed: u64) {
        let (hz, loud) = self.hz_loud(hit, vel);
        self.engine.start(hz, loud, &mut self.air);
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
        (self.level, self.range) = (made.level, made.range);
        (self.pitch, self.tilt) = (made.pitch, made.tilt);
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
