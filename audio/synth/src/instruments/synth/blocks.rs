//! The string of the tumbao's bass, until the one in audio/dsp is preferred to it.

use dsp::Part as _;
use dsp::{OnePole, Ring};

/// Seconds of decay to -60 dB as a per-sample pole radius.
pub fn t60_radius(t60: f32, sr: f32) -> f32 {
    if t60 <= 0.0 {
        0.0
    } else {
        (-6.907_755 / (t60 * sr)).exp()
    }
}

/// The longest string: 30 Hz at 48 kHz.
pub const STRING_MAX: usize = 1600;

/// A plucked string (Karplus-Strong waveguide) with a fractional delay so
/// it stays in tune and can glide, and a loop lowpass for brightness.
#[derive(Clone, Debug)]
pub struct Pluck {
    line: Ring<f32>,
    delay: f32,
    feedback: f32,
    damp: OnePole,
    sr: f32,
}

impl Pluck {
    pub fn new(sr: f32) -> Pluck {
        Pluck {
            line: Ring::new(STRING_MAX),
            delay: 100.0,
            feedback: 0.99,
            damp: OnePole::new(sr, 8000.0),
            sr,
        }
    }

    /// Plucks at `freq`: fills one period with `shape(i, len)`. `bright`
    /// 0..1 opens the loop filter.
    pub fn pluck(
        &mut self,
        freq: f32,
        t60: f32,
        bright: f32,
        mut shape: impl FnMut(usize, usize) -> f32,
    ) {
        self.tune(freq, t60);
        self.damp = OnePole::new(self.sr, self.sr * (0.05 + 0.4 * bright.clamp(0.0, 1.0)));
        let len = (self.delay as usize).clamp(2, STRING_MAX - 1);
        // One period, oldest first, on a string otherwise still: the reads,
        // one period behind, take the pluck before the loop writes over it.
        self.line.clear();
        for i in 0..len {
            self.line.push(shape(i, len));
        }
    }

    /// Changes pitch while ringing (meend).
    pub fn tune(&mut self, freq: f32, t60: f32) {
        let lowest = self.sr / (STRING_MAX as f32 - 2.0);
        self.delay = (self.sr / freq.max(lowest)).clamp(2.0, STRING_MAX as f32 - 2.0);
        self.feedback = t60_radius(t60, self.sr).powf(self.delay).min(0.9995);
    }

    pub fn run(&mut self) -> f32 {
        // (`delay` pushes back, 1 the last: the reader counts from 0.)
        let y = self.damp.run(self.line.read(self.delay - 1.0)) * self.feedback;
        self.line.push(y);
        y
    }
}
dsp::restore_fields!(Pluck {
    line,
    delay,
    feedback,
    damp,
    sr
});
