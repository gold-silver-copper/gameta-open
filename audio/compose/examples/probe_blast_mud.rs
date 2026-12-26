//! Measure whether restoring the 5,139 dropped blast kicks (via drop clutch)
//! makes blasts muddy or full: 40-100 Hz share & crest, 2-4 kHz share & crest,
//! overall LUFS/crest/dBTP on whole mix, hard sections, and solo drums for
//! `black metal/raw #93063` and `thall/melodeath #93067`, plus equal-loudness
//! (-14.0 LUFS) WAVs for the owner's drums folder (#8 and #9).

use compose::pattern::lower::RATE;
use compose::pattern::measure::render;
use compose::pattern::score::{Part, Role, Voiced};
use compose::vau;
use compose::vau::play::score;
use dsp::Part as _;
use std::fs::File;
use std::io::Write;
use synth::instruments::node::{Drum, Kit};

const RATE_F: f32 = RATE as f32;

fn mono(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn measure_block(label: &str, stereo: &[f32]) {
    let m = mono(stereo);
    let n = 8192usize;
    let hop = 4096usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let mut b = [0.0f64; 6];
    let (mut b40_100, mut b50_90, mut b2k_4k, mut tot) = (0.0, 0.0, 0.0, 0.0);
    let src = if m.len() < n {
        let mut p = vec![0.0f32; n];
        p[..m.len()].copy_from_slice(&m);
        p
    } else {
        m.clone()
    };
    dsp::measure::spectra(&src, n, hop, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let pf = f64::from(p);
            tot += pf;
            let idx = if hz < 60.0 {
                0
            } else if hz < 120.0 {
                1
            } else if hz < 400.0 {
                2
            } else if hz < 2000.0 {
                3
            } else if hz < 6000.0 {
                4
            } else {
                5
            };
            b[idx] += pf;
            if (40.0..100.0).contains(&hz) {
                b40_100 += pf;
            }
            if (50.0..90.0).contains(&hz) {
                b50_90 += pf;
            }
            if (2000.0..4000.0).contains(&hz) {
                b2k_4k += pf;
            }
        }
    });
    let pct = |v: f64| 100.0 * v / tot.max(1e-20);
    let band_crest = |lo: f32, hi: f32| -> f64 {
        let mut hp = dsp::Biquad::highpass(RATE_F, lo, 0.707);
        let mut lp = dsp::Biquad::lowpass(RATE_F, hi, 0.707);
        let (mut sum2, mut pk) = (0.0f64, 0.0f64);
        for &x in &m {
            let y = f64::from(lp.run(hp.run(x)));
            sum2 += y * y;
            pk = pk.max(y.abs());
        }
        let rms = (sum2 / m.len().max(1) as f64).sqrt();
        amp_db(pk) - amp_db(rms)
    };
    let lufs = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let tp = amp_db(f64::from(dsp::measure::true_peak(stereo)));
    let (mut sum2, mut pk) = (0.0f64, 0.0f64);
    for &x in stereo {
        let xf = f64::from(x);
        sum2 += xf * xf;
        pk = pk.max(xf.abs());
    }
    let crest = amp_db(pk) - amp_db((sum2 / stereo.len().max(1) as f64).sqrt());
    println!(
        "{label:28} LUFS={lufs:6.2} pk={tp:5.2} cr={crest:4.1} | <60={:4.1}% 60-120={:4.1}% 120-400={:4.1}% 400-2k={:4.1}% 2-6k={:4.1}% | 40-100={:4.1}%(cr{:4.1}) 50-90={:4.1}% 2-4k={:4.1}%(cr{:4.1})",
        pct(b[0]),
        pct(b[1]),
        pct(b[2]),
        pct(b[3]),
        pct(b[4]),
        pct(b40_100),
        band_crest(40.0, 100.0),
        pct(b50_90),
        pct(b2k_4k),
        band_crest(2000.0, 4000.0),
    );
}

fn write_wav_lufs(path: &str, stereo: &[f32], target_lufs: f64) -> (f64, f64) {
    let raw = f64::from(dsp::measure::loudness(stereo, RATE_F));
    let mut gain = 10f64.powf((target_lufs - raw) / 20.0);
    let pk = stereo
        .iter()
        .map(|x| f64::from(x.abs()))
        .fold(0.0, f64::max);
    let max_gain = 10f64.powf(-1.0 / 20.0) / pk.max(1e-9);
    if gain > max_gain {
        gain = max_gain;
    }
    let scaled: Vec<f32> = stereo
        .iter()
        .map(|&x| (f64::from(x) * gain) as f32)
        .collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, RATE_F));
    let mut f = File::create(path).expect("create wav");
    let data_bytes = (scaled.len() * 2) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&(RATE as u32).to_le_bytes()).unwrap();
    f.write_all(&((RATE * 4) as u32).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();
    for &x in &scaled {
        let s = (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        f.write_all(&s.to_le_bytes()).unwrap();
    }
    (raw, out_lufs)
}

fn solo_drums(page: &str) -> Option<Vec<f32>> {
    let mut song = vau::song("page", page, vau::shelf).ok()?;
    let keep: Vec<String> = song
        .players
        .iter()
        .filter(|p| p.sits_at_a_kit())
        .map(|p| p.name.to_string())
        .collect();
    song.music.events.retain(|e| {
        e.part
            .as_deref()
            .is_none_or(|n| keep.iter().any(|k| k == n))
    });
    let (sc, _) = score(&song).ok()?;
    render(&sc, 0.0).ok()
}

fn run_song(genre: &str, style: &str, seed: u64, wav_name: &str) {
    let page = vau::page_as(genre, style, seed).expect("page");
    let song = vau::song("p", &page, vau::shelf).expect("song");
    let (sc, _) = score(&song).expect("score");
    let mut kicks = 0usize;
    for (_, part) in sc.parts() {
        if let Part::Voiced { voice, .. } = part
            && let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>()
        {
            kicks += kv
                .notes
                .iter()
                .filter(|n| n.v.hit.drum == Drum::Kick)
                .count();
        }
    }
    println!(
        "\n=== {genre}/{style} #{seed} (bpm={} kicks_played={kicks}) ===",
        song.bpm
    );
    let audio = render(&sc, 0.0).expect("render");
    measure_block(&format!("{style}-{seed} WHOLE"), &audio);

    let bpm = f64::from(sc.chart.bpm.get());
    let mut hard = Vec::new();
    for sec in &sc.chart.sections {
        if sec.role != Role::Hard {
            continue;
        }
        let f0 = ((sec.span.from().to_f64() * 240.0 / bpm) * f64::from(RATE_F)).round() as usize;
        let f1 = ((sec.span.to().to_f64() * 240.0 / bpm) * f64::from(RATE_F))
            .round()
            .min((audio.len() / 2) as f64) as usize;
        if f1 > f0 {
            hard.extend_from_slice(&audio[2 * f0..2 * f1]);
        }
    }
    if !hard.is_empty() {
        measure_block(&format!("{style}-{seed} HARD"), &hard);
    }
    if let Some(drums) = solo_drums(&page) {
        measure_block(&format!("{style}-{seed} DRUMS"), &drums);
    }
    let (raw, out) = write_wav_lufs(wav_name, &audio, -14.0);
    println!("  WAV {wav_name}: raw={raw:.2} -> out={out:.2} LUFS");
}

fn main() {
    run_song("black metal", "raw", 93063, "raw_93063.wav");
    run_song("thall", "melodeath", 93067, "melodeath_93067.wav");
}
