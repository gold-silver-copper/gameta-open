//! A teacher for a whole track: what it measures of a rendered song
//! (interleaved stereo at the engine's rate, or its mono sum), section by
//! section and edit by edit. Each measure is a plain function of sound and
//! frames, so that a law can be stated of it on a sound made in a test:
//! how loud and how peaked a section is and how far a hard one stands over
//! the quiet one before it; whether the kick and the sub fight in the lows;
//! how much of the time the top is harsh; how far apart two sections are in
//! spectrum and in where their strokes fall, and how alike the bars of one
//! section are; whether a published move is heard where it is claimed; and
//! the clicks. The report that reads a song with them is
//! `examples/teacher.rs`, which also plants each fault a measure is for.
//!
//! A measure here is strict on purpose: it counts what it finds, and it
//! says what it did not check.

use crate::draw::Group;
use crate::lane::Gesture;
use crate::measure::frame;
use crate::score::{Edit, Fit, Part, Score, Tape};

/// A mean square (or a ratio of two) in decibels; -120 at the least.
pub fn db(power: f64) -> f64 {
    10.0 * power.max(1e-12).log10()
}

/// The mean square of `x`; 0 for nothing.
pub fn power(x: &[f32]) -> f64 {
    x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64
}

/// Samples `from..to` of `x`, as much of them as there is.
pub fn piece(x: &[f32], from: usize, to: usize) -> &[f32] {
    let to = to.min(x.len());
    x.get(from.min(to)..to).unwrap_or(&[])
}

/// The level (dB) of samples `from..to` of `x`.
pub fn level(x: &[f32], from: usize, to: usize) -> f64 {
    db(power(piece(x, from, to)))
}

/// The mono sum of `stereo`: half its left and right.
pub fn mono(stereo: &[f32]) -> Vec<f32> {
    let frames = stereo.as_chunks::<2>().0;
    frames.iter().map(|[l, r]| 0.5 * (l + r)).collect()
}

/// The `p`th quantile (0..1) of `v`; 0 for nothing.
pub fn quantile(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let i = ((s.len().max(1) - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    s.get(i).copied().unwrap_or(0.0)
}

/// A second-order low-pass or high-pass (Butterworth).
struct Two {
    b0: f64,
    b1: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Two {
    fn new(rate: f32, hz: f32, high: bool) -> Two {
        let hz = f64::from(hz.clamp(1.0, 0.45 * rate));
        let (sin, cos) = (std::f64::consts::TAU * hz / f64::from(rate)).sin_cos();
        let alpha = sin / std::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let (b0, b1) = if high {
            (0.5 * (1.0 + cos), -(1.0 + cos))
        } else {
            (0.5 * (1.0 - cos), 1.0 - cos)
        };
        Two {
            b0: b0 / a0,
            b1: b1 / a0,
            a1: -2.0 * cos / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b0 * x - self.a2 * y;
        y
    }
}

/// `x` (at `rate`) with what is under `low` Hz and what is over `high` Hz
/// taken out, where each is given: each edge a second-order filter run
/// forwards and then backwards, so nothing is moved in time (what a level
/// read at a frame needs) and an edge is 6 dB down, falling 24 dB an
/// octave.
pub fn band(x: &[f32], rate: f32, low: Option<f32>, high: Option<f32>) -> Vec<f32> {
    let mut y: Vec<f64> = x.iter().map(|v| f64::from(*v)).collect();
    for (hz, is_high) in [(low, true), (high, false)] {
        let Some(hz) = hz else {
            continue;
        };
        for _ in 0..2 {
            let mut f = Two::new(rate, hz, is_high);
            for v in &mut y {
                *v = f.run(*v);
            }
            y.reverse();
        }
    }
    y.iter().map(|v| *v as f32).collect()
}

/// The crest of `stereo` (dB): its mono sum's largest sample over its root
/// mean square. A sine reads 3 dB, a square wave 0; a mix pressed flat
/// reads low. Good: for a hard section 7 dB or more (under it the drops of
/// this program did not arrive, by its master's own notes).
pub fn crest(stereo: &[f32]) -> f64 {
    let m = mono(stereo);
    let peak = m.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    db(f64::from(peak).powi(2)) - db(power(&m))
}

/// The magnitude that the share `p` (0..1) of the samples of `x` lie at or
/// under, read to a 4096th of the largest: at 1, the largest itself. One
/// sample decides a peak; ten thousand decide this at 0.9999.
pub fn peak_at(x: &[f32], p: f64) -> f32 {
    const BINS: usize = 4096;
    let top = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if top <= 0.0 {
        return 0.0;
    }
    let mut counts = [0usize; BINS];
    for v in x {
        let bin = (v.abs() / top * (BINS - 1) as f32) as usize;
        if let Some(c) = counts.get_mut(bin) {
            *c += 1;
        }
    }
    let want = (p.clamp(0.0, 1.0) * x.len() as f64).ceil() as usize;
    let mut seen = 0;
    for (bin, c) in counts.iter().enumerate() {
        seen += c;
        if seen >= want {
            return top * (bin + 1) as f32 / BINS as f32;
        }
    }
    top
}

/// The crest of `stereo` (dB) by a peak that one sample does not decide:
/// what the share `p` of its mono sum's samples lie under ([`peak_at`]),
/// over its root mean square.
pub fn crest_at(stereo: &[f32], p: f64) -> f64 {
    let m = mono(stereo);
    db(f64::from(peak_at(&m, p)).powi(2)) - db(power(&m))
}

/// `stereo` (interleaved, at `rate`) K-weighted, each side: as ITU-R
/// BS.1770 hears it, before any level is taken.
pub fn k_weighted(stereo: &[f32], rate: f32) -> Vec<f32> {
    use dsp::Part as _;
    let mut sides = [
        dsp::Biquad::k_weighting(rate),
        dsp::Biquad::k_weighting(rate),
    ];
    let mut out = stereo.to_vec();
    for frame in out.as_chunks_mut::<2>().0 {
        for (v, k) in frame.iter_mut().zip(&mut sides) {
            *v = k.run(*v);
        }
    }
    out
}

/// The loudness (LUFS) of frames `from..to` of a sound already
/// [`k_weighted`], with no gate: silence in them counts as silence. (The
/// gated loudness of a bar that is half a rest is the loudness of its
/// other half.)
pub fn k_level(weighted: &[f32], from: usize, to: usize) -> f64 {
    -0.691 + db(2.0 * power(piece(weighted, 2 * from, 2 * to)))
}

/// What a section is to the song's loudness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// The song goes hard in it: a drop, a switch, an assault, a finale,
    /// a slam.
    Hard,
    /// It climbs to what follows: a build, a rise, a pickup.
    Ramp,
    /// Any other: what a hard section is set against.
    Quiet,
}

/// What a section of this name is to the song's loudness.
pub fn weight(name: &str) -> Weight {
    let n = name.to_lowercase();
    let is = |names: &[&str]| names.iter().any(|h| n.starts_with(h));
    if is(&["drop", "switch", "assault", "finale", "slam"]) {
        Weight::Hard
    } else if is(&["build", "rise", "pickup"]) {
        Weight::Ramp
    } else {
        Weight::Quiet
    }
}

/// Whether a section of this name is one the song goes hard in.
pub fn hard(name: &str) -> bool {
    weight(name) == Weight::Hard
}

/// Each arrival of a song whose sections weigh `sections` in order: a hard
/// section that follows one that is not, as (which section, which it is
/// set against, whether that one is a ramp). It is set against the quiet
/// section before it, the ramps between them passed over (a build climbs
/// to the drop's own level: the drop arrives from the breakdown before
/// the build); where no quiet section is before its ramps (a build
/// straight out of an assault), against the first of the ramps, and that
/// is said, since it is another kind of arrival.
pub fn arrivals(sections: &[Weight]) -> Vec<(usize, usize, bool)> {
    let weight = |k: usize| sections.get(k).copied();
    let mut out = Vec::new();
    for (k, w) in sections.iter().enumerate().skip(1) {
        if *w != Weight::Hard || weight(k - 1) == Some(Weight::Hard) {
            continue;
        }
        let mut j = k - 1;
        while j > 0 && weight(j) == Some(Weight::Ramp) && weight(j - 1) != Some(Weight::Hard) {
            j -= 1;
        }
        out.push((k, j, weight(j) == Some(Weight::Ramp)));
    }
    out
}

/// How a kick and a sub sum where both sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fight {
    /// The windows both sound in.
    pub windows: usize,
    /// The median of the windows' sums against the two alone (dB).
    pub median: f64,
    /// The worst tenth's (the 10th percentile, dB).
    pub worst: f64,
    /// The share of the windows (0..1) that lose 3 dB or more.
    pub fights: f64,
}

/// Whether `kick` and `sub` (each alone, in the band read, sample for
/// sample in time) fight: over windows of `window` samples where both
/// sound (each over -50 dB, neither 12 dB under the other), the level of
/// their sum less the level of their two powers added (dB). Two sounds
/// that have nothing to do with each other read 0; two in step read up to
/// +3; two against each other read under 0, without bound where they are
/// equal and opposite. Good: a median at 0 or over and no window under
/// -3 dB (half the power gone).
pub fn fight(kick: &[f32], sub: &[f32], window: usize) -> Fight {
    let window = window.max(1);
    let mut loss = Vec::new();
    for (k, s) in kick.chunks_exact(window).zip(sub.chunks_exact(window)) {
        let (pk, ps) = (power(k), power(s));
        if pk < 1e-5 || ps < 1e-5 || (db(pk) - db(ps)).abs() > 12.0 {
            continue;
        }
        let both = k.iter().zip(s).map(|(a, b)| f64::from(a + b).powi(2));
        let both = both.sum::<f64>() / window as f64;
        loss.push(db(both) - db(pk + ps));
    }
    let under = loss.iter().filter(|l| **l < -3.0).count();
    Fight {
        windows: loss.len(),
        median: quantile(&loss, 0.5),
        worst: quantile(&loss, 0.1),
        fights: under as f64 / loss.len().max(1) as f64,
    }
}

/// What a kick and a sub make together over each of `windows` (samples
/// `from..to` of both, each alone, in the band read): the level of their
/// sum less the level of the louder of the two alone (dB). Two alike in
/// step read +6; a sub that is silent or far under reads 0 (the kick is
/// all there is); two against each other read under 0, without bound.
/// No window is left out, whatever is in it: where the windows are the
/// score's (each kick stroke with a sub note under it), the same strokes
/// are read whatever a change does to the sound, which is what a cure of
/// the low end must be judged over ([`fight`] passes over a window where
/// one of the two has been ducked, the very window a duck changes).
pub fn pair_levels(kick: &[f32], sub: &[f32], windows: &[(usize, usize)]) -> Vec<f64> {
    (windows.iter())
        .map(|(from, to)| {
            let (k, s) = (piece(kick, *from, *to), piece(sub, *from, *to));
            let both = k.iter().zip(s).map(|(a, b)| f64::from(a + b).powi(2));
            let both = both.sum::<f64>() / k.len().max(1) as f64;
            db(both) - db(power(k)).max(db(power(s)))
        })
        .collect()
}

/// How unsteady the lows are beat to beat where there is nothing else to
/// go by: [`unsteady`] with the lows themselves for the whole, so that a
/// beat whose lows are 30 dB under the loudest beat's is taken for a rest.
/// (What a stem of lows alone is read with; a mix is read with
/// [`unsteady`].)
pub fn steadiness(low: &[f32], beat: usize) -> f64 {
    let all: Vec<f64> = (low.chunks_exact(beat.max(1)))
        .map(|c| db(power(c)))
        .collect();
    let top = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let beats: Vec<f64> = all.into_iter().filter(|b| *b > top - 30.0).collect();
    let n = beats.len().max(1) as f64;
    let mean = beats.iter().sum::<f64>() / n;
    (beats.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// How unsteady the low end is beat to beat: the spread (standard
/// deviation, dB) of the levels of `low` (the lows of a mix) over beats of
/// `beat` samples, of the beats where `whole` (the mix itself) is within
/// 30 dB of its loudest beat: a beat inside a cut is a rest, but a beat
/// whose lows alone are gone (a kick and a sub that cancel) is counted,
/// read no further than 40 dB under the loudest. 0 for a held note. Good:
/// low in a hard section.
pub fn unsteady(low: &[f32], whole: &[f32], beat: usize) -> f64 {
    let beat = beat.max(1);
    let all: Vec<(f64, f64)> = (low.chunks_exact(beat))
        .zip(whole.chunks_exact(beat))
        .map(|(l, w)| (db(power(l)), db(power(w))))
        .collect();
    let loud = all.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max);
    let top = all.iter().map(|b| b.0).fold(f64::NEG_INFINITY, f64::max);
    let beats: Vec<f64> = (all.iter())
        .filter(|b| b.1 > loud - 30.0)
        .map(|b| b.0.max(top - 40.0))
        .collect();
    let n = beats.len().max(1) as f64;
    let mean = beats.iter().sum::<f64>() / n;
    (beats.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// The top a harshness is read in (Hz): where the ear is keenest.
pub const TOP: (f64, f64) = (3_000.0, 8_000.0);

/// The share of pink noise's power (equal in every octave, 20 Hz to
/// 20 kHz) that lies in [`TOP`]: its octaves over all ten. A frame with
/// more of itself there than pink noise has is called harsh.
pub const PINK_TOP: f64 = 0.142;

/// How much of a sound is in its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harsh {
    /// The frames that sound (over -60 dB).
    pub frames: usize,
    /// The share of them (0..1) whose top holds more than the share asked.
    pub over: f64,
    /// The median frame's top against its whole (dB).
    pub median: f64,
    /// The 95th percentile frame's (dB).
    pub loud: f64,
    /// The median frame's top by itself (dBFS): what does not change when
    /// more is put under it.
    pub level: f64,
    /// The 95th percentile frame's top by itself (dBFS).
    pub level_loud: f64,
}

/// How harsh `mono` (at `rate`) is: frame by frame (2048 samples, 1024
/// apart), the power in [`TOP`] over the power from 20 Hz to 20 kHz, and
/// how many of the sounding frames have more than `share` of themselves
/// there. Good: less; no frame over [`PINK_TOP`] for long. A share is of
/// the frame's own power: more sub under the same top reads less harsh,
/// which is why the top's own level is given beside it.
pub fn harsh(mono: &[f32], rate: f32, share: f64) -> Harsh {
    const FRAME: usize = 2048;
    let bin_hz = f64::from(rate) / FRAME as f64;
    let scale = 2.0 / (0.375 * (FRAME as f64).powi(2));
    let (mut shares, mut levels) = (Vec::new(), Vec::new());
    dsp::measure::spectra(mono, FRAME, FRAME / 2, |bins| {
        let (mut top, mut all) = (0.0f64, 0.0f64);
        for (k, p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            if (20.0..20_000.0).contains(&hz) {
                all += f64::from(*p);
            }
            if (TOP.0..TOP.1).contains(&hz) {
                top += f64::from(*p);
            }
        }
        if all * scale > 1e-6 {
            shares.push(top / all);
            levels.push(top * scale);
        }
    });
    let over = shares.iter().filter(|s| **s > share).count();
    Harsh {
        frames: shares.len(),
        over: over as f64 / shares.len().max(1) as f64,
        median: db(quantile(&shares, 0.5)),
        loud: db(quantile(&shares, 0.95)),
        level: db(quantile(&levels, 0.5)),
        level_loud: db(quantile(&levels, 0.95)),
    }
}

/// The bands a [`shape`] has: half an octave each, from 31.25 Hz to 16 kHz.
pub const SHAPE_BANDS: usize = 18;

/// How far under its loudest band a [`shape`] is read (dB): a band
/// further down is next to nothing in the sound, and what it holds (a
/// window's leak, a tail) is not the section's.
pub const SHAPE_FLOOR: f64 = 30.0;

/// The shape of the spectrum of `mono` (at `rate`): the level (dB) of each
/// of [`SHAPE_BANDS`] half-octave bands of its mean power spectrum (frames
/// of 4096, 2048 apart), none read further than [`SHAPE_FLOOR`] under the
/// loudest, less their mean. A shape, not a level: a sound and the same
/// sound quieter have one shape.
pub fn shape(mono: &[f32], rate: f32) -> Vec<f64> {
    const FRAME: usize = 4096;
    let bin_hz = f64::from(rate) / FRAME as f64;
    let mut sums = [0.0f64; SHAPE_BANDS];
    dsp::measure::spectra(mono, FRAME, FRAME / 2, |bins| {
        for (k, p) in bins.iter().enumerate().skip(1) {
            let halves = 2.0 * (k as f64 * bin_hz / 31.25).log2();
            if halves >= 0.0
                && let Some(s) = sums.get_mut(halves as usize)
            {
                *s += f64::from(*p);
            }
        }
    });
    let top = sums.iter().map(|s| db(*s)).fold(f64::NEG_INFINITY, f64::max);
    let levels: Vec<f64> = sums.iter().map(|s| db(*s).max(top - SHAPE_FLOOR)).collect();
    let mean = levels.iter().sum::<f64>() / levels.len().max(1) as f64;
    levels.iter().map(|l| l - mean).collect()
}

/// How far apart two [`shape`]s are: the root mean square of their bands'
/// differences (dB). 0 for a sound against itself; a drop against a
/// breakdown should be several dB.
pub fn apart(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()).max(1) as f64;
    (a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / n).sqrt()
}

/// The levels (dB) of `x` over cells of `cell` samples (a part of a
/// sample kept, so a grid does not drift), the whole cells only.
fn cells(x: &[f32], cell: f64) -> Vec<f64> {
    let cell = cell.max(1.0);
    let at = |k: usize| (k as f64 * cell).round() as usize;
    (0..)
        .take_while(|k| at(k + 1) <= x.len())
        .map(|k| level(x, at(k), at(k + 1)))
        .collect()
}

/// Where the strokes of `x` fall in the bar: for each of a bar's sixteen
/// sixteenths (`sixteenth` samples each, `x` starting on a bar line), how
/// often (0..1) that sixteenth is a stroke: 3 dB over the sixteenth before
/// it, and within 40 dB of the loudest.
pub fn onsets(x: &[f32], sixteenth: f64) -> [f64; 16] {
    let levels = cells(x, sixteenth);
    let top = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (mut hits, mut seen) = ([0.0f64; 16], [0.0f64; 16]);
    for (k, w) in levels.windows(2).enumerate() {
        let place = (k + 1) % 16;
        if let ([before, here], Some(h), Some(n)) = (w, hits.get_mut(place), seen.get_mut(place)) {
            *n += 1.0;
            if here - before > 3.0 && *here > top - 40.0 {
                *h += 1.0;
            }
        }
    }
    let mut out = [0.0f64; 16];
    for ((o, h), n) in out.iter_mut().zip(hits).zip(seen) {
        *o = h / n.max(1.0);
    }
    out
}

/// How far apart two patterns of strokes ([`onsets`], one after another
/// where several bands are read) are: the mean difference of their
/// places, 0..1. 0 for a pattern against itself.
pub fn pattern_apart(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len()).max(1) as f64;
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / n
}

/// The correlation of two bars' levels: 1 for two flat bars (the same
/// nothing), 0 where only one is flat.
fn correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len()).max(1) as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (p, q) in x.iter().zip(y) {
        sxy += (p - mx) * (q - my);
        sxx += (p - mx).powi(2);
        syy += (q - my).powi(2);
    }
    match (sxx < 1e-9, syy < 1e-9) {
        (true, true) => 1.0,
        (true, false) | (false, true) => 0.0,
        (false, false) => sxy / (sxx * syy).sqrt(),
    }
}

/// How alike the bars of `x` are (`bar` samples each, `x` starting on a
/// bar line): each bar's levels a thirty-second at a time (none read
/// further than 40 dB under the loudest) against those of the bar before
/// it and of the bar before that, the better correlation of the two; the
/// mean over the bars. 1 for one bar round and round, near 0 for bars
/// that have nothing to do with each other. None for under two bars.
/// Good: a long section well under 1 (a break is cut differently every
/// bar or two), though not at 0 (it is one groove).
pub fn sameness(x: &[f32], bar: f64) -> Option<f64> {
    bar_similarity(x, bar, 1..=2)
}

/// As [`sameness`], but at one fixed lag, without taking the better match.
/// A lag of zero is the self-correlation, even for a single bar.
pub fn similarity_at(x: &[f32], bar: f64, lag: usize) -> Option<f64> {
    bar_similarity(x, bar, lag..=lag)
}

fn bar_similarity(x: &[f32], bar: f64, lags: std::ops::RangeInclusive<usize>) -> Option<f64> {
    let levels = cells(x, bar / 32.0);
    let top = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let levels: Vec<f64> = levels.iter().map(|l| l.max(top - 40.0)).collect();
    let bars = levels.as_chunks::<32>().0;
    let skip = *lags.start();
    if bars.len() <= skip {
        return None;
    }
    let mut sum = 0.0;
    for (k, here) in bars.iter().enumerate().skip(skip) {
        let before = bars.get(k.saturating_sub(*lags.end())..=k - skip).unwrap_or(&[]);
        sum += (before.iter())
            .map(|b| correlation(here, b))
            .fold(-1.0, f64::max);
    }
    Some(sum / (bars.len() - skip) as f64)
}

/// How far the level of samples `from..to` of `x` falls over them: the
/// level of their last eighth less their first half's (dB). A tape braked
/// to a stop falls far; a sound held reads 0.
pub fn fall(x: &[f32], from: usize, to: usize) -> f64 {
    let len = to.saturating_sub(from);
    level(x, to.saturating_sub(len / 8), to) - level(x, from, from + len / 2)
}

/// How deep a gate of `cells` equal cells cuts samples `from..to` of `x`,
/// open where `mask` has a cell's bit (the first cell the lowest): the
/// level of the open cells less that of the shut ones (dB), each read
/// over its middle half (a gate's edges are ramps). None for a gate all
/// open or all shut: nothing to set against.
pub fn gate_depth(x: &[f32], from: usize, to: usize, cells: u8, mask: u32) -> Option<f64> {
    let (len, n) = (to.saturating_sub(from) as f64, f64::from(cells.max(1)));
    let (mut open, mut shut) = ((0.0f64, 0u32), (0.0f64, 0u32));
    for c in 0..cells {
        let edge = |part: f64| from + (len * (f64::from(c) + part) / n) as usize;
        let p = power(piece(x, edge(0.25), edge(0.75)));
        let is_open = (mask >> u32::from(c).min(31)) & 1 == 1;
        let side = if is_open { &mut open } else { &mut shut };
        side.0 += p;
        side.1 += 1;
    }
    (open.1 > 0 && shut.1 > 0)
        .then(|| db(open.0 / f64::from(open.1)) - db(shut.0 / f64::from(shut.1)))
}

/// Where each of `n` strokes over `len` samples starts, each stroke
/// `ratio` as long as the one before where given (a drill), evenly where
/// not: as the tape strikes them.
pub fn stroke_starts(n: u16, ratio: Option<f32>, len: usize) -> Vec<usize> {
    let r = f64::from(ratio.unwrap_or(1.0));
    (0..n)
        .map(|k| {
            let x = if r < 1.0 {
                (1.0 - r.powi(i32::from(k))) / (1.0 - r.powi(i32::from(n)))
            } else {
                f64::from(k) / f64::from(n.max(1))
            };
            (len as f64 * x).round() as usize
        })
        .collect()
}

/// How sharply `x` (at `rate`) rises at sample `at`: the level of the
/// 4 ms after a point less the level of the 4 ms before it (dB), the most
/// of the points within 2 ms of `at`. A stroke that lands there reads
/// many dB; a held sound, or silence, reads 0.
pub fn rise(x: &[f32], rate: f32, at: usize) -> f64 {
    let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
    let (wide, reach) = (ms(4.0), ms(2.0));
    (0..=2 * reach)
        .step_by(ms(0.25))
        .map(|k| {
            let t = (at + k).saturating_sub(reach);
            level(x, t, t + wide) - level(x, t.saturating_sub(wide), t)
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// How a deck's strokes are read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Seconds a level is read over, before a point and after it.
    pub window: f32,
    /// Seconds off its grid a stroke may be and have landed.
    pub within: f32,
}

impl Reading {
    /// A deck played as a record: a stroke is there within a few
    /// milliseconds.
    pub const RECORD: Reading = Reading {
        window: 0.004,
        within: 0.003,
    };
    /// A deck played in grains of 35 ms under a Hann window: a stroke
    /// comes up over half a grain, and its levels are read over as much.
    /// It lands no further off its grid than a record's does: a grain's
    /// lateness is lateness.
    pub const GRAINS: Reading = Reading {
        window: 0.0175,
        within: 0.003,
    };
}

/// Whether the lowering strikes a deck played in grains: the first grain
/// of each stroke open from its start (`Cloud::struck`, as `lower.rs` has
/// asked of every such deck since its tape was mended), so a stroke is
/// there at once, as on a record, and is read as one ([`Reading::RECORD`]).
/// Read over half a grain, a stroke that now has its attack reads soft:
/// the window, not the deck. Were a deck in grains lowered unstruck again,
/// this is what to turn off for it to be read with [`Reading::GRAINS`].
pub const GRAINS_STRUCK: bool = true;

/// The sharpest rise near a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    /// How long after the point it is (ms; before it, under 0).
    pub lag: f64,
    /// How far the level rises there (dB).
    pub size: f64,
}

/// The sharpest rise of `x` (at `rate`) within `reach` samples of sample
/// `at`: at each point the level of the `wide` samples after it less the
/// level of the `wide` before it; of equal rises the one nearest `at`.
/// Where it is and how large it is are two things: a stroke that is late
/// and a stroke that is soft are not the same fault.
pub fn onset(x: &[f32], rate: f32, at: usize, wide: usize, reach: usize) -> Onset {
    let wide = wide.max(1);
    let step = (wide / 16).max(1);
    let reach = reach / step * step;
    let mut best = (at, f64::NEG_INFINITY, usize::MAX);
    let mut t = at.saturating_sub(reach);
    while t <= at + reach {
        let size = level(x, t, t + wide) - level(x, t.saturating_sub(wide), t);
        let off = t.abs_diff(at);
        let same = (size - best.1).abs() <= 1e-9;
        if (size > best.1 && !same) || (same && off < best.2) {
            best = (t, size, off);
        }
        t += step;
    }
    Onset {
        lag: 1000.0 * (best.0 as f64 - at as f64) / f64::from(rate),
        size: best.1,
    }
}

/// A stroke is soft where the level rises this far (dB) at it and no
/// further than [`STROKE_RISE`].
pub const SOFT_RISE: f64 = 3.0;

/// What a reading makes of a stroke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// A rise of [`STROKE_RISE`] or more, on its grid.
    Landed,
    /// A rise on its grid, of [`SOFT_RISE`] to [`STROKE_RISE`]: there,
    /// without an attack.
    Soft,
    /// No rise on its grid.
    Missed,
}

/// A stroke as read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// The sample its grid puts it at.
    pub at: usize,
    /// The sharpest rise near it.
    pub onset: Onset,
    /// What that makes of it.
    pub landing: Landing,
    /// What the same reading makes of the point half a gap after it,
    /// where nothing is written: what chance alone finds.
    pub null: Landing,
    /// The sharpest rise near that point.
    pub between: Onset,
    /// Its gap from the stroke before it (ms).
    pub gap: f64,
}

impl Stroke {
    /// Whether it has landed where a stroke may be `within` ms off its
    /// grid (an eighth of its gap at the most), and whether the point
    /// half a gap on has: the first less the second, over many strokes,
    /// is a curve in `within` where one tolerance is a cliff.
    pub fn landed(&self, within: f64) -> (bool, bool) {
        let within = within.min(0.125 * self.gap);
        (
            landing(self.onset, within) == Landing::Landed,
            landing(self.between, within) == Landing::Landed,
        )
    }
}

fn landing(o: Onset, within: f64) -> Landing {
    if o.lag.abs() > within || o.size < SOFT_RISE {
        Landing::Missed
    } else if o.size < STROKE_RISE {
        Landing::Soft
    } else {
        Landing::Landed
    }
}

/// The strokes of `grid` (samples, in order; the first is where the move
/// begins and is not read) in `x` (at `rate`), read as `how` says, the
/// rise looked for `reach` samples either side. A stroke's gap is from
/// the one before it; its levels are read over no more than half its
/// gap, its rise looked for no further than half of it (so how late a
/// late stroke is can be said), and it has landed no further off than
/// an eighth of it (so the point half a gap on, read the same way, lands
/// on nothing the stroke landed on). A stroke under 2 ms after the one
/// before it is too fast to read and is left out.
pub fn read_strokes(
    x: &[f32],
    rate: f32,
    grid: &[usize],
    how: Reading,
    reach: usize,
) -> Vec<Stroke> {
    let frames = |s: f32| (s * rate) as usize;
    (grid.windows(2))
        .filter_map(|w| {
            let [before, at] = w else {
                return None;
            };
            let gap = at.saturating_sub(*before);
            if gap < frames(0.002) {
                return None;
            }
            let wide = frames(how.window).min(gap / 2).max(1);
            let reach = reach.min(gap / 2);
            let within = f64::from(how.within).min(0.125 * gap as f64 / f64::from(rate));
            let here = onset(x, rate, *at, wide, reach);
            let between = onset(x, rate, at + gap / 2, wide, reach);
            Some(Stroke {
                at: *at,
                onset: here,
                landing: landing(here, 1000.0 * within),
                null: landing(between, 1000.0 * within),
                between,
                gap: 1000.0 * gap as f64 / f64::from(rate),
            })
        })
        .collect()
}

/// Whether samples `from..to` of `x` (at `rate`) swell or are struck: its
/// loudness 3 ms at a time, the squares of its falls summed over the
/// squares of its rises (dB). A drum struck and ringing rises at once and
/// falls slowly: under 0. The same read backwards swells and stops short:
/// over 0, by exactly as much.
pub fn swell(x: &[f32], rate: f32, from: usize, to: usize) -> f64 {
    let block = ((0.003 * rate) as usize).max(1);
    let loud: Vec<f64> = (piece(x, from, to).chunks_exact(block))
        .map(|c| power(c).sqrt())
        .collect();
    let (mut rises, mut falls) = (0.0f64, 0.0f64);
    for w in loud.windows(2) {
        if let [a, b] = w {
            rises += (b - a).max(0.0).powi(2);
            falls += (a - b).max(0.0).powi(2);
        }
    }
    db(falls) - db(rises)
}

/// The least jump [`ticks`] reads: under it a click is under -50 dB.
pub const TICK_FLOOR: f32 = 0.003;

/// How far (dB) a tick stands over what bends around it. (At 6 dB a
/// drum's own attack is one: a snare's first bend stands 6 to 11 dB over
/// its ring.)
pub const TICK_OVER: f64 = 12.0;

/// A tick: a bend in the waveform that stands alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// The sample it is at.
    pub at: usize,
    /// How far it stands over what bends around it (dB): over the third
    /// largest other bend within 40 ms, bends within 2 ms of each other
    /// being one.
    pub over: f64,
    /// Its size: the bend itself (a step of 0.1 reads 0.1).
    pub size: f64,
}

/// The ticks of `x` (at `rate`): the places its waveform jumps. The bend
/// at a sample is how far it leaves the line of the two before it (its
/// second difference: a step of 0.1 bends 0.1, a sine of 1 kHz of that
/// size 0.002). A tick is a bend of [`TICK_FLOOR`] or more that is the
/// largest within 2 ms either side of itself (the first of equals) and
/// stands [`TICK_OVER`] dB over the third largest of the other bends
/// within 40 ms either side, where bends within 2 ms of a larger one
/// are one with it. So one or two other jumps near it do not hide it (a
/// kick's stroke beside an edit's click), but three do: the edge of a
/// wave that buzzes comes round again and again within 40 ms, and a
/// noise goes on bending. Nothing in it is on a grid of its own: the
/// same sound later reads the same ticks later.
///
/// A tick is not yet a click. The first bend of a drum's stroke can
/// stand alone too, and so can a flat top the master's clip leaves; the
/// report sets a deck's ticks against the ticks of the same deck with
/// its edits taken off before it calls one a click. And it is blind to a
/// jump under four times the bends around it: how small a jump it reads
/// in a given song is measured there, not promised here.
pub fn ticks(x: &[f32], rate: f32) -> Vec<Tick> {
    let guard = ((0.002 * rate) as usize).max(4);
    let far = 20 * guard;
    let bends: Vec<f32> = (x.windows(3))
        .map(|w| match w {
            [a, b, c] => (c - 2.0 * b + a).abs(),
            _ => 0.0,
        })
        .collect();
    // (Each 2 ms by its first largest bend: a tick is one of these, and
    // seven of them over a quarter of it are three bends apart at least:
    // too many for it to stand 12 dB over the third.)
    let tops: Vec<(usize, f32)> = (bends.chunks(guard).enumerate())
        .map(|(c, v)| {
            let mut top = (c * guard, 0.0f32);
            for (i, b) in v.iter().enumerate() {
                if *b > top.1 {
                    top = (c * guard + i, *b);
                }
            }
            top
        })
        .collect();
    let mut out: Vec<Tick> = Vec::new();
    for (c, (at, top)) in tops.iter().enumerate() {
        let (at, top) = (*at, *top);
        if top < TICK_FLOOR {
            continue;
        }
        let earlier = piece(&bends, at.saturating_sub(guard), at);
        let later = piece(&bends, at + 1, at + guard + 1);
        if earlier.iter().any(|b| *b >= top) || later.iter().any(|b| *b > top) {
            continue;
        }
        let loud = (c.saturating_sub(19)..c.saturating_sub(1))
            .chain(c + 2..c + 20)
            .filter(|k| tops.get(*k).is_some_and(|t| t.1 > 0.26 * top))
            .count();
        if loud >= 7 {
            continue;
        }
        let (low, high) = (at.saturating_sub(far), (at + far + 1).min(bends.len()));
        let mut picked: Vec<usize> = Vec::new();
        let mut third = 0.0f32;
        for _ in 0..3 {
            let best = (low..high)
                .filter(|i| i.abs_diff(at) > guard)
                .filter(|i| picked.iter().all(|p| p.abs_diff(*i) > guard))
                .filter_map(|i| bends.get(i).map(|b| (i, *b)))
                .fold(None, |m: Option<(usize, f32)>, x| match m {
                    Some(m) if m.1 >= x.1 => Some(m),
                    _ => Some(x),
                });
            match best {
                Some((i, b)) => {
                    picked.push(i);
                    third = b;
                }
                None => {
                    third = 0.0;
                    break;
                }
            }
        }
        let over = 2.0 * (db(f64::from(top)) - db(f64::from(third)));
        if over >= TICK_OVER {
            out.push(Tick {
                at: at + 2,
                over,
                size: f64::from(top),
            });
        }
    }
    out
}

/// The `ticks` that none of `others` is within `within` samples of: a
/// mix's ticks that are not its kick's strokes.
pub fn unmatched(ticks: &[Tick], others: &[Tick], within: usize) -> Vec<Tick> {
    (ticks.iter())
        .filter(|t| !others.iter().any(|o| o.at.abs_diff(t.at) <= within))
        .copied()
        .collect()
}

/// Under this level (dB) a cut is silent.
pub const SILENT: f64 = -60.0;

/// A stop is heard where its level falls this far (dB) or more.
pub const STOP_FALL: f64 = 6.0;

/// A gate is heard where its open cells stand this far (dB) over its shut.
pub const GATE_DEPTH: f64 = 12.0;

/// A stroke lands where the level rises this far (dB) at it.
pub const STROKE_RISE: f64 = 6.0;

/// A move's name, as the report counts it.
pub fn kind(g: Gesture) -> &'static str {
    match g {
        Gesture::Stutter { .. } => "stutter",
        Gesture::Roll { .. } => "roll",
        Gesture::Reverse => "reverse",
        Gesture::Stop => "stop",
        Gesture::Gate { .. } => "gate",
        Gesture::Cut => "cut",
        Gesture::Threes => "threes",
        Gesture::Loop => "loop",
        Gesture::Staircase => "staircase",
        Gesture::Repitch { .. } => "repitch",
        Gesture::Smear => "smear",
        Gesture::Crush => "crush",
        Gesture::Swap => "swap",
        Gesture::Barrage => "barrage",
    }
}

/// A published move, and what the sound says of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    /// Its [`kind`].
    pub what: &'static str,
    /// The bar it starts on.
    pub bar: f64,
    /// How many bars it lasts.
    pub bars: f64,
    /// The deck it was read on, where the score says which plays it.
    pub deck: Option<&'static str>,
    /// Whether that deck is played in grains.
    pub grains: bool,
    /// What was read of it, where it is a kind that is read: for a cut
    /// or a barrage the level inside it past its first 64th of a bar
    /// (dB), for a stop its [`fall`], for a gate its [`gate_depth`], for
    /// a reverse its [`swell`].
    pub reading: Option<f64>,
    /// For a cut or a barrage, the level of its second half (dB).
    pub also: Option<f64>,
    /// For a cut or a barrage, how far the level inside it is under the
    /// level just before it (dB; just before: as long as the move, an
    /// eighth of a bar at the least); none where nothing sounded just
    /// before it.
    pub drop: Option<f64>,
    /// For a cut, the level inside it of the deck that rests (dB), where
    /// the score says which: a cut is that deck's rest, and what else
    /// sounds in the mix through it is another part's.
    pub own: Option<f64>,
    /// For a stop or a gate, the same reading of the same deck over the
    /// same part of a bar one or two bars away, where no move is
    /// published: what a slice left alone reads.
    pub null: Option<f64>,
    /// For a move of strokes, each stroke after its first.
    pub strokes: Vec<Stroke>,
}

/// Whether the tape `deck` of `score` is played in grains.
pub fn in_grains<G: Group>(score: &Score<G>, deck: &str) -> bool {
    score.parts().iter().any(|(name, _, p)| {
        *name == deck
            && matches!(p, Part::Tape { tape, .. } if matches!(tape.fit, Fit::Hybrid { .. }))
    })
}

/// Whether a play's edit `e` is what makes the move `what`.
fn makes(what: Gesture, e: &Edit) -> bool {
    matches!(
        (what, e),
        (Gesture::Reverse, Edit::Reverse)
            | (Gesture::Stop, Edit::Brake(_))
            | (Gesture::Gate { .. }, Edit::Gate { .. })
            | (Gesture::Cut, Edit::Rest)
            | (
                Gesture::Stutter { .. } | Gesture::Roll { .. },
                Edit::Strike { .. }
            )
    )
}

/// Which of the tapes `names` of `score` plays the move `what` over bars
/// `from..to`: the first with a play there that is edited as the move
/// needs, or else the first with a play that starts where it does.
fn deck_of<G: Group>(
    score: &Score<G>,
    names: &[&str],
    what: Gesture,
    (from, to): (f64, f64),
) -> Option<&'static str> {
    let mut starts = None;
    for (name, _, p) in score.parts() {
        let Part::Tape { tape, .. } = p else {
            continue;
        };
        if !names.contains(name) {
            continue;
        }
        for c in &tape.phrases {
            let (at, step) = (c.at.to_f64(), c.step.to_f64());
            for play in &c.plays {
                let a = at + step * f64::from(play.step);
                let b = a + step * f64::from(play.steps.max(1));
                let inside = a < to - 1e-6 && b > from + 1e-6;
                if inside && play.edits.iter().any(|e| makes(what, e)) {
                    return Some(*name);
                }
                if (a - from).abs() < 1e-6 && starts.is_none() {
                    starts = Some(*name);
                }
            }
        }
    }
    starts
}

/// The frames (at `rate`) at which the tape `deck` of `score` strikes in
/// bars `from..to`: where each of its plays that begin there starts, and
/// each stroke of one that is struck again.
fn strikes<G: Group>(
    score: &Score<G>,
    deck: &str,
    (from, to): (f64, f64),
    rate: f32,
) -> Vec<usize> {
    let bpm = score.chart.bpm.get();
    let at = |bar: f64| frame(bar, bpm, rate);
    let mut out = Vec::new();
    for (name, _, p) in score.parts() {
        let Part::Tape { tape, .. } = p else {
            continue;
        };
        if *name != deck {
            continue;
        }
        for c in &tape.phrases {
            let (start, step) = (c.at.to_f64(), c.step.to_f64());
            for play in &c.plays {
                let a = start + step * f64::from(play.step);
                let b = a + step * f64::from(play.steps.max(1));
                if a < from - 1e-6 || a > to - 1e-6 {
                    continue;
                }
                let (n, ratio) = (play.edits.iter())
                    .find_map(|e| match e {
                        Edit::Strike { n, ratio, .. } => Some((*n, *ratio)),
                        _ => None,
                    })
                    .unwrap_or((1, None));
                let first = at(a);
                let strokes = stroke_starts(n, ratio, at(b).saturating_sub(first));
                out.extend(strokes.iter().map(|s| first + s));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// What a tick of a deck is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A drum's own stroke: the deck with its edits off ticks there too,
    /// and so does the take played straight, at that place in that slice.
    Drum,
    /// A drum's own stroke struck again by an edit: only the deck as the
    /// song plays it ticks there, at a place in its slice where the take
    /// played straight ticks.
    Again,
    /// A join the chop makes: the deck with its edits off ticks there
    /// too, but the take played straight does not tick at that place in
    /// that slice (two slices that do not follow on the reel, or a play
    /// reading on past its slice).
    Join,
    /// The head of a stroke struck again, where nothing else ticks and
    /// the take played straight does not tick at its slice's head: the
    /// drum's attack as the strike lets it be heard, or the edge the
    /// strike itself makes where it starts the tape mid-wave. The sound
    /// alone does not say which (a take played straight in grains comes
    /// in under its window and ticks nowhere).
    Head,
    /// An edit's click: nothing else ticks there, and it is at no
    /// stroke's head.
    Edit,
}

/// How many slices the take of `tape` is cut into.
pub fn slices(tape: &Tape) -> usize {
    ((tape.take.length.to_f64() / tape.grid.to_f64().max(1e-9)).round() as usize).max(1)
}

/// Where a tape is at frame `t` of the song (`bar` frames a bar): the
/// slice it plays and how many frames into it (as the take runs: a play
/// pitched up runs through its slice faster), by the step whose start is
/// within `near` frames after `t` where there is one (a join ticks a
/// moment before its step as often as after), else by the step `t` is
/// in. With `straight`, the slice is the step's own number (the take in
/// reel order); else it is the ground's, a play struck again counts from
/// its last stroke (and whether `t` is at the head of a stroke after the
/// first is said), and a play that is reversed, braked, gated or smeared
/// has no place that can be said (none).
fn place(
    tape: &Tape,
    bar: f64,
    t: usize,
    near: usize,
    straight: bool,
) -> Option<(usize, f64, bool)> {
    let frame = |x: f64| (x * bar).round() as usize;
    for c in &tape.phrases {
        let (at, step) = (c.at.to_f64(), c.step.to_f64().max(1e-9));
        let k = (((t + near) as f64 / bar - at) / step).floor();
        if k < 0.0 || k as usize >= c.ground.len() {
            continue;
        }
        let k = k as usize;
        let k = if frame(at + k as f64 * step) > t + near && k > 0 {
            k - 1
        } else {
            k
        };
        let start = frame(at + k as f64 * step);
        let offset = t as f64 - start as f64;
        if straight {
            return Some((k % slices(tape), offset, false));
        }
        let play = (c.plays.iter())
            .find(|p| (p.step as usize..(p.step + p.steps.max(1)) as usize).contains(&k));
        let Some(play) = play else {
            return Some((*c.ground.get(k)?, offset, false));
        };
        let mut speed = 1.0;
        let mut strike = None;
        for e in &play.edits {
            match e {
                Edit::Pitch(p) => speed = 2f64.powf(f64::from(*p) / 12.0),
                Edit::Strike { n, ratio, .. } => strike = Some((*n, *ratio)),
                Edit::Velocity(_) => {}
                Edit::Reverse | Edit::Brake(_) | Edit::Gate { .. } | Edit::Rest | Edit::Smear => {
                    return None;
                }
            }
        }
        let Some((n, ratio)) = strike else {
            return Some((*c.ground.get(k)?, offset * speed, false));
        };
        // (Struck again: from the stroke at or just after `t`, or the
        // last before it.)
        let first = frame(at + f64::from(play.step) * step);
        let end = frame(at + f64::from(play.step + play.steps.max(1)) * step);
        let stroke = (stroke_starts(n, ratio, end.saturating_sub(first)).iter())
            .map(|s| first + s)
            .rfind(|s| *s <= t + near)
            .unwrap_or(first);
        let slice = *c.ground.get(play.step as usize)?;
        let head = stroke != first && stroke.abs_diff(t) <= near;
        return Some((slice, (t as f64 - stroke as f64) * speed, head));
    }
    None
}

/// What each of `ticks` (the ticks of the deck `tape`, alone, as the song
/// plays it) is, set against `plain` (the ticks of the same deck with its
/// moves' edits taken off) and `straight` (the ticks of the same take
/// played in reel order on the same steps, with no chop and no pitch: a
/// drum ticks there, a join cannot, since each slice follows the one
/// before it on the reel). At `bpm` and `rate`; two ticks are one where
/// they are within 1.5 ms.
pub fn sources(
    tape: &Tape,
    bpm: f64,
    rate: f32,
    ticks: &[Tick],
    plain: &[Tick],
    straight: &[Tick],
) -> Vec<Source> {
    let bar = 240.0 / bpm * f64::from(rate);
    let near = (0.0015 * rate) as usize;
    let drums: Vec<(usize, f64)> = (straight.iter())
        .filter_map(|t| place(tape, bar, t.at, near, true))
        .map(|(slice, offset, _)| (slice, offset))
        .collect();
    (ticks.iter())
        .map(|t| {
            let in_plain = plain.iter().any(|p| p.at.abs_diff(t.at) <= near);
            let at = place(tape, bar, t.at, near, false);
            let drum = at.is_some_and(|(slice, offset, _)| {
                (drums.iter()).any(|(s, o)| *s == slice && (o - offset).abs() <= near as f64)
            });
            let head = at.is_some_and(|(_, _, head)| head);
            match (in_plain, drum, head) {
                (true, true, _) => Source::Drum,
                (true, false, _) => Source::Join,
                (false, true, _) => Source::Again,
                (false, false, true) => Source::Head,
                (false, false, false) => Source::Edit,
            }
        })
        .collect()
}

/// Every move `score` publishes on its lane, read in the sound: `mix` is
/// the song's mono sum, `decks` each of its break decks alone by its
/// part's name (mono; a move is the editor's, on one break's tape, and is
/// read on the deck the score says plays it: on the decks' sum where it
/// does not say, on the mix where there are no decks), all at `rate`.
/// Nothing is judged here; what is read is: of a cut, the mix's level
/// inside it, its second half's, its drop from just before, and the
/// level inside it of the deck that rests; of a
/// barrage, the same of the decks' sum; of a stop, its deck's [`fall`]
/// and the fall of the same part of a bar with no move in it; of a gate,
/// its [`gate_depth`] and the same gate laid over a bar with no move in
/// it; of a reverse, its [`swell`]; of a stutter, a roll, threes, a
/// staircase and a loop, each stroke after the first ([`read_strokes`],
/// as a record, which a deck in grains is read as too where its strokes
/// are struck ([`GRAINS_STRUCK`]), the rise looked for a 64th of a bar
/// either side), on the frames where its deck starts each
/// play in the span and each stroke of a play struck again, or, where
/// the score does not say, a stutter's and a roll's strokes evenly,
/// threes every three sixteenths and a staircase every eighth. The other
/// kinds are counted only.
pub fn claims<G: Group>(
    score: &Score<G>,
    mix: &[f32],
    decks: &[(&'static str, &[f32])],
    rate: f32,
) -> Vec<Claim> {
    let bpm = score.chart.bpm.get();
    let at = |bar: f64| frame(bar, bpm, rate);
    let end = score.chart.end.to_f64();
    let names: Vec<&str> = decks.iter().map(|d| d.0).collect();
    let mut sum = vec![0.0f32; decks.first().map_or(0, |d| d.1.len())];
    for (_, deck) in decks {
        for (s, d) in sum.iter_mut().zip(deck.iter()) {
            *s += d;
        }
    }
    let all: &[f32] = if decks.is_empty() { mix } else { &sum };
    let reach = at(1.0 / 64.0);
    // (The same part of a bar one or two bars away, where no move is.)
    let away = |from: f64, to: f64| -> Option<(usize, usize)> {
        let free = |f: f64, t: f64| {
            !score.moves().iter().any(|m| {
                m.span.from().to_f64() < t - 1e-6 && m.span.to().to_f64() > f + 1e-6
            })
        };
        [-1.0, 1.0, -2.0, 2.0]
            .iter()
            .map(|d| (from + d, to + d))
            .find(|(f, t)| *f >= 0.0 && *t <= end && free(*f, *t))
            .map(|(f, t)| (at(f), at(t)))
    };
    (score.moves().iter())
        .map(|m| {
            let (from, to) = (m.span.from().to_f64(), m.span.to().to_f64());
            let (a, b) = (at(from), at(to));
            let len = b.saturating_sub(a);
            let past = at(from + 1.0 / 64.0).min(b);
            let deck = deck_of(score, &names, m.what, (from, to));
            let grains = deck.is_some_and(|d| in_grains(score, d));
            let how = if grains && !GRAINS_STRUCK {
                Reading::GRAINS
            } else {
                Reading::RECORD
            };
            let heard = (decks.iter())
                .find(|d| Some(d.0) == deck)
                .map_or(all, |d| d.1);
            let before = |x: &[f32]| level(x, a.saturating_sub(len.max(at(0.125))), a);
            // (Where the strokes start: as its deck strikes them, or as
            // `written` from the span's start where the score does not
            // say.)
            let strokes = |written: Vec<usize>| -> Vec<Stroke> {
                let played = deck
                    .map(|d| strikes(score, d, (from, to), rate))
                    .unwrap_or_default();
                let grid: Vec<usize> = if played.len() > 1 {
                    played
                } else {
                    written.iter().map(|s| a + s).collect()
                };
                read_strokes(heard, rate, &grid, how, reach)
            };
            let every = |step: f64| -> Vec<usize> {
                (0u32..)
                    .map(|k| from + f64::from(k) * step)
                    .take_while(|x| *x < to - 1e-6)
                    .map(|x| at(x).saturating_sub(a))
                    .collect()
            };
            let mut out = Claim {
                what: kind(m.what),
                bar: from,
                bars: to - from,
                deck,
                grains,
                reading: None,
                also: None,
                drop: None,
                own: None,
                null: None,
                strokes: Vec::new(),
            };
            // (Its drop is from what sounded just before: from nothing
            // there is no drop to read.)
            let inside = |x: &[f32]| {
                let l = level(x, past, b);
                (
                    Some(l),
                    Some(level(x, a + len / 2, b)),
                    Some(before(x)).filter(|was| *was > SILENT).map(|was| was - l),
                )
            };
            match m.what {
                Gesture::Cut => {
                    (out.reading, out.also, out.drop) = inside(mix);
                    out.own = (decks.iter())
                        .find(|d| Some(d.0) == deck)
                        .map(|d| level(d.1, past, b));
                }
                Gesture::Barrage if !decks.is_empty() => {
                    (out.reading, out.also, out.drop) = inside(all);
                }
                Gesture::Stop => {
                    out.reading = Some(fall(heard, a, b));
                    out.null = away(from, to).map(|(x, y)| fall(heard, x, y));
                }
                Gesture::Gate { cells, mask } => {
                    out.reading = gate_depth(heard, a, b, cells, mask);
                    out.null =
                        away(from, to).and_then(|(x, y)| gate_depth(heard, x, y, cells, mask));
                }
                Gesture::Reverse => out.reading = Some(swell(heard, rate, a, b)),
                Gesture::Stutter { strokes: n } | Gesture::Roll { strokes: n } => {
                    out.strokes = strokes(stroke_starts(n, None, len));
                }
                Gesture::Threes => out.strokes = strokes(every(3.0 / 16.0)),
                Gesture::Staircase => out.strokes = strokes(every(1.0 / 8.0)),
                Gesture::Loop => out.strokes = strokes(Vec::new()),
                _ => {}
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f32 = 44_100.0;

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / R).sin())
            .collect()
    }

    /// Noise in -1..1, the same for the same `seed`.
    fn noise(n: usize, seed: u32) -> Vec<f32> {
        let mut s = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 8) as f32 / (1u32 << 23) as f32 - 1.0
            })
            .collect()
    }

    fn sum(a: &[f32], b: &[f32]) -> Vec<f32> {
        a.iter().zip(b).map(|(x, y)| x + y).collect()
    }

    fn scaled(a: &[f32], g: f32) -> Vec<f32> {
        a.iter().map(|x| g * x).collect()
    }

    /// A drum of a kind: noise struck at once and dying away over `n`.
    fn struck(n: usize, seed: u32) -> Vec<f32> {
        noise(n, seed)
            .iter()
            .enumerate()
            .map(|(i, x)| x * (-6.0 * i as f32 / n as f32).exp())
            .collect()
    }

    #[test]
    fn teach_band_keeps_what_is_inside_and_loses_what_is_not() {
        let n = 44_100;
        let inside = band(&sine(60.0, 0.5, n), R, Some(30.0), Some(120.0));
        let under = band(&sine(7.0, 0.5, n), R, Some(30.0), Some(120.0));
        let over = band(&sine(480.0, 0.5, n), R, Some(30.0), Some(120.0));
        let whole = db(0.125);
        // (The ends aside: a filter run both ways rings at both. An octave
        // inside each edge is half a decibel down for each.)
        let mid = |x: &[f32]| level(x, n / 4, 3 * n / 4);
        assert!((mid(&inside) - whole).abs() < 1.5, "{}", mid(&inside));
        assert!(mid(&under) < whole - 20.0, "{}", mid(&under));
        assert!(mid(&over) < whole - 20.0, "{}", mid(&over));
        // (Nothing asked, nothing done.)
        let plain = sine(60.0, 0.5, 1_000);
        assert_eq!(band(&plain, R, None, None), plain);
    }

    #[test]
    fn teach_crest_of_a_sine_is_three_decibels_and_of_a_square_none() {
        let s: Vec<f32> = sine(441.0, 0.5, 44_100)
            .iter()
            .flat_map(|x| [*x, *x])
            .collect();
        assert!((crest(&s) - 3.01).abs() < 0.05, "{}", crest(&s));
        let square: Vec<f32> = s.iter().map(|x| 0.5 * x.signum()).collect();
        assert!(crest(&square).abs() < 0.05, "{}", crest(&square));
    }

    #[test]
    fn teach_arrivals_are_the_hard_sections_after_quiet_ones() {
        use Weight::{Hard, Quiet, Ramp};
        // (The second drop arrives from the breakdown, not from its build.)
        let song = [Quiet, Hard, Hard, Quiet, Ramp, Hard];
        assert_eq!(arrivals(&song), vec![(1, 0, false), (5, 3, false)]);
        // (With nothing quiet before its ramps, a drop is set against the
        // first of them, and that is said.)
        assert_eq!(arrivals(&[Hard, Ramp, Ramp, Hard]), vec![(3, 1, true)]);
        assert_eq!(arrivals(&[Ramp, Hard]), vec![(1, 0, true)]);
        assert_eq!(arrivals(&[Hard, Hard, Quiet]), vec![]);
        assert!(hard("drop") && hard("finale") && !hard("breakdown") && !hard("build"));
        assert_eq!(weight("build"), Ramp);
        assert_eq!(weight("half time"), Quiet);
    }

    #[test]
    fn teach_one_sample_decides_a_crest_but_not_a_percentile_peak() {
        // (437 Hz: no whole number of samples a cycle.)
        let tone = sine(437.0, 0.25, 44_100);
        let stereo = |x: &[f32]| -> Vec<f32> { x.iter().flat_map(|v| [*v, *v]).collect() };
        let mut spiked = tone.clone();
        spiked[1_000] = 1.0;
        let (plain, hit) = (stereo(&tone), stereo(&spiked));
        assert!(crest(&hit) - crest(&plain) > 11.0);
        let moved = crest_at(&hit, 0.9999) - crest_at(&plain, 0.9999);
        assert!(moved.abs() < 0.1, "{moved}");
        // (At 1 it is the peak; half of a sine's samples lie under 0.707
        // of its top.)
        assert!((crest_at(&plain, 1.0) - crest(&plain)).abs() < 0.01);
        let half = peak_at(&tone, 0.5);
        assert!(
            (half / 0.25 - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
            "{half}"
        );
        assert_eq!(peak_at(&scaled(&tone, 0.0), 0.5), 0.0);
    }

    #[test]
    fn teach_k_level_is_the_loudness_of_a_steady_sound_and_counts_its_rests() {
        let tone: Vec<f32> = sine(1_000.0, 0.5, 4 * 44_100)
            .iter()
            .flat_map(|x| [*x, *x])
            .collect();
        let frames = tone.len() / 2;
        // (The filter's first moments aside.)
        let steady = k_level(&k_weighted(&tone, R), frames / 4, frames);
        let gated = f64::from(dsp::measure::loudness(&tone, R));
        assert!((steady - gated).abs() < 0.2, "{steady} {gated}");
        // (Half of it a rest: 3 dB less with no gate. The gate hears no
        // rest.)
        let mut rested = tone.clone();
        for v in rested.iter_mut().skip(tone.len() / 2) {
            *v = 0.0;
        }
        let half = k_level(&k_weighted(&rested, R), 0, frames);
        assert!((half - (steady - 3.01)).abs() < 0.2, "{half} {steady}");
        let gated = f64::from(dsp::measure::loudness(&rested, R));
        assert!((gated - steady).abs() < 0.5, "{gated} {steady}");
    }

    #[test]
    fn teach_fight_reads_opposite_tones_as_lost_and_tones_in_step_as_kept() {
        let n = 44_100;
        let kick = sine(60.0, 0.5, n);
        let against = scaled(&kick, -1.0);
        let quarter: Vec<f32> = (0..n)
            .map(|i| 0.5 * (std::f32::consts::TAU * 60.0 * i as f32 / R).cos())
            .collect();
        let lost = fight(&kick, &against, 4410);
        assert_eq!(lost.windows, 10);
        assert!(lost.median < -40.0 && lost.fights == 1.0, "{lost:?}");
        let kept = fight(&kick, &kick, 4410);
        assert!(
            (kept.median - 3.01).abs() < 0.05 && kept.fights == 0.0,
            "{kept:?}"
        );
        let apart = fight(&kick, &quarter, 4410);
        assert!(apart.median.abs() < 0.1 && apart.fights == 0.0, "{apart:?}");
        // (More against it, more lost.)
        let half = fight(&kick, &scaled(&kick, -0.5), 4410);
        assert!(
            lost.median < half.median && half.median < apart.median,
            "{half:?}"
        );
        // (Where one of them is silent there is nothing to fight.)
        assert_eq!(fight(&kick, &scaled(&kick, 0.0), 4410).windows, 0);
    }

    #[test]
    fn teach_a_pair_is_read_over_every_window_given() {
        let n = 44_100;
        let kick = sine(60.0, 0.5, n);
        let windows: Vec<(usize, usize)> = (0..10).map(|k| (4410 * k, 4410 * (k + 1))).collect();
        // (Alike and in step: twice the wave, 6 dB over either.)
        let in_step = pair_levels(&kick, &kick, &windows);
        assert!(in_step.iter().all(|x| (x - 6.02).abs() < 0.05), "{in_step:?}");
        // (Against each other: nothing left.)
        let against = pair_levels(&kick, &scaled(&kick, -1.0), &windows);
        assert!(against.iter().all(|x| *x < -40.0), "{against:?}");
        // (A sub ducked 20 dB under is still read, where `fight` passes
        // over it: against the kick it takes a little off, in step it
        // adds a little.)
        let ducked = pair_levels(&kick, &scaled(&kick, -0.1), &windows);
        assert_eq!(ducked.len(), 10);
        assert!(ducked.iter().all(|x| (-1.5..0.0).contains(x)), "{ducked:?}");
        assert_eq!(fight(&kick, &scaled(&kick, -0.1), 4410).windows, 0);
        // (No sub at all: the kick is all there is.)
        let alone = pair_levels(&kick, &scaled(&kick, 0.0), &windows);
        assert!(alone.iter().all(|x| x.abs() < 1e-6), "{alone:?}");
    }

    #[test]
    fn teach_steadiness_is_nothing_for_a_held_note_and_the_spread_of_beats() {
        let beat = 4410;
        let held = sine(60.0, 0.5, 8 * beat);
        assert!(unsteady(&held, &held, beat) < 0.01);
        // (Beats 6 dB apart, turn about: a spread of 3 dB.)
        let uneven: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| {
                if (i / beat).is_multiple_of(2) {
                    *x
                } else {
                    0.5 * x
                }
            })
            .collect();
        assert!((unsteady(&uneven, &uneven, beat) - 3.01).abs() < 0.05);
        // (A beat of rest is a rest.)
        let rested: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| if i / beat == 3 { 0.0 } else { *x })
            .collect();
        assert!(unsteady(&rested, &rested, beat) < 0.01);
        // (A beat whose lows alone are gone is no rest: the low end fell
        // out of it.)
        assert!(unsteady(&rested, &held, beat) > 5.0);
        // (Read with nothing but the lows, the same beat is a rest.)
        assert!(steadiness(&rested, beat) < 0.01);
        assert!((steadiness(&uneven, beat) - unsteady(&uneven, &uneven, beat)).abs() < 1e-9);
    }

    #[test]
    fn teach_harsh_is_the_share_of_the_top() {
        let n = 44_100;
        let low = sine(200.0, 0.5, n);
        let dull = harsh(&low, R, PINK_TOP);
        assert!(
            dull.frames > 10 && dull.over == 0.0 && dull.median < -40.0,
            "{dull:?}"
        );
        // (As much again at 5 kHz: half of it is in the top.)
        let bright = harsh(&sum(&low, &sine(5_000.0, 0.5, n)), R, PINK_TOP);
        assert!(
            bright.over == 1.0 && (bright.median + 3.01).abs() < 0.2,
            "{bright:?}"
        );
        // (More top, more harsh: never less.)
        let mut last = dull.median;
        for amp in [0.01, 0.05, 0.2, 0.5] {
            let h = harsh(&sum(&low, &sine(5_000.0, amp, n)), R, PINK_TOP);
            assert!(h.median > last, "{amp}: {h:?}");
            last = h.median;
        }
        // (A top outside 3 to 8 kHz is not this top.)
        let air = harsh(&sum(&low, &sine(12_000.0, 0.5, n)), R, PINK_TOP);
        assert!(air.over == 0.0, "{air:?}");
        // (More sub under the same top: a smaller share of the frame, the
        // same top.)
        let top = sine(5_000.0, 0.1, n);
        let thin = harsh(&sum(&low, &top), R, PINK_TOP);
        let thick = harsh(&sum(&sum(&low, &sine(60.0, 0.9, n)), &top), R, PINK_TOP);
        assert!(thick.median < thin.median - 3.0, "{thick:?} {thin:?}");
        assert!((thick.level - thin.level).abs() < 0.1, "{thick:?} {thin:?}");
        assert!((thin.level - db(0.005)).abs() < 0.5, "{thin:?}");
        assert_eq!(harsh(&scaled(&low, 0.0), R, PINK_TOP).frames, 0);
    }

    #[test]
    fn teach_a_section_is_no_way_from_itself_and_far_from_noise() {
        let n = 44_100;
        let tone = sum(&sine(110.0, 0.4, n), &sine(880.0, 0.1, n));
        let hiss = noise(n, 1);
        let (a, b) = (shape(&tone, R), shape(&hiss, R));
        assert_eq!(a.len(), SHAPE_BANDS);
        assert!(apart(&a, &a) == 0.0);
        assert!(apart(&a, &b) > 6.0, "{}", apart(&a, &b));
        assert!((apart(&a, &b) - apart(&b, &a)).abs() < 1e-9);
        // (A shape is not a level.)
        let quiet = shape(&scaled(&tone, 0.1), R);
        assert!(apart(&a, &quiet) < 0.01, "{}", apart(&a, &quiet));
        // (Two noises are nearer each other than either is to the tone.)
        let other = shape(&noise(n, 2), R);
        assert!(apart(&b, &other) < 0.2 * apart(&a, &b));
    }

    /// Four bars of `six` samples a sixteenth, struck on the sixteenths
    /// `places` of every bar.
    fn bars_struck(six: usize, places: &[usize]) -> Vec<f32> {
        (0..64)
            .flat_map(|k| {
                if places.contains(&(k % 16)) {
                    struck(six, 3)
                } else {
                    vec![0.0; six]
                }
            })
            .collect()
    }

    #[test]
    fn teach_onsets_fall_where_the_strokes_do() {
        let six = 2_000;
        let beats = onsets(&bars_struck(six, &[0, 4, 8, 12]), six as f64);
        for (place, p) in beats.iter().enumerate() {
            let want = if place.is_multiple_of(4) { 1.0 } else { 0.0 };
            assert_eq!(*p, want, "sixteenth {place}");
        }
        let offs = onsets(&bars_struck(six, &[2, 6, 10, 14]), six as f64);
        assert_eq!(pattern_apart(&beats, &beats), 0.0);
        assert!((pattern_apart(&beats, &offs) - 0.5).abs() < 1e-9);
        // (Quieter, the same pattern.)
        let quiet = onsets(&scaled(&bars_struck(six, &[0, 4, 8, 12]), 0.1), six as f64);
        assert_eq!(pattern_apart(&beats, &quiet), 0.0);
    }

    #[test]
    fn teach_sameness_is_whole_for_a_bar_round_and_round() {
        let cell = 500;
        // (A bar of thirty-seconds, each at a level of its own.)
        let bar = |seed: u32| -> Vec<f32> {
            let amps = noise(32, seed);
            let tone = sine(1_000.0, 1.0, cell);
            amps.iter()
                .flat_map(|a| scaled(&tone, 0.05 + 0.4 * a.abs()))
                .collect()
        };
        let round: Vec<f32> = (0..6).flat_map(|_| bar(1)).collect();
        let same = sameness(&round, 32.0 * cell as f64);
        assert!(same.is_some_and(|s| s > 0.999), "{same:?}");
        let fresh: Vec<f32> = (0..12).flat_map(bar).collect();
        let other = sameness(&fresh, 32.0 * cell as f64);
        assert!(other.is_some_and(|s| s < 0.7), "{other:?}");
        assert_eq!(sameness(&bar(1), 32.0 * cell as f64), None);
    }

    #[test]
    fn teach_fall_and_gate_read_what_a_stop_and_a_gate_do() {
        let n = 16_000;
        let held = sine(1_000.0, 0.5, n);
        assert!(fall(&held, 0, n).abs() < 0.1);
        let braked: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| x * (1.0 - i as f32 / n as f32).powi(3))
            .collect();
        assert!(fall(&braked, 0, n) < -STOP_FALL, "{}", fall(&braked, 0, n));
        // (A stop that has not begun by its last eighth is no stop.)
        let late: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| if i < n - 100 { *x } else { 0.0 })
            .collect();
        assert!(fall(&late, 0, n) > -STOP_FALL, "{}", fall(&late, 0, n));
        // (A gate of eight cells, open on the even ones.)
        let mask: u32 = 0b0101_0101;
        let gated: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| {
                if (i / 2_000).is_multiple_of(2) {
                    *x
                } else {
                    0.0
                }
            })
            .collect();
        assert!(gate_depth(&gated, 0, n, 8, mask).is_some_and(|d| d > 60.0));
        assert!(gate_depth(&held, 0, n, 8, mask).is_some_and(|d| d.abs() < 0.5));
        // (The same gate a cell late is the gate turned over.)
        assert!(gate_depth(&gated, 0, n, 8, mask << 1).is_some_and(|d| d < -60.0));
        assert_eq!(gate_depth(&gated, 0, n, 8, 0xFF), None);
        assert_eq!(gate_depth(&gated, 0, n, 8, 0), None);
    }

    #[test]
    fn teach_strokes_start_where_the_tape_strikes_them() {
        assert_eq!(stroke_starts(4, None, 1_000), vec![0, 250, 500, 750]);
        let drill = stroke_starts(6, Some(0.8), 10_000);
        assert_eq!(drill.first(), Some(&0));
        let gaps: Vec<usize> = drill.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.windows(2).all(|g| g[1] < g[0]), "{gaps:?}");
        assert!(drill.iter().all(|s| *s < 10_000));
        // (Each stroke four fifths of the one before, to the frame.)
        for g in gaps.windows(2) {
            assert!((g[1] as f64 / g[0] as f64 - 0.8).abs() < 0.01, "{gaps:?}");
        }
    }

    #[test]
    fn teach_rise_is_at_a_stroke_and_nowhere_else() {
        let mut x = vec![0.0; 8_000];
        x.extend(struck(8_000, 5));
        assert!(rise(&x, R, 8_000) > 20.0, "{}", rise(&x, R, 8_000));
        // (A 32nd of a bar away it has not landed.)
        assert!(rise(&x, R, 8_000 + 1_900) < STROKE_RISE);
        assert!(rise(&x, R, 4_000) < STROKE_RISE);
        let held = sine(1_000.0, 0.5, 16_000);
        assert!(rise(&held, R, 8_000).abs() < 1.0);
    }

    #[test]
    fn teach_swell_turns_over_with_the_tape() {
        let block = (0.003 * R) as usize;
        let drums: Vec<f32> = (0..4).flat_map(|k| struck(20 * block, k)).collect();
        let n = drums.len();
        let forwards = swell(&drums, R, 0, n);
        let backwards: Vec<f32> = drums.iter().rev().copied().collect();
        let back = swell(&backwards, R, 0, n);
        assert!(forwards < -3.0, "{forwards}");
        assert!((forwards + back).abs() < 1e-6, "{forwards} {back}");
        assert_eq!(swell(&drums, R, 0, 0), 0.0);
    }

    #[test]
    fn teach_ticks_count_the_jumps_planted_and_no_others() {
        let n = 44_100;
        // (220.5 Hz: 200 samples a cycle.)
        let clean = sine(220.5, 0.5, n);
        assert_eq!(ticks(&clean, R), vec![]);
        // (A jump: the wave thrown a quarter of a cycle on, for a while.)
        let at = [10_000usize, 20_000, 30_000];
        let mut cut = clean.clone();
        for a in at {
            for (i, v) in cut.iter_mut().enumerate().skip(a).take(1_000) {
                *v = 0.5 * (std::f32::consts::TAU * (i as f32 / 200.0 + 0.25)).sin();
            }
        }
        let found = ticks(&cut, R);
        // (Each stretch thrown on begins with a jump and ends with one.)
        assert_eq!(found.len(), 6, "{found:?}");
        for (t, a) in found.iter().step_by(2).zip(at) {
            assert!(
                t.at.abs_diff(a) <= 2 && t.size > 0.4 && t.over > 30.0,
                "{t:?}"
            );
        }
        // (A jump beside two others is still a jump; among many it is the
        // edge of a wave.)
        let mut few = clean.clone();
        for a in [20_000usize, 20_400, 20_800] {
            for v in few.iter_mut().skip(a) {
                *v += 0.2;
            }
        }
        assert_eq!(ticks(&few, R).len(), 3);
        let mut many = clean.clone();
        for a in (20_000usize..23_000).step_by(300) {
            for v in many.iter_mut().skip(a) {
                *v += 0.02;
            }
        }
        assert_eq!(ticks(&many, R), vec![]);
        // (The same jumps in a quieter song are the same jumps.)
        assert_eq!(ticks(&scaled(&cut, 0.5), R).len(), 6);
        // (One planted, one counted.)
        let mut one = clean.clone();
        for v in one.iter_mut().skip(22_050) {
            *v += 0.3;
        }
        assert_eq!(ticks(&one, R).len(), 1);
    }

    #[test]
    fn teach_a_buzzing_wave_and_a_jump_under_a_hiss_are_no_ticks() {
        // (A saw of 80 Hz: its edge comes round every 12.5 ms.)
        let saw: Vec<f32> = (0..44_100)
            .map(|i| 0.1 * ((i as f32 * 80.0 / R).fract() - 0.5))
            .collect();
        assert_eq!(ticks(&saw, R), vec![]);
        // (A jump under the hiss around it is not heard, and not read.)
        let mut hiss = scaled(&noise(44_100, 7), 0.3);
        for v in hiss.iter_mut().skip(22_050) {
            *v += 0.05;
        }
        assert_eq!(ticks(&hiss, R), vec![]);
        // (But a jump over the saw's own edges is one.)
        let mut cut = saw.clone();
        for v in cut.iter_mut().skip(22_187) {
            *v += 0.5;
        }
        assert_eq!(ticks(&cut, R).len(), 1);
    }

    #[test]
    fn teach_the_same_sound_later_reads_the_same_ticks_later() {
        // (Silence, then a hiss with drums in it and jumps of several
        // sizes among them.)
        let mut x = vec![0.0; 2_000];
        x.extend(scaled(&noise(60_000, 11), 0.02));
        for k in 0..6usize {
            let drum = struck(5_000, k as u32);
            for (v, d) in x.iter_mut().skip(5_000 + 9_000 * k).zip(drum) {
                *v += 0.3 * d;
            }
        }
        for (k, size) in [0.05f32, 0.1, 0.2, 0.4, 0.8].iter().enumerate() {
            for v in x.iter_mut().skip(11_500 + 9_037 * k) {
                *v += size;
            }
        }
        let found = ticks(&x, R);
        assert!(found.len() >= 2, "{found:?}");
        for late in [1usize, 22, 45, 88, 131] {
            let mut y = vec![0.0; late];
            y.extend(&x);
            let moved: Vec<(usize, f64)> = (ticks(&y, R).iter())
                .map(|t| (t.at - late, t.size))
                .collect();
            let was: Vec<(usize, f64)> = found.iter().map(|t| (t.at, t.size)).collect();
            assert_eq!(moved, was, "{late} frames late");
        }
    }

    /// A deck of a kind: `n` drums `gap` samples apart, the first at
    /// `gap`, each dying away into the next.
    fn deck(n: usize, gap: usize) -> Vec<f32> {
        let mut x = vec![0.0; gap];
        for k in 0..n {
            x.extend(struck(gap, k as u32));
        }
        x
    }

    #[test]
    fn teach_a_stroke_on_its_grid_is_found_and_one_half_a_gap_off_is_not() {
        let gap = 4_000;
        let x = deck(8, gap);
        let grid: Vec<usize> = (1..=8).map(|k| k * gap).collect();
        let on = read_strokes(&x, R, &grid, Reading::RECORD, 900);
        assert_eq!(on.len(), 7);
        for s in &on {
            assert_eq!(
                (s.landing, s.null),
                (Landing::Landed, Landing::Missed),
                "{s:?}"
            );
            assert!(s.onset.lag.abs() < 1.0 && s.onset.size > 10.0, "{s:?}");
        }
        // (The same strokes half a gap off the grid: none lands, and the
        // reading of the points between finds them.)
        let off: Vec<usize> = grid.iter().map(|g| g + gap / 2).collect();
        let missed = read_strokes(&x, R, &off, Reading::RECORD, 900);
        assert!(
            missed.iter().all(|s| s.landing == Landing::Missed),
            "{missed:?}"
        );
        assert!(missed.iter().take(6).all(|s| s.null == Landing::Landed));
        // (2 ms late is on the grid of a deck played as a record; 4 ms
        // late is not.)
        for (late, want) in [(88usize, Landing::Landed), (176, Landing::Missed)] {
            let early: Vec<usize> = grid.iter().map(|g| g - late).collect();
            let read = read_strokes(&x, R, &early, Reading::RECORD, 900);
            assert!(read.iter().all(|s| s.landing == want), "{late}: {read:?}");
        }
        // (7 ms late: not landed, and said to be 7 ms late and loud, not
        // absent.)
        let early: Vec<usize> = grid.iter().map(|g| g - 309).collect();
        for s in read_strokes(&x, R, &early, Reading::RECORD, 900) {
            assert_eq!(s.landing, Landing::Missed);
            assert!(
                (s.onset.lag - 7.0).abs() < 0.5 && s.onset.size > 10.0,
                "{s:?}"
            );
        }
        // (Read as a deck in grains is read, its levels over half a
        // grain, 7 ms late is 7 ms late all the same; and a stroke is on
        // its grid at 12 ms of leave where it is not at 3.)
        for s in read_strokes(&x, R, &early, Reading::GRAINS, 900) {
            assert_eq!(s.landing, Landing::Missed);
            assert!((s.onset.lag - 7.0).abs() < 1.5, "{s:?}");
            assert_eq!(s.landed(3.0), (false, false));
            assert_eq!(s.landed(12.0), (true, false));
        }
        // (More leave, never fewer landed.)
        for s in &on {
            assert_eq!(s.landed(3.0), (true, false));
            assert_eq!(s.landed(6.0), (true, false));
            assert_eq!(s.landed(12.0), (true, false));
        }
        // (Strokes faster than can be read are left out, not missed.)
        let fast: Vec<usize> = (0..10).map(|k| gap + 40 * k).collect();
        assert_eq!(read_strokes(&x, R, &fast, Reading::RECORD, 900), vec![]);
    }

    #[test]
    fn teach_a_stroke_without_an_attack_is_soft_not_absent() {
        // (A hiss that steps up 5 dB at each stroke and sinks back to the
        // next.)
        let gap = 4_000;
        let x: Vec<f32> = (noise(9 * gap, 3).iter().enumerate())
            .map(|(i, v)| {
                let since = (i % gap) as f32 / gap as f32;
                0.2 * v * 10f32.powf(5.0 * (1.0 - since) / 20.0)
            })
            .collect();
        let grid: Vec<usize> = (1..=8).map(|k| k * gap).collect();
        let wide = Reading {
            window: 0.0175,
            within: 0.012,
        };
        let read = read_strokes(&x, R, &grid, wide, 900);
        assert_eq!(read.len(), 7);
        assert!(
            read.iter().all(|s| s.landing == Landing::Soft),
            "{read:?}"
        );
        assert!(read.iter().all(|s| s.null == Landing::Missed), "{read:?}");
    }

    #[test]
    fn teach_unmatched_ticks_are_those_no_other_is_near() {
        let t = |at| Tick {
            at,
            over: 20.0,
            size: 0.1,
        };
        let mix = [t(100), t(5_000), t(9_000)];
        let kick = [t(130), t(9_500)];
        assert_eq!(unmatched(&mix, &kick, 66), vec![t(5_000), t(9_000)]);
        assert_eq!(unmatched(&mix, &[], 66), mix.to_vec());
        assert_eq!(unmatched(&mix, &mix, 0), vec![]);
    }

    #[test]
    fn teach_a_tick_is_a_drum_a_join_or_an_edit_by_where_the_take_ticks() {
        use crate::score::{Bpm, Chain, Cuts, Play, Take};
        use crate::time::Q;
        // (150 bpm: 4410 frames a sixteenth. A take of a bar in sixteen
        // slices; a phrase of eight steps, its fifth and sixth one play of
        // slice 7 struck twice.)
        let six = 4_410;
        let tape = Tape {
            take: Take {
                bpm: Bpm::whole(150).unwrap(),
                players: Vec::new(),
                chain: Chain {
                    room: -20.0,
                    decay: 0.3,
                    size: 0.5,
                    threshold: 0.0,
                    ratio: 1.0,
                    makeup: 0.0,
                    drive: 0.0,
                    wear: 0.0,
                    tone: 16_000.0,
                },
                length: Q::BAR,
                tail: Q::ZERO,
                marks: Vec::new(),
            },
            grid: Q::sixteenths(1),
            phrases: vec![Cuts {
                at: Q::ZERO,
                step: Q::sixteenths(1),
                ground: vec![0, 1, 2, 3, 7, 7, 2, 3],
                plays: vec![Play {
                    step: 4,
                    steps: 2,
                    edits: vec![Edit::Strike {
                        n: 2,
                        ratio: None,
                        fall: 0.0,
                    }],
                }],
            }],
            fit: Fit::Record,
            inside: false,
        };
        assert_eq!(slices(&tape), 16);
        let t = |at| Tick {
            at,
            over: 20.0,
            size: 0.1,
        };
        // (The take in reel order ticks where its drums are: at the start
        // of slices 0 and 7, and 100 frames into slice 2.)
        let straight = [t(0), t(2 * six + 100), t(7 * six)];
        // (With its edits off the deck plays slice 7 once, at step 4.)
        let plain = [t(0), t(2 * six + 100), t(3 * six - 20), t(4 * six), t(6 * six + 100)];
        let deck = [
            t(0),
            t(2 * six + 100),
            t(3 * six - 20),
            t(4 * six),
            t(5 * six),
            t(5 * six + 900),
            t(6 * six + 100),
        ];
        let read = sources(&tape, 150.0, R, &deck, &plain, &straight);
        use Source::{Again, Drum, Edit as Click, Head, Join};
        // (A drum at its slice's start; a drum inside its slice; a tick
        // just before step 3, where slice 3 does not tick on the reel: a
        // join; slice 7's drum where the play starts; the same drum where
        // it is struck again; a tick inside the second stroke that the
        // take has nowhere in slice 7: an edit's; slice 2's drum again
        // where the chop plays it a second time.)
        assert_eq!(read, vec![Drum, Drum, Join, Drum, Again, Click, Drum]);
        // (With no take played straight to set them against, nothing is
        // known to be a drum; the second stroke's head is then a head, a
        // drum's attack or the strike's own edge.)
        let blind = sources(&tape, 150.0, R, &deck, &plain, &[]);
        assert_eq!(blind, vec![Join, Join, Join, Join, Head, Click, Join]);
    }

    #[test]
    fn teach_quantile_stays_inside_what_it_is_given() {
        let v = [3.0, 1.0, 2.0, 5.0, 4.0];
        assert_eq!(quantile(&v, 0.0), 1.0);
        assert_eq!(quantile(&v, 0.5), 3.0);
        assert_eq!(quantile(&v, 1.0), 5.0);
        assert_eq!(quantile(&[], 0.5), 0.0);
        assert_eq!(mono(&[1.0, 0.0, 0.5, 0.5]), vec![0.5, 0.5]);
    }
}
