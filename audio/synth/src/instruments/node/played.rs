//! The instruments of [`crate::instruments::played`] as nodes, on the voices shape
//! ([`super::voices`]): each note its own engine (a struck pan's modes, a
//! plucked string, a bow, a breath, an operator...), all of them through
//! the instrument's body (its room: a shell's resonances, the accordion's
//! bellows).
//!
//! - [`Hands`]: eleven of them, by their [`Played`] row: the steel pan,
//!   tubular bells, kora and koto ring on (a voice a note); the
//!   accordion holds its keys; the erhu, theremin, talkbox and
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
use crate::song::{Class, Db, Kind as _, Ratio, Scope, Semitones, Shape};
use dsp::Restore as _;

/// The rows of [`Hands`]: every instrument made in [`crate::instruments::played`].
pub const HANDS: [Played; 11] = [
    Played::SteelPan,
    Played::TubularBells,
    Played::Kora,
    Played::Koto,
    Played::Accordion,
    Played::MasterAccordion,
    Played::Bandoneon,
    Played::Erhu,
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

/// What is drawn of those here that are hired ([`super::sounds`]).
pub const SOUNDS: super::sounds::Sounds = &[
    (
        "accordion",
        &[super::sounds::Draw::Of(&[
            (
                "as it was made",
                &[("spread", 0.9, 1.1), ("trim", 0.0, 0.0)],
            ),
            (
                "low, a hand on its chamber",
                &[
                    ("sixteen", 1.0, 1.0),
                    ("eight", 0.3, 0.5),
                    ("musette", 0.0, 0.0),
                    ("chamber", 0.3, 0.5),
                    ("trim", 1.7, 1.7),
                ],
            ),
            (
                "thin",
                &[
                    ("slot", 0.25, 0.4),
                    ("eight", 1.0, 1.0),
                    ("musette", 0.1, 0.3),
                    ("four", 0.5, 0.7),
                    ("trim", -1.8, -1.8),
                ],
            ),
            (
                "old, its bellows leaking",
                &[
                    ("age", 0.6, 0.9),
                    ("unsteady", 3.0, 5.0),
                    ("sixteen", 0.4, 0.6),
                    ("attack", -0.7, -0.4),
                    ("chamber", 0.5, 0.7),
                    ("trim", -2.3, -2.3),
                ],
            ),
            (
                "wide open, very wet",
                &[
                    ("chamber", -1.0, -0.8),
                    ("spread", 1.8, 2.6),
                    ("musette", 0.9, 1.0),
                    ("bright", 0.3, 0.6),
                    ("trim", 2.0, 2.0),
                ],
            ),
            (
                "all its reeds",
                &[
                    ("sixteen", 0.9, 1.0),
                    ("four", 0.7, 0.9),
                    ("eight", 1.0, 1.0),
                    ("musette", 0.5, 0.7),
                    ("trim", 0.7, 0.7),
                ],
            ),
            (
                "shut in its chamber",
                &[
                    ("chamber", 0.8, 1.0),
                    ("musette", 0.2, 0.4),
                    ("spread", 0.4, 0.8),
                    ("trim", -3.9, -3.9),
                ],
            ),
        ])],
    ),
    (
        "master accordion",
        &[super::sounds::Draw::Of(&[
            (
                "as it was made",
                &[
                    ("sixteen", 0.55, 0.65),
                    ("eight", 1.0, 1.0),
                    ("trim", 0.0, 0.0),
                ],
            ),
            (
                "shut in its chamber",
                &[
                    ("chamber", 0.85, 1.0),
                    ("four", 0.0, 0.2),
                    ("trim", -3.9, -3.9),
                ],
            ),
            (
                "high and open",
                &[
                    ("sixteen", 0.0, 0.0),
                    ("eight", 0.6, 0.8),
                    ("four", 1.0, 1.0),
                    ("chamber", -0.8, -0.5),
                    ("trim", 0.3, 0.3),
                ],
            ),
            (
                "low",
                &[
                    ("sixteen", 1.0, 1.0),
                    ("eight", 0.3, 0.5),
                    ("four", 0.0, 0.0),
                    ("chamber", 0.4, 0.6),
                    ("trim", -0.4, -0.4),
                ],
            ),
            (
                "thin",
                &[
                    ("slot", 0.22, 0.35),
                    ("sixteen", 0.2, 0.4),
                    ("chamber", -0.3, 0.0),
                    ("trim", -2.9, -2.9),
                ],
            ),
            (
                "one reed, shaken",
                &[
                    ("tremolo", 0.45, 0.7),
                    ("slot", 1.3, 1.6),
                    ("sixteen", 0.0, 0.1),
                    ("four", 0.0, 0.1),
                    ("eight", 1.0, 1.0),
                    ("trim", -1.3, -1.3),
                ],
            ),
        ])],
    ),
    (
        "bandoneon",
        &[super::sounds::Draw::Of(&[
            (
                "as it was made",
                &[
                    ("eight", 1.0, 1.0),
                    ("four", 0.45, 0.55),
                    ("trim", 0.0, 0.0),
                ],
            ),
            (
                "shut in its chamber",
                &[
                    ("chamber", 0.85, 1.0),
                    ("four", 0.1, 0.3),
                    ("trim", -3.9, -3.9),
                ],
            ),
            (
                "sharp",
                &[
                    ("slot", 0.22, 0.35),
                    ("attack", 0.5, 1.0),
                    ("chamber", -0.4, -0.1),
                    ("trim", -1.8, -1.8),
                ],
            ),
            (
                "old, its bellows leaking",
                &[
                    ("age", 0.6, 0.9),
                    ("unsteady", 3.0, 5.0),
                    ("musette", 0.3, 0.5),
                    ("spread", 0.6, 1.2),
                    ("chamber", 0.4, 0.6),
                    ("trim", -2.0, -2.0),
                ],
            ),
            (
                "low",
                &[
                    ("sixteen", 0.7, 0.9),
                    ("four", 0.0, 0.1),
                    ("eight", 0.7, 0.9),
                    ("trim", 1.4, 1.4),
                ],
            ),
            (
                "one reed alone",
                &[
                    ("four", 0.0, 0.0),
                    ("eight", 1.0, 1.0),
                    ("chamber", 0.15, 0.3),
                    ("trim", -0.6, -0.6),
                ],
            ),
        ])],
    ),
    (
        "steel pan",
        &[super::sounds::Draw::Of(&[
            (
                "as it was made",
                &[("hammer", 0.9, 1.1), ("trim", 0.0, 0.0)],
            ),
            (
                "in the middle, only the note",
                &[
                    ("strike", 0.8, 1.0),
                    ("bloom", 0.2, 0.5),
                    ("ring", 1.2, 1.6),
                    ("trim", -1.2, -1.2),
                ],
            ),
            (
                "a hard stick",
                &[
                    ("hammer", 2.6, 3.8),
                    ("knock", 2.0, 3.0),
                    ("strike", -0.3, 0.0),
                    ("trim", 1.4, 1.4),
                ],
            ),
            (
                "a soft stick",
                &[
                    ("hammer", 0.3, 0.45),
                    ("strike", 0.3, 0.6),
                    ("knock", 0.2, 0.5),
                    ("trim", -0.7, -0.7),
                ],
            ),
            (
                "short and clicking",
                &[
                    ("ring", 0.3, 0.45),
                    ("knock", 2.0, 3.0),
                    ("hammer", 1.5, 2.0),
                    ("trim", 3.8, 3.8),
                ],
            ),
            (
                "blooming",
                &[
                    ("bloom", 1.8, 2.4),
                    ("ring", 1.1, 1.5),
                    ("spread", 1.5, 2.5),
                    ("trim", -2.6, -2.6),
                ],
            ),
        ])],
    ),
    (
        "talkbox",
        &[
            super::sounds::Draw::Of(&[
                (
                    "ah",
                    &[
                        ("says", 1.00, 1.00),
                        ("mouth-size", -0.30, 0.20),
                        ("bright", -0.40, 0.00),
                    ],
                ),
                (
                    "oh, a big one",
                    &[
                        ("says", 3.00, 3.00),
                        ("mouth-size", -1.00, -0.60),
                        ("bright", -0.30, 0.10),
                    ],
                ),
                (
                    "ee, softly",
                    &[
                        ("says", 4.00, 4.00),
                        ("mouth-size", -0.60, -0.20),
                        ("bite", -0.70, -0.30),
                        ("bright", -0.60, -0.30),
                    ],
                ),
                (
                    "a small mouth",
                    &[
                        ("says", 5.00, 5.00),
                        ("mouth-size", 0.30, 0.70),
                        ("bright", -0.50, -0.20),
                    ],
                ),
                (
                    "hollow",
                    &[
                        ("core", 2.00, 2.00),
                        ("says", 2.00, 2.00),
                        ("mouth-size", -0.50, 0.00),
                        ("bright", -0.40, 0.00),
                    ],
                ),
                (
                    "slow to open",
                    &[
                        ("mouth-speed", 0.12, 0.25),
                        ("says", 5.00, 5.00),
                        ("mouth-size", -1.00, -0.70),
                        ("bite", -0.40, 0.00),
                        ("bright", -0.30, 0.10),
                    ],
                ),
                (
                    "a pure one",
                    &[
                        ("core", 3.00, 3.00),
                        ("says", 3.00, 3.00),
                        ("bite", -0.60, -0.20),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("release", 0.80, 2.00),
        ],
    ),
    (
        "theremin",
        &[
            super::sounds::Draw::Of(&[
                ("its own", &[("reedy", 0.80, 1.40), ("vibrato", 0.70, 1.10)]),
                (
                    "pure",
                    &[
                        ("reedy", 0.00, 0.10),
                        ("vibrato", 0.30, 0.80),
                        ("glide", 1.50, 3.00),
                    ],
                ),
                (
                    "reedy",
                    &[
                        ("reedy", 2.50, 3.10),
                        ("vibrato", 0.60, 1.00),
                        ("bright", -0.10, 0.10),
                    ],
                ),
                (
                    "trembling",
                    &[
                        ("tremolo", 0.40, 0.80),
                        ("vibrato", 0.00, 0.30),
                        ("reedy", 7.00, 8.00),
                        ("bright", -0.20, 0.00),
                    ],
                ),
                (
                    "a slow hand",
                    &[
                        ("glide", 4.00, 8.00),
                        ("vibrato", 1.20, 1.80),
                        ("vibrato-speed", 0.60, 0.85),
                        ("reedy", 0.28, 0.38),
                    ],
                ),
                (
                    "a hoarse one",
                    &[
                        ("reedy", 22.00, 24.00),
                        ("bright", 0.60, 1.00),
                        ("vibrato", 0.30, 0.70),
                    ],
                ),
            ]),
            super::sounds::Draw::Word("attack", -0.60, 0.20),
            super::sounds::Draw::Word("release", 0.80, 1.80),
        ],
    ),
];

crate::song::kind!(Hands {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain] as "trim",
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
        VIBRATO: Ratio = Block(0.0, 4.0, 1.0) [Vibrato] as "vibrato",
        VIBRATO_SPEED: Ratio = Block(0.25, 3.0, 1.0) [Vibrato] as "vibrato-speed",
        HAND: Ratio = Block(0.1, 8.0, 1.0) [Pitch]
            as "glide": "how slow the hand is on its way to the next note, times its own",
        REEDY: Ratio = Block(0.0, 24.0, 1.0) [Timbre]
            as "reedy": "how much it has over its one pure tone, times its own: 0 nothing",
        SIZE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre]
            as "mouth-size": "how big the mouth is that says it: -1 large and dark, 0 its own, 1 small",
        QUICK: Ratio = Block(0.1, 6.0, 1.0) [Timbre]
            as "mouth-speed": "how quick the mouth opens and shuts, times its own",
        BITE: Ratio = Block(-1.0, 1.0, 0.0) [Timbre] as "bite",
        SAYS: Ratio = Block(0.0, 5.0, 0.0) [Timbre]
            as "says": "what it says: 0 one after another, 1 ah, 2 eh, 3 oh, 4 ee, 5 ae",
        CORE: Ratio = Block(0.0, 3.0, 0.0) [Timbre]
            as "core": "what it is made of: 0 its own, 1 saws, 2 hollow squares, 3 sines",
        RELEASE: Ratio = Block(0.25, 8.0, 1.0) [Decay] as "release",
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
        Shelled(self.played.body(rate), self.played)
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

    fn lasts(&self) -> bool {
        !self.played.struck()
    }

    fn rings(&self) -> bool {
        self.played == Played::TubularBells
    }
}

/// An instrument's body as the shape's room: its voices' sum in (one
/// side: they are the same), two sides out.
pub struct Shelled(Body, Played);

impl Room for Shelled {
    fn set(&mut self, settings: &[f32]) {
        self.0.set(&turned(self.1, settings));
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
    played: Played,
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
            played,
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

/// The node's values, in the order of its ports; what `played` has not is as it is
/// with nobody turning it (two of them may be one engine, and only one have the
/// word).
fn turned(played: Played, settings: &[f32]) -> Turned {
    let mut said = [0.0; 27];
    let ports = (Hands::PORTS.iter()).filter(|p| p.scope == Scope::Node);
    for ((s, port), x) in said.iter_mut().zip(ports).zip(settings) {
        let has = played.turns(port.word) && x.is_finite();
        *s = if has { *x } else { port.default };
    }
    let Some((all, rest)) = said.split_first_chunk::<17>() else {
        return Turned::PLAIN;
    };
    let [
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
    ] = *all;
    let Some(rest) = rest.first_chunk::<10>() else {
        return Turned::PLAIN;
    };
    let [
        vibrato,
        vibrato_speed,
        hand,
        reedy,
        size,
        quick,
        bite,
        says,
        core,
        release,
    ] = *rest;
    let (says, core) = (says.round() as u8, core.round() as u8);
    // (What a vowel makes it louder by, measured; a large mouth and a sine too.)
    let louder = match says {
        1 => 5.5,
        2 => 3.6,
        3 => 2.3,
        4 => 7.5,
        5 => 5.6,
        _ => 0.0,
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
        vibrato,
        vibrato_speed,
        hand,
        reedy,
        mouth: (0.5 * size).exp2(),
        sharp: (1.2 * bite).exp2(),
        quick,
        says: usize::from(says),
        core,
        level: super::gain(louder + 2.0 * size - if core >= 3 { 11.5 } else { 0.0 }),
        // (Softly: eight times as slow. Hard: an eighth.)
        onset: (-3.0 * attack).exp2(),
        release,
    }
}

impl Player for HandsPlayer {
    type Hit = Tone;

    fn set(&mut self, settings: &[f32]) {
        self.air.turned = turned(self.played, settings);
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
