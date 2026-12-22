//! Population diversity and intra-song evolution across seeds.

use crate::pattern::line::Line;
use crate::pattern::score::{Role, Score};
use crate::pattern::tower::catalog::ALL_GENRES;
use crate::pattern::tower::compose::compose;
use crate::pattern::tower::genre::{GenreSpec, ProductionLens};
use crate::pattern::tower::lens::HybridMode;
use crate::pattern::tower::styles::{REGISTRY, resolve};
use crate::pattern::tower::{Arrangement, Plan, TowerLock};
use std::collections::HashSet;
use synth::instruments::Kind;

/// Structural fingerprint extracted directly from an [`Arrangement`] and [`Score`],
/// fast enough to run over large seed populations inside CI tests.
#[derive(Clone, Debug)]
struct StructuralProfile {
    scale: u8,
    form_signature: Vec<(Role, u8)>,
    /// Quantized onset fingerprint over the first 4 bars of the first Hard section
    /// (48 steps/bar = captures 16ths, triplets, and off-grid microtiming).
    rhythm_bits: Vec<bool>,
    /// Root-degree sequence signature across unique chord changes.
    progression_sig: Vec<i32>,
    /// Interval-class histogram of lead/motif lines:
    /// [unison(0), minor2(1), major2(2), minor3(3), major3(4), P4(5), tritone(6), P5(7), wide(>=8)].
    interval_hist: [f64; 9],
    /// Normalized melodic contour sampled across 16 evenly spaced motif steps.
    motif_contour: [f64; 16],
    room_decay: f32,
    pass_onset_dist: f64,
}

/// Aggregated 6-axis diversity summary over a population of `N` seeds.
#[derive(Clone, Debug)]
struct PopulationReport {
    /// Axis 1: Form
    unique_forms: usize,
    /// Axis 2: Rhythm & Meter
    rhythm_jaccard_dist: f64,
    /// Axis 3: Harmony & Tonal Motion
    unique_progressions: usize,
    /// Axis 4: Melodic Contour & Idiom
    interval_hist_dist: f64,
    motif_contour_dist: f64,
    /// Axis 5: Timbre, Space & Production (structural)
    decay_span: f32,
    /// Axis 6: Intra-Song Evolution (mean across pieces)
    mean_pass_onset_dist: f64,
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

fn cosine_dist<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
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

fn jaccard_dist(a: &[bool], b: &[bool]) -> f64 {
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

fn onset_window(arr: &Arrangement, start_bar: f64) -> Vec<bool> {
    // 48 ticks per bar captures 16ths (every 3), triplets (every 4), and microtiming offsets.
    // 4 channels: Kick(0), Snare/Ghost(1), Hat/Ride/Cymbal(2), Bass(3).
    const SUBS: usize = 48;
    const CH: usize = 4;
    let total = 4 * SUBS * CH;
    let mut bits = vec![false; total];
    let end_bar = start_bar + 4.0;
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
                        if let Some(slot) = bits.get_mut(pos * CH + 3) {
                            *slot = true;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    bits
}

fn profile_structural(arr: &Arrangement, score: &Score<TowerLock>) -> StructuralProfile {
    let p: &Plan = &arr.plan;
    let form_signature: Vec<(Role, u8)> = p.sections.iter().map(|s| (s.role, s.active.0)).collect();

    let hard_sections: Vec<_> = p.sections.iter().filter(|s| s.role == Role::Hard).collect();
    let first_hard = hard_sections.first().copied();
    let last_hard = hard_sections.last().copied();

    let start0 = first_hard.map_or(0.0, |s| s.span.from().to_f64());
    let rhythm_bits = onset_window(arr, start0);

    // Harmony & progression signature
    let mut progression_sig = Vec::new();
    for c in &p.chords {
        if progression_sig.last().copied() != Some(c.root_degree) {
            progression_sig.push(c.root_degree);
        }
    }
    progression_sig.truncate(16);

    let mut interval_hist = [0.0f64; 9];
    let mut lead_notes: Vec<f32> = Vec::new();
    for tr in &arr.tracks {
        if tr.role == Kind::Lead
            && let Line::Notes(_, voices) = &tr.music
            && let Some(v0) = voices.first()
        {
            for n in v0 {
                lead_notes.push(n.v.pitch);
            }
        }
    }
    for win in lead_notes.windows(2) {
        let iv = (win[1] - win[0]).abs().round() as usize;
        let ib = iv.min(8);
        if let Some(slot) = interval_hist.get_mut(ib) {
            *slot += 1.0;
        }
    }
    let interval_hist = normalize(interval_hist);

    let mut motif_contour = [0.0f64; 16];
    if !p.motif.is_empty() {
        for (i, slot) in motif_contour.iter_mut().enumerate() {
            let idx = (i * p.motif.len()) / 16;
            if let Some(m) = p.motif.get(idx) {
                *slot = f64::from(m.degree);
            }
        }
    }

    let room_decay = score.chart.desk.space.decay;
    let pass_onset_dist = match (first_hard, last_hard) {
        (Some(a), Some(b)) if a.span != b.span => {
            let last = onset_window(arr, b.span.from().to_f64());
            jaccard_dist(&rhythm_bits, &last)
        }
        _ => 0.0,
    };
    StructuralProfile {
        scale: p.scale as u8,
        form_signature,
        rhythm_bits,
        progression_sig,
        interval_hist,
        motif_contour,
        room_decay,
        pass_onset_dist,
    }
}

fn summarize_population(profiles: &[StructuralProfile]) -> PopulationReport {
    let n = profiles.len();
    let unique_forms = profiles
        .iter()
        .map(|p| &p.form_signature)
        .collect::<HashSet<_>>()
        .len();
    let unique_progressions = profiles
        .iter()
        .map(|p| (p.scale, &p.progression_sig))
        .collect::<HashSet<_>>()
        .len();

    let dec_min = profiles
        .iter()
        .map(|p| p.room_decay)
        .fold(f32::INFINITY, f32::min);
    let dec_max = profiles
        .iter()
        .map(|p| p.room_decay)
        .fold(f32::NEG_INFINITY, f32::max);
    let decay_span = if n > 0 { dec_max - dec_min } else { 0.0 };

    let mut pairs = 0usize;
    let (mut r_sum, mut iv_sum, mut mc_sum) = (0.0, 0.0, 0.0);
    for (i, a) in profiles.iter().enumerate() {
        for b in profiles.iter().skip(i + 1) {
            pairs += 1;
            r_sum += jaccard_dist(&a.rhythm_bits, &b.rhythm_bits);
            iv_sum += cosine_dist(&a.interval_hist, &b.interval_hist);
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
        unique_forms,
        rhythm_jaccard_dist: r_sum / d,
        unique_progressions,
        interval_hist_dist: iv_sum / d,
        motif_contour_dist: mc_sum / d,
        decay_span,
        mean_pass_onset_dist: profiles.iter().map(|p| p.pass_onset_dist).sum::<f64>() / nf,
    }
}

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
        let r = summarize_population(&profiles);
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
