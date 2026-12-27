//! What a pad and a supersaw are turned by on a page, one set of words for
//! both: the same seven oscillators behind another wave, another filter,
//! another mouth. The voices take [`Turned::wash`]; the rest is heard on their
//! sum ([`Shade`]). Nothing turned, nothing is touched.

use dsp::{Biquad, Part as _, Wash, Wave};

/// The words as their ports have them, in this order: `bright`, `wave`,
/// `octave`, `air`, `bite`, `breath`, `chest`, `vowel`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turned(pub [f32; 8]);

/// Octaves its filter opens or shuts at the most.
const OPENS: f32 = 1.5;

impl Turned {
    /// The first eight of these, a number that is none left out.
    pub fn of(settings: &[f32]) -> Turned {
        let mut all = [0.0; 8];
        for (a, s) in all.iter_mut().zip(settings) {
            *a = if s.is_finite() { *s } else { 0.0 };
        }
        Turned(all)
    }

    /// What its voices are set to.
    pub fn wash(self) -> Wash {
        let Turned([bright, wave, octave, air, bite, breath, ..]) = self;
        Wash {
            wave: match wave.round() {
                x if x >= 3.0 => Wave::Pulse(0.14),
                x if x >= 2.0 => Wave::Square,
                x if x >= 1.0 => Wave::Triangle,
                _ => Wave::Saw,
            },
            open: (OPENS * bright).exp2(),
            octave,
            air,
            ring: 0.65 * bite,
            sway: if breath < 0.0 { breath } else { 0.55 * breath },
        }
    }
}

/// Where a mouth rings (Hz) and by how much (dB): on oo and on ah.
const OO: [(f32, f32); 3] = [(310.0, 11.0), (870.0, 9.0), (2_250.0, 2.0)];
const AH: [(f32, f32); 3] = [(680.0, 13.0), (1_100.0, 11.0), (2_600.0, 9.0)];
/// Its chest: under this, and by as much at the most.
const CHEST_HZ: f32 = 260.0;
const CHEST_DB: f32 = 10.0;

/// The chest and the mouth its voices sound through together.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    rate: f32,
    chest: [Biquad; 2],
    mouth: [[Biquad; 3]; 2],
    chested: bool,
    sung: bool,
    level: f32,
}

impl Shade {
    pub fn new(rate: f32) -> Shade {
        Shade {
            rate,
            chest: [Biquad::lowshelf(rate, CHEST_HZ, 0.6, 0.0); 2],
            mouth: [AH.map(|(hz, _)| Biquad::peak(rate, hz, 3.0, 0.0)); 2],
            chested: false,
            sung: false,
            level: 1.0,
        }
    }

    pub fn set(&mut self, to: Turned) {
        let Turned([_, _, octave, air, bite, _, chest, vowel]) = to;
        // (What each word makes a pad louder by, measured, taken back.)
        let louder = 3.4 * vowel.abs() - 2.6 * air + 1.6 * chest + 1.5 * bite - 0.3 * octave;
        self.level = super::gain(-louder);
        (self.chested, self.sung) = (chest != 0.0, vowel != 0.0);
        for f in &mut self.chest {
            f.set(&[CHEST_HZ, 0.6, CHEST_DB * chest]);
        }
        let on = if vowel < 0.0 { OO } else { AH };
        for f in &mut self.mouth {
            for (f, (hz, db)) in f.iter_mut().zip(on) {
                f.set(&[hz, 3.0, db * vowel.abs()]);
            }
        }
    }

    /// Whether anything is heard through it.
    pub fn on(&self) -> bool {
        self.chested || self.sung || self.level != 1.0
    }

    /// Nothing left ringing in it, set as it is.
    pub fn still(&mut self, to: Turned) {
        *self = Shade::new(self.rate);
        self.set(to);
    }

    pub fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        let [mut l, mut r] = x;
        if self.chested {
            let [a, b] = &mut self.chest;
            (l, r) = (a.run(l), b.run(r));
        }
        if self.sung {
            let [a, b] = &mut self.mouth;
            l = a.iter_mut().fold(l, |x, f| f.run(x));
            r = b.iter_mut().fold(r, |x, f| f.run(x));
        }
        [l * self.level, r * self.level]
    }
}
