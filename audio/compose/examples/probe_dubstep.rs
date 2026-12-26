//! Dubstep 5-style x 6-song drop probe (bands, 2-5 kHz harshness of wub/growl stems,
//! centroid, crest, LUFS, peak, growl vs wub, mono sub, and whole-drop wobble rate tracking).
//! Scratch tool on `feral/sound-scratch` — not part of shipped code.

use compose::pattern::lower::RATE;
use compose::pattern::measure::{frame, render};
use compose::pattern::score::{Part, Role, Score};
use compose::pattern::time::Q;
use compose::vau;
use dsp::Part as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use synth::instruments::Kind;

const RATE_F: f32 = RATE as f32;
const STYLES: [&str; 5] = ["brostep", "riddim", "tearout", "deep", "colorbass"];

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

fn amp_db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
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

fn max_val(v: &[f64]) -> f64 {
    v.iter()
        .copied()
        .filter(|x| x.is_finite())
        .fold(f64::NEG_INFINITY, f64::max)
}

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n_threads = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(4)
        .min(items.len().max(1));
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<R>>> = (0..items.len()).map(|_| Mutex::new(None)).collect();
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

struct Spectrum {
    shares: [f64; 6], // <60, 60-120, 120-400, 400-2k, 2k-6k, >6k
    pct_2_5k: f64,
    harsh_vs_body_db: f64, // 10*log10(P[2k..5k] / P[100..800])
    centroid_hz: f64,
}

fn spectrum_of(stereo: &[f32]) -> Spectrum {
    let mono: Vec<f32> = stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect();
    let n = 8192usize;
    let bin_hz = f64::from(RATE_F) / n as f64;
    let mut b = [0.0f64; 6];
    let mut p_2_5k = 0.0f64;
    let mut p_body = 0.0f64;
    let mut tot = 0.0f64;
    let mut mf = 0.0f64;
    let mut ms = 0.0f64;
    let mut buf = mono;
    if buf.len() < n {
        buf.resize(n, 0.0);
    }
    dsp::measure::spectra(&buf, n, 4096, |bins| {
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
            if (2000.0..5000.0).contains(&hz) {
                p_2_5k += pf;
            }
            if (100.0..800.0).contains(&hz) {
                p_body += pf;
            }
            let mag = pf.sqrt();
            mf += hz * mag;
            ms += mag;
        }
    });
    let shares = b.map(|x| 100.0 * x / tot.max(1e-20));
    Spectrum {
        shares,
        pct_2_5k: 100.0 * p_2_5k / tot.max(1e-20),
        harsh_vs_body_db: db(p_2_5k / p_body.max(1e-20)),
        centroid_hz: mf / ms.max(1e-20),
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

fn active_rms_db(stereo: &[f32]) -> f64 {
    let mono: Vec<f32> = stereo
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect();
    let win = (0.050 * RATE_F) as usize;
    let mut active_p = Vec::new();
    for chunk in mono.chunks(win) {
        if chunk.len() < win / 2 {
            continue;
        }
        let p = chunk.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / chunk.len() as f64;
        if db(p) > -50.0 {
            active_p.push(p);
        }
    }
    if active_p.is_empty() {
        f64::NAN
    } else {
        db(active_p.iter().sum::<f64>() / active_p.len() as f64)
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
    for &(from, to) in spans {
        let i = frame(from, bpm, RATE_F).min(held.len());
        let j = frame(to, bpm, RATE_F).min(held.len()).max(i);
        for &(l, r) in &held[i..j] {
            mid += f64::from(l + r).powi(2);
            side += f64::from(l - r).powi(2);
        }
    }
    if mid <= 1e-20 {
        f64::NAN
    } else {
        db(side / mid)
    }
}

fn extract_stereo(audio: &[f32], bpm: f64, spans: &[(f64, f64)]) -> Vec<f32> {
    let n = audio.len() / 2;
    let mut out = Vec::new();
    for &(a, b) in spans {
        let i = frame(a, bpm, RATE_F).min(n);
        let j = frame(b, bpm, RATE_F).min(n).max(i);
        out.extend_from_slice(&audio[2 * i..2 * j]);
    }
    out
}

fn transparent(s: &mut Score) {
    let m = &mut s.chart.desk.master;
    (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
}

fn cut_score(s: &mut Score, bars: i64) {
    let end = Q::bars(bars);
    s.chart.end = s.chart.end.min(end);
    s.chart.sections.retain(|x| x.span.from() < end);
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
        cut_score(&mut score, b);
    }
    let audio = render(&score, 0.25).map_err(|e| e.0)?;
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

fn sample_curve(pts: &[(Q, f32)], t_bar: f64, default: f32) -> f32 {
    if pts.is_empty() {
        return default;
    }
    let mut prev = (pts[0].0.to_f64(), pts[0].1);
    if t_bar <= prev.0 {
        return prev.1;
    }
    for &(q, v) in pts.iter().skip(1) {
        let tb = q.to_f64();
        if t_bar <= tb {
            let span = (tb - prev.0).max(1e-9);
            let frac = ((t_bar - prev.0) / span) as f32;
            return prev.1 + frac * (v - prev.1);
        }
        prev = (tb, v);
    }
    prev.1
}

struct RateTrack {
    n_rates: usize,
    n_spans: usize,
    matched_dft: usize,
    matched_cls: usize,
    med_err_pct: f64,
    med_mod_db: f64,
    trace: Vec<String>,
}

fn measure_wobble_rates(
    score: &Score,
    wub_audio: &[f32],
    bpm: f64,
    drop: (f64, f64),
    want_trace: bool,
) -> RateTrack {
    let wobble = score.parts().iter().find_map(|(name, part)| {
        if name.starts_with("wub")
            && let Part::Wobble(w) = part
        {
            return Some(w);
        }
        None
    });
    let Some(w) = wobble else {
        return RateTrack {
            n_rates: 0,
            n_spans: 0,
            matched_dft: 0,
            matched_cls: 0,
            med_err_pct: f64::NAN,
            med_mod_db: f64::NAN,
            trace: Vec::new(),
        };
    };
    let Some(mouth) = &w.mouth else {
        return RateTrack {
            n_rates: 0,
            n_spans: 0,
            matched_dft: 0,
            matched_cls: 0,
            med_err_pct: f64::NAN,
            med_mod_db: f64::NAN,
            trace: Vec::new(),
        };
    };

    // Bandpass 300-4500 Hz on mono wub audio, then compute 200 Hz RMS envelope.
    let mono: Vec<f32> = wub_audio
        .chunks_exact(2)
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect();
    let mut hp = dsp::Biquad::highpass(RATE_F, 300.0, 0.707);
    let mut lp = dsp::Biquad::lowpass(RATE_F, 4500.0, 0.707);
    let mut filt = vec![0.0f32; mono.len()];
    for (i, &x) in mono.iter().enumerate() {
        filt[i] = lp.run(hp.run(x));
    }
    let env_rate = 200.0f64;
    let hop = (f64::from(RATE_F) / env_rate).round() as usize;
    let mut env = Vec::with_capacity(filt.len() / hop + 1);
    for ch in filt.chunks(hop) {
        let rms =
            (ch.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / ch.len().max(1) as f64).sqrt();
        env.push(rms);
    }

    // Build merged constant-period spans across [drop.0, drop.1].
    let mut periods: Vec<(f64, f64)> = mouth
        .periods
        .iter()
        .map(|(q, p)| (q.to_f64(), p.to_f64()))
        .collect();
    periods.sort_by(|a, b| a.0.total_cmp(&b.0));

    let period_at = |t: f64| -> Option<f64> {
        periods
            .iter()
            .rfind(|&&(at, _)| at <= t + 1e-6)
            .map(|&(_, p)| p)
    };
    let mut cuts: Vec<f64> = vec![drop.0, drop.1];
    for &(at, _) in &periods {
        if at > drop.0 + 1e-6 && at < drop.1 - 1e-6 {
            cuts.push(at);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    // Merge consecutive spans with identical period.
    let mut spans: Vec<(f64, f64, f64)> = Vec::new();
    for w2 in cuts.windows(2) {
        let (a, b) = (w2[0], w2[1]);
        let Some(p) = period_at(0.5 * (a + b)) else {
            continue;
        };
        if p <= 1e-6 {
            continue;
        }
        if let Some(last) = spans.last_mut()
            && (last.2 - p).abs() < 1e-5
            && (last.1 - a).abs() < 1e-5
        {
            last.1 = b;
        } else {
            spans.push((a, b, p));
        }
    }

    let sec_per_bar = 240.0 / bpm;
    let candidates = [0.5f64, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0];
    let mut distinct_rates: Vec<i32> = Vec::new();
    let mut errs = Vec::new();
    let mut mods = Vec::new();
    let mut n_spans = 0usize;
    let mut matched_dft = 0usize;
    let mut matched_cls = 0usize;
    let mut trace = Vec::new();

    for &(a, b, p) in &spans {
        let len_bars = b - a;
        let cycles = len_bars / p;
        let mid_depth = sample_curve(mouth.depth.points(), 0.5 * (a + b), 1.0);
        if cycles < 0.95 || mid_depth < 0.15 {
            continue;
        }
        let i0 = ((a * sec_per_bar) * env_rate).round() as usize;
        let i1 = ((b * sec_per_bar) * env_rate).round() as usize;
        if i1 <= i0 + 8 || i1 > env.len() {
            continue;
        }
        let seg = &env[i0..i1];
        let seg_rms = (seg.iter().map(|x| x * x).sum::<f64>() / seg.len() as f64).sqrt();
        if amp_db(seg_rms) < -48.0 {
            continue;
        }

        let rate_per_beat = 0.25 / p;
        let rate_key = (rate_per_beat * 100.0).round() as i32;
        if !distinct_rates.contains(&rate_key) {
            distinct_rates.push(rate_key);
        }

        // Modulation contrast p90 / p10 in dB
        let mut sorted = seg.to_vec();
        sorted.sort_by(f64::total_cmp);
        let p10 = sorted[(sorted.len() / 10).min(sorted.len() - 1)].max(1e-6);
        let p90 = sorted[(9 * sorted.len() / 10).min(sorted.len() - 1)].max(1e-6);
        let mod_db = amp_db(p90 / p10);
        mods.push(mod_db);

        // Zero-mean Hann-windowed DFT magnitude at any frequency f Hz.
        let mean = seg.iter().sum::<f64>() / seg.len() as f64;
        let n_seg = seg.len();
        let dft_mag = |f_hz: f64| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (k, &v) in seg.iter().enumerate() {
                let w_h = 0.5
                    * (1.0 - (std::f64::consts::TAU * k as f64 / (n_seg - 1).max(1) as f64).cos());
                let x = (v - mean) * w_h;
                let ang = std::f64::consts::TAU * f_hz * (k as f64) / env_rate;
                re += x * ang.cos();
                im -= x * ang.sin();
            }
            (re * re + im * im).sqrt()
        };

        let f_exp = 1.0 / (p * sec_per_bar);
        // Continuous peak search in [0.5, 24.0] Hz.
        let mut best_f = 0.5f64;
        let mut best_m = -1.0f64;
        let mut f = 0.5f64;
        while f <= 24.0 {
            let m = dft_mag(f);
            if m > best_m {
                best_m = m;
                best_f = f;
            }
            f += 0.1;
        }
        let err_pct = 100.0 * (best_f - f_exp).abs() / f_exp.max(1e-6);
        errs.push(err_pct);
        if err_pct <= 18.0 {
            matched_dft += 1;
        }

        // Candidate beat-rate classifier: does nearest candidate to rate_per_beat win?
        let mut best_c = candidates[0];
        let mut best_cm = -1.0f64;
        for &c in &candidates {
            let fc = c * bpm / 60.0;
            let m = dft_mag(fc);
            if m > best_cm {
                best_cm = m;
                best_c = c;
            }
        }
        let exp_c = candidates
            .iter()
            .copied()
            .min_by(|x, y| {
                (x - rate_per_beat)
                    .abs()
                    .total_cmp(&(y - rate_per_beat).abs())
            })
            .unwrap();
        if (best_c - exp_c).abs() < 1e-3 {
            matched_cls += 1;
        }
        n_spans += 1;

        if want_trace && trace.len() < 12 {
            trace.push(format!(
                "  bars {a:.2}..{b:.2} ({cycles:.1}cyc): page={rate_per_beat:.2}/bt ({f_exp:.2}Hz) obs={best_f:.2}Hz (cls={best_c:.2}/bt) err={err_pct:.1}% mod={mod_db:.1}dB"
            ));
        }
    }

    RateTrack {
        n_rates: distinct_rates.len(),
        n_spans,
        matched_dft,
        matched_cls,
        med_err_pct: median(errs),
        med_mod_db: median(mods),
        trace,
    }
}

struct Row {
    style: &'static str,
    n: u64,
    shares: [f64; 6],
    drop_2_5k: f64,
    cent: f64,
    crest: f64,
    drop_lufs: f64,
    land_crest: f64,
    land_step: f64,
    whole_lufs: f64,
    tp_db: f64,
    sub_mono: f64,
    wub_lufs: f64,
    wub_act: f64,
    wub_2_5k: f64,
    wub_harsh_db: f64,
    wub_400_2k: f64,
    wub_cent: f64,
    grl_lufs: f64,
    grl_act: f64,
    grl_2_5k: f64,
    grl_harsh_db: f64,
    grl_400_2k: f64,
    grl_cent: f64,
    g_vs_w_lufs: f64,
    g_vs_w_act: f64,
    rates: RateTrack,
}

fn main() {
    let label = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "DUBSTEP".to_owned());
    let jobs: Vec<(&'static str, u64)> = STYLES
        .iter()
        .flat_map(|&s| (1..=6u64).map(move |n| (s, n)))
        .collect();

    let rows = par_map(&jobs, |&(style, n)| {
        let page = vau::page_as("dubstep", style, n).expect("page_as");
        let song = vau::song("page", &page, vau::shelf).expect("song");
        let (score, full) = render_song(&song, false, None).expect("render full");
        let bpm = score.chart.bpm.get();
        let drops = role_spans(&score, |r| r == Role::Hard);
        let drop_audio = extract_stereo(&full, bpm, &drops);
        let spec = spectrum_of(&drop_audio);
        let drop_lufs = f64::from(dsp::measure::loudness(&drop_audio, RATE_F));
        let whole_lufs = f64::from(dsp::measure::loudness(&full, RATE_F));
        let tp_db = amp_db(f64::from(dsp::measure::true_peak(&full)));
        let crest = crest_db(&drop_audio);
        let sub_mono = low_side_db(&full, bpm, &drops);

        // Where a drop lands: its first bar, against the half bar before it.
        let landings: Vec<f64> = (drops.iter())
            .map(|d| d.0)
            .filter(|at| *at >= 1.0 && !drops.iter().any(|d| (d.1 - at).abs() < 1e-6))
            .collect();
        let rms_db = |a: f64, b: f64| {
            amp_db(f64::from(dsp::measure::rms(&extract_stereo(&full, bpm, &[(a, b)]))))
        };
        let land_crest = median(
            (landings.iter())
                .map(|at| crest_db(&extract_stereo(&full, bpm, &[(*at, at + 1.0)])))
                .collect(),
        );
        let land_step = median(
            (landings.iter())
                .map(|at| rms_db(*at, at + 1.0) - rms_db(at - 0.5, *at))
                .collect(),
        );

        // First drop isolated wub & growl stems (transparent master, cut at first drop end)
        let first = drops[0];
        let cut_b = first.1.ceil() as i64;
        let has_wub = song.players.iter().any(|p| p.name.as_ref() == "wub");
        let has_grl = song.players.iter().any(|p| p.name.as_ref() == "growl");

        let (wub_lufs, wub_act, wub_2_5k, wub_harsh_db, wub_400_2k, wub_cent, rates) = if has_wub {
            let mut sub_w = subset_song(&song, |who, _| who == "wub");
            sub_w.press = (0.0, 0.0);
            let (sc_w, aw) = render_song(&sub_w, true, Some(cut_b)).expect("render wub");
            let aw_d = extract_stereo(&aw, bpm, &[first]);
            let sw = spectrum_of(&aw_d);
            let wl = f64::from(dsp::measure::loudness(&aw_d, RATE_F));
            let wa = active_rms_db(&aw_d);
            let want_trace = n == 1 && matches!(style, "brostep" | "riddim" | "tearout");
            let rt = measure_wobble_rates(&sc_w, &aw, bpm, first, want_trace);
            (
                wl,
                wa,
                sw.pct_2_5k,
                sw.harsh_vs_body_db,
                sw.shares[3],
                sw.centroid_hz,
                rt,
            )
        } else {
            (
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                f64::NAN,
                RateTrack {
                    n_rates: 0,
                    n_spans: 0,
                    matched_dft: 0,
                    matched_cls: 0,
                    med_err_pct: f64::NAN,
                    med_mod_db: f64::NAN,
                    trace: Vec::new(),
                },
            )
        };

        let (grl_lufs, grl_act, grl_2_5k, grl_harsh_db, grl_400_2k, grl_cent) = if has_grl {
            let mut sub_g = subset_song(&song, |who, _| who == "growl");
            sub_g.press = (0.0, 0.0);
            let (_, ag) = render_song(&sub_g, true, Some(cut_b)).expect("render growl");
            let ag_d = extract_stereo(&ag, bpm, &[first]);
            let sg = spectrum_of(&ag_d);
            let gl = f64::from(dsp::measure::loudness(&ag_d, RATE_F));
            let ga = active_rms_db(&ag_d);
            (
                gl,
                ga,
                sg.pct_2_5k,
                sg.harsh_vs_body_db,
                sg.shares[3],
                sg.centroid_hz,
            )
        } else {
            (f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN)
        };

        Row {
            style,
            n,
            shares: spec.shares,
            drop_2_5k: spec.pct_2_5k,
            cent: spec.centroid_hz,
            crest,
            drop_lufs,
            land_crest,
            land_step,
            whole_lufs,
            tp_db,
            sub_mono,
            wub_lufs,
            wub_act,
            wub_2_5k,
            wub_harsh_db,
            wub_400_2k,
            wub_cent,
            grl_lufs,
            grl_act,
            grl_2_5k,
            grl_harsh_db,
            grl_400_2k,
            grl_cent,
            g_vs_w_lufs: grl_lufs - wub_lufs,
            g_vs_w_act: grl_act - wub_act,
            rates,
        }
    });

    println!("=== {label}: DROP MIX MEDIANS (5 styles x 6 songs) ===");
    println!(
        "{:<10} {:>5} {:>6} {:>7} {:>6} {:>5} {:>5} {:>5} | {:>5} {:>5} {:>6} {:>6} {:>6} {:>6}",
        "style",
        "<60",
        "60-120",
        "120-400",
        "400-2k",
        "2k-6k",
        ">6k",
        "2-5k%",
        "cent",
        "crst",
        "dLUFS",
        "wLUFS",
        "dBTP",
        "S/M120"
    );
    for &st in &STYLES {
        let g: Vec<&Row> = rows.iter().filter(|r| r.style == st).collect();
        let m = |f: fn(&Row) -> f64| median(g.iter().map(|r| f(r)).collect());
        let mx_tp = max_val(&g.iter().map(|r| r.tp_db).collect::<Vec<_>>());
        println!(
            "{:<10} {:>5.1} {:>6.1} {:>7.1} {:>6.1} {:>5.1} {:>5.1} {:>5.1} | {:>5.0} {:>5.1} {:>6.1} {:>6.1} {:>6.2} {:>6.1}  (maxTP={mx_tp:.2})",
            st,
            m(|r| r.shares[0]),
            m(|r| r.shares[1]),
            m(|r| r.shares[2]),
            m(|r| r.shares[3]),
            m(|r| r.shares[4]),
            m(|r| r.shares[5]),
            m(|r| r.drop_2_5k),
            m(|r| r.cent),
            m(|r| r.crest),
            m(|r| r.drop_lufs),
            m(|r| r.whole_lufs),
            m(|r| r.tp_db),
            m(|r| r.sub_mono),
        );
    }

    println!("\n=== {label}: WUB & GROWL STEMS (2-5 kHz HARSHNESS, MID GROWL, GROWL vs WUB) ===");
    println!(
        "{:<10} | {:>5} {:>6} {:>5} {:>5} | {:>5} {:>6} {:>5} {:>5} | {:>6} {:>6} {:>6}",
        "style",
        "w2-5%",
        "wH/BdB",
        "wMid%",
        "wCnt",
        "g2-5%",
        "gH/BdB",
        "gMid%",
        "gCnt",
        "g-wLU",
        "g-wAct",
        "maxG-W"
    );
    for &st in &STYLES {
        let g: Vec<&Row> = rows.iter().filter(|r| r.style == st).collect();
        let m = |f: fn(&Row) -> f64| median(g.iter().map(|r| f(r)).collect());
        let mx_gw = max_val(&g.iter().map(|r| r.g_vs_w_act).collect::<Vec<_>>());
        println!(
            "{:<10} | {:>5.1} {:>6.1} {:>5.1} {:>5.0} | {:>5.1} {:>6.1} {:>5.1} {:>5.0} | {:>+6.1} {:>+6.1} {:>+6.1}",
            st,
            m(|r| r.wub_2_5k),
            m(|r| r.wub_harsh_db),
            m(|r| r.wub_400_2k),
            m(|r| r.wub_cent),
            m(|r| r.grl_2_5k),
            m(|r| r.grl_harsh_db),
            m(|r| r.grl_400_2k),
            m(|r| r.grl_cent),
            m(|r| r.g_vs_w_lufs),
            m(|r| r.g_vs_w_act),
            mx_gw,
        );
    }

    println!("\n=== {label}: WHOLE-DROP WOBBLE RATE TRACKING (wub stem vs page mouth.periods) ===");
    println!(
        "{:<10} {:>6} {:>8} {:>9} {:>9} {:>7} {:>7}",
        "style", "rates", "spans", "dft_hit", "cls_hit", "err%", "mod_dB"
    );
    for &st in &STYLES {
        let g: Vec<&Row> = rows.iter().filter(|r| r.style == st).collect();
        let tot_sp: usize = g.iter().map(|r| r.rates.n_spans).sum();
        let dft_h: usize = g.iter().map(|r| r.rates.matched_dft).sum();
        let cls_h: usize = g.iter().map(|r| r.rates.matched_cls).sum();
        let med_r = median(g.iter().map(|r| r.rates.n_rates as f64).collect());
        let med_err = median(g.iter().map(|r| r.rates.med_err_pct).collect());
        let med_mod = median(g.iter().map(|r| r.rates.med_mod_db).collect());
        println!(
            "{:<10} {:>6.1} {:>8} {:>4}/{:<4} {:>4}/{:<4} {:>6.1}% {:>7.1}",
            st, med_r, tot_sp, dft_h, tot_sp, cls_h, tot_sp, med_err, med_mod
        );
    }

    println!("\n=== {label}: SAMPLE WOBBLE RATE TRACES (n=1) ===");
    for r in &rows {
        if !r.rates.trace.is_empty() {
            println!("--- {}-{} ---", r.style, r.n);
            for line in &r.rates.trace {
                println!("{line}");
            }
        }
    }

    println!("\n=== {label}: WHERE A DROP LANDS (first bar; step up from the half bar before) ===");
    for &st in &STYLES {
        let g: Vec<&Row> = rows.iter().filter(|r| r.style == st).collect();
        println!(
            "LAND {st:<10} crest {:>5.1} step {:>5.1} dB",
            median(g.iter().map(|r| r.land_crest).collect()),
            median(g.iter().map(|r| r.land_step).collect())
        );
    }

    println!("\n=== {label}: PER-SONG GROWL vs WUB & HARSHNESS ===");
    for r in &rows {
        println!(
            "  {:<10} dLUFS={:>5.1} tp={:>5.2} S/M={:>5.1} | w2-5={:>4.1}%({:>+5.1}dB) g2-5={:>4.1}%({:>+5.1}dB) | g-wLU={:>+5.1} g-wAct={:>+5.1}",
            format!("{}-{}", r.style, r.n),
            r.drop_lufs,
            r.tp_db,
            r.sub_mono,
            r.wub_2_5k,
            r.wub_harsh_db,
            r.grl_2_5k,
            r.grl_harsh_db,
            r.g_vs_w_lufs,
            r.g_vs_w_act,
        );
    }
}
