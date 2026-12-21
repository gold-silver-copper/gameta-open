//! What the laws and the contact sheet measure in a render (interleaved
//! stereo at the engine's rate), the same way for an approved etude and a
//! generated song: levels a sixteenth at a time, how deep the rests go in
//! the lows, how much the level moves, jumps in the mids at given frames;
//! and the one render they read.

use crate::pattern::draw::Group;
use crate::pattern::score::Score;
use crate::pattern::time::Refused;
use dsp::Part as _;

/// A score lowered and rendered whole, and `tail` seconds past its end:
/// interleaved stereo at the engine's rate, the song's latency taken off.
pub fn render<G: Group>(score: &Score<G>, tail: f32) -> Result<Vec<f32>, Refused> {
    let song = crate::pattern::lower::lower(score)?;
    let rate = crate::pattern::lower::RATE as f32;
    let end = frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate)
        + (tail.max(0.0) * rate) as usize;
    let late = song.latency() as usize;
    let all = synth::mixer::render(&song, end + late, 2).map_err(|e| Refused(format!("{e:?}")))?;
    let ch = (all.len() / (end + late).max(1)).max(1);
    Ok(all
        .chunks(ch)
        .skip(late)
        .flat_map(|f| {
            [
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            ]
        })
        .collect())
}

/// The frame bar `bar` starts on at a held `bpm`, four beats a bar.
pub fn frame(bar: f64, bpm: f64, rate: f32) -> usize {
    (bar * 4.0 * 60.0 / bpm * f64::from(rate)).round().max(0.0) as usize
}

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
pub fn sixteenths(
    stereo: &[f32],
    rate: f32,
    bpm: f64,
    bars: (f64, f64),
    low: Option<f32>,
) -> Vec<f32> {
    levels(stereo, rate, bpm, bars, 16, low)
}

/// The level (dB) of each `per_bar`th of a bar in bars `from..to`.
pub fn levels(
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

/// The `p`th percentile (0..1) of `v`.
pub fn percentile(v: &[f32], p: f64) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    let i = ((s.len().max(1) - 1) as f64 * p).round() as usize;
    s.get(i).copied().unwrap_or(0.0)
}

/// How deep the rests go in the lows (under 250 Hz), against the strokes:
/// the 10th percentile of the sixteenths' low levels less the 90th (dB, so
/// negative; the deeper, the more the rests are rests).
pub fn rests(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
    let v = sixteenths(stereo, rate, bpm, bars, Some(250.0));
    percentile(&v, 0.1) - percentile(&v, 0.9)
}

/// The standard deviation of the sixteenths' levels (dB).
pub fn spread(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
    let v = sixteenths(stereo, rate, bpm, bars, None);
    let n = v.len().max(1) as f32;
    let mean = v.iter().sum::<f32>() / n;
    (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt()
}

/// The sixteenths' 95th percentile level less their 10th (dB).
pub fn range(stereo: &[f32], rate: f32, bpm: f64, bars: (f64, f64)) -> f32 {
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
pub fn jumps(stereo: &[f32], rate: f32, at: &[usize]) -> Vec<f32> {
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

/// The loudness (LUFS) of bars `from..to` of a render.
pub fn loudness(stereo: &[f32], rate: f32, bpm: f64, (from, to): (f64, f64)) -> f32 {
    let (a, b) = (frame(from, bpm, rate), frame(to, bpm, rate));
    let x = stereo.get(2 * a..(2 * b).min(stereo.len())).unwrap_or(&[]);
    dsp::measure::loudness(x, rate)
}
