pub(super) use crate::pattern::measure::{frame, loudness, percentile, render};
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

/// The level (dB) of each sixteenth of bars `from..to` (at `bpm`), low-passed
/// at `low` Hz where given.
pub(super) fn sixteenths(
    stereo: &[f32],
    rate: f32,
    bpm: f64,
    bars: (f64, f64),
    low: Option<f32>,
) -> Vec<f32> {
    levels(stereo, rate, bpm, bars, 16, low)
}

/// The level (dB) of each `per_bar`th of a bar in bars `from..to`.
pub(super) fn levels(
    stereo: &[f32],
    rate: f32,
    bpm: f64,
    (from, to): (f64, f64),
    per_bar: u32,
    low: Option<f32>,
) -> Vec<f32> {
    let m = mono(stereo, rate, low);
    let k = f64::from(per_bar);
    let mut out = Vec::new();
    let mut s = (from * k).round() as i64;
    while (s as f64) < to * k {
        let (a, b) = (
            frame(s as f64 / k, bpm, rate),
            frame((s + 1) as f64 / k, bpm, rate),
        );
        let x = m.get(a..b.min(m.len())).unwrap_or(&[]);
        let p = x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64;
        out.push(db(p));
        s += 1;
    }
    out
}

/// How deep the rests go in the lows (under 250 Hz), against the strokes:
/// the 10th percentile of the sixteenths' low levels less the 90th (dB, so
/// negative; the deeper, the more the rests are rests).
pub(super) fn rests(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
    let v = sixteenths(stereo, rate, bpm, bars, Some(250.0));
    percentile(&v, 0.1) - percentile(&v, 0.9)
}

/// The standard deviation of the sixteenths' levels (dB).
pub(super) fn spread(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
    let v = sixteenths(stereo, rate, bpm, bars, None);
    let n = v.len().max(1) as f32;
    let mean = v.iter().sum::<f32>() / n;
    (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt()
}

/// The sixteenths' 95th percentile level less their 10th (dB).
pub(super) fn range(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
    let v = sixteenths(stereo, rate, bpm, bars, None);
    percentile(&v, 0.95) - percentile(&v, 0.1)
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
