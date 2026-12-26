//! Scratch renderer for the trap drums before/after listening folders
//! (owner 4-in-a-row + 6 listener pairs, equally loud at -18.00 LUFS) and final
//! calibrated drum-bus summary table.

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::time::Q;
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{Instrument, score};
use std::path::Path;
use synth::instruments::node::kit::KitSound;

const RATE_F: f32 = RATE as f32;
const TARGET_LUFS: f64 = -18.0;

fn kit_word(s: KitSound) -> &'static str {
    match s {
        KitSound::Stage => "kit",
        KitSound::Tight => "tight-kit",
        KitSound::Metal => "metal-kit",
        KitSound::Garage => "garage-kit",
        KitSound::Studio => "studio-kit",
        KitSound::Tr808 => "tr808",
        KitSound::Tr909 => "tr909",
        KitSound::LowClap => "low-clap",
        KitSound::DullHat => "dull-hat",
    }
}

fn hz_to_erb(hz: f64) -> f64 {
    21.4 * (0.004_37 * hz + 1.0).log10()
}

#[derive(Clone)]
struct BusFeat {
    erb_db: [f64; 24],
    b26: f64,
    b6p: f64,
    t20_ms: f64,
}

fn analyze(audio: &[f32]) -> BusFeat {
    let m: Vec<f32> = audio
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect();
    let n = 4096usize;
    let hop = 2048usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let mut avg = vec![0.0f64; n / 2 + 1];
    let mut frames_n = 0usize;
    dsp::measure::spectra(&m, n, hop, |bins| {
        for (dst, &p) in avg.iter_mut().zip(bins.iter()) {
            *dst += f64::from(p);
        }
        frames_n += 1;
    });
    let inv = 1.0 / frames_n.max(1) as f64;
    for v in &mut avg {
        *v *= inv;
    }
    let e0 = hz_to_erb(30.0);
    let e1 = hz_to_erb(14_000.0);
    let mut erb_e = [0.0f64; 24];
    let mut tot = 0.0f64;
    let mut e26 = 0.0f64;
    let mut e6p = 0.0f64;
    for (k, &p) in avg.iter().enumerate().skip(1) {
        let hz = k as f64 * bin_hz;
        tot += p;
        if (2000.0..6000.0).contains(&hz) {
            e26 += p;
        } else if hz >= 6000.0 {
            e6p += p;
        }
        if (30.0..14_000.0).contains(&hz) {
            let idx = (((hz_to_erb(hz) - e0) / (e1 - e0)) * 24.0).floor() as usize;
            erb_e[idx.min(23)] += p;
        }
    }
    let tot = tot.max(1e-24);
    let erb_tot: f64 = erb_e.iter().sum::<f64>().max(1e-24);
    let mut erb_db = [0.0f64; 24];
    for i in 0..24 {
        erb_db[i] = 10.0 * (erb_e[i] / erb_tot).max(1e-8).log10();
    }
    let win = (0.005 * f64::from(RATE_F)) as usize;
    let env: Vec<f64> = m
        .chunks(win.max(1))
        .map(|c| {
            let s: f64 = c.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
            (s / c.len().max(1) as f64).sqrt()
        })
        .collect();
    let (pk_i, pk_v) = env
        .iter()
        .copied()
        .enumerate()
        .fold((0usize, 0.0f64), |a, b| if b.1 > a.1 { b } else { a });
    let t20_ms = if pk_v > 1e-6 {
        let thr = pk_v * 0.1;
        let mut end_i = pk_i;
        for (i, &v) in env.iter().enumerate().skip(pk_i) {
            if v >= thr {
                end_i = i;
            }
        }
        (end_i - pk_i) as f64 * 5.0
    } else {
        0.0
    };
    BusFeat {
        erb_db,
        b26: 100.0 * e26 / tot,
        b6p: 100.0 * e6p / tot,
        t20_ms,
    }
}

fn erb_dist(a: &BusFeat, b: &BusFeat) -> f64 {
    a.erb_db
        .iter()
        .zip(&b.erb_db)
        .map(|(x, y)| (x - y).abs())
        .sum::<f64>()
        / 24.0
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

fn first_full_bar(song: &vau::play::Song) -> i64 {
    song.music
        .events
        .iter()
        .filter_map(|e| match &e.what {
            What::Section { role, .. } if &**role == "full" => Some(e.at.to_f64().round() as i64),
            _ => None,
        })
        .min()
        .unwrap_or(8)
}

fn render_full_clip(tag: &str, style: &str, seed: u64) {
    let page = vau::page_as("trap", style, seed).expect("page_as");
    let song = vau::song("p", &page, vau::shelf).expect("song");
    let start = first_full_bar(&song);
    let mut kits = Vec::new();
    for p in &song.players {
        if let Instrument::Kit(k) = p.instrument {
            kits.push(format!("{}={}", p.name, kit_word(k.sound)));
        }
    }
    let mut sc = score(&song).expect("score").0;
    sc.chart.end = sc.chart.end.min(Q::bars(start + 8));
    let audio = render(&sc, 0.35).expect("render");
    let total_frames = audio.len() / 2;
    let i0 = frame(start as f64, f64::from(song.bpm), RATE_F).min(total_frames);
    let i1 = frame((start + 8) as f64, f64::from(song.bpm), RATE_F)
        .min(total_frames)
        .max(i0);
    let mut clip = audio[2 * i0..2 * i1].to_vec();

    // Gentle 15 ms fade-in and 150 ms fade-out at clip edges.
    let n_frames = clip.len() / 2;
    let fi = ((0.015 * f64::from(RATE_F)) as usize).min(n_frames);
    for i in 0..fi {
        let g = (i as f32) / (fi.max(1) as f32);
        clip[2 * i] *= g;
        clip[2 * i + 1] *= g;
    }
    let fo = ((0.150 * f64::from(RATE_F)) as usize).min(n_frames);
    for i in 0..fo {
        let idx = n_frames - 1 - i;
        let g = (i as f32) / (fo.max(1) as f32);
        clip[2 * idx] *= g;
        clip[2 * idx + 1] *= g;
    }

    // Equal-loudness normalization to TARGET_LUFS (-18.00 LUFS), peak <= -1.0 dBTP.
    let cur_lufs = f64::from(dsp::measure::loudness(&clip, RATE_F));
    let mut gain = 10.0f64.powf((TARGET_LUFS - cur_lufs) / 20.0);
    let pk = f64::from(dsp::measure::true_peak(&clip)).max(1e-9);
    let max_gain = 10.0f64.powf(-1.0 / 20.0) / pk;
    if gain > max_gain {
        gain = max_gain;
    }
    let gf = gain as f32;
    for s in &mut clip {
        *s *= gf;
    }
    let post_lufs = f64::from(dsp::measure::loudness(&clip, RATE_F));
    let post_tp = 20.0 * f64::from(dsp::measure::true_peak(&clip)).max(1e-9).log10();

    let fname = format!("{tag}_{style}_{seed}.wav");
    synth::play::wav::write(Path::new(&fname), &clip).expect("write wav");
    println!(
        "CLIP {fname:28} | name=\"{}\" bpm={} start={} | lufs={post_lufs:6.2} tp={post_tp:5.2}dB | {}",
        song.name,
        song.bpm,
        start,
        kits.join(" ")
    );
}

fn drum_bus_feat(style: &str, seed: u64) -> BusFeat {
    let page = vau::page_as("trap", style, seed).expect("page_as");
    let mut song = vau::song("p", &page, vau::shelf).expect("song");
    let start = first_full_bar(&song);
    let keep: Vec<String> = song
        .players
        .iter()
        .filter(|p| matches!(p.instrument, Instrument::Kit(_)))
        .map(|p| p.name.to_string())
        .collect();
    song.players.retain(|p| keep.iter().any(|k| k == &*p.name));
    song.music.events.retain(|e| match e.part.as_deref() {
        None => true,
        Some(who) => keep.iter().any(|k| k == who),
    });
    let mut sc = score(&song).expect("score").0;
    sc.chart.end = sc.chart.end.min(Q::bars(start + 8));
    let audio = render(&sc, 0.25).expect("render");
    let total_frames = audio.len() / 2;
    let i0 = frame(start as f64, f64::from(song.bpm), RATE_F).min(total_frames);
    let i1 = frame((start + 8) as f64, f64::from(song.bpm), RATE_F)
        .min(total_frames)
        .max(i0);
    analyze(&audio[2 * i0..2 * i1])
}

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_else(|| "new".to_string());
    let clips = [
        ("atlanta", 93040u64),
        ("atlanta", 93041),
        ("atlanta", 93042),
        ("atlanta", 93043),
        ("ukdrill", 93040),
        ("ukdrill", 93041),
        ("ukdrill", 93042),
        ("pluggnb", 93040),
        ("phonk", 93041),
        ("rage", 93043),
    ];
    println!("=== RENDERING 8 EXCERPTS ({tag}, 8 bars, {TARGET_LUFS:.1} LUFS) ===");
    for &(st, seed) in &clips {
        render_full_clip(&tag, st, seed);
    }

    if tag == "new" {
        println!("\n=== FINAL CALIBRATED 5-STYLE x 6-SEED SUMMARY (93040..93046) ===");
        let styles = ["atlanta", "ukdrill", "pluggnb", "phonk", "rage"];
        let mut all: Vec<(&str, BusFeat)> = Vec::new();
        for &st in &styles {
            let mut fs = Vec::new();
            for seed in 93040..93046u64 {
                let f = drum_bus_feat(st, seed);
                fs.push(f.clone());
                all.push((st, f));
            }
            let consec: Vec<f64> = fs.windows(2).map(|w| erb_dist(&w[0], &w[1])).collect();
            let cstr: Vec<String> = consec.iter().map(|d| format!("{d:.2}")).collect();
            println!(
                "  SUMMARY trap/{st:7} consec={:.2}dB (min={:.2}, [{}]) | 2-6k={:.2}% >6k={:.2}%",
                mean(&consec),
                consec.iter().copied().fold(f64::INFINITY, f64::min),
                cstr.join(", "),
                mean(&fs.iter().map(|f| f.b26).collect::<Vec<_>>()),
                mean(&fs.iter().map(|f| f.b6p).collect::<Vec<_>>()),
            );
        }
        let cross = |items: &[(&str, BusFeat)]| -> (f64, f64) {
            let (mut w, mut b) = (Vec::new(), Vec::new());
            for i in 0..items.len() {
                for j in (i + 1)..items.len() {
                    let d = erb_dist(&items[i].1, &items[j].1);
                    if items[i].0 == items[j].0 {
                        w.push(d);
                    } else {
                        b.push(d);
                    }
                }
            }
            (mean(&w), mean(&b))
        };
        let (wa, ba) = cross(&all);
        let np: Vec<_> = all.iter().filter(|(s, _)| *s != "phonk").cloned().collect();
        let (wn, bn) = cross(&np);
        println!(
            "  SUMMARY 5-STYLE: within={wa:.2} dB | between={ba:.2} dB ({:.2}x)",
            ba / wa
        );
        println!(
            "  SUMMARY 4-STYLE: within={wn:.2} dB | between={bn:.2} dB ({:.2}x)",
            bn / wn
        );
    }
}
