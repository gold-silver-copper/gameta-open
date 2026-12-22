//! Shared score render and measurements used by the song example and the laws.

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

/// The `p`th percentile (0..1) of `v`.
pub fn percentile(v: &[f32], p: f64) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    let i = ((s.len().max(1) - 1) as f64 * p).round() as usize;
    s.get(i).copied().unwrap_or(0.0)
}

/// The loudness (LUFS) of bars `from..to` of a render.
pub fn loudness(stereo: &[f32], rate: f32, bpm: f64, (from, to): (f64, f64)) -> f32 {
    let (a, b) = (frame(from, bpm, rate), frame(to, bpm, rate));
    let x = stereo.get(2 * a..(2 * b).min(stereo.len())).unwrap_or(&[]);
    dsp::measure::loudness(x, rate)
}
