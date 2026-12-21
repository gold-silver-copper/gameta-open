//! Multi-axis population diversity and intra-song evolution metrics for the
//! tower engine (`diversity-vision.md`).
//!
//! Measures six independent perceptual axes across populations of seeds:
//! 1. Form diversity (unique section/role blueprints, energy-curve spread, tempo spread)
//! 2. Rhythm & meter diversity (drum+bass onset Jaccard distance, microtiming spread)
//! 3. Harmony & tonal motion (key-normalized chroma distance, progression diversity,
//!    harmonic rhythm and mid-song tonal shift)
//! 4. Melodic contour & idiom (interval-class & IOI histogram distance, contour spread)
//! 5. Timbre, space & production (instrument lineup diversity, desk decay/drive spread,
//!    and acoustic spectral centroid, HF ratio, stereo width, LUFS, crest spread)
//! 6. Intra-song evolution (Pass 1 vs final Pass onset, register, role, harmony, and
//!    acoustic spectral contrast within each individual song)

use super::{Arrangement, Plan, TowerLock};
use crate::pattern::line::Line;
use crate::pattern::score::{Role, Score};
use synth::instruments::Kind;
use std::collections::{BTreeSet, HashSet};

/// Structural fingerprint extracted directly from an [`Arrangement`] and [`Score`],
/// fast enough to run over large seed populations inside CI tests.
#[derive(Clone, Debug)]
pub struct StructuralProfile {
    pub bpm: f64,
    pub key: i32,
    pub scale_name: &'static str,
    pub form_signature: Vec<(Role, u8)>,
    pub energy_curve: [f32; 32],
    /// Quantized onset fingerprint over the first 4 bars of the first Hard section
    /// (48 steps/bar = captures 16ths, triplets, and off-grid microtiming).
    pub rhythm_bits: Vec<bool>,
    /// Count of distinct off-16th-grid microtiming offsets observed in drums/bass.
    pub microtiming_steps: usize,
    /// Key-normalized (tonic = 0) pitch-class distribution across the whole song.
    pub chroma_norm: [f64; 12],
    /// Root-degree sequence signature across unique chord changes.
    pub progression_sig: Vec<i32>,
    /// Distinct chord masks encountered across the piece.
    pub distinct_chords: usize,
    /// Interval-class histogram of lead/motif lines:
    /// [unison(0), minor2(1), major2(2), minor3(3), major3(4), P4(5), tritone(6), P5(7), wide(>=8)].
    pub interval_hist: [f64; 9],
    /// Inter-onset interval histogram of lead/motif lines:
    /// [<=1/16, 1/8, dotted-1/8, 1/4, >1/4].
    pub ioi_hist: [f64; 5],
    /// Normalized melodic contour sampled across 16 evenly spaced motif steps.
    pub motif_contour: [f64; 16],
    /// Instrument seat lineup signature from the performed score.
    pub lineup_sig: Vec<&'static str>,
    pub room_decay: f32,
    pub master_drive: f32,
    /// Intra-song evolution metrics comparing Pass 1 vs Final Pass (and half 1 vs half 2).
    pub pass_onset_dist: f64,
    pub pass_register_shift: f64,
    pub pass_role_delta: f64,
    pub half_chroma_dist: f64,
}

/// Acoustic fingerprint measured from rendered stereo audio (interleaved L/R).
#[derive(Clone, Debug)]
pub struct AcousticProfile {
    pub lufs: f32,
    pub true_peak_dbtp: f32,
    pub crest_db: f32,
    /// Approximate energy-weighted spectral centroid via zero-crossing + multi-band energy.
    pub centroid_hz: f64,
    /// Ratio of high-frequency energy (> 2.5 kHz) to total energy.
    pub hf_ratio: f64,
    /// Stereo side / (mid + side) energy ratio.
    pub stereo_width: f64,
    /// Acoustic centroid delta (relative) between first Hard pass and final Hard pass.
    pub pass_centroid_delta: f64,
    /// Loudness contrast between Hard and Quiet/Open sections (LU).
    pub hard_vs_quiet_lu: f32,
}

/// Aggregated 6-axis diversity summary over a population of `N` seeds.
#[derive(Clone, Debug)]
pub struct PopulationReport {
    pub label: String,
    pub count: usize,
    /// Axis 1: Form
    pub unique_forms: usize,
    pub energy_curve_dist: f64,
    pub bpm_span: f64,
    /// Axis 2: Rhythm & Meter
    pub rhythm_jaccard_dist: f64,
    pub microtiming_ratio: f64,
    /// Axis 3: Harmony & Tonal Motion
    pub key_norm_chroma_dist: f64,
    pub unique_progressions: usize,
    pub mean_distinct_chords: f64,
    /// Axis 4: Melodic Contour & Idiom
    pub interval_hist_dist: f64,
    pub ioi_hist_dist: f64,
    pub motif_contour_dist: f64,
    /// Axis 5: Timbre, Space & Production (structural)
    pub unique_lineups: usize,
    pub decay_span: f32,
    pub drive_span: f32,
    /// Axis 6: Intra-Song Evolution (mean across pieces)
    pub mean_pass_onset_dist: f64,
    pub mean_pass_register_shift: f64,
    pub mean_pass_role_delta: f64,
    pub mean_half_chroma_dist: f64,
}

/// Aggregated acoustic spread across rendered seeds.
#[derive(Clone, Debug)]
pub struct AcousticSummary {
    pub count: usize,
    pub lufs_mean: f64,
    pub lufs_span: f64,
    pub crest_span: f64,
    pub centroid_mean_hz: f64,
    pub centroid_cv: f64,
    pub hf_ratio_span: f64,
    pub stereo_width_mean: f64,
    pub stereo_width_span: f64,
    pub mean_pass_centroid_delta: f64,
    pub max_true_peak_dbtp: f32,
}

fn scale_name(s: super::Scale) -> &'static str {
    use super::Scale::*;
    match s {
        Aeolian => "aeolian",
        Phrygian => "phrygian",
        Dorian => "dorian",
        HarmonicMinor => "harmonic_minor",
        Major => "major",
        Pentatonic => "pentatonic",
        Chromatic => "chromatic",
        Locrian => "locrian",
        PhrygianDominant => "phrygian_dominant",
        Lydian => "lydian",
    }
}

fn role_mask_bits(m: super::RoleMask) -> u8 {
    let mut bits = 0u8;
    for (i, r) in [
        Kind::Drums,
        Kind::Bass,
        Kind::Chords,
        Kind::Lead,
        Kind::Pad,
        Kind::Colour,
    ]
    .into_iter()
    .enumerate()
    {
        if m.contains(r) {
            bits |= 1 << i;
        }
    }
    bits
}

fn normalize<const N: usize>(mut v: [f64; N]) -> [f64; N] {
    let sum: f64 = v.iter().sum();
    if sum > 1e-12 {
        for x in &mut v {
            *x /= sum;
        }
    }
    v
}

pub fn cosine_dist<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na < 1e-12 && nb < 1e-12 {
        return 0.0;
    }
    if na < 1e-12 || nb < 1e-12 {
        return 1.0;
    }
    (1.0 - (dot / (na * nb)).clamp(-1.0, 1.0)).clamp(0.0, 2.0)
}

pub fn jaccard_dist(a: &[bool], b: &[bool]) -> f64 {
    let len = a.len().min(b.len());
    let (mut both, mut either) = (0usize, 0usize);
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(false);
        let y = b.get(i).copied().unwrap_or(false);
        both += usize::from(x && y);
        either += usize::from(x || y);
    }
    if either == 0 {
        0.0
    } else {
        1.0 - both as f64 / either as f64
    }
}

fn onset_window(arr: &Arrangement, start_bar: f64, bars: usize) -> (Vec<bool>, usize) {
    // 48 ticks per bar captures 16ths (every 3), triplets (every 4), and microtiming offsets.
    // 4 channels: Kick(0), Snare/Ghost(1), Hat/Ride/Cymbal(2), Bass(3).
    const SUBS: usize = 48;
    const CH: usize = 4;
    let total = bars * SUBS * CH;
    let mut bits = vec![false; total];
    let mut off_sixteenth = 0usize;
    let end_bar = start_bar + bars as f64;
    for tr in &arr.tracks {
        match &tr.music {
            Line::Drums(notes) => {
                for n in notes {
                    let t = n.at.to_f64();
                    if t < start_bar - 1e-6 || t >= end_bar - 1e-6 {
                        continue;
                    }
                    let rel = (t - start_bar).max(0.0);
                    let pos = (rel * SUBS as f64).round() as usize;
                    if !pos.is_multiple_of(3) {
                        off_sixteenth += 1;
                    }
                    let ch = match n.v.drum {
                        synth::instruments::node::Drum::Kick => 0,
                        synth::instruments::node::Drum::Snare
                        | synth::instruments::node::Drum::Ghost
                        | synth::instruments::node::Drum::Clap => 1,
                        _ => 2,
                    };
                    if let Some(slot) = bits.get_mut(pos * CH + ch) {
                        *slot = true;
                    }
                }
            }
            Line::Notes(Kind::Bass, voices) => {
                for voice in voices {
                    for n in voice {
                        let t = n.at.to_f64();
                        if t < start_bar - 1e-6 || t >= end_bar - 1e-6 {
                            continue;
                        }
                        let rel = (t - start_bar).max(0.0);
                        let pos = (rel * SUBS as f64).round() as usize;
                        if !pos.is_multiple_of(3) {
                            off_sixteenth += 1;
                        }
                        if let Some(slot) = bits.get_mut(pos * CH + 3) {
                            *slot = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (bits, off_sixteenth)
}

fn mean_register_in(arr: &Arrangement, start_bar: f64, end_bar: f64) -> f64 {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for tr in &arr.tracks {
        if !matches!(tr.role, Kind::Lead | Kind::Colour) {
            continue;
        }
        if let Line::Notes(_, voices) = &tr.music {
            for voice in voices {
                for note in voice {
                    let t = note.at.to_f64();
                    if t >= start_bar - 1e-6 && t < end_bar - 1e-6 {
                        sum += f64::from(note.v.pitch);
                        n += 1;
                    }
                }
            }
        }
    }
    if n == 0 { 0.0 } else { sum / n as f64 }
}

fn chroma_in(arr: &Arrangement, key: i32, start_bar: f64, end_bar: f64) -> [f64; 12] {
    let mut hist = [0.0f64; 12];
    for tr in &arr.tracks {
        if let Line::Notes(_, voices) = &tr.music {
            for voice in voices {
                for n in voice {
                    let t = n.at.to_f64();
                    if t < start_bar - 1e-6 || t >= end_bar - 1e-6 {
                        continue;
                    }
                    let pc = (n.v.pitch.round() as i32 - key).rem_euclid(12) as usize;
                    if let Some(slot) = hist.get_mut(pc) {
                        *slot += n.len.to_f64().max(0.05) * f64::from(n.v.vel.get());
                    }
                }
            }
        }
    }
    normalize(hist)
}

/// Extracts a 6-axis structural profile from an arrangement and its performed score.
pub fn profile_structural(arr: &Arrangement, score: &Score<TowerLock>) -> StructuralProfile {
    let p: &Plan = &arr.plan;
    let total_bars = p.end.to_f64().max(1.0);
    let form_signature: Vec<(Role, u8)> = p
        .sections
        .iter()
        .map(|s| (s.role, role_mask_bits(s.active)))
        .collect();

    let mut energy_curve = [0.0f32; 32];
    for (i, slot) in energy_curve.iter_mut().enumerate() {
        let bar = (i as f64 + 0.5) / 32.0 * total_bars;
        if let Some(sec) = p
            .sections
            .iter()
            .find(|s| bar >= s.span.from().to_f64() && bar < s.span.to().to_f64())
            .or_else(|| p.sections.last())
        {
            *slot = sec.energy;
        }
    }

    let hard_sections: Vec<_> = p.sections.iter().filter(|s| s.role == Role::Hard).collect();
    let first_hard = hard_sections.first().copied();
    let last_hard = hard_sections.last().copied();

    let start0 = first_hard.map_or(0.0, |s| s.span.from().to_f64());
    let (rhythm_bits, microtiming_steps) = onset_window(arr, start0, 4);

    // Harmony & progression signature
    let chroma_norm = chroma_in(arr, p.key, 0.0, total_bars);
    let mut progression_sig = Vec::new();
    let mut distinct_masks = BTreeSet::new();
    for c in &p.chords {
        distinct_masks.insert(c.pitch_classes);
        if progression_sig.last().copied() != Some(c.root_degree) {
            progression_sig.push(c.root_degree);
        }
    }
    progression_sig.truncate(16);

    // Melodic contour, interval-class histogram, and IOI histogram from lead (fallback: motif)
    let mut interval_hist = [0.0f64; 9];
    let mut ioi_hist = [0.0f64; 5];
    let mut lead_notes: Vec<(f64, f32)> = Vec::new();
    for tr in &arr.tracks {
        if tr.role == Kind::Lead
            && let Line::Notes(_, voices) = &tr.music
            && let Some(v0) = voices.first()
        {
            for n in v0 {
                lead_notes.push((n.at.to_f64(), n.v.pitch));
            }
        }
    }
    for win in lead_notes.windows(2) {
        let (t0, p0) = win.first().copied().unwrap_or((0.0, 60.0));
        let (t1, p1) = win.get(1).copied().unwrap_or((0.0, 60.0));
        let iv = (p1 - p0).abs().round() as usize;
        let ib = iv.min(8);
        if let Some(slot) = interval_hist.get_mut(ib) {
            *slot += 1.0;
        }
        let dt = (t1 - t0).max(0.0);
        let tb = if dt <= 0.075 {
            0
        } else if dt <= 0.14 {
            1
        } else if dt <= 0.21 {
            2
        } else if dt <= 0.30 {
            3
        } else {
            4
        };
        if let Some(slot) = ioi_hist.get_mut(tb) {
            *slot += 1.0;
        }
    }
    let interval_hist = normalize(interval_hist);
    let ioi_hist = normalize(ioi_hist);

    let mut motif_contour = [0.0f64; 16];
    if !p.motif.is_empty() {
        for (i, slot) in motif_contour.iter_mut().enumerate() {
            let idx = (i * p.motif.len()) / 16;
            if let Some(m) = p.motif.get(idx) {
                *slot = f64::from(m.degree);
            }
        }
    }

    // Timbre / lineup / desk space
    let mut lineup_sig: Vec<&'static str> = score.parts().iter().map(|(name, _, _)| *name).collect();
    lineup_sig.sort_unstable();
    let room_decay = score.chart.desk.space.decay;
    let master_drive = score.chart.desk.master.drive;

    // Intra-song evolution: Pass 1 vs Final Pass + first half vs second half
    let (pass_onset_dist, pass_register_shift, pass_role_delta) = match (first_hard, last_hard) {
        (Some(a), Some(b)) if a.span != b.span => {
            let (bits_a, _) = onset_window(arr, a.span.from().to_f64(), 4);
            let (bits_b, _) = onset_window(arr, b.span.from().to_f64(), 4);
            let reg_a = mean_register_in(arr, a.span.from().to_f64(), a.span.to().to_f64());
            let reg_b = mean_register_in(arr, b.span.from().to_f64(), b.span.to().to_f64());
            let roles_a = role_mask_bits(a.active);
            let roles_b = role_mask_bits(b.active);
            let diff_bits = (roles_a ^ roles_b).count_ones() as f64 / 6.0;
            (
                jaccard_dist(&bits_a, &bits_b),
                (reg_b - reg_a).abs(),
                diff_bits,
            )
        }
        _ => (0.0, 0.0, 0.0),
    };
    let mid = total_bars * 0.5;
    let c1 = chroma_in(arr, p.key, 0.0, mid);
    let c2 = chroma_in(arr, p.key, mid, total_bars);
    let half_chroma_dist = cosine_dist(&c1, &c2);

    StructuralProfile {
        bpm: p.bpm.get(),
        key: p.key,
        scale_name: scale_name(p.scale),
        form_signature,
        energy_curve,
        rhythm_bits,
        microtiming_steps,
        chroma_norm,
        progression_sig,
        distinct_chords: distinct_masks.len(),
        interval_hist,
        ioi_hist,
        motif_contour,
        lineup_sig,
        room_decay,
        master_drive,
        pass_onset_dist,
        pass_register_shift,
        pass_role_delta,
        half_chroma_dist,
    }
}

/// Computes spectral/stereo acoustic metrics from rendered stereo audio.
pub fn profile_acoustic(stereo: &[f32], score: &Score<TowerLock>, rate: f32) -> AcousticProfile {
    let hearing = super::listen::listen_audio(stereo, &score.chart, rate, 0.0);
    let (centroid_hz, hf_ratio) = spectral_stats(stereo, rate);
    let stereo_width = stereo_width_ratio(stereo);

    // Compare spectral centroid of first Hard section vs last Hard section.
    let hard: Vec<_> = score
        .chart
        .sections
        .iter()
        .filter(|s| s.role == Role::Hard)
        .collect();
    let pass_centroid_delta = match (hard.first(), hard.last()) {
        (Some(a), Some(b)) if a.span != b.span => {
            let frames = stereo.len() / 2;
            let bpm = score.chart.bpm.get();
            let to_idx = |bars: f64| {
                ((bars * 240.0 / bpm.max(1.0) * f64::from(rate)).round() as usize).min(frames)
            };
            let sa = stereo
                .get(2 * to_idx(a.span.from().to_f64())..2 * to_idx(a.span.to().to_f64()))
                .unwrap_or(&[]);
            let sb = stereo
                .get(2 * to_idx(b.span.from().to_f64())..2 * to_idx(b.span.to().to_f64()))
                .unwrap_or(&[]);
            let ca = spectral_stats(sa, rate).0;
            let cb = spectral_stats(sb, rate).0;
            (cb - ca).abs() / ca.max(100.0)
        }
        _ => 0.0,
    };

    AcousticProfile {
        lufs: hearing.integrated_lufs,
        true_peak_dbtp: hearing.true_peak_dbtp,
        crest_db: hearing.crest_db,
        centroid_hz,
        hf_ratio,
        stereo_width,
        pass_centroid_delta,
        hard_vs_quiet_lu: hearing.hard_vs_quiet_lu.unwrap_or(0.0),
    }
}

fn spectral_stats(stereo: &[f32], rate: f32) -> (f64, f64) {
    use dsp::Part as _;
    if stereo.len() < 64 {
        return (0.0, 0.0);
    }
    // 4-band filter bank: sub/low (<250), low-mid (250..1000), hi-mid (1000..2800), high (>2800).
    let mut lp_low = dsp::Biquad::lowpass(rate, 250.0, 0.707);
    let mut lp_mid = dsp::Biquad::lowpass(rate, 1000.0, 0.707);
    let mut lp_hi = dsp::Biquad::lowpass(rate, 2800.0, 0.707);
    let (mut e0, mut e1, mut e2, mut e3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for &[l, r] in stereo.as_chunks::<2>().0 {
        let m = 0.5 * (l + r);
        let b0 = lp_low.run(m);
        let b01 = lp_mid.run(m);
        let b012 = lp_hi.run(m);
        let low = b0;
        let lmid = b01 - b0;
        let hmid = b012 - b01;
        let hi = m - b012;
        e0 += f64::from(low) * f64::from(low);
        e1 += f64::from(lmid) * f64::from(lmid);
        e2 += f64::from(hmid) * f64::from(hmid);
        e3 += f64::from(hi) * f64::from(hi);
    }
    let total = (e0 + e1 + e2 + e3).max(1e-12);
    let centroid = (e0 * 110.0 + e1 * 560.0 + e2 * 1800.0 + e3 * 5200.0) / total;
    (centroid, e3 / total)
}

fn stereo_width_ratio(stereo: &[f32]) -> f64 {
    let (mut mid_e, mut side_e) = (0.0f64, 0.0f64);
    for &[l, r] in stereo.as_chunks::<2>().0 {
        let l = f64::from(l);
        let r = f64::from(r);
        let m = 0.5 * (l + r);
        let s = 0.5 * (l - r);
        mid_e += m * m;
        side_e += s * s;
    }
    side_e / (mid_e + side_e).max(1e-12)
}

/// Aggregates 6-axis structural diversity over a population of profiles.
pub fn summarize_population(label: impl Into<String>, profiles: &[StructuralProfile]) -> PopulationReport {
    let n = profiles.len();
    let unique_forms = profiles
        .iter()
        .map(|p| &p.form_signature)
        .collect::<HashSet<_>>()
        .len();
    let unique_progressions = profiles
        .iter()
        .map(|p| (&p.scale_name, &p.progression_sig))
        .collect::<HashSet<_>>()
        .len();
    let unique_lineups = profiles
        .iter()
        .map(|p| &p.lineup_sig)
        .collect::<HashSet<_>>()
        .len();

    let bpm_min = profiles.iter().map(|p| p.bpm).fold(f64::INFINITY, f64::min);
    let bpm_max = profiles.iter().map(|p| p.bpm).fold(f64::NEG_INFINITY, f64::max);
    let bpm_span = if n > 0 { bpm_max - bpm_min } else { 0.0 };

    let dec_min = profiles.iter().map(|p| p.room_decay).fold(f32::INFINITY, f32::min);
    let dec_max = profiles.iter().map(|p| p.room_decay).fold(f32::NEG_INFINITY, f32::max);
    let decay_span = if n > 0 { dec_max - dec_min } else { 0.0 };

    let drv_min = profiles.iter().map(|p| p.master_drive).fold(f32::INFINITY, f32::min);
    let drv_max = profiles.iter().map(|p| p.master_drive).fold(f32::NEG_INFINITY, f32::max);
    let drive_span = if n > 0 { drv_max - drv_min } else { 0.0 };

    let mut pairs = 0usize;
    let (mut e_sum, mut r_sum, mut c_sum, mut iv_sum, mut ioi_sum, mut mc_sum) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, a) in profiles.iter().enumerate() {
        for b in profiles.iter().skip(i + 1) {
            pairs += 1;
            let e_dist = a
                .energy_curve
                .iter()
                .zip(&b.energy_curve)
                .map(|(x, y)| f64::from((x - y).abs()))
                .sum::<f64>()
                / 32.0;
            e_sum += e_dist;
            r_sum += jaccard_dist(&a.rhythm_bits, &b.rhythm_bits);
            c_sum += cosine_dist(&a.chroma_norm, &b.chroma_norm);
            iv_sum += cosine_dist(&a.interval_hist, &b.interval_hist);
            ioi_sum += cosine_dist(&a.ioi_hist, &b.ioi_hist);
            let mc = a
                .motif_contour
                .iter()
                .zip(&b.motif_contour)
                .map(|(x, y)| (x - y).abs())
                .sum::<f64>()
                / 16.0;
            mc_sum += mc;
        }
    }
    let d = pairs.max(1) as f64;
    let nf = n.max(1) as f64;

    PopulationReport {
        label: label.into(),
        count: n,
        unique_forms,
        energy_curve_dist: e_sum / d,
        bpm_span,
        rhythm_jaccard_dist: r_sum / d,
        microtiming_ratio: profiles.iter().filter(|p| p.microtiming_steps > 0).count() as f64 / nf,
        key_norm_chroma_dist: c_sum / d,
        unique_progressions,
        mean_distinct_chords: profiles.iter().map(|p| p.distinct_chords as f64).sum::<f64>() / nf,
        interval_hist_dist: iv_sum / d,
        ioi_hist_dist: ioi_sum / d,
        motif_contour_dist: mc_sum / d,
        unique_lineups,
        decay_span,
        drive_span,
        mean_pass_onset_dist: profiles.iter().map(|p| p.pass_onset_dist).sum::<f64>() / nf,
        mean_pass_register_shift: profiles.iter().map(|p| p.pass_register_shift).sum::<f64>() / nf,
        mean_pass_role_delta: profiles.iter().map(|p| p.pass_role_delta).sum::<f64>() / nf,
        mean_half_chroma_dist: profiles.iter().map(|p| p.half_chroma_dist).sum::<f64>() / nf,
    }
}

/// Aggregates acoustic spread across rendered profiles.
pub fn summarize_acoustic(profiles: &[AcousticProfile]) -> AcousticSummary {
    let n = profiles.len();
    let nf = n.max(1) as f64;
    let lufs_mean = profiles.iter().map(|p| f64::from(p.lufs)).sum::<f64>() / nf;
    let span = |iter: Box<dyn Iterator<Item = f64> + '_>| {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for x in iter {
            lo = lo.min(x);
            hi = hi.max(x);
        }
        if lo.is_finite() && hi.is_finite() { hi - lo } else { 0.0 }
    };
    let lufs_span = span(Box::new(profiles.iter().map(|p| f64::from(p.lufs))));
    let crest_span = span(Box::new(profiles.iter().map(|p| f64::from(p.crest_db))));
    let centroid_mean_hz = profiles.iter().map(|p| p.centroid_hz).sum::<f64>() / nf;
    let centroid_var = profiles
        .iter()
        .map(|p| (p.centroid_hz - centroid_mean_hz).powi(2))
        .sum::<f64>()
        / nf;
    let centroid_cv = centroid_var.sqrt() / centroid_mean_hz.max(1.0);
    let hf_ratio_span = span(Box::new(profiles.iter().map(|p| p.hf_ratio)));
    let stereo_width_mean = profiles.iter().map(|p| p.stereo_width).sum::<f64>() / nf;
    let stereo_width_span = span(Box::new(profiles.iter().map(|p| p.stereo_width)));
    let mean_pass_centroid_delta = profiles
        .iter()
        .map(|p| p.pass_centroid_delta)
        .sum::<f64>()
        / nf;
    let max_true_peak_dbtp = profiles
        .iter()
        .map(|p| p.true_peak_dbtp)
        .fold(f32::NEG_INFINITY, f32::max);

    AcousticSummary {
        count: n,
        lufs_mean,
        lufs_span,
        crest_span,
        centroid_mean_hz,
        centroid_cv,
        hf_ratio_span,
        stereo_width_mean,
        stereo_width_span,
        mean_pass_centroid_delta,
        max_true_peak_dbtp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::tower::catalog::ALL_GENRES;
    use crate::pattern::tower::compose::compose;
    use crate::pattern::tower::genre::{GenreSpec, ProductionLens};
    use crate::pattern::tower::lens::HybridMode;
    use crate::pattern::tower::styles::{REGISTRY, resolve};

    #[test]
    fn all_genres_exhibit_multi_axis_diversity_across_seeds() {
        for spec in ALL_GENRES {
            let mut profiles = Vec::new();
            for seed in 1..=12u64 {
                let arr = compose(spec, seed, Some(60.0)).unwrap();
                arr.plan.validate().unwrap();
                let band = spec.band.build_for(&arr.plan, seed);
                let (score, _) = band.perform(&arr).unwrap();
                profiles.push(profile_structural(&arr, &score));
            }
            let r = summarize_population(spec.name, &profiles);
            assert!(
                r.unique_forms >= 2,
                "{}: unique_forms {} < 2",
                spec.name,
                r.unique_forms
            );
            assert!(
                r.unique_progressions >= 6,
                "{}: unique_progressions {} < 6",
                spec.name,
                r.unique_progressions
            );
            assert!(
                r.rhythm_jaccard_dist >= 0.08,
                "{}: rhythm_jaccard_dist {:.3} < 0.08",
                spec.name,
                r.rhythm_jaccard_dist
            );
            assert!(
                r.interval_hist_dist >= 0.10,
                "{}: interval_hist_dist {:.3} < 0.10",
                spec.name,
                r.interval_hist_dist
            );
            assert!(
                r.motif_contour_dist >= 1.0,
                "{}: motif_contour_dist {:.2} < 1.0",
                spec.name,
                r.motif_contour_dist
            );
            assert!(
                r.mean_pass_onset_dist >= 0.15,
                "{}: mean_pass_onset_dist {:.3} < 0.15",
                spec.name,
                r.mean_pass_onset_dist
            );
            assert!(
                r.decay_span >= 1.0,
                "{}: decay_span {:.2} < 1.0",
                spec.name,
                r.decay_span
            );
        }
    }

    #[test]
    fn every_registered_style_lens_and_hybrid_composes_purely_and_genre_blindly() {
        for (idx, entry) in REGISTRY.iter().enumerate() {
            for lens in entry.styles {
                let spec = resolve(
                    entry.genre,
                    Some(lens.name),
                    None,
                    HybridMode::None,
                    None,
                    3,
                )
                .unwrap();
                let a = compose(&spec, 3, Some(45.0)).unwrap();
                let b = compose(&spec, 3, Some(45.0)).unwrap();
                assert_eq!(a, b, "{}:{} non-deterministic", entry.genre, lens.name);
                let renamed = GenreSpec {
                    name: "anonymous",
                    ..spec
                };
                assert_eq!(
                    a,
                    compose(&renamed, 3, Some(45.0)).unwrap(),
                    "{}:{} depended on genre name",
                    entry.genre,
                    lens.name
                );
                let band = spec.band.build_for(&a.plan, 3);
                let (score, _) = band.perform(&a).unwrap();
                assert!(!score.parts().is_empty());
            }
            let other = REGISTRY.get((idx + 1) % REGISTRY.len()).unwrap();
            for &mode in HybridMode::ALL {
                let spec = resolve(
                    entry.genre,
                    Some("auto"),
                    Some(other.genre),
                    mode,
                    Some(ProductionLens::ModernClean),
                    5,
                )
                .unwrap();
                let arr = compose(&spec, 5, Some(45.0)).unwrap();
                arr.plan.validate().unwrap();
                let band = spec.band.build_for(&arr.plan, 5);
                let (score, _) = band.perform(&arr).unwrap();
                assert!(!score.parts().is_empty());
            }
        }
    }
}
