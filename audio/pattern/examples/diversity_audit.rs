//! Quantitative 6-axis diversity audit across all tower catalog genres.
//!
//! Usage:
//!   cargo run --release -p pattern --example diversity_audit -- [STRUCT_SEEDS [AUDIO_SEEDS]]
//!
//! Defaults: 12 structural seeds + 4 acoustic rendered seeds per genre.

use pattern::draw::Takes;
use pattern::lower::RATE;
use pattern::measure;
use pattern::settings::Length;
use pattern::tower::catalog::{ALL_GENRES, BAROQUE, BLACK_METAL};
use pattern::tower::compose;
use pattern::tower::diversity::{
    cosine_dist, profile_acoustic, profile_structural, summarize_acoustic, summarize_population,
};
use pattern::tower::lens::HybridMode;
use pattern::tower::styles;
use pattern::{breakcore, dubstep, trap};
use std::path::Path;
use std::process::ExitCode;

fn write_wav(name: &str, stereo: &[f32]) -> Result<(), String> {
    let path = Path::new(name);
    let mut w =
        play::wav::Writer::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
    w.push(stereo)
        .and_then(|()| w.finish())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let lufs = dsp::measure::loudness(stereo, RATE as f32);
    let peak = 20.0 * dsp::measure::true_peak(stereo).max(1e-9).log10();
    let secs = stereo.len() as f32 / (2.0 * RATE as f32);
    println!("rendered {name}: {secs:.1}s  {lufs:.1} LUFS  {peak:.1} dBTP");
    Ok(())
}

fn render_listening_pack() -> Result<(), String> {
    println!("\n## Listening Pack Renders\n");
    let short = Length::new(90.0).map_err(|e| e.to_string())?;

    let dub = dubstep::dubstep(
        &Takes::of(2),
        &dubstep::DubSettings {
            length: short,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    write_wav("dubstep-s2.wav", &measure::render(&dub, 1.0).map_err(|e| e.to_string())?)?;

    let trp = trap::trap(
        &Takes::of(2),
        &trap::TrapSettings {
            length: short,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    write_wav("trap-s2.wav", &measure::render(&trp, 1.0).map_err(|e| e.to_string())?)?;

    for (label, genre, base, seed) in [
        ("baroque-s2.wav", "baroque", &BAROQUE, 2u64),
        ("blackmetal-s2.wav", "black metal", &BLACK_METAL, 2u64),
        ("blackmetal-s7.wav", "black metal", &BLACK_METAL, 7u64),
    ] {
        let spec = styles::resolve(genre, Some("auto"), None, HybridMode::None, None, seed)
            .unwrap_or(*base);
        let arr = compose::compose(&spec, seed, Some(60.0)).map_err(|e| e.to_string())?;
        let band = spec.band.build_for(&arr.plan, seed);
        let (score, _) = band.perform(&arr).map_err(|e| e.to_string())?;
        write_wav(label, &measure::render(&score, 1.0).map_err(|e| e.to_string())?)?;
    }

    for (label, seed) in [("breakcore-s2.wav", 2u64), ("breakcore-s7.wav", 7u64)] {
        let bc = breakcore::breakcore(
            &Takes::of(seed),
            &breakcore::BcSettings {
                length: short,
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        write_wav(label, &measure::render(&bc, 1.0).map_err(|e| e.to_string())?)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let render_pack = raw_args.iter().any(|a| a == "--render");
    let mut nums = raw_args.iter().filter(|a| !a.starts_with("--"));
    let struct_seeds: u64 = nums
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    let audio_seeds: u64 = nums
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);

    println!(
        "# Tower 6-Axis Diversity Audit (struct_seeds={struct_seeds}, audio_seeds={audio_seeds})\n"
    );
    println!(
        "| Genre | Forms | E-Dist | BPMΔ | RhyJac | Micro | ChrDist | Progs | Chords | IvDist | IOIDist | Contour | Lineups | DecΔ | DrvΔ | P1≠PN Ons | P1≠PN Reg | P1≠PN Role | HalfChr |"
    );
    println!(
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );

    let mut mean_intervals: Vec<(&'static str, [f64; 9])> = Vec::new();
    let mut acoustic_rows = Vec::new();

    for spec in ALL_GENRES {
        let mut s_profiles = Vec::new();
        let mut a_profiles = Vec::new();
        let mut iv_acc = [0.0f64; 9];

        for seed in 1..=struct_seeds {
            let arr = match compose::compose(spec, seed, Some(60.0)) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("compose failed for {} seed {seed}: {e}", spec.name);
                    return ExitCode::FAILURE;
                }
            };
            let band = spec.band.build_for(&arr.plan, seed);
            let (score, _) = match band.perform(&arr) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("perform failed for {} seed {seed}: {e}", spec.name);
                    return ExitCode::FAILURE;
                }
            };
            let sp = profile_structural(&arr, &score);
            for (acc, v) in iv_acc.iter_mut().zip(&sp.interval_hist) {
                *acc += *v;
            }
            if seed <= audio_seeds {
                match measure::render(&score, 0.0) {
                    Ok(stereo) => {
                        a_profiles.push(profile_acoustic(&stereo, &score, RATE as f32));
                    }
                    Err(e) => {
                        eprintln!("render failed for {} seed {seed}: {e}", spec.name);
                        return ExitCode::FAILURE;
                    }
                }
            }
            s_profiles.push(sp);
        }

        let r = summarize_population(spec.name, &s_profiles);
        println!(
            "| {} | {}/{} | {:.3} | {:.0} | {:.3} | {:.2} | {:.3} | {}/{} | {:.1} | {:.3} | {:.3} | {:.2} | {}/{} | {:.2} | {:.2} | {:.3} | {:.2} | {:.3} | {:.3} |",
            r.label,
            r.unique_forms,
            r.count,
            r.energy_curve_dist,
            r.bpm_span,
            r.rhythm_jaccard_dist,
            r.microtiming_ratio,
            r.key_norm_chroma_dist,
            r.unique_progressions,
            r.count,
            r.mean_distinct_chords,
            r.interval_hist_dist,
            r.ioi_hist_dist,
            r.motif_contour_dist,
            r.unique_lineups,
            r.count,
            r.decay_span,
            r.drive_span,
            r.mean_pass_onset_dist,
            r.mean_pass_register_shift,
            r.mean_pass_role_delta,
            r.mean_half_chroma_dist,
        );
        mean_intervals.push((spec.name, iv_acc));
        if !a_profiles.is_empty() {
            acoustic_rows.push((spec.name, summarize_acoustic(&a_profiles)));
        }
    }

    println!("\n## Acoustic Spread (Rendered Stereo Audio)\n");
    println!(
        "| Genre | LUFS mean | LUFSΔ | CrestΔ | Centroid Hz | Centroid CV | HFΔ | Width | WidthΔ | P1≠PN Centroid | Max dBTP |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (name, a) in &acoustic_rows {
        println!(
            "| {name} | {:.1} | {:.2} | {:.2} | {:.0} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.1} |",
            a.lufs_mean,
            a.lufs_span,
            a.crest_span,
            a.centroid_mean_hz,
            a.centroid_cv,
            a.hf_ratio_span,
            a.stereo_width_mean,
            a.stereo_width_span,
            a.mean_pass_centroid_delta,
            a.max_true_peak_dbtp,
        );
    }

    // Cross-genre melodic interval-signature distance (are genres melodically distinct?)
    let mut inter_sum = 0.0;
    let mut inter_n = 0usize;
    for (i, (_, a)) in mean_intervals.iter().enumerate() {
        for (_, b) in mean_intervals.iter().skip(i + 1) {
            inter_sum += cosine_dist(a, b);
            inter_n += 1;
        }
    }
    println!(
        "\nCross-genre melodic interval-signature cosine distance (mean across {} genre pairs): {:.4}",
        inter_n,
        inter_sum / inter_n.max(1) as f64
    );
    if render_pack && let Err(e) = render_listening_pack() {
        eprintln!("listening pack failed: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
