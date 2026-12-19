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
use crate::score::{Edit, Part, Score};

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

/// Each arrival of a song whose sections are `(weight, LUFS)` in order: a
/// hard section that follows one that is not, as (which section, which it
/// is set against, how many LU it stands over that one). It is set
/// against the quiet section before it, the ramps between them passed
/// over (a build climbs to the drop's own level: the drop arrives from
/// the breakdown before the build); against the first of the ramps where
/// no quiet section is before them. Good: 5 to 7 LU, where the owner's
/// exports sit; near 0 the drop does not arrive.
pub fn arrivals(sections: &[(Weight, f64)]) -> Vec<(usize, usize, f64)> {
    let weight = |k: usize| sections.get(k).map(|s| s.0);
    let mut out = Vec::new();
    for (k, (w, loud)) in sections.iter().enumerate().skip(1) {
        if *w != Weight::Hard || weight(k - 1) == Some(Weight::Hard) {
            continue;
        }
        let mut j = k - 1;
        while j > 0 && weight(j) == Some(Weight::Ramp) && weight(j - 1) != Some(Weight::Hard) {
            j -= 1;
        }
        if let Some((_, quiet)) = sections.get(j)
            && quiet.is_finite()
            && loud.is_finite()
        {
            out.push((k, j, loud - quiet));
        }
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

/// How unsteady the low end is beat to beat: the spread (standard
/// deviation, dB) of the levels of `low` (the lows of a mix) over beats of
/// `beat` samples, of the beats within 30 dB of the loudest (a beat inside
/// a cut is a rest, not an unsteady low end). 0 for a held note. Good: low
/// in a hard section; a kick and a sub that cancel on some beats and boom
/// on others raise it.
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
}

/// How harsh `mono` (at `rate`) is: frame by frame (2048 samples, 1024
/// apart), the power in [`TOP`] over the power from 20 Hz to 20 kHz, and
/// how many of the sounding frames have more than `share` of themselves
/// there. Good: less; no frame over [`PINK_TOP`] for long.
pub fn harsh(mono: &[f32], rate: f32, share: f64) -> Harsh {
    const FRAME: usize = 2048;
    let bin_hz = f64::from(rate) / FRAME as f64;
    let scale = 2.0 / (0.375 * (FRAME as f64).powi(2));
    let mut shares = Vec::new();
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
        }
    });
    let over = shares.iter().filter(|s| **s > share).count();
    Harsh {
        frames: shares.len(),
        over: over as f64 / shares.len().max(1) as f64,
        median: db(quantile(&shares, 0.5)),
        loud: db(quantile(&shares, 0.95)),
    }
}

/// The bands a [`shape`] has: half an octave each, from 31.25 Hz to 16 kHz.
pub const SHAPE_BANDS: usize = 18;

/// The shape of the spectrum of `mono` (at `rate`): the level (dB) of each
/// of [`SHAPE_BANDS`] half-octave bands of its mean power spectrum (frames
/// of 4096, 2048 apart), none read further than 60 dB under the loudest,
/// less their mean. A shape, not a level: a sound and the same sound
/// quieter have one shape.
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
    let levels: Vec<f64> = sums.iter().map(|s| db(*s).max(top - 60.0)).collect();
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
    let levels = cells(x, bar / 32.0);
    let top = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let levels: Vec<f64> = levels.iter().map(|l| l.max(top - 40.0)).collect();
    let bars = levels.as_chunks::<32>().0;
    if bars.len() < 2 {
        return None;
    }
    let mut sum = 0.0;
    for (k, here) in bars.iter().enumerate().skip(1) {
        let before = bars.get(k.saturating_sub(2)..k).unwrap_or(&[]);
        sum += (before.iter())
            .map(|b| correlation(here, b))
            .fold(-1.0, f64::max);
    }
    Some(sum / (bars.len() - 1) as f64)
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
    /// largest bend of the 40 ms either side, 2 ms at a time.
    pub over: f64,
    /// Its size: the bend itself (a step of 0.1 reads 0.1).
    pub size: f64,
}

/// The ticks of `x` (at `rate`): the places its waveform jumps. The bend
/// at a sample is how far it leaves the line of the two before it (its
/// second difference: a step of 0.1 bends 0.1, a sine of 1 kHz of that
/// size 0.002). The sound is read 2 ms at a time, each stretch by its
/// largest bend; a tick is a stretch whose bend is [`TICK_FLOOR`] or
/// more, is larger than its two neighbours', and stands [`TICK_OVER`] dB
/// over the third largest of the twenty stretches before it and the
/// twenty after (its neighbours aside: a click is over in them). So one
/// or two other jumps near it do not hide it (a kick's stroke beside an
/// edit's click), but three do: a drum's stroke goes on bending for many
/// milliseconds after it starts, and the edge of a wave that buzzes
/// comes round again and again within 40 ms, and neither is a tick. A
/// tick is a click as an ear has it: a millisecond of broadband sound
/// that what is around it does not mask. It is blind to a jump under
/// four times the bends around it: in a bright loud passage only a large
/// one is read, and an edit's click no sharper than a drum's own attack
/// is not.
pub fn ticks(x: &[f32], rate: f32) -> Vec<Tick> {
    const REACH: usize = 20;
    let stretch = ((0.002 * rate) as usize).max(4);
    let bends: Vec<f32> = (x.windows(3))
        .map(|w| match w {
            [a, b, c] => (c - 2.0 * b + a).abs(),
            _ => 0.0,
        })
        .collect();
    let tops: Vec<(usize, f32)> = (bends.chunks(stretch).enumerate())
        .map(|(c, v)| {
            let mut top = (c * stretch, 0.0f32);
            for (i, b) in v.iter().enumerate() {
                if *b > top.1 {
                    top = (c * stretch + i, *b);
                }
            }
            top
        })
        .collect();
    let bend = |c: usize| tops.get(c).map_or(0.0, |t| t.1);
    let mut out: Vec<Tick> = Vec::new();
    for (c, (at, top)) in tops.iter().enumerate() {
        let before = if c > 0 { bend(c - 1) } else { 0.0 };
        if *top < TICK_FLOOR || before > *top || bend(c + 1) >= *top {
            continue;
        }
        let mut around: Vec<f32> = (c.saturating_sub(REACH)..c.saturating_sub(1))
            .chain(c + 2..=c + REACH)
            .map(bend)
            .collect();
        around.sort_by(|a, b| b.total_cmp(a));
        let third = around.get(2).copied().unwrap_or(0.0);
        let over = 2.0 * (db(f64::from(*top)) - db(f64::from(third)));
        if over >= TICK_OVER {
            out.push(Tick {
                at: at + 2,
                over,
                size: f64::from(*top),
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

/// A published move, and whether the sound bears it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Claim {
    /// Its [`kind`].
    pub what: &'static str,
    /// The bar it starts on.
    pub bar: f64,
    /// How many bars it lasts.
    pub bars: f64,
    /// The deck it was read on, where the score says which plays it.
    pub deck: Option<&'static str>,
    /// What was read of it, where it is a kind that is checked: for a cut
    /// or a barrage the level inside it (dB), for a stop its [`fall`], for
    /// a gate its [`gate_depth`], for a reverse its [`swell`], for a move
    /// of strokes the share of them that land.
    pub reading: Option<f64>,
    /// A second reading: for a cut, the level of its second half (dB).
    pub also: Option<f64>,
    /// Whether that bears the move out; none where it is not checked.
    pub found: Option<bool>,
    /// Its strokes after the first that land, and how many it has.
    pub strokes: (usize, usize),
}

/// The ratio of the roll of `strokes` strokes a tape of `score` plays
/// over bars `from..to`, where one does and it is a drill.
fn drill<G: Group>(score: &Score<G>, (from, to): (f64, f64), strokes: u16) -> Option<f32> {
    score.parts().iter().find_map(|(_, _, p)| {
        let Part::Tape { tape, .. } = p else {
            return None;
        };
        tape.phrases.iter().find_map(|c| {
            let (at, step) = (c.at.to_f64(), c.step.to_f64());
            c.plays.iter().find_map(|play| {
                let a = at + step * f64::from(play.step);
                let b = a + step * f64::from(play.steps.max(1));
                if (a - from).abs() > 1e-6 || (b - to).abs() > 1e-6 {
                    return None;
                }
                play.edits.iter().find_map(|e| match e {
                    Edit::Strike { n, ratio, .. } if *n == strokes => *ratio,
                    _ => None,
                })
            })
        })
    })
}

/// Whether a play's edit `e` is what makes the move `what`.
fn makes(what: Gesture, e: &Edit) -> bool {
    matches!(
        (what, e),
        (Gesture::Reverse, Edit::Reverse)
            | (Gesture::Stop, Edit::Brake(_))
            | (Gesture::Gate { .. }, Edit::Gate { .. })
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

/// The bars at which the tape `deck` of `score` starts a play after bar
/// `from` and before bar `to`: where a move of laps strikes again.
fn laps<G: Group>(score: &Score<G>, deck: &str, (from, to): (f64, f64)) -> Vec<f64> {
    let mut out = Vec::new();
    for (name, _, p) in score.parts() {
        let Part::Tape { tape, .. } = p else {
            continue;
        };
        if *name != deck {
            continue;
        }
        for c in &tape.phrases {
            let (at, step) = (c.at.to_f64(), c.step.to_f64());
            for play in &c.plays {
                let a = at + step * f64::from(play.step);
                if a > from + 1e-6 && a < to - 1e-6 {
                    out.push(a);
                }
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

/// Every move `score` publishes on its lane, read in the sound: `mix` is
/// the song's mono sum, `decks` each of its break decks alone by its
/// part's name (mono; a move is the editor's, on one break's tape, and is
/// read on the deck the score says plays it: on the decks' sum where it
/// does not say, on the mix where there are no decks), all at `rate`. A
/// cut is borne out where the mix is under [`SILENT`] inside it past its
/// first 64th of a bar; a barrage where the decks' sum is; a stop where
/// its deck's level falls by [`STOP_FALL`]; a gate where its open cells
/// stand [`GATE_DEPTH`] over its shut; a reverse where its deck swells
/// ([`swell`] over 0); a stutter, a roll, threes, a staircase and a loop
/// where at least half of their strokes after the first land ([`rise`]
/// of [`STROKE_RISE`] on the frame the grid gives: a stutter's and a
/// roll's strokes as the tape strikes them, the others' where the deck
/// starts each lap, or every three sixteenths and every eighth where the
/// score does not say; a stroke under 8 ms after the one before it is too
/// fast to read and is not counted). The other kinds are counted and not
/// checked.
pub fn claims<G: Group>(
    score: &Score<G>,
    mix: &[f32],
    decks: &[(&'static str, &[f32])],
    rate: f32,
) -> Vec<Claim> {
    let bpm = score.chart.bpm.get();
    let at = |bar: f64| frame(bar, bpm, rate);
    let names: Vec<&str> = decks.iter().map(|d| d.0).collect();
    let mut sum = vec![0.0f32; decks.first().map_or(0, |d| d.1.len())];
    for (_, deck) in decks {
        for (s, d) in sum.iter_mut().zip(deck.iter()) {
            *s += d;
        }
    }
    let all: &[f32] = if decks.is_empty() { mix } else { &sum };
    let none: (Option<f64>, Option<bool>, (usize, usize)) = (None, None, (0, 0));
    (score.moves().iter())
        .map(|c| {
            let (from, to) = (c.span.from().to_f64(), c.span.to().to_f64());
            let (a, b) = (at(from), at(to));
            let past = at(from + 1.0 / 64.0).min(b);
            let deck = deck_of(score, &names, c.what, (from, to));
            let heard = (decks.iter())
                .find(|d| Some(d.0) == deck)
                .map_or(all, |d| d.1);
            let mut also = None;
            let landed = |starts: Vec<usize>| {
                let least = (0.008 * rate) as usize;
                let gaps = starts.windows(2).filter_map(|w| match w {
                    [before, here] => (here.saturating_sub(*before) >= least).then_some(*here),
                    _ => None,
                });
                let rises: Vec<f64> = gaps.map(|s| rise(heard, rate, a + s)).collect();
                let on = rises.iter().filter(|r| **r >= STROKE_RISE).count();
                if rises.is_empty() {
                    none
                } else {
                    (
                        Some(on as f64 / rises.len() as f64),
                        Some(2 * on >= rises.len()),
                        (on, rises.len()),
                    )
                }
            };
            // (Where each lap starts, from the span's own start: as the
            // deck plays them, or `step` bars apart where it does not say.)
            let every = |step: Option<f64>| -> Vec<usize> {
                let played = deck
                    .map(|d| laps(score, d, (from, to)))
                    .unwrap_or_default();
                let bars: Vec<f64> = match (played.is_empty(), step) {
                    (false, _) => played,
                    (true, Some(step)) => (1u32..)
                        .map(|k| from + f64::from(k) * step)
                        .take_while(|x| *x < to - 1e-6)
                        .collect(),
                    (true, None) => Vec::new(),
                };
                std::iter::once(0)
                    .chain(bars.iter().map(|x| at(*x).saturating_sub(a)))
                    .collect()
            };
            let (reading, found, strokes) = match c.what {
                Gesture::Cut => {
                    let l = level(mix, past, b);
                    also = Some(level(mix, a + b.saturating_sub(a) / 2, b));
                    (Some(l), Some(l < SILENT), (0, 0))
                }
                Gesture::Barrage if !decks.is_empty() => {
                    let l = level(all, past, b);
                    (Some(l), Some(l < SILENT), (0, 0))
                }
                Gesture::Stop => {
                    let f = fall(heard, a, b);
                    (Some(f), Some(f <= -STOP_FALL), (0, 0))
                }
                Gesture::Gate { cells, mask } => gate_depth(heard, a, b, cells, mask)
                    .map_or(none, |d| (Some(d), Some(d >= GATE_DEPTH), (0, 0))),
                Gesture::Reverse => {
                    let s = swell(heard, rate, a, b);
                    (Some(s), Some(s > 0.0), (0, 0))
                }
                Gesture::Stutter { strokes } => {
                    landed(stroke_starts(strokes, None, b.saturating_sub(a)))
                }
                Gesture::Roll { strokes } => {
                    let ratio = drill(score, (from, to), strokes);
                    landed(stroke_starts(strokes, ratio, b.saturating_sub(a)))
                }
                Gesture::Threes => landed(every(Some(3.0 / 16.0))),
                Gesture::Staircase => landed(every(Some(1.0 / 8.0))),
                Gesture::Loop => landed(every(None)),
                _ => none,
            };
            Claim {
                what: kind(c.what),
                bar: from,
                bars: to - from,
                deck,
                reading,
                also,
                found,
                strokes,
            }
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
        let song = [
            (Quiet, -16.0),
            (Hard, -9.0),
            (Hard, -8.0),
            (Quiet, -15.0),
            (Ramp, -10.0),
            (Hard, -9.0),
        ];
        assert_eq!(arrivals(&song), vec![(1, 0, 7.0), (5, 3, 6.0)]);
        // (A song pressed flat arrives nowhere.)
        let flat = [(Quiet, -9.0), (Hard, -9.0)];
        assert_eq!(arrivals(&flat), vec![(1, 0, 0.0)]);
        // (With nothing quiet before its ramps, a drop is set against the
        // first of them.)
        let ramps = [(Hard, -8.0), (Ramp, -12.0), (Ramp, -10.0), (Hard, -8.0)];
        assert_eq!(arrivals(&ramps), vec![(3, 1, 4.0)]);
        let begun = [(Ramp, -12.0), (Hard, -8.0)];
        assert_eq!(arrivals(&begun), vec![(1, 0, 4.0)]);
        assert!(hard("drop") && hard("finale") && !hard("breakdown") && !hard("build"));
        assert_eq!(weight("build"), Ramp);
        assert_eq!(weight("half time"), Quiet);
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
    fn teach_steadiness_is_nothing_for_a_held_note_and_the_spread_of_beats() {
        let beat = 4410;
        let held = sine(60.0, 0.5, 8 * beat);
        assert!(steadiness(&held, beat) < 0.01);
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
        assert!((steadiness(&uneven, beat) - 3.01).abs() < 0.05);
        // (A beat of rest is a rest.)
        let rested: Vec<f32> = (held.iter().enumerate())
            .map(|(i, x)| if i / beat == 3 { 0.0 } else { *x })
            .collect();
        assert!(steadiness(&rested, beat) < 0.01);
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
        assert!(apart(&a, &b) > 10.0, "{}", apart(&a, &b));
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
    fn teach_a_drum_stroke_and_a_buzzing_wave_are_no_ticks() {
        // (A drum: its noise goes on after it starts.)
        let mut drums = vec![0.0; 4_000];
        for k in 0..4 {
            drums.extend(struck(6_000, k));
        }
        assert_eq!(ticks(&drums, R), vec![]);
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
    fn teach_quantile_stays_inside_what_it_is_given() {
        let v = [3.0, 1.0, 2.0, 5.0, 4.0];
        assert_eq!(quantile(&v, 0.0), 1.0);
        assert_eq!(quantile(&v, 0.5), 3.0);
        assert_eq!(quantile(&v, 1.0), 5.0);
        assert_eq!(quantile(&[], 0.5), 0.0);
        assert_eq!(mono(&[1.0, 0.0, 0.5, 0.5]), vec![0.5, 0.5]);
    }
}
