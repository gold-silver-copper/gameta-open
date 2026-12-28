//! The 808's cowbell playing a tune, as a node, on the voices shape
//! ([`super::voices`]): the machine's own circuit ([`dsp::Cowbell808`]), its two
//! squares tuned to the note.
//!   The machine has its band-pass at 2.6 kHz, whatever it is tuned to: a tune on it
//! squeaks. Here the band goes with the note, and what is over [`TOP`] is taken off.
//! The higher square is a fifth over the lower, 22 cents flat, and that is the sound of
//! it; the lower is the note, so the higher is softer.
//!
//! **Hit:** a [`Tone`] (MIDI pitch) in [`RANGE`].
//!
//! **Ownership:** a voice a note, from the song's pool. A stroke is all in its start:
//! its `Off` lets it ring out.
//!
//! **Ports:** per note `PITCH` (semitones), `GAIN` (dB) and `TIMBRE` (-1 dark .. 1
//! bright: where the band is); for the node `RING` (times its own).
//!
//! **Outputs:** one stereo pair, the same on both sides.

use super::voices::{Family, Player, Tone, Voices};
use crate::song::{Class, Db, Ratio, Semitones, Shape};
use dsp::{COWBELL, Cowbell808, OnePole, Part};

/// The notes it plays (MIDI): c3 to c6.
pub const RANGE: (f32, f32) = (48.0, 84.0);
/// How many times its note its band is, and how loud the higher square is.
const BAND: f32 = 2.6;
const UPPER: f32 = 0.45;
/// Nothing squeaks: two poles here (Hz).
const TOP: f32 = 1_800.0;
/// How much louder than the drum it is made: what is in its band is a small part of
/// two squares.
const LOUD: f32 = 3.0;
/// Seconds a stroke takes to fall 60 dB.
const RINGS: f32 = 0.9;

/// The 808's cowbell, where its squares are when it is struck from `seed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cowbell {
    pub seed: u32,
}

impl Cowbell {
    pub const NAME: &'static str = "808 cowbell";
    pub const SAYS: &'static str = "the drum machine's cowbell, tuned: a dry, hollow clank";

    pub const fn new() -> Cowbell {
        Cowbell { seed: 0xC0_3B }
    }
}

impl Default for Cowbell {
    fn default() -> Cowbell {
        Cowbell::new()
    }
}

crate::song::kind!(Cowbell {
    hit: Tone,
    ports: {
        PITCH: Semitones = Held(-24.0, 24.0, 0.0) [Pitch],
        GAIN: Db = Held(-60.0, 12.0, 0.0) [Gain],
        TIMBRE: Ratio = Held(-1.0, 1.0, 0.0) [Timbre] as "bright",
        RING: Ratio = Block(0.25, 4.0, 1.0) [Decay] as "ring",
    },
    shape: |_| Shape {
        audio_out: 2,
        tail: 6 * 96_000,
        class: Class::Voice,
        ..Shape::default()
    },
    make: |c, prep| Voices::new(c, prep),
    playable: |t| t.pitch.is_finite() && (RANGE.0..=RANGE.1).contains(&t.pitch),
});

impl Family for Cowbell {
    type Player = Struck;
    type Room = ();

    fn room(&self, _rate: f32) {}

    fn mono(&self) -> bool {
        false
    }

    fn player(&self, rate: f32, index: usize) -> Struck {
        let rate = dsp::rate(rate);
        Struck {
            bell: Cowbell808::new(rate, self.seed ^ index as u32),
            top: [OnePole::new(rate, TOP); 2],
            pitch: RANGE.0,
            bend: 0.0,
            bright: 0.0,
            ring: 1.0,
        }
    }

    fn hits(&self, pitch: f32) -> Vec<(&'static str, Tone)> {
        vec![("note", Tone::at(pitch))]
    }

    fn range(&self) -> (f32, f32) {
        RANGE
    }

    fn lasts(&self) -> bool {
        false
    }

    fn rings(&self) -> bool {
        true
    }
}

/// One stroke of it: its circuit, and the note it is tuned to.
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    bell: Cowbell808,
    top: [OnePole; 2],
    pitch: f32,
    bend: f32,
    bright: f32,
    ring: f32,
}

impl Struck {
    fn tune(&mut self) {
        let hz = dsp::hz(self.pitch + self.bend);
        self.bell.tune = hz / COWBELL;
        self.bell.band_hz = BAND * hz * (0.5 * self.bright).exp2();
        self.bell.upper = UPPER;
        self.bell.decay = RINGS * self.ring;
        self.bell.banded();
    }
}

impl Player for Struck {
    type Hit = Tone;

    fn start(&mut self, hit: &Tone, vel: f32, _span: u64, _elapsed: u64) {
        self.pitch = hit.pitch;
        self.tune();
        self.bell.hit(vel);
    }

    /// (It rings out.)
    fn release(&mut self) {}

    fn express(&mut self, pitch: f32, timbre: f32, _extras: &[f32]) {
        let sane = |x: f32, most: f32| {
            if x.is_finite() {
                x.clamp(-most, most)
            } else {
                0.0
            }
        };
        let (bend, bright) = (sane(pitch, 24.0), sane(timbre, 1.0));
        if (bend, bright) != (self.bend, self.bright) {
            (self.bend, self.bright) = (bend, bright);
            self.tune();
        }
    }

    fn set(&mut self, settings: &[f32]) {
        if let Some(ring) = settings.first().filter(|r| r.is_finite()) {
            self.ring = ring.clamp(0.25, 4.0);
        }
    }

    fn run(&mut self) -> [f32; 2] {
        if self.quiet() {
            return [0.0; 2];
        }
        let [a, b] = &mut self.top;
        let y = LOUD * b.run(a.run(self.bell.run()));
        [y, y]
    }

    fn quiet(&self) -> bool {
        self.bell.done()
    }

    fn restore(&mut self, made: &Struck) {
        *self = *made;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 44_100.0;

    /// How much of a stroke is over 2.5 kHz (a share), and how loud its higher square is
    /// against its lower (dB).
    fn heard(bell: &mut dyn FnMut() -> f32, pitch: f32) -> (f32, f32) {
        let x: Vec<f32> = (0..16_384).map(|_| bell()).collect();
        let n = 8192;
        let mut bins = vec![0.0f32; n / 2 + 1];
        dsp::measure::spectra(&x, n, n / 2, |b| {
            for (all, p) in bins.iter_mut().zip(b) {
                *all += p;
            }
        });
        let at = |hz: f32| (hz * n as f32 / RATE).round() as usize;
        let near = |hz: f32| bins[at(hz) - 2..=at(hz) + 2].iter().sum::<f32>();
        let low = dsp::hz(pitch);
        let high = low * 800.0 / 540.0;
        let over = bins[at(2_500.0)..].iter().sum::<f32>() / bins.iter().sum::<f32>();
        (over, 10.0 * (near(high) / near(low)).log10())
    }

    /// Over all a hook has, next to nothing of it is over 2.5 kHz, its harmonics are
    /// there, and its note is its lower square. The machine's own, tuned to the same
    /// notes, fails.
    #[test]
    fn a_tune_on_it_is_its_lower_square_and_does_not_squeak() {
        for pitch in [54.0, 60.0, 65.0, 72.0, 79.0] {
            let mut own = Cowbell::new().player(RATE, 0);
            own.start(&Tone::at(pitch), 0.8, 0, 0);
            let (over, higher) = heard(&mut || own.run()[0], pitch);
            assert!(over < 0.02, "{pitch}: {over} over 2.5 kHz");
            assert!(higher < -0.5, "{pitch}: the higher square at {higher} dB");
            let mut drum = Cowbell808::new(RATE, 1);
            drum.tune = dsp::hz(pitch) / COWBELL;
            drum.hit(0.8);
            let (over, _) = heard(&mut || drum.run(), pitch);
            assert!(over > 0.2, "{pitch}: the drum has only {over} there");
        }
    }
}
