//! A tape's colour: the high end it loses, and loud parts squashed.

use crate::filter::Biquad;
use crate::part::{Part, Table};
use crate::shape::AdaaTanh;

/// A tape's colour, from `AMOUNT` 0 (none: the sound as it is) to 1 (an old
/// cassette): its top falls from 18 kHz toward 5 kHz, and loud parts warm and
/// squash through a tanh that does not alias. Mono: two of them
/// ([`crate::Stereo`]) colour a bus.
#[derive(Clone, Debug)]
pub struct Tape {
    amount: f32,
    drive: f32,
    top: Biquad,
    shape: AdaaTanh,
}

crate::params!(Tape {
    AMOUNT: Ratio = Block(0.0, 1.0, 0.3),
});

impl Tape {
    pub fn new(rate: f32) -> Tape {
        let rate = crate::rate(rate);
        let mut t = Tape {
            amount: 0.0,
            drive: 1.0,
            top: Biquad::lowpass(rate, 18_000.0, 0.6),
            shape: AdaaTanh::default(),
        };
        let d = Tape::TABLE.defaults();
        t.set(&d);
        t
    }
}

impl Part for Tape {
    type Frame = f32;
    const PARAMS: Table = Tape::TABLE;

    fn set(&mut self, p: &[f32]) {
        if let [amount, ..] = *p {
            self.amount = amount;
            self.drive = 1.0 + 2.5 * amount;
            let top = 18_000.0 * (1.0 - 0.72 * amount);
            self.top.set(&[top, 0.6, 0.0]);
            if amount <= 0.0 {
                // (None of it is the sound as it is: nothing is kept to
                // ring when some is turned back on.)
                self.top.reset();
                self.shape.reset();
            }
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        if self.amount <= 0.0 {
            return x;
        }
        let d = self.drive;
        self.top.run(self.shape.run(x * d) / d.sqrt())
    }

    fn reset(&mut self) {
        self.top.reset();
        self.shape.reset();
    }

    fn quiet(&self) -> bool {
        self.top.quiet() && self.shape.quiet()
    }
}
