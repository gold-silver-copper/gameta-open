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
    /// The dearest 0.3 s on end, and the dearest block, as shares of the time
    /// they last.
    worst_third: f64,
    worst_block: f64,
    /// Where the dearest 0.3 s is (s).
    worst_at: f64,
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
    let lasts = BLOCK_FRAMES as f64 / f64::from(RATE_F) * 1e6;
    let many = ((0.3 * f64::from(RATE_F)) / BLOCK_FRAMES as f64).round() as usize;
    let (mut worst_third, mut worst_at) = (0.0f64, 0.0);
    let mut sum: f64 = times_us.iter().take(many).sum();
    for k in 0..times_us.len().saturating_sub(many) {
        let share = sum / (many as f64 * lasts);
        if share > worst_third {
            (worst_third, worst_at) = (share, k as f64 * lasts / 1e6);
        }
        sum += times_us[k + many] - times_us[k];
    }
    let worst_block = times_us.iter().copied().fold(0.0, f64::max) / lasts;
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
            worst_third,
            worst_block,
            worst_at,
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

/// REFERENCE: what no family has changed, through the whole engine: a 909, a
/// supersaw and the hall for ten seconds; the mean of its blocks (us), the best
/// of three.
fn reference() -> f64 {
    let t = "(phrase p (grid (kick \"X---X---X---X---\") (snare \"----X-------X---\") (hats \"x-x-x-x-x-x-x-x-\")))
        (song t (bpm 120) (key d minor) (players (d tr909 (room -10)) (s supersaw-lead (room -8)))
          (section 4 full (d (loop p)) (s (loop (tune (1 2) (3 2) (5 2) (4 2))))))";
    let song = vau::song("t", t, |_| None).unwrap_or_else(|e| panic!("{e}"));
    let score = vau::play::score(&song)
        .unwrap_or_else(|e| panic!("{}", e.0))
        .0;
    let built = lower(&score).unwrap_or_else(|e| panic!("{}", e.0));
    let frames = 10 * RATE as usize;
    (0..3)
        .map(|_| render_timed(&built, frames).map_or(f64::NAN, |(_, c)| c.mean_us))
        .fold(f64::INFINITY, f64::min)
}

/// The page's players as it hires them.
fn built_players(page: &str) -> String {
    let from = page.find("(players").map_or("", |i| &page[i..]);
    let line: String = from.chars().take(2000).collect();
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `songs GENRE N [GENRE N]..`: each song's loudness and cost, one line each.
fn cmd_songs(list: &[String]) {
    for pair in list.chunks_exact(2) {
        let genre = pair[0].replace('-', " ");
        let Ok(n) = pair[1].parse::<u64>() else {
            continue;
        };
        // (`trap:pluggnb` is a style by its name.)
        let (genre, asked) = match genre.split_once(':') {
            Some((g, s)) => (g.to_owned(), Some(s.to_owned())),
            None => (genre, None),
        };
        let style = (asked.clone()).unwrap_or_else(|| vau::style(&genre, n).unwrap_or_default());
        let made = match &asked {
            Some(s) => vau::styled(&genre, s, n),
            None => vau::piece(&genre, n),
        };
        let score = match made {
            Ok(p) => p.score,
            Err(e) => {
                println!("SONG {genre} {n} REFUSED {e}");
                continue;
            }
        };
        let built = match lower(&score) {
            Ok(b) => b,
            Err(e) => {
                println!("SONG {genre} {n} REFUSED {}", e.0);
                continue;
            }
        };
        let page = match &asked {
            Some(s) => vau::page_as(&genre, s, n),
            None => vau::page(&genre, n),
        }
        .unwrap_or_default();
        let bowed = [
            "(lead cello",
            " cello)",
            " viola)",
            " violin)",
            "double-bass",
            "bowed-low",
            " cello ",
            " viola ",
            " violin ",
        ]
        .iter()
        .any(|w| page.contains(w));
        let players = built_players(&page);
        let bpm = score.chart.bpm.get();
        let end = frame(score.chart.end.to_f64(), bpm, RATE_F) + (1.5 * RATE_F) as usize;
        let late = built.latency() as usize;
        let before = reference();
        let Ok((all, cost)) = render_timed(&built, end + late) else {
            println!("SONG {genre} {n} REFUSED by the engine");
            continue;
        };
        let machine = 0.5 * (before + reference());
        let full = all.get(late * 2..).unwrap_or(&[]);
        let hard: Vec<f32> = (score.chart.sections.iter())
            .filter(|s| s.role == ScoreRole::Hard)
            .flat_map(|s| {
                let at = |q: compose::pattern::time::Q| {
                    frame(q.to_f64(), bpm, RATE_F).min(full.len() / 2)
                };
                let (a, b) = (at(s.span.from()), at(s.span.to()));
                full[2 * a..2 * b.max(a)].to_vec()
            })
            .collect();
        let hard = if hard.is_empty() { full } else { &hard[..] };
        println!(
            "SONG {genre} | {style} | {n} | lufs {:.2} | hard {:.2} | tp {:.2} | mean {:.0} p99 {:.0} machine {machine:.0} | r_mean {:.3} r_p99 {:.3} | third {:.3} at {:.1} block {:.3} | bad {} | bowed {bowed} {players}",
            dsp::measure::loudness(full, RATE_F),
            dsp::measure::loudness(hard, RATE_F),
            amp_db(f64::from(dsp::measure::true_peak(full))),
            cost.mean_us,
            cost.p99_us,
            cost.mean_us / machine,
            cost.p99_us / machine,
            cost.worst_third,
            cost.worst_at,
            cost.worst_block,
            click_metrics(full).non_finite
        );
    }
}

/// `near`: every instrument on the same notes, at one loudness, and how far
/// each is from each (dB between their spectra, stroke, start and ring).
fn cmd_near() {
    use std::io::Write;
    let mut names = vau::play::instruments();
    names.sort();
    names.dedup();
    let edges: Vec<(f32, f32)> = (0..22)
        .map(|k| {
            (
                40.0 * 2f32.powf(k as f32 * 0.4),
                40.0 * 2f32.powf((k + 1) as f32 * 0.4),
            )
        })
        .collect();
    let feel = |x: &[f32]| -> Vec<f32> {
        let peak = x.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-9);
        let at = x.iter().position(|v| v.abs() > 0.02 * peak).unwrap_or(0);
        let x = &x[at..];
        let ms = |a: usize, b: usize| x.get(a * 48..(b * 48).min(x.len())).unwrap_or(&[]);
        let mut all = Vec::new();
        for (a, b) in [(0, 60), (60, 300), (300, 900)] {
            let p = dsp::measure::band_power(ms(a, b), RATE_F, 2048, 512, &edges);
            let sum: f32 = p.iter().sum::<f32>().max(1e-20);
            all.extend(p.iter().map(|p| 10.0 * (p / sum).max(1e-6).log10()));
        }
        let whole = dsp::measure::rms(x).max(1e-9);
        for (a, b) in [
            (0, 10),
            (10, 30),
            (30, 80),
            (80, 200),
            (200, 400),
            (400, 700),
            (700, 1000),
        ] {
            let r = dsp::measure::rms(ms(a, b)) / whole;
            // (A stroke's shape weighs as much as its colour.)
            all.extend([20.0 * r.max(1e-3).log10(); 5]);
        }
        all
    };
    let mut felt: Vec<(String, bool, Vec<f32>)> = Vec::new();
    for name in &names {
        let say = |line: &str, kit: bool| -> Option<Vec<f32>> {
            let part = if kit {
                format!("(grid {line})")
            } else {
                line.to_owned()
            };
            let t = format!(
                "(song t (bpm 60) (key d minor) (press 1 0) (players (it {name} (room -80))) (section 1 full (it {part})))"
            );
            let song = vau::song("t", &t, |_| None).ok()?;
            let score = vau::play::score(&song).ok()?.0;
            let audio = compose::pattern::measure::render(&score, 0.5).ok()?;
            let m = mono_of(&audio);
            (m.iter().any(|v| v.abs() > 1e-5)).then_some(m)
        };
        let split = |m: Vec<f32>| -> Vec<f32> {
            let beat = RATE_F as usize;
            m.chunks(beat).take(4).flat_map(&feel).collect()
        };
        let notes = say(
            "(tune (1 1) (5 1 hard) (low (tune (1 1))) (3 1 soft))",
            false,
        )
        .or_else(|| say("(tune (1 1) (5 1 hard) (1 1) (3 1 soft))", false));
        let kit = say(
            "(kick \"X---\") (snare \"-X--\") (hats \"--X-\") (crash \"---X\")",
            true,
        );
        match (kit, notes) {
            (Some(k), None) => felt.push((name.clone(), true, split(k))),
            (_, Some(n)) => felt.push((name.clone(), false, split(n))),
            _ => println!("NEAR {name}: not heard"),
        }
    }
    let mut out = std::fs::File::create("pairs.txt").expect("pairs");
    for (i, (a, ka, fa)) in felt.iter().enumerate() {
        let mut best = (f32::INFINITY, "");
        for (j, (b, kb, fb)) in felt.iter().enumerate() {
            if i == j || ka != kb || fa.len() != fb.len() {
                continue;
            }
            let d = (fa
                .iter()
                .zip(fb)
                .map(|(x, y)| (x - y) * (x - y))
                .sum::<f32>()
                / fa.len() as f32)
                .sqrt();
            if j > i {
                writeln!(out, "{a} {b} {d:.3}").expect("pairs");
            }
            if d < best.0 {
                best = (d, b);
            }
        }
        println!("NEAR {a} -> {} {:.2}", best.1, best.0);
    }
}

/// `thall NAME..`: void and doom with their sub played by each of these.
fn cmd_thall(names: &[String]) {
    let low = |x: &[f32]| -> Vec<f32> {
        let mut f = [
            dsp::Biquad::highpass(RATE_F, 28.0, 0.707),
            dsp::Biquad::lowpass(RATE_F, 100.0, 0.707),
            dsp::Biquad::lowpass(RATE_F, 100.0, 0.707),
        ];
        (mono_of(x).iter())
            .map(|v| f.iter_mut().fold(*v, |y, b| dsp::Part::run(b, y)))
            .collect()
    };
    for (style, n) in [("void", 1), ("doom", 1), ("doom", 2)] {
        let page = vau::page_as("thall", style, n).expect("page");
        for name in names {
            let text = page.replace("808-bass", name);
            let song = vau::song("song", &text, vau::shelf).unwrap_or_else(|e| panic!("{e}"));
            let mut sub = song.clone();
            sub.music
                .events
                .retain(|e| e.part.as_deref().is_none_or(|p| p == "sub"));
            sub.press = (0.0, 0.0);
            let play = |s: &vau::play::Song| {
                let score = vau::play::score(s).unwrap_or_else(|e| panic!("{}", e.0)).0;
                let bpm = score.chart.bpm.get();
                let x = compose::pattern::measure::render(&score, 1.0)
                    .unwrap_or_else(|e| panic!("{}", e.0));
                (x, bpm)
            };
            let (mix, bpm) = play(&song);
            let (alone, _) = play(&sub);
            let (lm, la) = (low(&mix), low(&alone));
            let step = (0.25 * RATE_F) as usize;
            let levels = |x: &[f32]| -> Vec<f64> {
                x.chunks(step)
                    .map(|c| amp_db(f64::from(dsp::measure::rms(c))))
                    .collect()
            };
            let bar = 240.0 / bpm;
            // The sub's notes: how far down it is as each ends, and the mix's
            // bottom in the last quarter second of the long ones.
            let mut notes: Vec<(f64, f64)> = (sub.music.events.iter())
                .filter(|e| matches!(e.what, vau::music::What::Note { .. }))
                .map(|e| (e.at.to_f64() * bar, e.len.to_f64() * bar))
                .collect();
            notes.sort_by(|a, b| a.0.total_cmp(&b.0));
            let at = |x: &[f32], t: f64| -> f64 {
                let i = ((t * f64::from(RATE_F)) as usize).min(x.len());
                amp_db(f64::from(dsp::measure::rms(&x[i..(i + step).min(x.len())])))
            };
            let long: Vec<&(f64, f64)> = notes.iter().filter(|n| n.1 >= 2.0).collect();
            let falls: Vec<f64> = long
                .iter()
                .map(|n| at(&la, n.0 + n.1 - 0.3) - at(&la, n.0 + 0.1))
                .collect();
            let ends: Vec<f64> = long.iter().map(|n| at(&lm, n.0 + n.1 - 0.3)).collect();
            let longest = notes.iter().map(|n| n.1).fold(0.0, f64::max);
            let sounding: Vec<f64> = levels(&lm);
            println!(
                "THALL {style} {n} {name}: mix {:.2} LUFS, sub alone {:.2} LUFS, its bottom {:.2} dB | mix bottom p10 {:.1} p25 {:.1} p50 {:.1} | notes {} longest {longest:.1} s, long {} fall p50 {:.1} p90 {:.1} | mix bottom at their ends p10 {:.1} p50 {:.1}",
                dsp::measure::loudness(&mix, RATE_F),
                dsp::measure::loudness(&alone, RATE_F),
                amp_db(f64::from(dsp::measure::rms(&la))),
                percentile(sounding.clone(), 0.10),
                percentile(sounding.clone(), 0.25),
                percentile(sounding, 0.50),
                notes.len(),
                long.len(),
                percentile(falls.clone(), 0.5),
                percentile(falls, 0.1),
                percentile(ends.clone(), 0.1),
                percentile(ends, 0.5),
            );
        }
    }
}

/// `costs`: each instrument alone, struck and held: its block's cost.
fn cmd_costs() {
    let mut names = vau::play::instruments();
    names.sort();
    names.dedup();
    let machine = reference();
    println!("machine {machine:.0}");
    for name in &names {
        let try_it = |part: &str| -> Option<CostMetrics> {
            let t = format!(
                "(song t (bpm 90) (key d minor) (players (it {name})) (section 3 full (it {part})))"
            );
            let song = vau::song("t", &t, |_| None).ok()?;
            let score = vau::play::score(&song).ok()?.0;
            let built = lower(&score).ok()?;
            let (x, cost) = render_timed(&built, 8 * RATE as usize).ok()?;
            x.iter().any(|v| v.abs() > 1e-5).then_some(cost)
        };
        let cost = try_it("(tune (1 1/2) (3 1/2) (5 1/2) (1 1/2) (4 1) (6 1) (5 1/4) (3 1/4) (1 1/4) (2 1/4) (1 3))")
            .or_else(|| try_it("(grid (kick \"X---X---X-X-X---\") (snare \"----X-------X---\") (hats \"xxxxxxxxxxxxxxxx\") (crash \"X-------X-------\"))"));
        match cost {
            Some(c) => println!(
                "COSTS {name} mean {:.1} p99 {:.1} max {:.1}",
                c.mean_us, c.p99_us, c.max_us
            ),
            None => println!("COSTS {name} silent"),
        }
    }
}

/// `tails`: every instrument holds a note 14 s, rests 14 s: what its blocks
/// cost at the end of the one and of the other.
fn cmd_tails() {
    machine_says();
    let mut names = vau::play::instruments();
    names.sort();
    names.dedup();
    for name in &names {
        let try_it = |part: &str| -> Option<Vec<f64>> {
            let t = format!(
                "(song t (bpm 60) (key d minor) (players (it {name})) (section 8 full (it {part})))"
            );
            let song = vau::song("t", &t, |_| None).ok()?;
            let score = vau::play::score(&song).ok()?.0;
            let built = lower(&score).ok()?;
            let channels = usize::from(built.channels()).max(2);
            let cfg = Config {
                rate: built.rate(),
                channels: u16::try_from(channels).ok()?,
                ..Config::default()
            };
            let (mut host, engine) = Host::new(&cfg).ok()?;
            host.seek_at(&built, EngineFrame(0), SongFrame(0)).ok()?;
            let mut r = Render::new(engine);
            let mut block = vec![0.0f32; BLOCK_FRAMES * channels];
            let mut all = Vec::new();
            let mut loud = 0.0f32;
            for _ in 0..(28 * RATE as usize / BLOCK_FRAMES) {
                let t0 = Instant::now();
                r.pull(&mut block, channels);
                all.push(t0.elapsed().as_secs_f64() * 1e6);
                loud = block.iter().fold(loud, |a, b| a.max(b.abs()));
            }
            (loud > 1e-4).then_some(all)
        };
        let all = try_it("(tune (1 14) (- 18))").or_else(|| {
            try_it("(grid (kick \"X\") (snare \"-X\") (hats \"--X-\") (crash \"---X\"))")
        });
        let Some(all) = all else {
            println!("TAIL {name} silent");
            continue;
        };
        let at = |a: f64, b: f64| -> f64 {
            let k = |t: f64| (t * f64::from(RATE_F) / BLOCK_FRAMES as f64) as usize;
            let mut v = all[k(a)..k(b).min(all.len())].to_vec();
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let each: Vec<String> = [
            (2.0, 4.0),
            (11.0, 13.5),
            (15.0, 17.0),
            (17.0, 19.0),
            (19.0, 21.0),
            (21.0, 24.0),
            (24.0, 27.5),
        ]
        .iter()
        .map(|(a, b)| format!("{:.0}", at(*a, *b)))
        .collect();
        println!("TAIL {name} {}", each.join(" "));
    }
}

/// What this machine is, and whether numbers next to zero are zero on it.
fn machine_says() {
    let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = info
        .lines()
        .find(|l| l.starts_with("model name"))
        .unwrap_or("?");
    let small = std::hint::black_box(1.0e-30f32) * std::hint::black_box(1.0e-10f32);
    println!(
        "MACHINE {model} | next to zero is {}",
        if small == 0.0 { "ZERO" } else { "kept" }
    );
}

/// `who GENRE:STYLE N ..`: a song's players, each alone in its own part.
fn cmd_who(list: &[String]) {
    for pair in list.chunks_exact(2) {
        let (genre, style) = pair[0].split_once(':').expect("genre:style");
        let genre = genre.replace('-', " ");
        let n: u64 = pair[1].parse().expect("a number");
        let page = vau::page_as(&genre, style, n).expect("page");
        let song = vau::song("song", &page, vau::shelf).unwrap_or_else(|e| panic!("{e}"));
        machine_says();
        println!("WHO {genre} {style} {n} machine {:.0}", reference());
        {
            let score = vau::play::score(&song)
                .unwrap_or_else(|e| panic!("{}", e.0))
                .0;
            let built = lower(&score).unwrap_or_else(|e| panic!("{}", e.0));
            let end = frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE_F);
            if let Ok((_, c)) = render_timed(&built, end) {
                println!(
                    "ALONE ALL | mean {:.0} p99 {:.0} max {:.0} | third {:.3} at {:.1}",
                    c.mean_us, c.p99_us, c.max_us, c.worst_third, c.worst_at
                );
            }
        }
        println!("PLAYERS {}", built_players(&page));
        for p in &song.players {
            let mut alone = song.clone();
            alone
                .music
                .events
                .retain(|e| e.part.as_ref().is_none_or(|w| *w == p.name));
            let score = vau::play::score(&alone)
                .unwrap_or_else(|e| panic!("{}", e.0))
                .0;
            let Ok(built) = lower(&score) else { continue };
            let end = frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE_F);
            let Ok((_, c)) = render_timed(&built, end) else {
                continue;
            };
            println!(
                "ALONE {} {:?} | mean {:.0} p99 {:.0} max {:.0} | third {:.3} at {:.1}",
                p.name, p.instrument, c.mean_us, c.p99_us, c.max_us, c.worst_third, c.worst_at
            );
        }
    }
}

/// `dump GENRE:STYLE N ..`: whole songs as they are, 32-bit float.
fn cmd_dump(list: &[String]) {
    for pair in list.chunks_exact(2) {
        let (genre, style) = pair[0].split_once(':').expect("genre:style");
        let genre = genre.replace('-', " ");
        let n: u64 = pair[1].parse().expect("a number");
        let page = vau::page_as(&genre, style, n).expect("page");
        let song = vau::song("song", &page, vau::shelf).unwrap_or_else(|e| panic!("{e}"));
        let score = vau::play::score(&song)
            .unwrap_or_else(|e| panic!("{}", e.0))
            .0;
        let x =
            compose::pattern::measure::render(&score, 1.0).unwrap_or_else(|e| panic!("{}", e.0));
        let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
        let name = format!("{}-{style}-{n}.f32", genre.replace(' ', "-"));
        std::fs::write(&name, bytes).expect("written");
        println!("DUMP {name} {}", x.len());
    }
}

/// `trap NAME ..`: which code reckons next to nothing while a note is held 14 s and rests 14.
fn cmd_trap(names: &[String]) {
    machine_says();
    for name in names {
        let t = format!("(song t (bpm 60) (key d minor) (players (it {name})) (section 8 full (it (tune (1 14) (- 18)))))");
        let song = vau::song("t", &t, |_| None).unwrap_or_else(|e| panic!("{e}"));
        let score = vau::play::score(&song).unwrap_or_else(|e| panic!("{}", e.0)).0;
        let built = lower(&score).unwrap_or_else(|e| panic!("{}", e.0));
        let channels = usize::from(built.channels()).max(2);
        let cfg = Config { rate: built.rate(), channels: channels as u16, ..Config::default() };
        let (mut host, engine) = Host::new(&cfg).ok().expect("host");
        host.seek_at(&built, EngineFrame(0), SongFrame(0)).ok().expect("seek");
        let mut r = Render::new(engine);
        let mut block = vec![0.0f32; BLOCK_FRAMES * channels];
        dsp::trap::FOUND.lock().unwrap().clear();
        dsp::trap::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        for k in 0..(28 * RATE as usize / BLOCK_FRAMES) {
            r.pull(&mut block, channels);
            dsp::trap::look("after the block");
            if k % 172 == 0 {
                println!("LEVEL {name} {k} s {:.1} peak {:e}", k as f64 * BLOCK_FRAMES as f64 / RATE_F as f64, block.iter().fold(0.0f32, |a, b| a.max(b.abs())));
            }
        }
        dsp::trap::ON.store(false, std::sync::atomic::Ordering::Relaxed);
        let found = dsp::trap::FOUND.lock().unwrap();
        let mut all: Vec<_> = found.iter().collect();
        all.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
        for (what, (n, a, b)) in all {
            println!("TRAP {name} {n} times {:.1}..{:.1} s: {what}", *a as f64 / RATE_F as f64, *b as f64 / RATE_F as f64);
        }
    }
}

pub fn main() {
    println!("REFERENCE: {:.1} us", reference());
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("songs") => return cmd_songs(&args[1..]),
        Some("near") => return cmd_near(),
        Some("dump") => return cmd_dump(&args[1..]),
        Some("trap") => return cmd_trap(&args[1..]),
        Some("tails") => return cmd_tails(),
        Some("who") => return cmd_who(&args[1..]),
        Some("costs") => return cmd_costs(),
        Some("thall") => return cmd_thall(&args[1..]),
        _ => {}
    }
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
