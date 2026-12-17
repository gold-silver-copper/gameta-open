//! Measuring sound: how loud it is (power, RMS, peak, true peak, decibels), where its
//! energy sits (an FFT, short spectra, the power in frequency bands, how
//! much of it is in a few partials) and
//! how its level moves (short-window levels, the steepest step, how long a
//! change takes to be heard). For tests, reports and tools: these read
//! whole buffers and may allocate, unlike the blocks.

use crate::part::Part as _;

/// The least power [`db`] reads: what silence measures, -120 dB.
pub const FLOOR: f32 = 1e-12;

/// The least level [`levels`] reads, dB: silence counts as this.
pub const SILENCE: f32 = -70.0;

/// Seconds a level is read over in [`onset`] (EBU's momentary window).
pub const MOMENT: f32 = 0.4;

/// The mean square of `x` (summed in double precision); 0 for nothing.
pub fn power(x: &[f32]) -> f32 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64) as f32
}

/// The root mean square of `x`.
pub fn rms(x: &[f32]) -> f32 {
    power(x).sqrt()
}

/// The true peak of `stereo` (interleaved): the largest magnitude either
/// side reaches on or between its samples, as [`crate::TruePeak`] reads it
/// (four points a sample and the crests between them, ITU-R BS.1770's
/// way with a longer filter). Never under [`peak`]; a file whose true peak
/// is over 1 clips in the converter that plays it, though no sample of it
/// does. `stereo` is read as a file is played: with silence before its
/// first sample and after its last, so a sound that begins or ends at
/// once has that step read too. Between samples it may read as much as
/// 0.23 dB low up to 0.45 of the rate, and lower above.
pub fn true_peak(stereo: &[f32]) -> f32 {
    let (on, between) = read(stereo);
    on.max(between)
}

/// The highest the true peak of `stereo` may be: what whoever holds a
/// sound under a ceiling compares with it. [`true_peak`], with what lies
/// between the samples taken 0.3 dB higher than it reads, as
/// [`crate::Limiter`] takes it, since it may read that low. That is so
/// for sound up to 0.45 of the rate (19.8 kHz at 44.1 kHz), and that is
/// all: what a sound has above it is read lower than this allows for (a
/// burst made to hide between the samples can pass 2 dB over).
pub fn true_peak_at_most(stereo: &[f32]) -> f32 {
    let (on, between) = read(stereo);
    on.max(between / crate::truepeak::SHORT)
}

/// The largest sample of `stereo` and the largest reading between its
/// samples, read as a file is played ([`true_peak`]).
fn read(stereo: &[f32]) -> (f32, f32) {
    let mut sides = [crate::TruePeak::default(), crate::TruePeak::default()];
    let frames = stereo.as_chunks::<2>().0;
    // (Silence after the end, until the last sample has been read from
    // both sides of it.)
    let after = [[0.0; 2]; 2 * crate::truepeak::REACH + 1];
    let mut between = 0.0f32;
    for frame in frames.iter().chain(&after) {
        for (side, x) in sides.iter_mut().zip(frame) {
            between = between.max(side.read(*x));
        }
    }
    (peak(stereo), between)
}

/// The largest magnitude in `x`.
pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// A power (or a ratio of powers) in decibels, [`FLOOR`] at the least.
pub fn db(power: f32) -> f32 {
    10.0 * power.max(FLOOR).log10()
}

/// An amplitude (or a ratio of amplitudes) in decibels: [`db`] of its square.
pub fn amp_db(amplitude: f32) -> f32 {
    db(amplitude * amplitude)
}

/// The level of `x` in decibels: [`db`] of its [`power`].
pub fn level(x: &[f32]) -> f32 {
    db(power(x))
}

/// The discrete Fourier transform of `re` + i `im`, in place (radix 2).
/// Only the longest power-of-two start of the two is transformed.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len().min(im.len());
    let n = if n == 0 { 0 } else { 1 << n.ilog2() };
    let (Some(re), Some(im)) = (re.get_mut(..n), im.get_mut(..n)) else {
        return;
    };
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    // e^(-2πik/n) for k below n/2: a stage of `len` takes every (n/len)th.
    let turns: Vec<(f32, f32)> = (0..n / 2)
        .map(|k| {
            let (sin, cos) = (-std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
            (cos as f32, sin as f32)
        })
        .collect();
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        for (cr, ci) in re.chunks_exact_mut(len).zip(im.chunks_exact_mut(len)) {
            let (ar, br) = cr.split_at_mut(half);
            let (ai, bi) = ci.split_at_mut(half);
            let butterflies = ar.iter_mut().zip(br).zip(ai).zip(bi);
            for ((((xr, yr), xi), yi), (wr, wi)) in butterflies.zip(turns.iter().step_by(n / len)) {
                let (tr, ti) = (*yr * wr - *yi * wi, *yr * wi + *yi * wr);
                (*yr, *yi) = (*xr - tr, *xi - ti);
                *xr += tr;
                *xi += ti;
            }
        }
        len *= 2;
    }
}

/// A Hann window of `n` points (periodic: it starts at 0 and peaks at `n / 2`).
pub fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n.max(1) as f32).cos())
        .collect()
}

/// The power spectrum of `mono` a frame at a time: every whole frame of
/// `frame` samples (rounded up to a power of two), `hop` apart, through a
/// [`hann`] window, its bins' powers |X|² given to `each`. Bin `k` is at
/// `k * rate / frame` Hz; there are `frame / 2` of them, 0 Hz up to under
/// half the rate. A frame longer than `mono` (or past the largest power of
/// two) reads nothing.
pub fn spectra(mono: &[f32], frame: usize, hop: usize, mut each: impl FnMut(&[f32])) {
    let Some(frame) = whole(mono, frame) else {
        return;
    };
    let window = hann(frame);
    let (mut re, mut im) = (vec![0.0f32; frame], vec![0.0f32; frame]);
    let mut bins = vec![0.0f32; frame / 2];
    for chunk in mono.windows(frame).step_by(hop.max(1)) {
        for (((x, y), s), w) in re.iter_mut().zip(&mut im).zip(chunk).zip(&window) {
            *x = s * w;
            *y = 0.0;
        }
        fft(&mut re, &mut im);
        for (p, (x, y)) in bins.iter_mut().zip(re.iter().zip(&im)) {
            *p = x * x + y * y;
        }
        each(&bins);
    }
}

/// The power of `mono` (at `rate` Hz) in each of `bands`, `low..high` Hz,
/// read over [`spectra`] of `frame` samples `hop` apart and averaged: a
/// steady sine of amplitude A inside a band reads A²/2 there, its
/// [`power`]. 0 Hz is in no band. With no whole frame to read (one longer
/// than `mono`), every band reads 0.
pub fn band_power(
    mono: &[f32],
    rate: f32,
    frame: usize,
    hop: usize,
    bands: &[(f32, f32)],
) -> Vec<f32> {
    let Some(frame) = whole(mono, frame) else {
        return vec![0.0; bands.len()];
    };
    let bin_hz = rate / frame as f32;
    let mut sums = vec![0.0f64; bands.len()];
    let mut frames = 0u64;
    spectra(mono, frame, hop, |bins| {
        frames += 1;
        for (k, p) in bins.iter().enumerate().skip(1) {
            let hz = k as f32 * bin_hz;
            for (sum, (low, high)) in sums.iter_mut().zip(bands) {
                if (*low..*high).contains(&hz) {
                    *sum += f64::from(*p);
                }
            }
        }
    });
    // A Hann window passes 3/8 of a steady signal's power, and half of a
    // sine's power is in the bins above half the rate.
    let scale = 2.0 / (0.375 * frame as f64 * frame as f64 * frames.max(1) as f64);
    sums.iter().map(|s| (s * scale) as f32).collect()
}

/// How much of `mono` (at `rate` Hz) is pitched: the share of its power,
/// 0..1, in its `count` strongest partials, each a stretch `wide` Hz
/// across (no two nearer than a stretch apart), read over the mean of
/// [`spectra`] of 8192 samples. A bell or a cowbell keeps most of itself
/// in two or three partials; a cymbal, a snare's wires or any noise keeps
/// a hundredth or so in each. 0 for silence, or a sound shorter than a
/// frame.
pub fn strongest(mono: &[f32], rate: f32, wide: f32, count: usize) -> f32 {
    let frame = 8192;
    let mut mean = vec![0.0f64; frame / 2];
    spectra(mono, frame, frame / 4, |bins| {
        for (m, b) in mean.iter_mut().zip(bins) {
            *m += f64::from(*b);
        }
    });
    // Under 20 Hz is no partial of anything heard.
    let skip = (20.0 * frame as f32 / rate.max(1.0)) as usize + 1;
    let total: f64 = mean.iter().skip(skip).sum();
    if total <= 0.0 {
        return 0.0;
    }
    let bins = ((wide * frame as f32 / rate.max(1.0)) as usize).max(1);
    let mut stretches: Vec<(usize, f64)> = mean
        .windows(bins)
        .enumerate()
        .skip(skip)
        .map(|(k, w)| (k, w.iter().sum()))
        .collect();
    stretches.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut taken: Vec<(usize, f64)> = Vec::new();
    for (k, p) in stretches {
        if taken.len() >= count {
            break;
        }
        if taken.iter().all(|(t, _)| t.abs_diff(k) >= 2 * bins) {
            taken.push((k, p));
        }
    }
    (taken.iter().map(|t| t.1).sum::<f64>() / total) as f32
}

/// The frame [`spectra`] reads `mono` in for one of `frame` samples: the
/// power of two at or over it (2 at the least); None where there is none or
/// it is longer than `mono` (no whole frame).
fn whole(mono: &[f32], frame: usize) -> Option<usize> {
    frame
        .max(2)
        .checked_next_power_of_two()
        .filter(|f| *f <= mono.len())
}

/// The level of `sound` (interleaved stereo) in decibels, over windows of
/// `window` frames taken every `hop`; [`SILENCE`] at the least. None for a
/// window longer than the sound.
pub fn levels(sound: &[f32], window: usize, hop: usize) -> Vec<f32> {
    let frames = sound.len() / 2;
    let mut out = Vec::new();
    let mut at = 0usize;
    while at.checked_add(window).is_some_and(|end| end <= frames) {
        let piece = sound.get(at * 2..(at + window) * 2).unwrap_or_default();
        out.push(level(piece).max(SILENCE));
        at = at.saturating_add(hop.max(1));
    }
    out
}

/// The largest step, in decibels, from one of `levels` to the next: what
/// a gradual change keeps small.
pub fn steepest(levels: &[f32]) -> f32 {
    let steps = levels.windows(2).filter_map(|w| match w {
        [a, b] => Some((b - a).abs()),
        _ => None,
    });
    steps.fold(0.0, f32::max)
}

/// How long a change takes to be heard, in seconds: `a` and `b` are the
/// same sound (interleaved stereo at `rate` Hz) until frame `from`, where
/// something changed in `a` alone; this is the time from there until what
/// differs between them first reaches half of the level it settles at
/// (the median of its levels over the later half of what follows `from`,
/// so the change must be done by halfway: music is louder in some bars
/// than others, and its loudest moment long after says nothing of when the
/// change came in), each level the power of [`MOMENT`] seconds around its time
/// (centred), so that one hit, or the gaps of a sparse part, is not taken
/// for the level. A step is there at once; a gradual change takes as long
/// as it glides.
pub fn onset(a: &[f32], b: &[f32], from: usize, rate: f32) -> f32 {
    let differs: Vec<f32> = a.iter().zip(b).map(|(x, y)| x - y).collect();
    let (window, hop) = ((rate * MOMENT) as usize, 256);
    // Each window centred `hop` frames after the last, the first on `from`.
    let start = from.saturating_sub(window / 2);
    let level = levels(differs.get(start * 2..).unwrap_or_default(), window, hop);
    let mut settled = level.get(level.len() / 2..).unwrap_or_default().to_vec();
    settled.sort_by(f32::total_cmp);
    let usual = settled.get(settled.len() / 2).copied().unwrap_or(SILENCE);
    let reached = level.iter().position(|x| *x >= usual - 6.0).unwrap_or(0);
    let centre = start + window / 2 + reached * hop;
    centre.saturating_sub(from) as f32 / rate.max(1.0)
}

/// The band a wub's speed is in (Hz): from a mouth opening once in two
/// beats at 180 bpm to one opening a sixteenth at 180.
pub const WUB_BAND: (f32, f32) = (1.5, 12.0);

/// How much the timbre of `stereo` (interleaved, at `rate`) moves at a
/// wub's speed, in octaves: frame by frame (2048 samples through a Hann
/// window, 512 apart), the power-weighted centroid of the mono mix's
/// spectrum over 60 Hz to 4 kHz (where a bass's mouth moves, under a
/// kit's hats), in octaves (a bin is in the band where its
/// centre frequency is); a frame more than 50 dB under the loudest is no
/// sound and is taken at the mean (a rest is no movement). That series, its
/// mean taken out, is kept over [`WUB_BAND`] (by its spectrum, its bins
/// chosen by their centre frequency); its root-mean-square is the measure. A
/// still sound reads nothing however it is equalised; a mouth that opens and
/// shuts at a wub's speed is the measure. It is not blind to a static boost
/// of what moves, though: a quiet moving part of a sound, boosted and left
/// so, pulls the centroid further each way, and reads more by up to the
/// boost's power (a partial moving at 4 Hz, boosted 12 dB: about 15 times).
/// So it compares mixes of one sound, not sounds. None for a sound of under
/// eight frames, one that is silent, or one that is no number.
pub fn wub(stereo: &[f32], rate: f32) -> Option<f32> {
    let (frame, hop) = (2048usize, 512usize);
    if !rate.is_finite() || rate <= 0.0 || stereo.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mono: Vec<f32> = stereo
        .chunks(2)
        .map(|f| f.iter().sum::<f32>() * 0.5)
        .collect();
    let centre = |k: usize| k as f32 * rate / frame as f32;
    let mut frames: Vec<(f32, f32)> = Vec::new();
    spectra(&mono, frame, hop, |bins| {
        let (mut weighted, mut all) = (0.0f64, 0.0f64);
        for (k, p) in bins.iter().enumerate() {
            let hz = centre(k);
            if (60.0..4_000.0).contains(&hz) {
                weighted += f64::from(hz.log2()) * f64::from(*p);
                all += f64::from(*p);
            }
        }
        // (A frame with nothing in the band has no centroid: it is no sound,
        // and the series takes it at the mean.)
        let centroid = if all > 0.0 { weighted / all } else { 0.0 };
        frames.push((centroid as f32, all as f32));
    });
    if frames.len() < 8 {
        return None;
    }
    let loudest = frames.iter().map(|f| f.1).fold(0.0f32, f32::max);
    if loudest <= 0.0 {
        return None;
    }
    let heard = |f: &(f32, f32)| f.1 >= loudest * 1e-5;
    let count = frames.iter().filter(|f| heard(f)).count().max(1) as f32;
    let mean = frames.iter().filter(|f| heard(f)).map(|f| f.0).sum::<f32>() / count;
    let series: Vec<f32> = frames
        .iter()
        .map(|f| if heard(f) { f.0 - mean } else { 0.0 })
        .collect();
    let n = series.len();
    let size = n.next_power_of_two();
    let (mut re, mut im) = (vec![0.0f32; size], vec![0.0f32; size]);
    for (r, v) in re.iter_mut().zip(&series) {
        *r = *v;
    }
    fft(&mut re, &mut im);
    let per_second = rate / hop as f32;
    let mut power = 0.0f64;
    let bins = re.iter().zip(&im).enumerate().take(size / 2).skip(1);
    for (k, (a, b)) in bins {
        let hz = k as f32 * per_second / size as f32;
        if (WUB_BAND.0..WUB_BAND.1).contains(&hz) {
            let (a, b) = (f64::from(*a), f64::from(*b));
            power += a * a + b * b;
        }
    }
    // (Parseval: a bin and its mirror, over the transform's length and the
    // series' own.)
    let rms = (2.0 * power / (size as f64 * n as f64)).sqrt() as f32;
    rms.is_finite().then_some(rms)
}

/// How wide `stereo` (interleaved, at `rate`) is above `above` Hz: in each
/// octave from `above` up (to 16 kHz, or half the rate), the power of its
/// side (half the difference of its channels) over the power of its middle
/// (half their sum), read in [`band_power`]'s bins (2048 samples, 512
/// apart); the mean of those over the octaves whose middle is within 40 dB
/// of the loudest octave's. 0 for a
/// sound the same in both channels, about 1 for two unrelated ones, more
/// for channels turned against each other. An octave at a time, so an
/// equaliser on both channels alike (it turns the side and the middle of
/// an octave alike) moves it little. None for one with no middle there
/// (silent, or shorter than a frame), or one that is no number.
pub fn side_over_mid(stereo: &[f32], rate: f32, above: f32) -> Option<f32> {
    if !rate.is_finite() || rate <= 0.0 || stereo.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (mid, side): (Vec<f32>, Vec<f32>) = (stereo.as_chunks::<2>().0.iter())
        .map(|[l, r]| (0.5 * (l + r), 0.5 * (l - r)))
        .unzip();
    let top = (0.5 * rate).min(16_000.0);
    let octaves: Vec<(f32, f32)> = std::iter::successors(Some(above.max(1.0)), |f| Some(2.0 * f))
        .take_while(|f| *f < top)
        .map(|f| (f, (2.0 * f).min(top)))
        .collect();
    let m = band_power(&mid, rate, 2048, 512, &octaves);
    let w = band_power(&side, rate, 2048, 512, &octaves);
    // (Only octaves within 40 dB of the loudest vote: an inaudible octave
    // of hiss is no width. An equaliser that moves an octave against the
    // loudest across that line moves it in or out of the vote.)
    let loudest = m.iter().fold(0.0f32, |a, b| a.max(*b));
    let ratios: Vec<f32> = (m.iter().zip(&w))
        .filter(|(m, _)| **m > 0.0 && **m >= 1e-4 * loudest)
        .map(|(m, w)| w / m)
        .collect();
    (!ratios.is_empty()).then(|| ratios.iter().sum::<f32>() / ratios.len() as f32)
}

/// Where `mono`'s (at `rate`) power reaches 85 % from the bottom, its mean
/// power spectrum's rolloff (Hz; whole windows of 2048 samples, 512 apart,
/// the bins above 0 Hz and under half the rate summed): how wide its band
/// is. None for silence, a sound shorter than a frame, or one that is
/// no number.
pub fn rolloff(mono: &[f32], rate: f32) -> Option<f32> {
    if !rate.is_finite() || rate <= 0.0 || mono.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let frame = whole(mono, 2048)?;
    let mut sum = vec![0.0f64; frame / 2];
    spectra(mono, frame, 512, |bins| {
        for (s, p) in sum.iter_mut().zip(bins) {
            *s += f64::from(*p);
        }
    });
    let all: f64 = sum.iter().skip(1).sum();
    if all <= 0.0 {
        return None;
    }
    let mut below = 0.0;
    let k = sum.iter().skip(1).position(|p| {
        below += p;
        below >= 0.85 * all
    })?;
    Some((k + 1) as f32 * rate / frame as f32)
}

/// How far `stereo`'s (interleaved, at `rate`) top closes down from its
/// first half to its second, against its bottom. Its middle's mean power
/// spectrum is read in each half ([`spectra`]: windows of 2048 samples, 512
/// apart), and each bin's change from the first half to the second taken in
/// dB, bin by bin; an octave's change (from 62.5 Hz to 16 kHz, or half the
/// rate) is the mean of its bins' (those with power over [`FLOOR`] in both
/// halves); the mean change of the octaves under 1 kHz less that of the
/// octaves over 2 kHz, as a power ratio. About 1 for a sound whose balance
/// holds (louder or quieter, every bin moves alike); a band closed down at
/// its end reads many times.
///
/// What it is blind to, and what it is not: a static equaliser multiplies a
/// bin's power alike in both halves, so each bin's change, and the whole,
/// is the same through it (to within the window's spread of a steep bin
/// into its neighbours: the law's controls, a deep 1 kHz bell and two
/// narrow 24 dB bells at 450 Hz and 14 kHz, move it under a fifth). It
/// cannot tell a filter closing from a top the music itself lets fall over
/// the clip (a fade of its highs written in), nor from a processor whose
/// colour follows level (a compressor's, a drive's): those read as closing
/// too. None where either side of the comparison has no octave with power
/// in both halves.
pub fn closing(stereo: &[f32], rate: f32) -> Option<f32> {
    if !rate.is_finite() || rate <= 0.0 || stereo.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mid: Vec<f32> = (stereo.as_chunks::<2>().0.iter())
        .map(|[l, r]| 0.5 * (l + r))
        .collect();
    let (first, second) = mid.split_at(mid.len() / 2);
    let frame = whole(first, 2048)?;
    // (Each half's mean power in each bin.)
    let mean = |x: &[f32]| {
        let mut sum = vec![0.0f64; frame / 2];
        let mut n = 0u64;
        spectra(x, frame, 512, |bins| {
            n += 1;
            for (s, p) in sum.iter_mut().zip(bins) {
                *s += f64::from(*p);
            }
        });
        sum.iter()
            .map(|s| (s / n.max(1) as f64) as f32)
            .collect::<Vec<f32>>()
    };
    let (a, b) = (mean(first), mean(second));
    let bin_hz = rate / frame as f32;
    let top = (0.5 * rate).min(16_000.0);
    let octaves: Vec<(f32, f32)> = std::iter::successors(Some(62.5f32), |f| Some(2.0 * f))
        .take_while(|f| *f < top)
        .map(|f| (f, (2.0 * f).min(top)))
        .collect();
    // An octave's change: the mean of its bins' own.
    let octave = |(low, high): (f32, f32)| {
        let moved: Vec<f32> = (a.iter().zip(&b).enumerate().skip(1))
            .filter(|(k, (x, y))| {
                let hz = *k as f32 * bin_hz;
                (low..high).contains(&hz) && **x > FLOOR && **y > FLOOR
            })
            .map(|(_, (x, y))| db(*y) - db(*x))
            .collect();
        (!moved.is_empty()).then(|| moved.iter().sum::<f32>() / moved.len() as f32)
    };
    let change = |keep: &dyn Fn(&(f32, f32)) -> bool| {
        let moved: Vec<f32> = (octaves.iter().filter(|o| keep(o)))
            .filter_map(|o| octave(*o))
            .collect();
        (!moved.is_empty()).then(|| moved.iter().sum::<f32>() / moved.len() as f32)
    };
    let low = change(&|o| o.1 <= 1_000.0)?;
    let high = change(&|o| o.0 >= 2_000.0)?;
    Some(10f32.powf((low - high) / 10.0))
}

/// The integrated loudness of `stereo` (interleaved, at `rate`) in LUFS, as
/// ITU-R BS.1770-4 measures it: each channel K-weighted (a 4 dB shelf above
/// about 1.7 kHz and a high-pass at 38 Hz), mean squares over 400 ms blocks
/// every 100 ms summed over the two channels, a block's loudness
/// `-0.691 + 10 log10(sum)`; blocks under -70 LUFS are gated out, then
/// blocks 10 LU under the mean of those left; the loudness of the mean of
/// what remains. Silence, or a sound shorter than a block, has none:
/// negative infinity.
pub fn loudness(stereo: &[f32], rate: f32) -> f32 {
    let frames = stereo.as_chunks::<2>().0;
    let mut weighted = [Vec::new(), Vec::new()];
    for (side, out) in weighted.iter_mut().enumerate() {
        let mut k = crate::Biquad::k_weighting(rate);
        *out = frames
            .iter()
            .map(|f| {
                let y = k.run(f.get(side).copied().unwrap_or(0.0));
                f64::from(y) * f64::from(y)
            })
            .collect::<Vec<f64>>();
    }
    let (block, hop) = ((0.4 * rate) as usize, (0.1 * rate) as usize);
    let [l, r] = &weighted;
    let mut blocks = Vec::new();
    let mut at = 0;
    while block > 0 && hop > 0 && at + block <= frames.len() {
        let sum = |x: &Vec<f64>| x.get(at..at + block).map_or(0.0, |w| w.iter().sum::<f64>());
        blocks.push((sum(l) + sum(r)) / block as f64);
        at += hop;
    }
    let lufs = |z: f64| -0.691 + 10.0 * z.log10();
    let mean = |gate: f64| {
        let kept: Vec<f64> = blocks.iter().copied().filter(|z| lufs(*z) > gate).collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    };
    let above = mean(-70.0);
    if above <= 0.0 {
        return f32::NEG_INFINITY;
    }
    lufs(mean((lufs(above) - 10.0).max(-70.0))) as f32
}

/// Two clips made ready to compare by ear ([`match_pair`]): each one's
/// loudness as it came (LUFS; none: negative infinity), the gain each is
/// given (dB), how far both were lowered together to keep under the ceiling
/// (dB, 0 for not at all), and each one's true peak once given its gain
/// (dBTP).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub loudness: [f32; 2],
    pub gain: [f32; 2],
    pub lowered: f32,
    pub peak: [f32; 2],
}

/// Matches a pair of clips (interleaved stereo at `rate`): each is turned to
/// `target` LUFS ([`loudness`]); if either would then pass `ceiling` dBTP
/// ([`true_peak_at_most`]), both are lowered by the same amount, so the one
/// nearer the ceiling meets it and the two stay equally loud. A clip with no
/// loudness (silence) is given no gain. The clips are changed in place.
pub fn match_pair(clips: [&mut [f32]; 2], rate: f32, target: f32, ceiling: f32) -> Pair {
    let [a, b] = clips;
    let loudness = [loudness(a, rate), loudness(b, rate)];
    let to = |l: f32| if l.is_finite() { target - l } else { 0.0 };
    let gain = loudness.map(to);
    let after = |x: &[f32], g: f32| amp_db(true_peak_at_most(x)) + g;
    let over = after(a, gain[0]).max(after(b, gain[1])) - ceiling;
    let lowered = if over > 0.0 { over } else { 0.0 };
    let gain = gain.map(|g| g - lowered);
    for (clip, g) in [(&mut *a, gain[0]), (&mut *b, gain[1])] {
        let k = 10f32.powf(g / 20.0);
        clip.iter_mut().for_each(|x| *x *= k);
    }
    let peak = [amp_db(true_peak(a)), amp_db(true_peak(b))];
    Pair {
        loudness,
        gain,
        lowered,
        peak,
    }
}
