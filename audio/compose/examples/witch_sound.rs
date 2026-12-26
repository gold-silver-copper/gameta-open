//! Fast parallel scratch sound probe:
//! 1. Old trap baseline (5 styles x 6 songs = 30 songs, `long-808`).
//! 2. Calibration of `808-spinz`, `808-zay`, `808-glide`, `808-blown`, `808-screw`
//!    against `long-808` in trap drops (5 styles x 3 songs = 15 songs).
//! 3. Verification of each calibrated 808 alone, under its assigned style's own drums,
//!    and in the full song mix.

#![allow(dead_code, unused)]
use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::score::{Role, Score};
use compose::pattern::time::Q;
use compose::vau;
use dsp::Part as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use synth::instruments::Kind;

const RATE_F: f32 = RATE as f32;
const STYLES: [&str; 4] = ["drag", "chapel", "static", "hex"];
const EIGHTS: [&str; 5] = [
    "808-spinz",
    "808-zay",
    "808-glide",
    "808-blown",
    "808-screw",
];
// Assigned 808 per trap style:
// atlanta -> 808-spinz (0), ukdrill -> 808-glide (2), phonk -> 808-zay (1),
// pluggnb -> 808-screw (4), rage -> 808-blown (3).
const STYLE_EIGHT: [(&str, usize); 5] = [
    ("atlanta", 0),
    ("ukdrill", 2),
    ("phonk", 1),
    ("pluggnb", 4),
    ("rage", 3),
];

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-10).log10()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.retain(|x| x.is_finite());
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => v[n / 2],
        n => 0.5 * (v[n / 2 - 1] + v[n / 2]),
    }
}

fn frames(audio: &[f32], bpm: f64, (a, b): (f64, f64)) -> (usize, usize) {
    let n = audio.len() / 2;
    let i = frame(a, bpm, RATE_F).min(n);
    (i, frame(b, bpm, RATE_F).min(n).max(i))
}

fn extract_stereo(audio: &[f32], bpm: f64, spans: &[(f64, f64)]) -> Vec<f32> {
    let mut out = Vec::new();
    for &s in spans {
        let (i, j) = frames(audio, bpm, s);
        if j > i {
            out.extend_from_slice(&audio[2 * i..2 * j]);
        }
    }
    out
}

fn mono_of(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect()
}

struct Spectrum {
    /// Band shares in %: <60, 60-120, 120-400, 400-2k, 2k-6k, >6k Hz.
    shares: [f64; 6],
    /// Power in 100-400 Hz (raw average bin power).
    p_100_400: f64,
    /// Magnitude-weighted spectral centroid (Hz).
    centroid_hz: f64,
}

fn spectrum_of(stereo: &[f32]) -> Spectrum {
    let mono = mono_of(stereo);
    let n = 8192usize;
    let hop = 4096usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let mut bands = [0.0f64; 6];
    let mut p_100_400 = 0.0f64;
    let mut total_p = 0.0f64;
    let mut mag_f = 0.0f64;
    let mut mag_sum = 0.0f64;
    let mut count = 0u64;
    dsp::measure::spectra(&mono, n, hop, |bins| {
        count += 1;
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
            if (100.0..400.0).contains(&hz) {
                p_100_400 += pf;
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
    }
    let scale = 2.0 / (0.375 * (n as f64).powi(2) * count.max(1) as f64);
    Spectrum {
        shares,
        p_100_400: p_100_400 * scale,
        centroid_hz: if mag_sum > 0.0 {
            mag_f / mag_sum
        } else {
            f64::NAN
        },
    }
}

/// Crest factor (dB): 20 * log10(peak / rms).
fn crest_db(stereo: &[f32]) -> f64 {
    let pk = f64::from(dsp::measure::peak(stereo));
    let rms = f64::from(dsp::measure::rms(stereo));
    if rms <= 1e-12 {
        f64::NAN
    } else {
        amp_db(pk / rms)
    }
}

/// Side over middle under 120 Hz (dB) over `spans`.
fn low_side_db(audio: &[f32], bpm: f64, spans: &[(f64, f64)]) -> f64 {
    let mut f = [0; 4].map(|_| dsp::Biquad::lowpass(RATE_F, 120.0, 0.707));
    let mut held = vec![(0.0f32, 0.0f32); audio.len() / 2];
    for (i, x) in audio.chunks_exact(2).enumerate() {
        let [a, b, c, d] = &mut f;
        held[i] = (b.run(a.run(x[0])), d.run(c.run(x[1])));
    }
    let (mut mid, mut side) = (0.0f64, 0.0f64);
    for &s in spans {
        let (i, j) = frames(audio, bpm, s);
        for &(l, r) in &held[i..j] {
            mid += f64::from(0.5 * (l + r)).powi(2);
            side += f64::from(0.5 * (l - r)).powi(2);
        }
    }
    if mid <= 1e-20 {
        f64::NAN
    } else {
        db(side / mid)
    }
}

/// Max |L - R| level balance (dB) across sections with non-trivial energy.
fn max_section_lr_db(audio: &[f32], score: &Score) -> f64 {
    let bpm = score.chart.bpm.get();
    let mut worst = 0.0f64;
    for s in &score.chart.sections {
        let (i, j) = frames(audio, bpm, (s.span.from().to_f64(), s.span.to().to_f64()));
        if j <= i {
            continue;
        }
        let (mut pl, mut pr) = (0.0f64, 0.0f64);
        for c in audio[2 * i..2 * j].chunks_exact(2) {
            pl += f64::from(c[0]).powi(2);
            pr += f64::from(c[1]).powi(2);
        }
        if pl + pr < 1e-9 {
            continue;
        }
        let diff = (db(pl) - db(pr)).abs();
        if diff.is_finite() {
            worst = worst.max(diff);
        }
    }
    worst
}

/// Mono sum between 30 and 120 Hz, 4th-order Butterworth.
fn bottom(audio: &[f32]) -> Vec<f32> {
    let mut f = [
        dsp::Biquad::highpass(RATE_F, 30.0, 0.707),
        dsp::Biquad::highpass(RATE_F, 30.0, 0.707),
        dsp::Biquad::lowpass(RATE_F, 120.0, 0.707),
        dsp::Biquad::lowpass(RATE_F, 120.0, 0.707),
    ];
    audio
        .chunks_exact(2)
        .map(|x| {
            let m = 0.5 * (x[0] + x[1]);
            f.iter_mut().fold(m, |y, b| b.run(y))
        })
        .collect()
}

fn windows(x: &[f32], bpm: f64, bars: f64, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut at = 0.0;
    while at < bars {
        let (i, j) = (frame(at, bpm, RATE_F), frame(at + step, bpm, RATE_F));
        let w = x.get(i..j.min(x.len())).unwrap_or(&[]);
        out.push(w.iter().map(|v| f64::from(*v).powi(2)).sum());
        at += step;
    }
    out
}

/// Kick + sub low-end interaction (cancel_db, power_loss_db, wander_db).
fn low_pair(kick: &[f32], sub: &[f32], both: &[f32], bpm: f64, bars: f64) -> [f64; 3] {
    let step = 1.0 / 16.0;
    let [k, s, b] = [kick, sub, both].map(|x| windows(&bottom(x), bpm, bars, step));
    let top = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    let (kt, st) = (top(&k), top(&s));
    let (mut louder, mut kept, mut power, mut sum) = (0.0, 0.0, 0.0, 0.0);
    let mut ratios = Vec::new();
    for ((k, s), b) in k.iter().zip(&s).zip(&b) {
        if *k < kt * 1e-3 || *s < st * 1e-3 || kt <= 0.0 || st <= 0.0 {
            continue;
        }
        louder += k.max(*s);
        kept += b.min(k.max(*s));
        power += k + s;
        sum += b;
        ratios.push(db(b / (k + s)));
    }
    if ratios.is_empty() {
        return [f64::NAN; 3];
    }
    let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
    let wander =
        (ratios.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / ratios.len() as f64).sqrt();
    [db(louder / kept), db(power / sum), wander]
}

fn transparent(s: &mut Score) {
    let m = &mut s.chart.desk.master;
    (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
}

fn subset_song(song: &vau::play::Song, keep: impl Fn(&str, Kind) -> bool) -> vau::play::Song {
    let mut sub = song.clone();
    let names: Vec<String> = song
        .players
        .iter()
        .filter(|p| keep(&p.name, p.chair))
        .map(|p| p.name.to_string())
        .collect();
    sub.music.events.retain(|e| {
        e.part
            .as_deref()
            .is_none_or(|who| names.iter().any(|n| n == who))
    });
    sub
}

fn render_song(
    song: &vau::play::Song,
    is_transparent: bool,
    cut_bars: Option<i64>,
) -> Result<(Score, Vec<f32>), String> {
    let (mut score, _) = vau::play::score(song).map_err(|e| e.0)?;
    if is_transparent {
        transparent(&mut score);
    }
    if let Some(b) = cut_bars {
        score.chart.end = score.chart.end.min(Q::bars(b));
    }
    let tail = if cut_bars.is_some() { 0.25 } else { 1.5 };
    let audio = render(&score, tail).map_err(|e| e.0)?;
    Ok((score, audio))
}

fn role_spans(score: &Score, pred: impl Fn(Role) -> bool) -> Vec<(f64, f64)> {
    score
        .chart
        .sections
        .iter()
        .filter(|s| pred(s.role))
        .map(|s| (s.span.from().to_f64(), s.span.to().to_f64()))
        .collect()
}

fn first_drop_cut(drops: &[(f64, f64)]) -> (i64, Vec<(f64, f64)>) {
    if let Some(&first) = drops.first() {
        let cut = first.1.ceil() as i64;
        (cut.max(16), vec![first])
    } else {
        (32, vec![(0.0, 32.0)])
    }
}

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(items.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<R>>> = (0..items.len())
        .map(|_| std::sync::Mutex::new(None))
        .collect();
    std::thread::scope(|s| {
        for _ in 0..n_threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    *results[i].lock().unwrap() = Some(r);
                }
            });
        }
    });
    results
        .into_iter()
        .map(|m| m.into_inner().unwrap().unwrap())
        .collect()
}

struct BaselineRow {
    style: &'static str,
    n: u64,
    page: String,
    shares: [f64; 6],
    centroid: f64,
    drop_lufs: f64,
    drop_crest: f64,
    quiet_lufs: f64,
    quiet_crest: f64,
    whole_lufs: f64,
    tp_db: f64,
    sub_above_rest_100_400: f64,
    max_lr: f64,
    sub_mono: f64,
    iso_808_lufs: f64,
    iso_808_shares: [f64; 6],
    iso_808_cent: f64,
    iso_808_sm: f64,
}

fn main() {
    let mut jobs: Vec<(&'static str, u64)> = Vec::new();
    for &style in &STYLES {
        for n in 96001..=96006u64 {
            jobs.push((style, n));
        }
    }

    let all_base: Vec<BaselineRow> = par_map(&jobs, |&(style, n)| {
        let page = vau::page_as("witch house", style, n).expect("page_as");
        let song = vau::song("page", &page, vau::shelf).expect("song");
        let (score, full) = render_song(&song, false, None).expect("render full");
        let bpm = score.chart.bpm.get();
        let drops = role_spans(&score, |r| r == Role::Hard);
        let mut quiets = role_spans(&score, |r| r == Role::Quiet);
        if quiets.is_empty() {
            quiets = role_spans(&score, |r| {
                matches!(r, Role::Open | Role::Gap | Role::Close)
            });
        }
        let drop_audio = extract_stereo(&full, bpm, &drops);
        let quiet_audio = extract_stereo(&full, bpm, &quiets);
        let spec = spectrum_of(&drop_audio);
        let drop_lufs = f64::from(dsp::measure::loudness(&drop_audio, RATE_F));
        let drop_crest = crest_db(&drop_audio);
        let quiet_lufs = if quiet_audio.is_empty() {
            f64::NAN
        } else {
            f64::from(dsp::measure::loudness(&quiet_audio, RATE_F))
        };
        let quiet_crest = if quiet_audio.is_empty() {
            f64::NAN
        } else {
            crest_db(&quiet_audio)
        };
        let whole_lufs = f64::from(dsp::measure::loudness(&full, RATE_F));
        let tp_db = amp_db(f64::from(dsp::measure::true_peak(&full)));
        let max_lr = max_section_lr_db(&full, &score);
        let sub_mono = low_side_db(&full, bpm, &drops);

        // Stem renders cut to first drop end for 4x speed
        let (cut_b, first_drop) = first_drop_cut(&drops);
        let mut only808 = subset_song(&song, |who, _| who == "low808");
        only808.press = (0.0, 0.0);
        let (_, a808) = render_song(&only808, true, Some(cut_b)).expect("render 808");
        let mut rest = subset_song(&song, |who, _| who != "low808");
        rest.press = (0.0, 0.0);
        let (_, arest) = render_song(&rest, true, Some(cut_b)).expect("render rest");
        let a808_d = extract_stereo(&a808, bpm, &first_drop);
        let arest_d = extract_stereo(&arest, bpm, &first_drop);
        let s808 = spectrum_of(&a808_d);
        let srest = spectrum_of(&arest_d);
        let sub_above = db(s808.p_100_400 / srest.p_100_400.max(1e-20));
        // (The 808 and the one an octave up that reads its string, over the rest.)
        let pair = |yes: bool| {
            let mut m = subset_song(&song, |who, _| matches!(who, "low808" | "growl") == yes);
            m.press = (0.0, 0.0);
            let (_, a) = render_song(&m, true, Some(cut_b)).expect("render pair");
            spectrum_of(&extract_stereo(&a, bpm, &first_drop)).p_100_400
        };
        let iso_808_lufs = db(pair(true) / pair(false).max(1e-20));
        let iso_808_sm = low_side_db(&a808, bpm, &first_drop);

        BaselineRow {
            style,
            n,
            page,
            shares: spec.shares,
            centroid: spec.centroid_hz,
            drop_lufs,
            drop_crest,
            quiet_lufs,
            quiet_crest,
            whole_lufs,
            tp_db,
            sub_above_rest_100_400: sub_above,
            max_lr,
            sub_mono,
            iso_808_lufs,
            iso_808_shares: s808.shares,
            iso_808_cent: s808.centroid_hz,
            iso_808_sm,
        }
    });

    println!("=== WITCH HOUSE ===");
    println!(
        "{:<10} {:>5} {:>6} {:>7} {:>6} {:>5} {:>5} {:>6} {:>6} {:>5} {:>6} {:>5} {:>6} {:>6} {:>6} {:>5} {:>6}",
        "style",
        "<60",
        "60-120",
        "120-400",
        "400-2k",
        "2k-6k",
        ">6k",
        "cent",
        "dLUFS",
        "dCrst",
        "qLUFS",
        "qCrst",
        "wLUFS",
        "dBTP",
        "808vsR",
        "L-R",
        "S/M120"
    );
    for &style in &STYLES {
        let rows: Vec<&BaselineRow> = all_base.iter().filter(|r| r.style == style).collect();
        for r in &rows {
            println!(
                "  {}-{:<2} {:>5.1} {:>6.1} {:>7.1} {:>6.1} {:>5.1} {:>5.1} {:>6.0} {:>6.1} {:>5.1} {:>6.1} {:>5.1} {:>6.1} {:>6.2} {:>6.1} {:>5.2} {:>6.1}",
                r.style,
                r.n,
                r.shares[0],
                r.shares[1],
                r.shares[2],
                r.shares[3],
                r.shares[4],
                r.shares[5],
                r.centroid,
                r.drop_lufs,
                r.drop_crest,
                r.quiet_lufs,
                r.quiet_crest,
                r.whole_lufs,
                r.tp_db,
                r.sub_above_rest_100_400,
                r.max_lr,
                r.sub_mono
            );
        }
        let med = |f: fn(&BaselineRow) -> f64| median(rows.iter().map(|r| f(r)).collect());
        println!(
            "MED {:<6} {:>5.1} {:>6.1} {:>7.1} {:>6.1} {:>5.1} {:>5.1} {:>6.0} {:>6.1} {:>5.1} {:>6.1} {:>5.1} {:>6.1} {:>6.2} {:>6.1} {:>5.2} {:>6.1}",
            style,
            med(|r| r.shares[0]),
            med(|r| r.shares[1]),
            med(|r| r.shares[2]),
            med(|r| r.shares[3]),
            med(|r| r.shares[4]),
            med(|r| r.shares[5]),
            med(|r| r.centroid),
            med(|r| r.drop_lufs),
            med(|r| r.drop_crest),
            med(|r| r.quiet_lufs),
            med(|r| r.quiet_crest),
            med(|r| r.whole_lufs),
            med(|r| r.tp_db),
            med(|r| r.sub_above_rest_100_400),
            med(|r| r.max_lr),
            med(|r| r.sub_mono)
        );
    }
    let max_tp = all_base
        .iter()
        .map(|r| r.tp_db)
        .fold(f64::NEG_INFINITY, f64::max);
    for &style in &STYLES {
        let v: Vec<f64> = all_base
            .iter()
            .filter(|r| r.style == style)
            .map(|r| r.iso_808_lufs)
            .collect();
        println!(
            "PAIR {style}: both 808s over the rest at 100-400 Hz, median {:.1} dB of {v:.1?}",
            median(v.clone())
        );
    }
    println!("MAX dBTP {max_tp:.2}");
    // Who has the top, and who is in the 808's way: each alone in the first drop.
    let solos: Vec<String> = par_map(&jobs, |&(style, n)| {
        if n > 96003 {
            return String::new();
        }
        let page = vau::page_as("witch house", style, n).unwrap();
        let song = vau::song("page", &page, vau::shelf).unwrap();
        let mut out = String::new();
        for p in song.players.clone() {
            let mut one = subset_song(&song, |who, _| who == &*p.name);
            one.press = (0.0, 0.0);
            let Ok((score, _)) = vau::play::score(&one).map_err(|e| e.0) else {
                continue;
            };
            let drops = role_spans(&score, |r| r == Role::Hard);
            // (The last drop: everybody is in it.)
            let Some(&last) = drops.last() else { continue };
            let Ok((_, audio)) = render_song(&one, true, Some(last.1.ceil() as i64)) else {
                continue;
            };
            let bpm = score.chart.bpm.get();
            let d = extract_stereo(&audio, bpm, &[last]);
            let sp = spectrum_of(&d);
            let l = f64::from(dsp::measure::loudness(&d, RATE_F));
            out += &format!(
                "SOLO {style}-{n} {:<8} LUFS {l:>6.1} p100-400 {:>6.1} dB cent {:>5.0} 2-6k {:>4.1} >6k {:>4.1}\n",
                p.name,
                db(sp.p_100_400),
                sp.centroid_hz,
                sp.shares[4],
                sp.shares[5]
            );
        }
        out
    });
    for s in solos {
        print!("{s}");
    }
}
