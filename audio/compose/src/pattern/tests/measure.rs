pub(super) use crate::pattern::measure::{frame, render};
use dsp::Part as _;

fn db(power: f64) -> f32 {
    (10.0 * power.max(1e-12).log10()) as f32
}

/// The mono sum, low-passed at `low` Hz where given.
fn mono(stereo: &[f32], rate: f32, low: Option<f32>) -> Vec<f32> {
    let mut lp = low.map(|hz| {
        (
            dsp::Biquad::lowpass(rate, hz, 0.707),
            dsp::Biquad::lowpass(rate, hz, 0.707),
        )
    });
    stereo
        .chunks(2)
        .map(|f| {
            let x = 0.5 * (f.first().copied().unwrap_or(0.0) + f.get(1).copied().unwrap_or(0.0));
            match &mut lp {
                Some((a, b)) => b.run(a.run(x)),
                None => x,
            }
        })
        .collect()
}

/// The mids (500 Hz to 6 kHz) of `stereo`.
fn mids(stereo: &[f32], rate: f32) -> Vec<f32> {
    let mut hp = dsp::Biquad::highpass(rate, 500.0, 0.707);
    let mut lp = dsp::Biquad::lowpass(rate, 6000.0, 0.707);
    mono(stereo, rate, None)
        .into_iter()
        .map(|x| lp.run(hp.run(x)))
        .collect()
}

/// At each frame of `at`, the change (dB) of the mids' level from the 512
/// frames before it to the 512 after: a mouth that snaps open jumps.
pub(super) fn jumps(stereo: &[f32], rate: f32, at: &[usize]) -> Vec<f32> {
    let m = mids(stereo, rate);
    let level = |a: usize, b: usize| {
        let x = m.get(a..b.min(m.len())).unwrap_or(&[]);
        db(x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64)
    };
    at.iter()
        .filter(|f| **f >= 512)
        .map(|f| level(*f, f + 512) - level(f - 512, *f))
        .collect()
}
