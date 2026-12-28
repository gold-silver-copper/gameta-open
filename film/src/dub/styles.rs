//! The four kinds of dubstep a song can be, and what each asks of its
//! drums, its bass and its tunes. A song's style comes from its seed.
//!
//! - **Riddim**: sparse and repetitive. The kick and snare leave a lot of
//!   room; the bass says the same one-bar phrase over and over in triplet
//!   wobbles, one sound calling and another answering in the same rhythm.
//! - **Brostep**: aggressive and busy. FM growls and talking basses trade
//!   every two beats, ghost snares and sixteenth hats; halfway through a
//!   drop the drums go double time.
//! - **Melodic**: big chords on a supersaw, a lead that sings in the break
//!   and the drops, a reese and a smooth wub under it; slower wobbles,
//!   long bass notes that follow the chords.
//! - **Deep 140**: dark and spacious, sub-heavy, minimal: a shuffled
//!   shaker, a snare in a long room, a dark reese and slow wobbles with
//!   whole beats of silence between them.

use crate::voices::{BassKind, BassTone};

/// A splitmix64 stream: every choice a song makes.
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn pick<T: Copy>(&mut self, from: &[T], or: T) -> T {
        let i = (self.next() % from.len().max(1) as u64) as usize;
        from.get(i).copied().unwrap_or(or)
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

/// A seed of its own for one part of a song, from the song's seed.
pub fn sub_seed(seed: u64, part: u64) -> u64 {
    Dice(seed ^ part.wrapping_mul(0xd6e8_feb8_6659_fd93)).next()
}

/// A row of the catalogue and its level.
pub type Seated = (&'static str, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Riddim,
    Brostep,
    Melodic,
    Deep,
}

impl Style {
    pub const ALL: [Style; 4] = [Style::Riddim, Style::Brostep, Style::Melodic, Style::Deep];

    /// The style of song `seed`: the four in turn, so neighbouring songs
    /// (the next in a set) differ.
    pub fn of(seed: u64) -> Style {
        Style::ALL.get((seed % 4) as usize).copied().unwrap_or(Style::Brostep)
    }

    pub fn name(self) -> &'static str {
        match self {
            Style::Riddim => "riddim",
            Style::Brostep => "brostep",
            Style::Melodic => "melodic",
            Style::Deep => "deep 140",
        }
    }

    /// The tempos it is played at.
    pub fn tempos(self) -> &'static [f32] {
        match self {
            Style::Riddim => &[140.0, 145.0, 150.0],
            Style::Brostep => &[145.0, 150.0, 150.0],
            Style::Melodic => &[140.0, 145.0, 150.0],
            Style::Deep => &[140.0, 140.0, 142.0],
        }
    }

    /// The bass sounds its bank always has, and those it may add.
    pub fn bank(self) -> (&'static [BassKind], &'static [BassKind]) {
        use BassKind::*;
        match self {
            Style::Riddim => (&[Wub, Talk, Crush], &[Dive, Wub, Growl]),
            Style::Brostep => (&[Growl, Talk, Growl], &[Crush, Dive, Reese, Wub]),
            Style::Melodic => (&[Reese, Wub, Growl], &[Dive, Talk]),
            Style::Deep => (&[Reese, Wub, Dive], &[Talk, Reese]),
        }
    }

    /// How many bass sounds the bank has, at most.
    pub fn bank_size(self) -> usize {
        match self {
            Style::Brostep => 6,
            Style::Deep => 4,
            _ => 5,
        }
    }

    /// The wobble rates its bass writes (places in [`crate::voices::RATES`]).
    pub fn rates(self) -> &'static [u8] {
        match self {
            Style::Riddim => &[3, 5, 5, 7, 5, 4],
            Style::Brostep => &[4, 6, 8, 9, 5, 6, 8],
            Style::Melodic => &[2, 4, 6, 4, 0, 2],
            Style::Deep => &[1, 2, 0, 2, 4],
        }
    }

    /// Sixteenths one bass sound plays before the other answers.
    pub fn trade(self) -> u32 {
        match self {
            Style::Riddim => 16,
            Style::Brostep => 8,
            Style::Melodic => 32,
            Style::Deep => 32,
        }
    }

    /// Halfway through a drop the drums go double time.
    pub fn doubles(self) -> bool {
        matches!(self, Style::Brostep | Style::Melodic)
    }

    /// How far the kick pushes the bass and the pads down, and how fast
    /// they come back (seconds).
    pub fn duck(self) -> (f32, f32, f32) {
        match self {
            Style::Riddim => (0.75, 0.5, 0.16),
            Style::Brostep => (0.6, 0.45, 0.12),
            Style::Melodic => (0.55, 0.6, 0.2),
            Style::Deep => (0.8, 0.5, 0.22),
        }
    }

    /// The pads, bells and plucks it may play its chords and tunes on.
    pub fn pads(self) -> &'static [Seated] {
        match self {
            Style::Riddim => &[("darkpad", 1.297), ("pad", 0.984)],
            Style::Brostep => &[("darkpad", 1.297), ("pad", 0.984), ("strings", 0.8)],
            Style::Melodic => &[("air pads", 0.962), ("strings", 0.8), ("choir", 0.8)],
            Style::Deep => &[("darkpad", 1.297), ("choir", 0.8)],
        }
    }
    pub fn bells(self) -> &'static [Seated] {
        match self {
            Style::Riddim => &[("music box", 0.8), ("glass", 0.681)],
            Style::Brostep => &[("glass", 0.681), ("bell", 0.8)],
            Style::Melodic => &[("bell", 0.8), ("glass", 0.681), ("music box", 0.8)],
            Style::Deep => &[("glass", 0.681), ("bell", 0.8)],
        }
    }
    pub fn plucks(self) -> &'static [Seated] {
        match self {
            Style::Melodic => &[("pluck", 0.8), ("pluck", 0.8), ("harpsichord", 0.643)],
            Style::Deep => &[("pluck", 0.8), ("harpsichord", 0.643)],
            _ => &[("pluck", 0.8), ("pluck", 0.8)],
        }
    }

    /// A tone of `kind` for this style, from the bass's dice: deep's darker
    /// and lower, brostep's brighter and harder, riddim's squarer.
    pub fn tone(self, kind: BassKind, d: &mut Dice) -> BassTone {
        let bright = match self {
            Style::Deep => 0.55,
            Style::Melodic => 0.8,
            Style::Riddim => 1.0,
            Style::Brostep => 1.25,
        };
        let mut t = BassTone::plain(kind);
        t.octave = d.pick(&[1.0, 2.0, 2.0], 2.0);
        t.low = d.range(60.0, 130.0);
        t.open = d.range(700.0, 2200.0) * bright;
        t.resonance = d.range(1.2, 3.0);
        t.drive = d.range(1.3, 3.2) * bright.sqrt();
        t.detune = d.range(0.002, 0.01);
        t.sub = d.range(0.3, 0.4) * if self == Style::Deep { 1.25 } else { 1.0 };
        match kind {
            BassKind::Growl => {
                t.ratio = d.pick(&[0.5, 1.0, 1.5, 2.0, 3.0], 1.0);
                t.index = (d.range(0.05, 0.3), d.range(0.8, 2.5) * bright);
                t.drift = d.pick(&[0.0, 0.0, 0.01, 0.5, 1.0], 0.0);
                t.open = d.range(1500.0, 4500.0) * bright;
            }
            BassKind::Talk => {
                // yoy (i to o), wow (u to a), ow (o to u), yah (e to a)
                t.vowels = d.pick(&[(2.0, 3.0), (4.0, 0.0), (3.0, 4.0), (1.0, 0.0), (4.0, 2.0)], (2.0, 3.0));
                t.shift = d.range(0.55, 0.95);
                t.octave = 2.0;
            }
            BassKind::Reese => {
                t.detune = d.range(0.006, 0.016);
                t.open = d.range(400.0, 1400.0) * bright;
                t.resonance = d.range(0.8, 1.6);
                t.octave = d.pick(&[1.0, 2.0], 1.0);
            }
            BassKind::Dive => {
                t.dive = d.pick(&[12.0, 12.0, 24.0, 7.0, -12.0], 12.0);
            }
            BassKind::Crush => {
                t.bits = d.range(3.5, 6.0);
                t.hold = d.range(4000.0, 9000.0);
                t.decay = d.range(0.08, 0.3);
            }
            BassKind::Wub | BassKind::Sub => {}
        }
        t
    }
}
