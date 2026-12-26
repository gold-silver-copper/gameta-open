//! Exact baseline probe for dark atlanta (`fbe5dc95` on `feral/trap`):
//! Six songs (`n = 1..=6`), medians old beside new, identical metrics to
//! `sound_probe.rs` (PART 1).

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::score::{Role, Score};
use compose::pattern::time::Q;
use compose::vau;
use dsp::Part as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use synth::instruments::Kind;

const RATE_F: f32 = RATE as f32;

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

fn crest_db(stereo: &[f32]) -> f64 {
    let pk = f64::from(dsp::measure::peak(stereo));
    let rms = f64::from(dsp::measure::rms(stereo));
    if rms <= 1e-12 {
        f64::NAN
    } else {
        amp_db(pk / rms)
    }
}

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

struct Row {
    n: u64,
    bpm: f64,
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
    iso_808_cent: f64,
    n_808s: usize,
}

fn main() {
    let style = std::env::args().nth(1).unwrap_or_else(|| "atlanta".into());
    let first: u64 = std::env::args().nth(2).map_or(1, |x| x.parse().unwrap());
    let seeds: Vec<u64> = (first..first + 6).collect();
    let rows: Vec<Row> = par_map(&seeds, |&n| {
        let page = vau::page_as("trap", &style, n).expect("page_as");
        let song = vau::song("page", &page, vau::shelf).expect("song");
        let n_808s = song
            .players
            .iter()
            .filter(|p| p.chair == Kind::Bass || p.name.as_ref() == "low808")
            .count();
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

        let (cut_b, first_drop) = first_drop_cut(&drops);
        let mut only808 = subset_song(&song, |who, _| who == "low808" || who == "growl");
        only808.press = (0.0, 0.0);
        let (_, a808) = render_song(&only808, true, Some(cut_b)).expect("render 808");
        let mut rest = subset_song(&song, |who, _| who != "low808" && who != "growl");
        rest.press = (0.0, 0.0);
        let (_, arest) = render_song(&rest, true, Some(cut_b)).expect("render rest");
        let a808_d = extract_stereo(&a808, bpm, &first_drop);
        let arest_d = extract_stereo(&arest, bpm, &first_drop);
        let s808 = spectrum_of(&a808_d);
        let srest = spectrum_of(&arest_d);
        let sub_above = db(s808.p_100_400 / srest.p_100_400.max(1e-20));
        let iso_808_lufs = f64::from(dsp::measure::loudness(&a808_d, RATE_F));

        Row {
            n,
            bpm,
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
            iso_808_cent: s808.centroid_hz,
            n_808s,
        }
    });

    println!("=== PROBE {style} ===");
    println!(
        "{:<10} {:>5} {:>6} {:>7} {:>6} {:>5} {:>5} {:>6} {:>6} {:>5} {:>6} {:>5} {:>6} {:>6} {:>6} {:>5} {:>6}",
        "song",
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
    for r in &rows {
        println!(
            "  atl-{:<4} {:>5.1} {:>6.1} {:>7.1} {:>6.1} {:>5.1} {:>5.1} {:>6.0} {:>6.1} {:>5.1} {:>6.1} {:>5.1} {:>6.1} {:>6.2} {:>6.1} {:>5.2} {:>6.1}  (bpm={:.0} 808s={} iso={:.1}@{:.0}Hz)",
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
            r.sub_mono,
            r.bpm,
            r.n_808s,
            r.iso_808_lufs,
            r.iso_808_cent,
        );
    }
    let med = |f: fn(&Row) -> f64| median(rows.iter().map(f).collect());
    println!(
        "NEW MED    {:>5.1} {:>6.1} {:>7.1} {:>6.1} {:>5.1} {:>5.1} {:>6.0} {:>6.1} {:>5.1} {:>6.1} {:>5.1} {:>6.1} {:>6.2} {:>6.1} {:>5.2} {:>6.1}",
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
        med(|r| r.sub_mono),
    );
    println!(
        "OLD MED     28.6   35.0    12.1   15.1   4.0   1.1   3268  -10.3  10.3  -20.1  18.8  -11.8  -1.37    8.6  0.81  -39.3"
    );
}
