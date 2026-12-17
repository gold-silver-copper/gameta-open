//! A worn record's dust: crackle and hiss over what plays.

use crate::noise::{Pink, White};
use crate::part::{Part, Table};

/// The seeds of a record's clicks and its hiss: one record, the same dust
/// on every render (and on both sides of a [`crate::Stereo`] pair).
const CLICKS: u32 = 0x5EED_D057;
const HISS: u32 = 0x0B5C_A11E;

/// How much of a click is left a sample on: a tick some 0.2 ms long.
const TICK: f32 = 0.35;
/// Seconds the record's dust outlasts what it plays (through the gaps
/// between a break's hits), and the input over which it is all there.
const LASTS: f32 = 0.5;
const FULL: f32 = 0.003;

/// A record's dust over the input: `DENSITY` clicks a second (0: none), each
/// a short tick of a random size and sign up to `LEVEL` dB, and `HISS` dB of
/// pink noise under them (-120: none). With neither, the input as it is.
/// The dust is the record's, heard while it plays: it follows the input,
/// all there over -50 dBFS and for half a second after, then gone (fed
/// silence, it falls silent and quiet). Mono.
#[derive(Clone, Debug)]
pub struct Dust {
    rate: f32,
    chance: f32,
    level: f32,
    hiss: f32,
    tick: f32,
    follow: f32,
    fall: f32,
    white: White,
    pink: Pink,
}

crate::params!(Dust {
    DENSITY: Hz = Block(0.0, 400.0, 0.0),
    LEVEL: Db = Block(-80.0, -6.0, -30.0),
    HISS: Db = Block(-120.0, -30.0, -120.0),
});

impl Dust {
    pub fn new(rate: f32) -> Dust {
        let mut d = Dust {
            rate: crate::rate(rate),
            chance: 0.0,
            level: 0.0,
            hiss: 0.0,
            tick: 0.0,
            follow: 0.0,
            fall: (-1.0 / (LASTS * crate::rate(rate))).exp(),
            white: White::new(CLICKS),
            pink: Pink::new(HISS),
        };
        let v = Dust::TABLE.defaults();
        d.set(&v);
        d
    }

    fn sounds(&self) -> bool {
        self.chance > 0.0 || self.hiss > 0.0
    }
}

impl Part for Dust {
    type Frame = f32;
    const PARAMS: Table = Dust::TABLE;

    fn set(&mut self, p: &[f32]) {
        let gain = |db: f32| {
            if db <= -120.0 {
                0.0
            } else {
                10f32.powf(db / 20.0)
            }
        };
        if let [density, level, hiss, ..] = *p {
            self.chance = (density / self.rate).clamp(0.0, 1.0);
            self.level = gain(level);
            self.hiss = gain(hiss);
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        if !self.sounds() {
            return x;
        }
        self.follow = (self.follow * self.fall).max(if x.is_finite() { x.abs() } else { 0.0 });
        if self.follow < 1e-7 {
            self.follow = 0.0;
        }
        let on = (self.follow / FULL).min(1.0);
        if on == 0.0 && self.tick == 0.0 {
            // (Gone quiet: the record starts again as a fresh one does.)
            self.white = White::new(CLICKS);
            self.pink = Pink::new(HISS);
            return x;
        }
        let mut y = x + on * self.hiss * self.pink.sample();
        if self.chance > 0.0 && 0.5 + 0.5 * self.white.sample() < self.chance * on {
            // (Mostly small ones: the size squared, a random sign.)
            let a = self.white.sample();
            self.tick = self.level * a * a.abs();
        }
        y += self.tick;
        self.tick *= TICK;
        if self.tick.abs() < 1e-9 {
            self.tick = 0.0;
        }
        y
    }

    fn reset(&mut self) {
        self.tick = 0.0;
        self.follow = 0.0;
        self.white = White::new(CLICKS);
        self.pink = Pink::new(HISS);
    }

    fn quiet(&self) -> bool {
        self.follow == 0.0 && self.tick == 0.0
    }
}
