//! Shared instrument measurement & review probe (`inst/probe`).
//!
//! Used by all seven instrument families and the Chief of Instruments to measure:
//! - Equal loudness vs `levels::TARGET` (-20.0 LUFS) and suggested `levels.rs` offset
//! - Clicks, glitches, and non-finite samples (note on/off, rapid retriggers, velocity/register sweeps)
//! - Real-time CPU block cost (256-frame blocks at 48 kHz: mean, p95, p99, max us vs 1450 us budget)
//! - Mono fold-down compatibility (`corr_LR`, `mono_loss_dB`, `|L-R|`, sub `S/M<120 Hz`)
//! - True peak (`dBTP`)
//! - Gap-table profile: 6-band energy shares, centroid, crest, attack (ms) by band, T20/T40 decay,
//!   velocity brightness/level slope, and repeated equal-stroke life (`lvlSD`, `corr_r`)
//! - Side-by-side WAV comparison (`compare ref.wav ours.wav`) against open reference recordings
//! - Whole-song checks (`song <genre> <style> <n>`) and custom `.vau` snippets (`page <file.vau>`)
//! - Equal-loudness (-18 LUFS) WAV export (`--wav out.wav`, always printing unmatched LUFS too)

use compose::pattern::lower::{RATE, lower};
use compose::pattern::measure::frame;
use compose::pattern::score::{Role as ScoreRole, Score};
use compose::vau;
use dsp::Part as _;
use std::fs::File;
use std::io::{Read, Write};
use std::time::Instant;
use synth::fx::desk::{Desk, Space};
use synth::instruments::node::{catalogue, levels};
use synth::mixer::{Config, Host, Render};
use synth::song::{Beat, EngineFrame, Song, SongBuilder, SongFrame, Tempo, TempoMap};

const RATE_F: f32 = RATE as f32;
const BLOCK_FRAMES: usize = 256;
const BUDGET_US: f64 = 1450.0;

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn mono_of(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect()
}

fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let i = ((v.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    v[i]
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64;
    (m, var.sqrt())
}

struct Spectrum {
    /// Band shares (%): <60, 60-120, 120-400, 400-2k, 2k-6k, >6k Hz.
    shares: [f64; 6],
    /// Normalized 24-band 1/3-octave spectrum (40 Hz..16 kHz) for spectral distance.
    bands24: [f64; 24],
    centroid_hz: f64,
}

fn spectrum_of(mono: &[f32], rate: f32) -> Spectrum {
    let n = 8192usize;
    let hop = 4096usize;
    let bin_hz = f64::from(rate) / n as f64;
    let mut bands = [0.0f64; 6];
    let mut bands24 = [0.0f64; 24];
    let mut total_p = 0.0f64;
    let mut mag_f = 0.0f64;
    let mut mag_sum = 0.0f64;
    let padded: Vec<f32>;
    let src = if mono.len() < n {
        let mut p = vec![0.0f32; n];
        p[..mono.len()].copy_from_slice(mono);
        padded = p;
        &padded[..]
    } else {
        mono
    };
    dsp::measure::spectra(src, n, hop, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * bin_hz;
            let pf = f64::from(p);
            total_p += pf;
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
            bands[idx] += pf;
            if (40.0..16000.0).contains(&hz) {
                let b = ((hz / 40.0).log2() * 3.0).floor() as usize;
                if b < 24 {
                    bands24[b] += pf;
                }
            }
            let mag = pf.sqrt();
            mag_f += hz * mag;
            mag_sum += mag;
        }
    });
    let mut shares = [0.0; 6];
    if total_p > 0.0 {
        for (s, b) in shares.iter_mut().zip(bands) {
            *s = 100.0 * b / total_p;
        }
        for b in &mut bands24 {
            *b /= total_p;
        }
    }
    Spectrum {
        shares,
        bands24,
        centroid_hz: if mag_sum > 0.0 {
            mag_f / mag_sum
        } else {
            f64::NAN
        },
    }
}

fn spec_dist_db(a: &Spectrum, b: &Spectrum) -> f64 {
    let mut sum = 0.0;
    let mut cnt = 0;
    for (&x, &y) in a.bands24.iter().zip(&b.bands24) {
        if x > 1e-8 || y > 1e-8 {
            let d = db(x.max(1e-8)) - db(y.max(1e-8));
            sum += d * d;
            cnt += 1;
        }
    }
    if cnt == 0 {
        0.0
    } else {
        (sum / cnt as f64).sqrt()
    }
}

fn crest_db(samples: &[f32]) -> f64 {
    let pk = f64::from(dsp::measure::peak(samples));
    let rms = f64::from(dsp::measure::rms(samples));
    if rms <= 1e-12 {
        f64::NAN
    } else {
        amp_db(pk / rms)
    }
}

struct MonoMetrics {
    corr_lr: f64,
    mono_loss_db: f64,
    lr_diff_db: f64,
    sm_120_db: f64,
}

fn mono_metrics(stereo: &[f32], rate: f32) -> MonoMetrics {
    let (mut pl, mut pr, mut dot, mut p_mono) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for c in stereo.chunks_exact(2) {
        let (l, r) = (f64::from(c[0]), f64::from(c[1]));
        pl += l * l;
        pr += r * r;
        dot += l * r;
        let m = 0.5 * (l + r);
        p_mono += m * m;
    }
    let corr_lr = if pl > 1e-20 && pr > 1e-20 {
        dot / (pl * pr).sqrt()
    } else {
        1.0
    };
    let p_avg = 0.5 * (pl + pr);
    let mono_loss_db = if p_avg > 1e-20 {
        db(p_mono / p_avg)
    } else {
        0.0
    };
    let lr_diff_db = if pl > 1e-20 && pr > 1e-20 {
        (db(pl) - db(pr)).abs()
    } else {
        0.0
    };

    let mut f = [0; 4].map(|_| dsp::Biquad::lowpass(rate, 120.0, 0.707));
    let (mut mid, mut side) = (0.0f64, 0.0f64);
    for c in stereo.chunks_exact(2) {
        let [a, b, d, e] = &mut f;
        let l = f64::from(b.run(a.run(c[0])));
        let r = f64::from(e.run(d.run(c[1])));
        mid += (0.5 * (l + r)).powi(2);
        side += (0.5 * (l - r)).powi(2);
    }
    let sm_120_db = if mid > 1e-20 {
        db(side / mid)
    } else {
        f64::NEG_INFINITY
    };
    MonoMetrics {
        corr_lr,
        mono_loss_db,
        lr_diff_db,
        sm_120_db,
    }
}

struct ClickMetrics {
    non_finite: usize,
    max_step: f64,
    step_over_rms: f64,
}

fn click_metrics(stereo: &[f32]) -> ClickMetrics {
    let mut non_finite = 0usize;
    let mut max_step = 0.0f64;
    let mut prev = [0.0f32; 2];
    for c in stereo.chunks_exact(2) {
        for (ch, &x) in c.iter().enumerate() {
            if !x.is_finite() {
                non_finite += 1;
            } else {
                let d = f64::from((x - prev[ch]).abs());
                if d > max_step {
                    max_step = d;
                }
                prev[ch] = x;
            }
        }
    }
    let rms = f64::from(dsp::measure::rms(stereo)).max(1e-12);
    ClickMetrics {
        non_finite,
        max_step,
        step_over_rms: max_step / rms,
    }
}

/// Attack time (10% -> 90% of peak RMS envelope, ms) and T20/T40 decay (ms) on a single event.
fn envelope_times(mono: &[f32], rate: f32) -> (f64, f64, f64) {
    let hop = ((0.001 * rate) as usize).max(1); // 1 ms frames
    let win = ((0.004 * rate) as usize).max(1);
    let mut env = Vec::new();
    let mut i = 0;
    while i + win <= mono.len() {
        let p = mono[i..i + win]
            .iter()
            .map(|x| f64::from(*x).powi(2))
            .sum::<f64>()
            / win as f64;
        env.push(p.sqrt());
        i += hop;
    }
    if env.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let (pk_i, pk) = env
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, &v)| (i, v))
        .unwrap_or((0, 0.0));
    if pk <= 1e-9 {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let t10 = env[..=pk_i]
        .iter()
        .position(|&v| v >= 0.1 * pk)
        .unwrap_or(0);
    let t90 = env[..=pk_i]
        .iter()
        .position(|&v| v >= 0.9 * pk)
        .unwrap_or(pk_i);
    let attack_ms = (t90.saturating_sub(t10)) as f64 * (hop as f64 * 1000.0 / f64::from(rate));

    // Schroeder reverse-integrated decay (T20: -5 to -25 dB, T40: -5 to -45 dB)
    let tail = &env[pk_i..];
    let mut rev = vec![0.0f64; tail.len()];
    let mut acc = 0.0;
    for k in (0..tail.len()).rev() {
        acc += tail[k] * tail[k];
        rev[k] = acc;
    }
    let tot = rev.first().copied().unwrap_or(0.0).max(1e-20);
    let at_db = |target_db: f64| -> Option<f64> {
        rev.iter()
            .position(|&e| db(e / tot) <= target_db)
            .map(|k| k as f64 * (hop as f64 * 1000.0 / f64::from(rate)))
    };
    let t5 = at_db(-5.0).unwrap_or(0.0);
    let t25 = at_db(-25.0);
    let t45 = at_db(-45.0);
    let t20 = t25.map_or(f64::NAN, |x| x - t5);
    let t40 = t45.map_or(f64::NAN, |x| x - t5);
    (attack_ms, t20, t40)
}

fn band_attack_ms(mono: &[f32], rate: f32) -> [f64; 3] {
    let filt = |lo: f32, hi: f32| -> Vec<f32> {
        let mut hp = (lo > 20.0).then(|| dsp::Biquad::highpass(rate, lo, 0.707));
        let mut lp = (hi < rate * 0.45).then(|| dsp::Biquad::lowpass(rate, hi, 0.707));
        mono.iter()
            .map(|&x| {
                let y = hp.as_mut().map_or(x, |f| f.run(x));
                lp.as_mut().map_or(y, |f| f.run(y))
            })
            .collect()
    };
    [
        envelope_times(&filt(20.0, 250.0), rate).0,
        envelope_times(&filt(250.0, 2000.0), rate).0,
        envelope_times(&filt(2000.0, 16000.0), rate).0,
    ]
}

fn pearson_max_lag(a: &[f32], b: &[f32], max_lag: usize) -> f64 {
    let len = a.len().min(b.len());
    if len < 32 {
        return 0.0;
    }
    let norm = |x: &[f32]| -> f64 { x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>().sqrt() };
    let mut best = f64::NEG_INFINITY;
    for lag in -(max_lag as isize)..=(max_lag as isize) {
        let (sa, sb) = if lag >= 0 {
            (&a[lag as usize..len], &b[..len - lag as usize])
        } else {
            let k = (-lag) as usize;
            (&a[..len - k], &b[k..len])
        };
        let na = norm(sa);
        let nb = norm(sb);
        if na > 1e-9 && nb > 1e-9 {
            let dot: f64 = sa
                .iter()
                .zip(sb)
                .map(|(x, y)| f64::from(*x) * f64::from(*y))
                .sum();
            best = best.max(dot / (na * nb));
        }
    }
    if best.is_finite() { best } else { 0.0 }
}

struct CostMetrics {
    mean_us: f64,
    p95_us: f64,
    p99_us: f64,
    max_us: f64,
}

/// Renders `frames` frames in 256-frame blocks via `Engine` and returns audio + per-block cost.
fn render_timed(song: &Song, frames: usize) -> Result<(Vec<f32>, CostMetrics), String> {
    let channels = usize::from(song.channels()).max(2);
    let cfg = Config {
        rate: song.rate(),
        channels: u16::try_from(channels).map_err(|_| "channels overflow".to_string())?,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
    host.seek_at(song, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let mut r = Render::new(engine);
    let mut out = Vec::with_capacity(frames * 2);
    let mut block = vec![0.0f32; BLOCK_FRAMES * channels];
    let mut times_us = Vec::new();
    let mut done = 0usize;
    while done < frames {
        let take = (frames - done).min(BLOCK_FRAMES);
        let slice = &mut block[..take * channels];
        let t0 = Instant::now();
        r.pull(slice, channels);
        let us = t0.elapsed().as_secs_f64() * 1e6;
        if take == BLOCK_FRAMES {
            times_us.push(us);
        }
        for f in slice.chunks_exact(channels) {
            out.push(f[0]);
            out.push(f[1]);
        }
        done += take;
    }
    let (mean_us, _) = mean_sd(&times_us);
    let p95_us = percentile(times_us.clone(), 0.95);
    let p99_us = percentile(times_us.clone(), 0.99);
    let max_us = times_us.iter().copied().fold(0.0f64, f64::max);
    Ok((
        out,
        CostMetrics {
            mean_us,
            p95_us,
            p99_us,
            max_us,
        },
    ))
}

fn write_wav_equal_lufs(path: &str, stereo: &[f32], rate: u32, target_lufs: f64) -> (f64, f64) {
    let raw_lufs = f64::from(dsp::measure::loudness(stereo, rate as f32));
    let gain = if raw_lufs.is_finite() {
        10.0f64.powf((target_lufs - raw_lufs) / 20.0)
    } else {
        1.0
    };
    let raw_pk = f64::from(dsp::measure::true_peak(stereo)).max(1e-9);
    let cap = 10.0f64.powf(-1.0 / 20.0) / raw_pk;
    let g = gain.min(cap) as f32;
    let scaled: Vec<f32> = stereo.iter().map(|&x| (x * g).clamp(-1.0, 1.0)).collect();
    let out_lufs = f64::from(dsp::measure::loudness(&scaled, rate as f32));
    let mut f = File::create(path).expect("create wav");
    let n_samples = scaled.len() as u32;
    let data_bytes = n_samples * 2;
    let riff_size = 36 + data_bytes;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&riff_size.to_le_bytes()).unwrap();
    f.write_all(b"WAVE").unwrap();
    f.write_all(b"fmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&2u16.to_le_bytes()).unwrap();
    f.write_all(&rate.to_le_bytes()).unwrap();
    f.write_all(&(rate * 4).to_le_bytes()).unwrap();
    f.write_all(&4u16.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();
    let mut buf = Vec::with_capacity(scaled.len() * 2);
    for &x in &scaled {
        let s = (x * 32767.0).round() as i16;
        buf.extend_from_slice(&s.to_le_bytes());
    }
    f.write_all(&buf).unwrap();
    (raw_lufs, out_lufs)
}

/// Minimal WAV reader supporting PCM16, PCM24, and IEEE float32 (mono or stereo).
fn read_wav(path: &str) -> Result<(u32, Vec<f32>), String> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(|e| format!("open {path}: {e}"))?
        .read_to_end(&mut data)
        .map_err(|e| format!("read {path}: {e}"))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(format!("{path}: not a RIFF WAVE file"));
    }
    let (mut fmt_tag, mut channels, mut rate, mut bits) = (1u16, 1u16, 48000u32, 16u16);
    let mut pos = 12usize;
    let mut pcm: Option<&[u8]> = None;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let len = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body_start = pos + 8;
        let body_end = (body_start + len).min(data.len());
        if id == b"fmt " && body_end - body_start >= 16 {
            fmt_tag = u16::from_le_bytes(data[body_start..body_start + 2].try_into().unwrap());
            channels = u16::from_le_bytes(data[body_start + 2..body_start + 4].try_into().unwrap());
            rate = u32::from_le_bytes(data[body_start + 4..body_start + 8].try_into().unwrap());
            bits = u16::from_le_bytes(data[body_start + 14..body_start + 16].try_into().unwrap());
        } else if id == b"data" {
            pcm = Some(&data[body_start..body_end]);
            break;
        }
        pos = body_start + len + (len & 1);
    }
    let raw = pcm.ok_or_else(|| format!("{path}: missing data chunk"))?;
    let ch = channels.max(1) as usize;
    let mut samples = Vec::new();
    match (fmt_tag, bits) {
        (1, 16) => {
            for b in raw.chunks_exact(2) {
                samples.push(f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0);
            }
        }
        (1, 24) => {
            for b in raw.chunks_exact(3) {
                let v =
                    ((i32::from(b[2]) << 24) | (i32::from(b[1]) << 16) | (i32::from(b[0]) << 8))
                        >> 8;
                samples.push(v as f32 / 8_388_608.0);
            }
        }
        (3, 32) => {
            for b in raw.chunks_exact(4) {
                samples.push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
            }
        }
        _ => {
            return Err(format!(
                "{path}: unsupported format tag={fmt_tag} bits={bits}"
            ));
        }
    }
    let mut stereo = Vec::with_capacity((samples.len() / ch) * 2);
    for frame in samples.chunks_exact(ch) {
        let l = frame[0];
        let r = if ch >= 2 { frame[1] } else { l };
        stereo.push(l);
        stereo.push(r);
    }
    Ok((rate, stereo))
}

fn transparent(s: &mut Score) {
    let m = &mut s.chart.desk.master;
    (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
}

fn vau_render(
    text: &str,
    is_transparent: bool,
    tail: f32,
) -> Result<(Score, Vec<f32>, CostMetrics), String> {
    let song = vau::song("probe", text, vau::shelf).map_err(|e| format!("{e}"))?;
    let (mut score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    if is_transparent {
        transparent(&mut score);
    }
    let built = lower(&score).map_err(|e| e.0)?;
    let end = frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE_F)
        + (tail.max(0.0) * RATE_F) as usize;
    let late = built.latency() as usize;
    let (all, cost) = render_timed(&built, end + late)?;
    let trimmed = all.get(late * 2..).unwrap_or(&[]).to_vec();
    Ok((score, trimmed, cost))
}

fn cmd_list() {
    println!("=== CATALOGUE ROWS (synth::instruments::node::catalogue) ===");
    println!(
        "{:<22} {:<10} {:<12} {:>7}",
        "name", "role", "kind", "lvl_dB"
    );
    for e in catalogue() {
        let lvl = e
            .level()
            .map_or("NONE".to_string(), |d| format!("{d:+6.1}"));
        println!(
            "{:<22} {:<10?} {:<12} {:>7}",
            e.name(),
            e.role(),
            e.kind(),
            lvl
        );
    }
    println!("\n=== VAU HIREABLE INSTRUMENTS ===");
    let mut names = vau::play::instruments();
    names.sort();
    names.dedup();
    println!("{}", names.join(", "));
}

fn cmd_review(name: &str, force_vau: bool, wav_out: Option<&str>) {
    let cat_name = name.replace('-', " ");
    let entry = (!force_vau)
        .then(|| catalogue::named(name).or_else(|| catalogue::named(&cat_name)))
        .flatten();

    if let Some(ref e) = entry {
        let beat = Tempo::hold(120_000).unwrap();
        let map =
            TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, beat)]).unwrap();
        let mut s = SongBuilder::new(map);
        let mut desk = Desk::new(&mut s, Space::default());
        e.tour(&mut s, &mut desk, 0).expect("tour");
        let built = s.build().expect("build tour");
        let frames = (6 * RATE) as usize; // 6 seconds (tour phrase + tail)
        let (audio, cost) = render_timed(&built, frames).expect("render tour");
        let mono = mono_of(&audio);
        let lufs = f64::from(dsp::measure::loudness(&audio, RATE_F));
        let tp = amp_db(f64::from(dsp::measure::true_peak(&audio)));
        let clicks = click_metrics(&audio);
        let mm = mono_metrics(&audio, RATE_F);
        let sp = spectrum_of(&mono, RATE_F);
        let crest = crest_db(&audio);
        let cur_lvl = e.level().unwrap_or(0.0);
        let target = f64::from(levels::TARGET);
        let delta = lufs - target;
        let suggested = f64::from(cur_lvl) - delta;

        println!("=== CHIEF REVIEW (catalogue tour): {} ===", e.name());
        println!(
            "LEVEL:  authored={cur_lvl:+.1} dB  tour_LUFS={lufs:.2} (target {target:.1}, delta {delta:+.2} dB)  suggested_levels_rs={suggested:+.1}"
        );
        println!(
            "CLICKS: non_finite={}  max_step={:.4}  step/rms={:.2}",
            clicks.non_finite, clicks.max_step, clicks.step_over_rms
        );
        println!(
            "COST:   256f block mean={:.1}us  p95={:.1}us  p99={:.1}us  max={:.1}us  (budget <{BUDGET_US:.0}us: {})",
            cost.mean_us,
            cost.p95_us,
            cost.p99_us,
            cost.max_us,
            if cost.p99_us < BUDGET_US {
                "OK"
            } else {
                "OVER"
            }
        );
        println!(
            "MONO:   corr_LR={:+.3}  mono_loss={:+.2} dB  |L-R|={:.2} dB  S/M<120={:.1} dB  peak={tp:.2} dBTP",
            mm.corr_lr, mm.mono_loss_db, mm.lr_diff_db, mm.sm_120_db
        );
        println!(
            "SPEC:   <60={:.1}% 60-120={:.1}% 120-400={:.1}% 400-2k={:.1}% 2k-6k={:.1}% >6k={:.1}%  cent={:.0}Hz  crest={crest:.1}dB",
            sp.shares[0],
            sp.shares[1],
            sp.shares[2],
            sp.shares[3],
            sp.shares[4],
            sp.shares[5],
            sp.centroid_hz
        );
        println!(
            "REVIEW {}: level={lufs:.1}({delta:+.1}) | clicks={} step={:.3} | p99={:.0}us | mono={:+.2}dB S/M120={:.1}dB | peak={tp:.2}dBTP",
            e.name(),
            clicks.non_finite,
            clicks.max_step,
            cost.p99_us,
            mm.mono_loss_db,
            mm.sm_120_db
        );
        if let Some(path) = wav_out {
            let (raw_l, eq_l) = write_wav_equal_lufs(path, &audio, RATE, -18.0);
            println!("WAV:    wrote {path} (unmatched={raw_l:.2} LUFS -> equal={eq_l:.2} LUFS)");
        }
        println!();
    }

    // Vau single-note / dynamics / repetition probe (if hireable by vau name)
    let vau_name = name.replace(' ', "-");
    let vau_names = vau::play::instruments();
    if vau_names.iter().any(|n| n == &vau_name) {
        let is_kit = matches!(
            vau_name.as_str(),
            "kit"
                | "tight-kit"
                | "tr808"
                | "tr909"
                | "low-clap"
                | "dull-hat"
                | "metal-kit"
                | "garage-kit"
                | "studio-kit"
        );
        let phrase = if is_kit {
            "(phrase p (grid (kick \"X-----x---X-----\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))"
        } else {
            "(phrase p (tune (1 2) (3 1) (5 1) (6 2) (5 1) (3 1) (2 2) (1 2)))"
        };
        let text = format!(
            "{phrase}\n(song t (bpm 120) (key d minor) (seed 42) (world (loose 0.35) (varied 0.65))\n  (players (inst {vau_name} (level 0)))\n  (section 4 full (inst (loop p))))"
        );
        match vau_render(&text, false, 1.5) {
            Ok((_, audio, cost)) => {
                let mono = mono_of(&audio);
                let lufs = f64::from(dsp::measure::loudness(&audio, RATE_F));
                let tp = amp_db(f64::from(dsp::measure::true_peak(&audio)));
                let clicks = click_metrics(&audio);
                let mm = mono_metrics(&audio, RATE_F);
                let sp = spectrum_of(&mono, RATE_F);
                let crest = crest_db(&audio);
                println!("=== VAU PROBE (4-bar phrase): {vau_name} ===");
                println!(
                    "VAU:    LUFS={lufs:.2}  peak={tp:.2} dBTP  crest={crest:.1}dB  p99={:.1}us  non_finite={}  max_step={:.4}",
                    cost.p99_us, clicks.non_finite, clicks.max_step
                );
                println!(
                    "MONO:   corr_LR={:+.3}  mono_loss={:+.2} dB  |L-R|={:.2} dB  S/M<120={:.1} dB",
                    mm.corr_lr, mm.mono_loss_db, mm.lr_diff_db, mm.sm_120_db
                );
                println!(
                    "SPEC:   <60={:.1}% 60-120={:.1}% 120-400={:.1}% 400-2k={:.1}% 2k-6k={:.1}% >6k={:.1}%  cent={:.0}Hz",
                    sp.shares[0],
                    sp.shares[1],
                    sp.shares[2],
                    sp.shares[3],
                    sp.shares[4],
                    sp.shares[5],
                    sp.centroid_hz
                );
                if entry.is_none()
                    && let Some(path) = wav_out
                {
                    let (raw_l, eq_l) = write_wav_equal_lufs(path, &audio, RATE, -18.0);
                    println!(
                        "WAV:    wrote {path} (unmatched={raw_l:.2} LUFS -> equal={eq_l:.2} LUFS)"
                    );
                }
            }
            Err(err) => println!("VAU PROBE {vau_name} skipped: {err}"),
        }

        // Single-stroke dynamics (soft vs hard) + attack/T20/T40 + 6 equal-stroke correlation
        if !is_kit {
            let one = |vel: &str| {
                let t = format!(
                    "(song t (bpm 120) (key d minor) (seed 42)\n  (players (inst {vau_name} (level 0)))\n  (section 1 full (inst (tune (1 4 {vel})))))"
                );
                vau_render(&t, true, 1.0).ok().map(|(_, a, _)| mono_of(&a))
            };
            if let (Some(soft), Some(hard)) = (one("soft"), one("hard")) {
                let (ss, sh) = (spectrum_of(&soft, RATE_F), spectrum_of(&hard, RATE_F));
                let (atk, t20, t40) = envelope_times(&hard, RATE_F);
                let batk = band_attack_ms(&hard, RATE_F);
                let dlvl = amp_db(f64::from(dsp::measure::rms(&hard)))
                    - amp_db(f64::from(dsp::measure::rms(&soft)));
                println!(
                    "DYN:    hard-soft={dlvl:+.1}dB  cent_soft={:.0}Hz -> hard={:.0}Hz ({:+.0}Hz)  atk={atk:.1}ms (lo:{:.1} mid:{:.1} hi:{:.1})  T20={t20:.0}ms  T40={t40:.0}ms",
                    ss.centroid_hz,
                    sh.centroid_hz,
                    sh.centroid_hz - ss.centroid_hz,
                    batk[0],
                    batk[1],
                    batk[2]
                );
            }
            let rep_text = format!(
                "(song t (bpm 120) (key d minor) (seed 42) (world (loose 0.35) (varied 0.65))\n  (players (inst {vau_name} (level 0)))\n  (section 2 full (inst (tune (1 1) (1 1) (1 1) (1 1) (1 1) (1 1)))))"
            );
            if let Ok((_, rep_a, _)) = vau_render(&rep_text, true, 0.3) {
                let rm = mono_of(&rep_a);
                let beat_f = (0.5 * RATE_F) as usize;
                let wlen = (0.25 * RATE_F) as usize;
                let mut clips = Vec::new();
                let mut lvs = Vec::new();
                for k in 0..6 {
                    let s0 = k * beat_f;
                    let s1 = (s0 + wlen).min(rm.len());
                    if s1 > s0 + 64 {
                        let sl = &rm[s0..s1];
                        lvs.push(amp_db(f64::from(dsp::measure::rms(sl))));
                        clips.push(sl.to_vec());
                    }
                }
                let mut rs = Vec::new();
                for i in 0..clips.len() {
                    for j in (i + 1)..clips.len() {
                        rs.push(pearson_max_lag(&clips[i], &clips[j], 32));
                    }
                }
                let (_, lsd) = mean_sd(&lvs);
                let (rmean, _) = mean_sd(&rs);
                println!("LIFE:   6 repeated notes: lvlSD={lsd:.2} dB  corr_r={rmean:.3}");
            }
        }
    } else if entry.is_none() {
        eprintln!("Unknown instrument `{name}`. Run `probe list` to see available names.");
        std::process::exit(1);
    }
}

fn cmd_song(genre: &str, style: &str, n: u64, wav_out: Option<&str>) {
    let page = vau::page_as(genre, style, n).expect("page_as");
    let song = vau::song("song", &page, vau::shelf).expect("song");
    let (score, _) = vau::play::score(&song).expect("score");
    let built = lower(&score).expect("lower");
    let bpm = score.chart.bpm.get();
    let end = frame(score.chart.end.to_f64(), bpm, RATE_F) + (1.5 * RATE_F) as usize;
    let late = built.latency() as usize;
    let (all, cost) = render_timed(&built, end + late).expect("render timed");
    let full = all.get(late * 2..).unwrap_or(&[]);

    let mut drops: Vec<(f64, f64)> = score
        .chart
        .sections
        .iter()
        .filter(|s| s.role == ScoreRole::Hard)
        .map(|s| (s.span.from().to_f64(), s.span.to().to_f64()))
        .collect();
    if drops.is_empty() {
        drops.push((0.0, score.chart.end.to_f64()));
    }
    let mut drop_audio = Vec::new();
    for &(a, b) in &drops {
        let i = frame(a, bpm, RATE_F).min(full.len() / 2);
        let j = frame(b, bpm, RATE_F).min(full.len() / 2).max(i);
        drop_audio.extend_from_slice(&full[2 * i..2 * j]);
    }
    let sp = spectrum_of(&mono_of(&drop_audio), RATE_F);
    let w_lufs = f64::from(dsp::measure::loudness(full, RATE_F));
    let d_lufs = f64::from(dsp::measure::loudness(&drop_audio, RATE_F));
    let d_crest = crest_db(&drop_audio);
    let tp = amp_db(f64::from(dsp::measure::true_peak(full)));
    let mm = mono_metrics(&drop_audio, RATE_F);
    let clicks = click_metrics(full);

    println!("=== SONG {genre}/{style} #{n} (bpm={bpm:.0}) ===");
    println!(
        "MIX:    wLUFS={w_lufs:.1}  dLUFS={d_lufs:.1}  dCrst={d_crest:.1}  dBTP={tp:.2}  S/M120={:.1}  |L-R|={:.2}  non_finite={}",
        mm.sm_120_db, mm.lr_diff_db, clicks.non_finite
    );
    println!(
        "COST:   256f block mean={:.1}us  p95={:.1}us  p99={:.1}us  max={:.1}us  (budget <{BUDGET_US:.0}us: {})",
        cost.mean_us,
        cost.p95_us,
        cost.p99_us,
        cost.max_us,
        if cost.p99_us < BUDGET_US {
            "OK"
        } else {
            "OVER"
        }
    );
    println!(
        "BANDS:  <60={:.1}% 60-120={:.1}% 120-400={:.1}% 400-2k={:.1}% 2k-6k={:.1}% >6k={:.1}%  cent={:.0}Hz",
        sp.shares[0],
        sp.shares[1],
        sp.shares[2],
        sp.shares[3],
        sp.shares[4],
        sp.shares[5],
        sp.centroid_hz
    );
    if let Some(path) = wav_out {
        let clip_len = (12.0 * f64::from(RATE_F)) as usize * 2;
        let clip = &drop_audio[..drop_audio.len().min(clip_len)];
        let (raw_l, eq_l) = write_wav_equal_lufs(path, clip, RATE, -18.0);
        println!("WAV:    wrote {path} (unmatched={raw_l:.2} LUFS -> equal={eq_l:.2} LUFS)");
    }
}

fn cmd_page(file: &str, wav_out: Option<&str>) {
    let text = std::fs::read_to_string(file).expect("read vau page");
    let (_, audio, cost) = vau_render(&text, false, 1.5).expect("render page");
    let sp = spectrum_of(&mono_of(&audio), RATE_F);
    let lufs = f64::from(dsp::measure::loudness(&audio, RATE_F));
    let tp = amp_db(f64::from(dsp::measure::true_peak(&audio)));
    let mm = mono_metrics(&audio, RATE_F);
    let clicks = click_metrics(&audio);
    println!("=== PAGE {file} ===");
    println!(
        "MIX:    LUFS={lufs:.2}  dBTP={tp:.2}  crest={:.1}  S/M120={:.1}  |L-R|={:.2}  p99={:.1}us  non_finite={}  max_step={:.4}",
        crest_db(&audio),
        mm.sm_120_db,
        mm.lr_diff_db,
        cost.p99_us,
        clicks.non_finite,
        clicks.max_step
    );
    println!(
        "BANDS:  <60={:.1}% 60-120={:.1}% 120-400={:.1}% 400-2k={:.1}% 2k-6k={:.1}% >6k={:.1}%  cent={:.0}Hz",
        sp.shares[0],
        sp.shares[1],
        sp.shares[2],
        sp.shares[3],
        sp.shares[4],
        sp.shares[5],
        sp.centroid_hz
    );
    if let Some(path) = wav_out {
        let (raw_l, eq_l) = write_wav_equal_lufs(path, &audio, RATE, -18.0);
        println!("WAV:    wrote {path} (unmatched={raw_l:.2} LUFS -> equal={eq_l:.2} LUFS)");
    }
}

fn cmd_compare(ref_path: &str, ours_path: &str) {
    let (rr, ref_s) = read_wav(ref_path).expect("read ref wav");
    let (or, our_s) = read_wav(ours_path).expect("read ours wav");
    let (rm, om) = (mono_of(&ref_s), mono_of(&our_s));
    let (sr, so) = (spectrum_of(&rm, rr as f32), spectrum_of(&om, or as f32));
    let (ra, rt20, rt40) = envelope_times(&rm, rr as f32);
    let (oa, ot20, ot40) = envelope_times(&om, or as f32);
    let (rba, oba) = (
        band_attack_ms(&rm, rr as f32),
        band_attack_ms(&om, or as f32),
    );
    let dist = spec_dist_db(&sr, &so);
    let (rlufs, olufs) = (
        f64::from(dsp::measure::loudness(&ref_s, rr as f32)),
        f64::from(dsp::measure::loudness(&our_s, or as f32)),
    );
    let (rcrst, ocrst) = (crest_db(&ref_s), crest_db(&our_s));
    println!("=== GAP TABLE: REF ({ref_path}) vs OURS ({ours_path}) ===");
    println!("24-band 1/3-oct RMS distance = {dist:.2} dB");
    println!(
        "{:<8} {:>6} {:>6} {:>7} {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}",
        "source",
        "<60%",
        "60-120",
        "120-400",
        "400-2k",
        "2k-6k",
        ">6k%",
        "cent",
        "crest",
        "LUFS",
        "atk_ms",
        "T20ms",
        "T40ms"
    );
    println!(
        "{:<8} {:6.1} {:6.1} {:7.1} {:6.1} {:6.1} {:6.1} | {:6.0} {:6.1} {:6.1} {:6.1} {:6.0} {:6.0}",
        "REF",
        sr.shares[0],
        sr.shares[1],
        sr.shares[2],
        sr.shares[3],
        sr.shares[4],
        sr.shares[5],
        sr.centroid_hz,
        rcrst,
        rlufs,
        ra,
        rt20,
        rt40
    );
    println!(
        "{:<8} {:6.1} {:6.1} {:7.1} {:6.1} {:6.1} {:6.1} | {:6.0} {:6.1} {:6.1} {:6.1} {:6.0} {:6.0}",
        "OURS",
        so.shares[0],
        so.shares[1],
        so.shares[2],
        so.shares[3],
        so.shares[4],
        so.shares[5],
        so.centroid_hz,
        ocrst,
        olufs,
        oa,
        ot20,
        ot40
    );
    println!(
        "Attack by band (lo<250 / mid250-2k / hi>2k ms): REF=[{:.1}, {:.1}, {:.1}]  OURS=[{:.1}, {:.1}, {:.1}]",
        rba[0], rba[1], rba[2], oba[0], oba[1], oba[2]
    );
}

/// Scratch: the kick's 50-100 Hz over the bass's at each stroke, both alone,
/// for each way the bass is set; and the band's balance.
fn cmd_kick(which: &str) {
    use compose::pattern::score::Part;
    use vau::music::What;
    let low = |x: &[f32]| -> f64 {
        let m = mono_of(x);
        let (mut h1, mut h2) = (dsp::Biquad::highpass(RATE_F, 50.0, 0.707), dsp::Biquad::highpass(RATE_F, 50.0, 0.707));
        let (mut l1, mut l2) = (dsp::Biquad::lowpass(RATE_F, 100.0, 0.707), dsp::Biquad::lowpass(RATE_F, 100.0, 0.707));
        let y: Vec<f32> = m.iter().map(|v| l2.run(l1.run(h2.run(h1.run(*v))))).collect();
        y.get(y.len() / 2..).unwrap_or(&[]).iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()
    };
    for (genre, style, n) in [
        ("thall", "doom", 1), ("thall", "doom", 2), ("thall", "deathcore", 1), ("thall", "void", 1), ("thall", "melodeath", 1),
        ("black metal", "raw", 1), ("black metal", "atmospheric", 1), ("breakcore", "metal", 1), ("breakcore", "metal", 2),
    ].into_iter().skip(which.parse::<usize>().unwrap_or(0)).take(3) {
        let Ok(page) = vau::page_as(genre, style, n) else { println!("no page {genre} {style}"); continue };
        let song = vau::song("song", &page, vau::shelf).expect("song");
        let whole = vau::play::score(&song).expect("score").0;
        let bpm = whole.chart.bpm.get();
        let is_bass = |p: &vau::play::Player| matches!(p.instrument, vau::play::Instrument::Sound(compose::pattern::tower::genre::Sound::Guitar(g)) if g.name == "bassgtr");
        let Some(bass) = song.players.iter().find(|p| is_bass(p)).cloned() else { println!("{genre} {style} {n}: no bassgtr"); continue };
        let kicks: Vec<(f64, std::rc::Rc<str>)> = song.music.events.iter().filter_map(|e| match (&e.what, &e.part) {
            (What::Hit { drum: synth::instruments::node::Drum::Kick, .. }, Some(p)) => Some((e.at.to_f64(), p.clone())),
            _ => None,
        }).collect();
        let taped = song.music.events.iter().find(|e| matches!(e.what, What::Read(_))).and_then(|e| e.part.clone());
        let Some(kit) = kicks.first().map(|k| k.1.clone()).or(taped) else { println!("{genre} {style} {n}: no kick"); continue };
        let alone = |who: &str| {
            let mut a = song.clone();
            a.music.events.retain(|e| e.part.is_none() || e.part.as_deref() == Some(who));
            a.press = (0.0, 0.0);
            vau::play::score(&a).expect("score").0
        };
        let drums = compose::pattern::measure::render(&alone(&kit), 1.0).expect("render");
        // (Off a tape: the sixteenths whose lows are the loudest tenth.)
        let kicks = if kicks.is_empty() {
            let step = 1.0 / 16.0;
            let mut all: Vec<(f64, f64)> = (1..(whole.chart.end.to_f64() / step) as usize).filter_map(|k| {
                let at = k as f64 * step;
                let i = 2 * frame(at, bpm, RATE_F);
                drums.get(i.saturating_sub(2 * 3840)..i + 2 * 3840).map(|w| (low(w), at))
            }).collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            all.truncate(all.len() / 10);
            all.into_iter().map(|a| (a.1, kit.clone())).collect()
        } else { kicks };
        for (tag, slip, eases) in [("d3", 0.0f32, 3.0f32), ("d5", 0.0, 5.0)] {
            let set = |score: &mut compose::pattern::score::Score| {
                for (_, part) in score.parts_mut() {
                    if let Part::Guitars(g) = part && g.guitar.patch.ring == bass_ring(&bass) { let _ = (slip, eases); }
                }
            };
            vau::play::HELD_TRY.store((-10.0 * eases) as i32, std::sync::atomic::Ordering::Relaxed);
            let mut b = alone(&bass.name);
            set(&mut b);
            let b = compose::pattern::measure::render(&b, 1.0).expect("render");
            let mut over: Vec<f64> = Vec::new();
            for (at, _) in kicks.iter().filter(|k| k.1 == kit) {
                let i = 2 * frame(*at, bpm, RATE_F);
                // (150 ms before for the filters, 80 ms of the stroke: the later half is read.)
                let w = i.saturating_sub(2 * 3840)..i + 2 * 3840;
                let (Some(k), Some(b)) = (drums.get(w.clone()), b.get(w)) else { continue };
                let (k, b) = (low(k), low(b));
                if b > 1e-9 { over.push(db(k / b)) }
            }
            over.sort_by(f64::total_cmp);
            let q = |p: f64| over.get((p * over.len().saturating_sub(1) as f64) as usize).copied().unwrap_or(f64::NAN);
            let mut all = vau::play::score(&song).expect("score").0;
            set(&mut all);
            let x = compose::pattern::measure::render(&all, 1.0).expect("render");
            let drops: Vec<f32> = all.chart.sections.iter().filter(|s| s.role == ScoreRole::Hard).flat_map(|s| {
                let (i, j) = (2 * frame(s.span.from().to_f64(), bpm, RATE_F), 2 * frame(s.span.to().to_f64(), bpm, RATE_F));
                x.get(i.min(x.len())..j.min(x.len())).unwrap_or(&[]).to_vec()
            }).collect();
            let (sb, sa) = (spectrum_of(&mono_of(&b), RATE_F), spectrum_of(&mono_of(&drops), RATE_F));
            println!("KICK {genre} {style} {n} {tag}: kicks over bass {} : p10 {:.1} median {:.1} p90 {:.1} dB | bass alone {:.1} LUFS 2-6k {:.2}% | band {:.1} LUFS shares {:?}", over.len(), q(0.1), q(0.5), q(0.9), dsp::measure::loudness(&b, RATE_F), sb.shares[4], dsp::measure::loudness(&x, RATE_F), sa.shares.map(|v| (v * 10.0).round() / 10.0));
        }
    }
}

fn bass_ring(p: &vau::play::Player) -> f32 {
    match p.instrument {
        vau::play::Instrument::Sound(compose::pattern::tower::genre::Sound::Guitar(g)) => g.patch.ring,
        _ => f32::NAN,
    }
}

/// Scratch: guitar notes written joined, 20 songs a genre: how many there are,
/// how many start as another note of that player ends (within a 64th).
fn cmd_joined() {
    use compose::pattern::tower::genre::Sound;
    use vau::{music::What, play::Instrument};
    for genre in vau::GENRES {
        let mut by: std::collections::BTreeMap<&str, [usize; 5]> = Default::default();
        let (mut songs, mut refused) = (0, 0);
        for n in 1..=20u64 {
            let Ok(song) = vau::page(genre, n).and_then(|p| vau::song("s", &p, vau::shelf).map_err(|e| e.to_string())) else { refused += 1; continue };
            songs += 1;
            for p in &song.players {
                let Instrument::Sound(Sound::Guitar(g)) = p.instrument else { continue };
                let mut notes: Vec<(f64, f64, f64, bool)> = Vec::new();
                for e in &song.music.events {
                    if e.part.as_ref() != Some(&p.name) { continue }
                    if let What::Note { pitch, joined, .. } = &e.what {
                        let at = e.at.to_f64();
                        notes.push((at, at + e.len.to_f64(), f64::from(*pitch), *joined));
                    }
                }
                let c = by.entry(g.name).or_default();
                c[0] += notes.len();
                for a in notes.iter().filter(|a| a.3) {
                    c[1] += 1;
                    c[4] += usize::from(notes.iter().any(|b| b.0 > a.0 && (a.1 - b.0).abs() < 1.0 / 64.0 && b.2 != a.2));
                    let before = notes.iter().find(|b| b.0 < a.0 && (b.1 - a.0).abs() < 1.0 / 64.0);
                    if let Some(b) = before { c[2] += 1; c[3] += usize::from(b.2 != a.2); }
                }
            }
        }
        println!("{genre}: {songs} songs, {refused} refused: guitar [notes, joined, touching the note before, at another pitch, next touches at another pitch] {by:?}");
    }
}

/// Scratch: each guitar part of the songs as its strings give it and as its rig
/// does, 10 s from the first hard section, one take, mono f32.
fn cmd_parts() {
    use compose::pattern::score::Part;
    for (genre, style, n) in [
        ("thall", "void", 1), ("thall", "doom", 1), ("thall", "deathcore", 1), ("thall", "deathcore", 2),
        ("thall", "melodeath", 1), ("black metal", "raw", 1), ("black metal", "atmospheric", 1),
        ("black metal", "depressive", 1), ("black metal", "raw", 2), ("black metal", "atmospheric", 2),
        ("thall", "melodeath", 2), ("thall", "doom", 2),
    ] {
        let page = vau::page_as(genre, style, n).expect("page_as");
        let song = vau::song("song", &page, vau::shelf).expect("song");
        let score = vau::play::score(&song).expect("score").0;
        let hard = (score.chart.sections.iter()).find(|s| s.role == ScoreRole::Hard).map_or(0.0, |s| s.span.from().to_f64());
        let bpm = score.chart.bpm.get();
        let from = frame(hard, bpm, RATE_F);
        for (k, (name, part)) in score.parts().iter().enumerate() {
            let Part::Guitars(g) = part else { continue };
            let kind = song.players.iter().find(|p| *p.name == **name).map_or("", |p| match p.instrument {
                vau::play::Instrument::Sound(compose::pattern::tower::genre::Sound::Guitar(g)) => g.name, _ => "" });
            let pool = g.guitar.strings.map_or(16, usize::from);
            let d = dsp::Guitar::for_node(RATE_F, g.guitar.patch, g.guitar.lowest, g.guitar.seed, pool);
            let mut d = if g.guitar.strings.is_none() { d.as_keys() } else { d };
            let mut rig = g.guitar.patch.voicing.map(|v| dsp::guitar::rig(RATE_F, v));
            let mut ev: Vec<(usize, u64, bool)> = Vec::new();
            for (i, x) in g.notes.iter().enumerate() {
                let (a, b) = (frame(x.at.to_f64(), bpm, RATE_F), frame(x.at.to_f64() + x.len.to_f64(), bpm, RATE_F));
                if a + 1000 >= from && a < from + 10 * RATE as usize { ev.push((a, i as u64, true)); ev.push((b, i as u64, false)); }
            }
            if ev.len() < 12 { continue }
            ev.sort_by_key(|e| (e.0, e.2));
            let (mut dry, mut amp, mut next) = (Vec::new(), Vec::new(), 0);
            for t in from.saturating_sub(1000)..from + 10 * RATE as usize {
                while let Some(&(at, i, on)) = ev.get(next).filter(|e| e.0 <= t) {
                    let _ = at;
                    if on {
                        let x = &g.notes[i as usize];
                        let hold = ((x.len.to_f64()) * 240.0 / bpm * f64::from(RATE)) as u64;
                        d.start(i + 1, x.v.touch, (dsp::hz(x.v.pitch.get() as f32), x.v.vel.get()), hold.max(1), false, 0);
                    } else { d.release(i + 1); }
                    next += 1;
                }
                let x = d.run_takes()[0];
                dry.push(x);
                amp.push(rig.as_mut().map_or(x, |r| r.run(x)));
            }
            let tag = format!("{}-{style}-{n}_{k}_{}", genre.replace(' ', "-"), kind.replace(' ', "-"));
            for (what, x) in [("dry", &dry), ("amp", &amp)] {
                let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(format!("{tag}_{what}.f32"), bytes).unwrap();
            }
            let trem = g.notes.iter().filter(|x| x.v.touch == dsp::Touch::Tremolo).count();
            println!("PART {tag} notes {} tremolo {trem} contact {}", g.notes.len(), g.guitar.patch.contact);
        }
    }
}

/// Scratch: every guitar reviewed, songs whole, and their guitars alone.
fn cmd_guitars() {
    for p in synth::instruments::node::guitar::PRESETS {
        let mut line = format!("RAW {:13}", p.name);
        for m in [28.0f32, 39.0, 50.0, 61.0, 72.0, 83.0] {
            let l = |vel: f32| {
                let mut g = dsp::Guitar::for_node(RATE_F, p.patch, 28.0, 0x5EED, 8);
                let v = p.patch.voicing.unwrap_or(dsp::Voicing::RHYTHM);
                let (mut a, mut b) = (dsp::guitar::rig(RATE_F, v), dsp::guitar::rig(RATE_F, v));
                g.start(1, dsp::Touch::Picked, (dsp::hz(m), vel), 38_400, false, 0);
                let mut x = Vec::new();
                for i in 0..RATE as usize {
                    if i == 38_400 { g.release(1); }
                    let [l, r] = g.run_takes();
                    let rigged = p.patch.voicing.is_some();
                    x.extend(if rigged { [a.run(l), b.run(r)] } else { [l, r] });
                }
                dsp::measure::loudness(&x, RATE_F)
            };
            let h = l(0.9);
            line += &format!(" {h:6.2}({:4.1})", h - l(0.3));
        }
        println!("{line}");
    }
     for name in ["bassgtr"] {
        cmd_review(name, false, None);
    }
    for (genre, style, n) in [
        ("thall", "void", 1), ("thall", "doom", 1), ("thall", "deathcore", 1), ("thall", "deathcore", 2),
        ("thall", "melodeath", 1), ("black metal", "raw", 1), ("black metal", "atmospheric", 1),
        ("black metal", "depressive", 1),
    ] {
        let tag = format!("{}-{style}-{n}", genre.replace(' ', "-"));
        cmd_song(genre, style, n, Some(&format!("{tag}-whole.wav")));
        let page = vau::page_as(genre, style, n).expect("page_as");
        let song = vau::song("song", &page, vau::shelf).expect("song");
        let guitars: Vec<_> = (song.players.iter())
            .filter(|p| matches!(p.instrument, vau::play::Instrument::Sound(compose::pattern::tower::genre::Sound::Guitar(g)) if g.patch.voicing.is_some() && g.name == "bassgtr"))
            .cloned()
            .collect();
        let whole = vau::play::score(&song).expect("score").0;
        let hard = (whole.chart.sections.iter()).find(|s| s.role == ScoreRole::Hard).map_or(0.0, |s| s.span.from().to_f64());
        for p in &guitars {
            let mut alone = song.clone();
            alone.music.events.retain(|e| e.part.is_none() || e.part.as_ref() == Some(&p.name));
            alone.press = (0.0, 0.0);
            let Ok((score, _)) = vau::play::score(&alone) else { continue };
            let Ok(audio) = compose::pattern::measure::render(&score, 1.0) else { continue };
            let i = 2 * frame(hard, score.chart.bpm.get(), RATE_F);
            let clip = audio.get(i.min(audio.len())..(i + 2 * 12 * RATE as usize).min(audio.len())).unwrap_or(&[]);
            let sp = spectrum_of(&mono_of(clip), RATE_F);
            let kind = match p.instrument { vau::play::Instrument::Sound(compose::pattern::tower::genre::Sound::Guitar(g)) => g.name, _ => "" };
            let (raw, _) = write_wav_equal_lufs(&format!("{tag}-{}.wav", p.name), clip, RATE, -18.0);
            println!("ALONE {tag} {} ({kind}): {raw:.1} LUFS crest {:.1} bands {:?} cent {:.0}", p.name, crest_db(clip), sp.shares.map(|x| (x * 10.0).round() / 10.0), sp.centroid_hz);
        }
    }
}

fn usage() {
    eprintln!(
        "Usage:
  probe list
  probe review <instrument> [--vau] [--wav out.wav]
  probe song <genre> <style> <n> [--wav out.wav]
  probe page <file.vau> [--wav out.wav]
  probe compare <ref.wav> <ours.wav>"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        std::process::exit(2);
    }
    let mut wav_out: Option<String> = None;
    let mut force_vau = false;
    let mut pos: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--wav" if i + 1 < args.len() => {
                wav_out = Some(args[i + 1].clone());
                i += 2;
            }
            "--vau" => {
                force_vau = true;
                i += 1;
            }
            other => {
                pos.push(other);
                i += 1;
            }
        }
    }
    match pos.as_slice() {
        ["list"] => cmd_list(),
        ["guitars"] => cmd_guitars(),
        ["parts"] => cmd_parts(),
        ["kick", which] => cmd_kick(which),
        ["joined"] => cmd_joined(),
        ["review", name] => cmd_review(name, force_vau, wav_out.as_deref()),
        ["song", genre, style, n] => {
            let n: u64 = n.parse().expect("song number");
            cmd_song(genre, style, n, wav_out.as_deref());
        }
        ["page", file] => cmd_page(file, wav_out.as_deref()),
        ["compare", r, o] => cmd_compare(r, o),
        _ => {
            usage();
            std::process::exit(2);
        }
    }
}
