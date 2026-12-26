//! Waveshapers: soft clipping and folding, and a tanh and a soft clip
//! that do not alias (parts with no parameters: drive one harder by feeding it
//! more, as [`crate::Drive`] does).

use crate::part::{Part, Table};

/// Color a unit sine without putting its fundamental into the return.
/// Mix this in parallel with the oscillator, not after its envelope: the
/// identities for cos(2x), sin(3x) and sin(5x) depend on unit amplitude.
/// `turns` is the oscillator frequency divided by sample rate. Each partial
/// fades over the last tenth of the sample rate before Nyquist. This guards
/// the stationary partials, not sidebands from arbitrary modulation.
#[inline]
pub fn sine_grit(sine: f32, turns: f32) -> f32 {
    if !sine.is_finite() || !turns.is_finite() {
        return 0.0;
    }
    let x = sine.clamp(-1.0, 1.0);
    let y = x * x;
    let pass = |n: f32| (5.0 - 10.0 * n * turns.abs()).clamp(0.0, 1.0);
    let second = 1.0 - 2.0 * y;
    let third = x * (3.0 - 4.0 * y);
    let fifth = x * (5.0 + y * (16.0 * y - 20.0));
    0.32 * pass(2.0) * second + 0.45 * pass(3.0) * third + 0.23 * pass(5.0) * fifth
}

/// A cheap tanh, for saturation: odd, smooth, near unity for small inputs,
/// reaching ±1 at ±3 and flat beyond.
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    // (So small a square is lost in the 27 to the last bit; and one of a sound
    // that has nearly died away would be next to nothing: `crate::rest`.)
    let bend = if x.abs() < 1e-9 { 0.0 } else { x };
    x * (27.0 + bend * bend) / (27.0 + 9.0 * bend * bend)
}

/// A wavefolder: past ±1 the signal folds back instead of clipping, so
/// driving it harder adds ever brighter harmonics. Output stays in -1..1.
pub fn fold(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    // A triangle wave of x with period 4: identity on -1..1.
    let t = (x + 1.0).rem_euclid(4.0);
    if t < 2.0 { t - 1.0 } else { 3.0 - t }
}

/// When two inputs in a row are closer than this, a first-order
/// antiderivative shaper reads the curve at their middle instead of
/// dividing by their difference (which would be mostly rounding).
const ADAA_NEAR: f64 = 1e-5;

/// One step of a first-order antiderivative shaper (Parker, Zavalishin
/// and Le Bivic, DAFx 2016, as Sanfilippo's MIT-licensed `ADAA1` of the
/// Faust `aanl.lib` writes it): the curve's mean over the straight line
/// from the last input to this one, `(F(x) - F(x1)) / (x - x1)`, which
/// is what a continuous signal through the curve would average to over
/// the sample. Harmonics past Nyquist are mostly averaged away instead
/// of folding back. In double precision, as the division needs.
fn adaa(last: &mut (f64, f64), x: f32, f: fn(f64) -> f64, big: fn(f64) -> f64) -> f32 {
    // (Held to where the antiderivatives are exact in double precision.)
    let x = f64::from(x).clamp(-1e4, 1e4);
    let (x1, f1) = *last;
    let fx = big(x);
    let y = if (x - x1).abs() < ADAA_NEAR {
        f(0.5 * (x + x1))
    } else {
        (fx - f1) / (x - x1)
    };
    *last = (x, fx);
    y as f32
}

/// `ln cosh x`, tanh's antiderivative, without overflow for large `x`.
fn log_cosh(x: f64) -> f64 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
}

/// A tanh that does not alias: first-order antiderivative antialiasing
/// ([`adaa`]). It delays the sound by half a sample and rounds off the
/// top octave a little; at 2× oversampling neither is heard.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdaaTanh {
    last: (f64, f64),
}

impl Part for AdaaTanh {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: f32) -> f32 {
        adaa(&mut self.last, x, f64::tanh, log_cosh)
    }

    fn reset(&mut self) {
        self.last = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.last == (0.0, 0.0)
    }
}

/// Where the soft clip leaves the straight line (half of full scale) and
/// where it reaches full scale: between the two it bends along a parabola
/// whose slope falls from 1 to 0.
const CLIP_LINEAR: f64 = 0.5;
const CLIP_FULL: f64 = 1.5;

/// The soft clip: the input itself up to ±0.5, ±1 from ±1.5 on.
fn clip_curve(x: f64) -> f64 {
    let a = x.abs().min(CLIP_FULL);
    let bent = if a <= CLIP_LINEAR {
        a
    } else {
        a - 0.5 * (a - CLIP_LINEAR) * (a - CLIP_LINEAR)
    };
    bent.copysign(x)
}

/// Its antiderivative, continuous at both bends.
fn clip_area(x: f64) -> f64 {
    let a = x.abs();
    let over = |a: f64| (a - CLIP_LINEAR).max(0.0);
    if a <= CLIP_FULL {
        0.5 * a * a - over(a).powi(3) / 6.0
    } else {
        let full = 0.5 * CLIP_FULL * CLIP_FULL - over(CLIP_FULL).powi(3) / 6.0;
        full + a - CLIP_FULL
    }
}

/// A soft clip that does not alias: the input itself up to ±0.5, then a
/// parabola that reaches ±1 smoothly at ±1.5 and stays there, with
/// first-order antiderivative antialiasing ([`adaa`]). Sound under half
/// its ceiling passes as it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdaaSoftClip {
    last: (f64, f64),
}

impl Part for AdaaSoftClip {
    type Frame = f32;
    const PARAMS: Table = Table::EMPTY;

    fn set(&mut self, _: &[f32]) {}

    fn run(&mut self, x: f32) -> f32 {
        adaa(&mut self.last, x, clip_curve, clip_area)
    }

    fn reset(&mut self) {
        self.last = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.last == (0.0, 0.0)
    }
}
crate::restore_copy!(AdaaTanh);

#[cfg(test)]
mod harmonic_tests {
    use super::sine_grit;
    use std::f32::consts::TAU;

    #[test]
    fn the_return_contains_no_sub_or_dc_and_sheds_high_partials_first() {
        let amplitude = |turns, n: f32| {
            let mut sum = (0., 0.);
            for i in 0..256 {
                let phase = TAU * i as f32 / 256.;
                let x = sine_grit(phase.sin(), turns);
                sum.0 += x * (n * phase).cos();
                sum.1 += x * (n * phase).sin();
            }
            sum.0.hypot(sum.1) / 128.
        };
        for n in [0., 1., 4.] {
            assert!(amplitude(0.01, n) < 1e-5);
        }
        assert!(amplitude(0.01, 5.) > 0.2);
        assert!(amplitude(0.11, 5.) < 1e-5);
        assert!(amplitude(0.11, 3.) > 0.4);
        assert!(amplitude(0.18, 3.) < 1e-5);
        assert!(amplitude(0.18, 2.) > 0.3);
        assert!(amplitude(0.25, 2.) < 1e-5);
    }
}
