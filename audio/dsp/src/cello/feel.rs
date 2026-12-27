//! What a player's bow arm feels, and does about it.
//!
//! A bowed string has more than one way to go. Drawn well it lets go of the
//! hair once a period; started a little wrong it may let go twice, an octave's
//! whistle over the note ("surface sound"), and goes on so for as long as
//! nothing changes; pressed too hard it holds on past its time. A player
//! hears it at once and draws nearer the bridge, or lets up, until the string
//! comes round, and then slowly goes back; and if it does not, draws slower.
//! So does this one.

/// How many lettings-go it judges by.
const HEARS: usize = 4;
/// How long the arm takes to lean in (seconds).
const LEANS: f32 = 0.030;
/// How long it leans in before it draws slower as well, and how long it takes
/// to (seconds). (A heavy string that is still finding its motion comes round
/// by the leaning alone, and under a slower bow it did not.)
/// (Heard blind, with it and without: without it the low G sharp that closes
/// dungeon synth 29 collapsed, by up to 7.7 dB from 2:45 on, and a slow D sharp
/// in baroque 9 thinned by 2 to 3.5, at 1:46 and 1:48.)
const TRIES: (f32, f32) = (0.25, 0.1);

/// A bow arm that feels one string.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// Seconds since each of the last lettings-go, the latest first.
    since: [f32; HEARS],
    /// How long the hair has held the string (seconds).
    held: f32,
    slipping: bool,
    /// How far it leans in: 1 all it does, under 0 it lets up.
    lean: f32,
    /// How long it has leant in for nothing (seconds).
    tried: f32,
}

impl Feel {
    pub const NEW: Feel = Feel {
        since: [1.0; HEARS],
        held: 1.0,
        slipping: false,
        lean: 0.0,
        tried: 0.0,
    };

    /// A sample of `dt` seconds of a string whose note has a `period`
    /// (seconds) and that slides under the hair now or not. `back`: how long
    /// the arm takes to go back once the string has come round (seconds).
    pub fn step(&mut self, slides: bool, period: f32, back: f32, dt: f32) {
        for s in &mut self.since {
            *s += dt;
        }
        if slides {
            // (Caught for less than a twentieth of a period, it had not
            // stopped.)
            if !self.slipping && self.held > 0.05 * period {
                self.since.rotate_right(1);
                if let Some(s) = self.since.first_mut() {
                    *s = 0.0;
                }
            }
            (self.slipping, self.held) = (true, 0.0);
        } else {
            self.held += dt;
            self.slipping = false;
        }
        let first = self.since.first().copied().unwrap_or(1.0);
        let last = self.since.last().copied().unwrap_or(1.0);
        // (How many times a period it lets go; one that has not for two
        // periods holds.)
        let often = (HEARS - 1) as f32 * period / (last - first).max(1e-6);
        let to = if last > 12.0 * period || period <= 0.0 {
            0.0
        } else if often > 1.35 {
            1.0
        } else if often < 0.75 {
            -0.4
        } else {
            0.0
        };
        self.tried = if to > 0.0 {
            (self.tried + dt).min(TRIES.0 + TRIES.1)
        } else {
            (self.tried - dt).max(0.0)
        };
        let over = if to == 0.0 { back.max(LEANS) } else { LEANS };
        self.lean = crate::rest::kept(self.lean + (to - self.lean) * (dt / over).min(1.0));
    }

    /// How much slower it draws, of all it does (1).
    pub fn slows(&self) -> f32 {
        ((self.tried - TRIES.0) / TRIES.1).clamp(0.0, 1.0)
    }

    /// How far it leans in now.
    pub fn lean(&self) -> f32 {
        self.lean
    }
}

crate::restore_copy!(Feel);
