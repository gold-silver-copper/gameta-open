//! Kit bench: per-drum IOI and velocity statistics, drummer-body playability,
//! sympathetic air response (kit-only render via lowering vs air-off), and
//! single-core render cost.
//!
//! ```text
//! cargo run --release -p pattern --example kit --
//!     [--genres thall,dubstep,trap]
//!     [--seeds 1..=6]
//!     [--all-styles]
//!     [--wav GENRE[:STYLE]:SEED:OUT.wav]
//! ```

use dsp::Part as _;
use fx::desk::{Desk, Track};
use instruments::node::kit::{self, Drum, Kit, KitPreset, Stroke};
use instruments::storm::Group as KitGroup;
use pattern::body::{Clock, Drummer, Performance, Stroke as BodyStroke, Why};
use pattern::draw::{Group, Takes};
use pattern::form::Placed;
use pattern::lower::{self, RATE, Tapes};
use pattern::measure;
use pattern::score::{Chart, Kit as ScoreKit, Part, Score, Struck};
use pattern::settings::{Kind, Settings, Value};
use pattern::time::Q;
use pattern::{dubstep, thall, trap};
use song::{Beat, Note, SongBuilder, SongFrame, Tempo, TempoMap};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

fn db(rms: f64) -> f64 {
    20.0 * rms.max(1e-9).log10()
}

fn drum_name(d: Drum) -> &'static str {
    match d {
        Drum::Kick => "kick",
        Drum::Snare => "snare",
        Drum::Ghost => "ghost",
        Drum::Clap => "clap",
        Drum::Hat => "hat",
        Drum::OpenHat => "openhat",
        Drum::Ride => "ride",
        Drum::Crash => "crash",
        Drum::China => "china",
        Drum::Cowbell => "cowbell",
        Drum::Agogo => "agogo",
        Drum::HighTom => "tom1",
        Drum::MidTom => "tom2",
        Drum::FloorTom => "tom3",
        Drum::Timpani => "timp",
    }
}

fn drum_order(d: Drum) -> usize {
    Drum::ALL.iter().position(|x| *x == d).unwrap_or(99)
}

#[derive(Clone, Debug)]
struct DrumStats {
    drum: Drum,
    count: usize,
    rolls: usize,
    ioi_mean_ms: f64,
    ioi_sd_ms: f64,
    ioi_min_ms: f64,
    ioi_max_ms: f64,
    vel_mean: f64,
    vel_sd: f64,
    vel_entropy: f64,
    vel_unique: usize,
    vel_same_pct: f64,
}

fn mean_sd(xs: &[f64]) -> (f64, f64) {
    if xs.is_empty() {
        return (0.0, 0.0);
    }
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    (mean, var.sqrt())
}

fn shannon_entropy(vels: &[f64]) -> (f64, usize) {
    if vels.is_empty() {
        return (0.0, 0);
    }
    let mut bins: BTreeMap<i32, usize> = BTreeMap::new();
    for &v in vels {
        let k = (v * 1000.0).round() as i32;
        *bins.entry(k).or_insert(0) += 1;
    }
    let n = vels.len() as f64;
    let h: f64 = bins
        .values()
        .map(|&c| {
            let p = c as f64 / n;
            if p > 0.0 { -p * p.log2() } else { 0.0 }
        })
        .sum();
    (h, bins.len())
}

fn collect_stats(notes: &[Placed<Struck>], bpm: f64) -> Vec<DrumStats> {
    let sec_per_bar = 240.0 / bpm.max(1.0);
    let mut by_drum: BTreeMap<usize, Vec<&Placed<Struck>>> = BTreeMap::new();
    for n in notes {
        by_drum.entry(drum_order(n.v.drum)).or_default().push(n);
    }
    let mut out = Vec::new();
    for list in by_drum.values_mut() {
        list.sort_by_key(|n| n.at);
        let Some(first) = list.first() else {
            continue;
        };
        let drum = first.v.drum;
        let rolls = list.iter().filter(|n| n.v.roll.is_some()).count();
        let mut iois = Vec::new();
        for pair in list.windows(2) {
            if let [a, b] = pair {
                let dt_ms = (b.at.to_f64() - a.at.to_f64()) * sec_per_bar * 1000.0;
                if dt_ms > 1e-6 {
                    iois.push(dt_ms);
                }
            }
        }
        let (ioi_mean_ms, ioi_sd_ms) = mean_sd(&iois);
        let ioi_min_ms = iois.iter().copied().fold(f64::INFINITY, f64::min);
        let ioi_max_ms = iois.iter().copied().fold(0.0f64, f64::max);
        let vels: Vec<f64> = list.iter().map(|n| f64::from(n.v.vel.get())).collect();
        let (vel_mean, vel_sd) = mean_sd(&vels);
        let (vel_entropy, vel_unique) = shannon_entropy(&vels);
        let mut same = 0usize;
        for pair in vels.windows(2) {
            if let [a, b] = pair
                && (a - b).abs() < 1e-4
            {
                same += 1;
            }
        }
        let vel_same_pct = if vels.len() > 1 {
            100.0 * same as f64 / (vels.len() - 1) as f64
        } else {
            0.0
        };
        out.push(DrumStats {
            drum,
            count: list.len(),
            rolls,
            ioi_mean_ms,
            ioi_sd_ms,
            ioi_min_ms: if ioi_min_ms.is_finite() {
                ioi_min_ms
            } else {
                0.0
            },
            ioi_max_ms,
            vel_mean,
            vel_sd,
            vel_entropy,
            vel_unique,
            vel_same_pct,
        });
    }
    out
}

fn to_body_strokes(notes: &[Placed<Struck>], bpm: f64) -> Vec<BodyStroke> {
    let sec_per_bar = 240.0 / bpm.max(1.0);
    let mut strokes = Vec::with_capacity(notes.len());
    for n in notes {
        if let Some(hz) = n.v.roll {
            let len_sec = n.len.to_f64() * sec_per_bar;
            let step_sec = 1.0 / f64::from(hz.max(1.0));
            let count = ((len_sec / step_sec).floor() as usize).max(1);
            for k in 0..count {
                let t_bars = n.at.to_f64() + k as f64 * step_sec / sec_per_bar;
                let f16 = t_bars * 16.0;
                let step = f16.floor() as i64;
                let late = ((f16 - step as f64) * 8.0).round() as i64;
                let soft = if k % 2 == 1 { 0.88 } else { 1.0 };
                strokes.push(BodyStroke {
                    step,
                    piece: n.v.drum,
                    loud: f64::from(n.v.vel.get()) * soft,
                    late,
                });
            }
        } else {
            let f16 = n.at.to_f64() * 16.0;
            let step = f16.floor() as i64;
            let late = ((f16 - step as f64) * 8.0).round() as i64;
            strokes.push(BodyStroke {
                step,
                piece: n.v.drum,
                loud: f64::from(n.v.vel.get()),
                late,
            });
        }
    }
    strokes
}

fn judge_body(
    notes: &[Placed<Struck>],
    bpm: f64,
    seed: u64,
    double: bool,
    gravity: bool,
) -> Performance {
    let strokes = to_body_strokes(notes, bpm);
    let drummer = Drummer {
        double,
        gravity,
        ..Drummer::new(seed)
    }
    .plain();
    drummer.perform(&strokes, Clock::straight(bpm))
}

fn why_counts(p: &Performance) -> (usize, usize, usize) {
    let c = |w: Why| p.dropped.iter().filter(|d| d.why == w).count();
    (c(Why::Crowded), c(Why::Fast), c(Why::Reach))
}

/// 4th-order Butterworth bandpass `lo..hi` Hz on mono signal.
fn bandpass(mono: &[f32], rate: f32, lo: f32, hi: f32) -> Vec<f32> {
    let (mut h1, mut h2) = (
        dsp::Biquad::highpass(rate, lo, 0.707),
        dsp::Biquad::highpass(rate, lo, 0.707),
    );
    let (mut l1, mut l2) = (
        dsp::Biquad::lowpass(rate, hi, 0.707),
        dsp::Biquad::lowpass(rate, hi, 0.707),
    );
    mono.iter()
        .map(|&x| l2.run(l1.run(h2.run(h1.run(x)))))
        .collect()
}

fn mono_of(stereo: &[f32]) -> Vec<f32> {
    stereo
        .chunks(2)
        .map(|f| 0.5 * (f.first().copied().unwrap_or(0.0) + f.get(1).copied().unwrap_or(0.0)))
        .collect()
}

fn rms_slice(xs: &[f32]) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    let sum: f64 = xs.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    (sum / xs.len() as f64).sqrt()
}

/// Render a song for `frames` frames (latency stripped), returning `(audio, wall_s)`.
fn render_frames(song: &song::Song, frames: usize) -> Result<(Vec<f32>, f64), String> {
    let late = song.latency() as usize;
    let t0 = Instant::now();
    let all = mixer::render(song, frames + late, 2).map_err(|e| format!("{e:?}"))?;
    let wall = t0.elapsed().as_secs_f64();
    let ch = (all.len() / (frames + late).max(1)).max(1);
    let out: Vec<f32> = all
        .chunks(ch)
        .skip(late)
        .flat_map(|f| {
            [
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            ]
        })
        .collect();
    Ok((out, wall))
}

/// Render a direct no-air kit probe (exact same Kit preset, notes, and strips,
/// guaranteed without `KitAir`) for A/B sympathetic measurement against `lower`.
fn render_kit_no_air(chart: &Chart, kit: &ScoreKit, frames: usize) -> Result<Vec<f32>, String> {
    let tempo = Tempo::hold(chart.bpm.milli()).map_err(|e| format!("{e:?}"))?;
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)])
        .map_err(|e| format!("{e:?}"))?;
    let mut s = SongBuilder::new(map);
    let d = &chart.desk;
    let desk = Desk::with_master(&mut s, d.space, d.master);
    let node = s.add(Kit::new(kit.preset));
    let g = &kit.groups;
    let track = |x: KitGroup| -> Track {
        match x {
            KitGroup::Kick => g.kick.track,
            KitGroup::Snare => g.snare.track,
            KitGroup::Hats => g.hats.track,
            KitGroup::Toms => g.toms.track,
            KitGroup::Cymbals => g.cymbals.track,
            KitGroup::Hands => g.hands.track,
        }
    };
    let _strips = kit::mixed(&desk, &mut s, node, track);
    for n in &kit.notes {
        let mut stroke = Stroke::of(n.v.drum).tuned(n.v.tune);
        if let Some(r) = n.v.roll {
            stroke = stroke.roll(r);
        }
        let at = lower::beat(n.at).map_err(|e| e.to_string())?;
        let len = lower::beat(n.len).map_err(|e| e.to_string())?;
        let note = Note::new(at, len, stroke).velocity(n.v.vel.get());
        s.note(node, note);
    }
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    let (audio, _) = render_frames(&song, frames)?;
    Ok(audio)
}

/// Measure sympathetic snare-wire-band (1.5..8 kHz) energy in `[15 ms, 115 ms]`
/// after isolated kick/tom strokes relative to stroke RMS `[0, 100 ms]`,
/// comparing the actual `lower::lower` path against a guaranteed air-off kit.
fn sympathetic_probe<G: Group>(
    score: &Score<G>,
    preset: KitPreset,
    groups: &pattern::score::KitStrips,
    source_notes: &[Placed<Struck>],
) -> Result<(f64, f64, f64), String> {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    // Pick up to 6 real kick/tom strokes from the song and space them every half bar
    // so each has a clean > 200 ms tail.
    let mut probe_notes = Vec::new();
    for (idx, n) in source_notes
        .iter()
        .filter(|n| {
            matches!(
                n.v.drum,
                Drum::Kick | Drum::HighTom | Drum::MidTom | Drum::FloorTom
            )
        })
        .take(6)
        .enumerate()
    {
        let at = Q::bars(idx as i64)
            .over(Q::bars(2))
            .map_err(|e| e.to_string())?;
        probe_notes.push(Placed {
            at,
            len: Q::sixteenths(1),
            v: Struck {
                drum: n.v.drum,
                vel: n.v.vel,
                tune: n.v.tune,
                roll: None,
            },
        });
    }
    if probe_notes.is_empty() {
        return Ok((f64::NEG_INFINITY, f64::NEG_INFINITY, 0.0));
    }
    let end_bars = (probe_notes.len() as i64 / 2) + 2;
    let mut chart = score.chart.clone();
    chart.end = Q::bars(end_bars);
    chart.sections.clear();
    chart.desk.echo_return = Default::default();
    chart.desk.room_return = Default::default();
    chart.desk.room_decay = Default::default();
    chart.desk.level = Default::default();
    // Clean dry desk (no reverb smear) so we measure the kit's own air, not room reverb.
    let mut dry_groups = groups.clone();
    for g in [
        &mut dry_groups.kick,
        &mut dry_groups.snare,
        &mut dry_groups.hats,
        &mut dry_groups.toms,
        &mut dry_groups.cymbals,
        &mut dry_groups.hands,
    ] {
        g.track.room = None;
        g.track.echo = None;
        g.rides.clear();
    }
    let probe_kit = ScoreKit {
        preset,
        notes: probe_notes.clone(),
        groups: dry_groups,
    };
    let mut probe_score: Score<G> = Score::new(chart.clone(), &[]);
    probe_score
        .kit("kit", &[], probe_kit.clone())
        .map_err(|e| e.to_string())?;
    let frames = measure::frame(chart.end.to_f64(), bpm, rate);
    let lowered_song = lower::lower(&probe_score).map_err(|e| e.to_string())?;
    let (lowered_audio, _) = render_frames(&lowered_song, frames)?;
    let no_air_audio = render_kit_no_air(&chart, &probe_kit, frames)?;

    let measure_rel = |stereo: &[f32]| -> f64 {
        let m = mono_of(stereo);
        let wire = bandpass(&m, rate, 1_500.0, 8_000.0);
        let w15 = (0.015 * f64::from(rate)) as usize;
        let w100 = (0.100 * f64::from(rate)) as usize;
        let w115 = (0.115 * f64::from(rate)) as usize;
        let mut rels = Vec::new();
        for n in &probe_notes {
            let f0 = measure::frame(n.at.to_f64(), bpm, rate);
            let stroke_rms = rms_slice(m.get(f0..(f0 + w100).min(m.len())).unwrap_or(&[]));
            let wire_rms = rms_slice(
                wire.get((f0 + w15).min(wire.len())..(f0 + w115).min(wire.len()))
                    .unwrap_or(&[]),
            );
            if stroke_rms > 1e-6 {
                rels.push(db(wire_rms) - db(stroke_rms));
            }
        }
        if rels.is_empty() {
            -120.0
        } else {
            rels.iter().sum::<f64>() / rels.len() as f64
        }
    };
    let with_lower = measure_rel(&lowered_audio);
    let no_air = measure_rel(&no_air_audio);
    Ok((with_lower, no_air, with_lower - no_air))
}

#[derive(Clone, Debug)]
struct SongSummary {
    genre: String,
    seed: u64,
    preset: &'static str,
    bpm: f64,
    bars: f64,
    strokes: usize,
    vel_entropy: f64,
    vel_same_pct: f64,
    drop2: usize,
    drop1: usize,
    symp_lower_db: f64,
    symp_noair_db: f64,
    symp_delta_db: f64,
    cost_full_s_per_s: f64,
    cost_kit_s_per_s: f64,
}

fn analyze<G: Group>(
    label: &str,
    seed: u64,
    score: &Score<G>,
    verbose: bool,
) -> Result<SongSummary, String> {
    let bpm = score.chart.bpm.get();
    let bars = score.chart.end.to_f64();
    let mut non_kit = Vec::new();
    let mut kit_names = Vec::new();
    let mut all_notes: Vec<Placed<Struck>> = Vec::new();
    let mut first_preset: Option<KitPreset> = None;
    let mut main_groups = None;
    for (i, (name, _, part)) in score.parts().iter().enumerate() {
        if let Part::Kit(k) = part {
            kit_names.push(*name);
            if first_preset.is_none() {
                first_preset = Some(k.preset);
            }
            // Prefer the main "kit" strip (has snare room send) if multiple kit parts exist.
            if main_groups.is_none() || *name == "kit" {
                main_groups = Some(k.groups.clone());
            }
            all_notes.extend(k.notes.iter().cloned());
        } else {
            non_kit.push(i);
        }
    }
    all_notes.sort_by_key(|n| n.at);
    let preset = first_preset.ok_or_else(|| format!("{label} seed {seed}: no Part::Kit"))?;
    let groups = main_groups.ok_or_else(|| format!("{label} seed {seed}: no KitStrips"))?;

    let stats = collect_stats(&all_notes, bpm);
    let all_vels: Vec<f64> = all_notes.iter().map(|n| f64::from(n.v.vel.get())).collect();
    let (all_h, all_uniq) = shannon_entropy(&all_vels);
    let mut same_all = 0usize;
    let mut pairs_all = 0usize;
    for st in &stats {
        if st.count > 1 {
            pairs_all += st.count - 1;
            same_all += ((st.vel_same_pct / 100.0) * (st.count - 1) as f64).round() as usize;
        }
    }
    let vel_same_pct = if pairs_all > 0 {
        100.0 * same_all as f64 / pairs_all as f64
    } else {
        0.0
    };

    let gravity = label.contains("black");
    let p2 = judge_body(&all_notes, bpm, seed, true, gravity);
    let p1 = judge_body(&all_notes, bpm, seed, false, gravity);
    let (c2, f2, r2) = why_counts(&p2);
    let (c1, f1, r1) = why_counts(&p1);

    let (symp_lower_db, symp_noair_db, symp_delta_db) =
        sympathetic_probe(score, preset, &groups, &all_notes)?;

    // Render cost on up to 20 s of audio (1 core) for full song and kit-only.
    let rate = RATE as f32;
    let song_frames = measure::frame(bars, bpm, rate);
    let bench_frames = song_frames.min((20.0 * f64::from(rate)) as usize).max(1);
    let bench_secs = bench_frames as f64 / f64::from(rate);

    let full_song = lower::lower(score).map_err(|e| e.to_string())?;
    let (_, full_wall) = render_frames(&full_song, bench_frames)?;
    let cost_full_s_per_s = full_wall / bench_secs;

    let (kit_song, _) = lower::lower_seen(score, &non_kit, false, None, &mut Tapes::default())
        .map_err(|e| e.to_string())?;
    let (_, kit_wall) = render_frames(&kit_song, bench_frames)?;
    let cost_kit_s_per_s = kit_wall / bench_secs;

    if verbose {
        println!(
            "\n=== {label} seed={seed} preset=\"{}\" bpm={bpm:.0} bars={bars:.0} parts={kit_names:?} strokes={} ===",
            preset.name,
            all_notes.len()
        );
        println!(
            "  {:<8} {:>5} {:>4} {:>16} {:>15} {:>11} {:>6} {:>5} {:>7}",
            "drum", "n", "roll", "ioi_ms(m±sd)", "ioi[min..max]", "vel(m±sd)", "H(bit)", "uniq", "same%"
        );
        for st in &stats {
            println!(
                "  {:<8} {:>5} {:>4} {:>7.1}±{:<7.1} [{:>5.0}..{:<6.0}] {:>4.2}±{:<5.3} {:>6.2} {:>5} {:>6.1}%",
                drum_name(st.drum),
                st.count,
                st.rolls,
                st.ioi_mean_ms,
                st.ioi_sd_ms,
                st.ioi_min_ms,
                st.ioi_max_ms,
                st.vel_mean,
                st.vel_sd,
                st.vel_entropy,
                st.vel_unique,
                st.vel_same_pct
            );
        }
        println!(
            "  ALL      {:>5}      vel_H={all_h:.2} bits, uniq={all_uniq}, same_prev_per_drum={vel_same_pct:.1}%",
            all_notes.len()
        );
        println!(
            "  body(2-pedal): written={} played={} dropped={} (crowded={c2} fast={f2} reach={r2}) rebounds={}",
            p2.played.iter().filter(|x| x.from.is_some()).count() + p2.dropped.len(),
            p2.played.iter().filter(|x| x.from.is_some()).count(),
            p2.dropped.len(),
            p2.played.iter().filter(|x| x.rebound).count()
        );
        println!(
            "  body(1-pedal): dropped={} (crowded={c1} fast={f1} reach={r1})",
            p1.dropped.len()
        );
        println!(
            "  sympathetic(1.5-8kHz, 15..115ms vs stroke): lower={symp_lower_db:.2} dB  no_air={symp_noair_db:.2} dB  delta={symp_delta_db:+.2} dB"
        );
        println!(
            "  render_cost(1-core, {bench_secs:.1}s): full={cost_full_s_per_s:.3} s/s  kit_only={cost_kit_s_per_s:.3} s/s"
        );
    }

    Ok(SongSummary {
        genre: label.to_owned(),
        seed,
        preset: preset.name,
        bpm,
        bars,
        strokes: all_notes.len(),
        vel_entropy: all_h,
        vel_same_pct,
        drop2: p2.dropped.len(),
        drop1: p1.dropped.len(),
        symp_lower_db,
        symp_noair_db,
        symp_delta_db,
        cost_full_s_per_s,
        cost_kit_s_per_s,
    })
}

fn parse_seeds(spec: &str) -> Result<Vec<u64>, String> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        if let Some((a, b)) = part.split_once("..=") {
            let lo: u64 = a.parse().map_err(|_| format!("bad seed {a}"))?;
            let hi: u64 = b.parse().map_err(|_| format!("bad seed {b}"))?;
            out.extend(lo..=hi);
        } else if let Some((a, b)) = part.split_once("..") {
            let lo: u64 = a.parse().map_err(|_| format!("bad seed {a}"))?;
            let hi: u64 = b.parse().map_err(|_| format!("bad seed {b}"))?;
            out.extend(lo..hi);
        } else {
            let v: u64 = part.parse().map_err(|_| format!("bad seed {part}"))?;
            out.push(v);
        }
    }
    Ok(out)
}

fn settings_for<S: Settings>(style: Option<&str>) -> Result<S, String> {
    let mut set = S::default();
    let Some(style) = style else {
        return Ok(set);
    };
    for (field, spec) in S::FIELDS {
        if spec.path.ends_with(".style")
            && let Kind::Choice { names } = spec.kind
            && let Some(i) = names.iter().position(|s| s.replace(' ', "") == style)
        {
            set.set(*field, Value::Choice(i))
                .map_err(|e| e.to_string())?;
            return Ok(set);
        }
    }
    Err(format!("unknown style {style}"))
}

fn all_style_names<S: Settings>() -> Vec<&'static str> {
    for (_, spec) in S::FIELDS {
        if spec.path.ends_with(".style")
            && let Kind::Choice { names } = spec.kind
        {
            return names.to_vec();
        }
    }
    Vec::new()
}

fn write_wav<G: Group>(label: &str, score: &Score<G>, path: &str, kit_only: bool) -> Result<(), String> {
    let audio = if kit_only {
        let non_kit: Vec<usize> = score
            .parts()
            .iter()
            .enumerate()
            .filter(|(_, (_, _, p))| !matches!(p, Part::Kit(_)))
            .map(|(i, _)| i)
            .collect();
        let (song, _) = lower::lower_seen(score, &non_kit, false, None, &mut Tapes::default())
            .map_err(|e| e.to_string())?;
        let frames = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE as f32)
            + (2.0 * RATE as f32) as usize;
        let (a, _) = render_frames(&song, frames)?;
        a
    } else {
        measure::render(score, 2.0).map_err(|e| e.to_string())?
    };
    let p = Path::new(path);
    let mut w = play::wav::Writer::create_new(p).map_err(|e| format!("{path}: {e}"))?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| format!("{path}: {e}"))?;
    println!("WAV {label} -> {path} ({:.1} s)", audio.len() as f64 / 2.0 / f64::from(RATE));
    Ok(())
}

fn run_genre(
    genre: &str,
    seeds: &[u64],
    all_styles: bool,
    verbose: bool,
    summaries: &mut Vec<SongSummary>,
) -> Result<(), String> {
    let (name, explicit_style) = genre
        .split_once(':')
        .map_or((genre, None), |(n, s)| (n, Some(s)));
    match name {
        "thall" => {
            let styles: Vec<Option<String>> = if let Some(s) = explicit_style {
                vec![Some(s.to_owned())]
            } else if all_styles {
                all_style_names::<thall::ThallSettings>()
                    .into_iter()
                    .map(|s| Some(s.replace(' ', "")))
                    .collect()
            } else {
                vec![None]
            };
            for st in styles {
                let set: thall::ThallSettings = settings_for(st.as_deref())?;
                let lbl = match &st {
                    Some(s) => format!("thall:{s}"),
                    None => "thall".to_owned(),
                };
                for &seed in seeds {
                    let score = thall::thall(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
                    summaries.push(analyze(&lbl, seed, &score, verbose)?);
                }
            }
        }
        "dubstep" => {
            let styles: Vec<Option<String>> = if let Some(s) = explicit_style {
                vec![Some(s.to_owned())]
            } else if all_styles {
                all_style_names::<dubstep::DubSettings>()
                    .into_iter()
                    .map(|s| Some(s.replace(' ', "")))
                    .collect()
            } else {
                vec![None]
            };
            for st in styles {
                let set: dubstep::DubSettings = settings_for(st.as_deref())?;
                let lbl = match &st {
                    Some(s) => format!("dubstep:{s}"),
                    None => "dubstep".to_owned(),
                };
                for &seed in seeds {
                    let score =
                        dubstep::dubstep(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
                    summaries.push(analyze(&lbl, seed, &score, verbose)?);
                }
            }
        }
        "trap" => {
            let styles: Vec<Option<String>> = if let Some(s) = explicit_style {
                vec![Some(s.to_owned())]
            } else if all_styles {
                all_style_names::<trap::TrapSettings>()
                    .into_iter()
                    .map(|s| Some(s.replace(' ', "")))
                    .collect()
            } else {
                vec![None]
            };
            for st in styles {
                let set: trap::TrapSettings = settings_for(st.as_deref())?;
                let lbl = match &st {
                    Some(s) => format!("trap:{s}"),
                    None => "trap".to_owned(),
                };
                for &seed in seeds {
                    let score = trap::trap(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
                    summaries.push(analyze(&lbl, seed, &score, verbose)?);
                }
            }
        }
        other => return Err(format!("unknown genre {other}")),
    }
    Ok(())
}

fn export_wav(spec: &str, kit_only: bool) -> Result<(), String> {
    let parts: Vec<&str> = spec.split(':').collect();
    let (genre, style, seed_s, out) = match parts.as_slice() {
        [g, s, o] => (*g, None, *s, *o),
        [g, st, s, o] => (*g, Some(*st), *s, *o),
        _ => return Err(format!("bad --wav spec {spec} (want GENRE[:STYLE]:SEED:OUT.wav)")),
    };
    let seed: u64 = seed_s.parse().map_err(|_| format!("bad seed {seed_s}"))?;
    let label = match style {
        Some(st) => format!("{genre}:{st}#{seed}"),
        None => format!("{genre}#{seed}"),
    };
    match genre {
        "thall" => {
            let set: thall::ThallSettings = settings_for(style)?;
            let score = thall::thall(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
            write_wav(&label, &score, out, kit_only)
        }
        "dubstep" => {
            let set: dubstep::DubSettings = settings_for(style)?;
            let score = dubstep::dubstep(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
            write_wav(&label, &score, out, kit_only)
        }
        "trap" => {
            let set: trap::TrapSettings = settings_for(style)?;
            let score = trap::trap(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
            write_wav(&label, &score, out, kit_only)
        }
        other => Err(format!("unknown genre {other}")),
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let mut genres: Vec<String> = vec!["thall".into(), "dubstep".into(), "trap".into()];
    let mut seeds: Vec<u64> = (1..=6).collect();
    let mut all_styles = false;
    let mut verbose = true;
    let mut wavs: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while let Some(arg) = args.get(i) {
        match arg.as_str() {
            "--genres" => {
                i += 1;
                let v = args.get(i).ok_or("--genres needs a value")?;
                genres = v.split(',').map(str::to_owned).collect();
            }
            "--seeds" => {
                i += 1;
                let v = args.get(i).ok_or("--seeds needs a value")?;
                seeds = parse_seeds(v)?;
            }
            "--all-styles" => all_styles = true,
            "--brief" => verbose = false,
            "--wav" => {
                i += 1;
                let v = args.get(i).ok_or("--wav needs GENRE[:STYLE]:SEED:OUT.wav")?;
                wavs.push((v.clone(), false));
            }
            "--kit-wav" => {
                i += 1;
                let v = args.get(i).ok_or("--kit-wav needs GENRE[:STYLE]:SEED:OUT.wav")?;
                wavs.push((v.clone(), true));
            }
            other => return Err(format!("unknown argument {other}")),
        }
        i += 1;
    }

    let mut summaries = Vec::new();
    for g in &genres {
        run_genre(g, &seeds, all_styles, verbose, &mut summaries)?;
    }

    println!("\n==================== SUMMARY ====================");
    println!(
        "{:<16} {:>4} {:<10} {:>4} {:>4} {:>5} {:>6} {:>6} {:>5} {:>5} {:>8} {:>8} {:>7} {:>7} {:>7}",
        "genre", "seed", "preset", "bpm", "bars", "hits", "vel_H", "same%", "drp2", "drp1",
        "symp_lo", "no_air", "air_dB", "full_x", "kit_x"
    );
    for s in &summaries {
        println!(
            "{:<16} {:>4} {:<10} {:>4.0} {:>4.0} {:>5} {:>6.2} {:>5.1}% {:>5} {:>5} {:>8.2} {:>8.2} {:>+7.2} {:>7.3} {:>7.3}",
            s.genre,
            s.seed,
            s.preset,
            s.bpm,
            s.bars,
            s.strokes,
            s.vel_entropy,
            s.vel_same_pct,
            s.drop2,
            s.drop1,
            s.symp_lower_db,
            s.symp_noair_db,
            s.symp_delta_db,
            s.cost_full_s_per_s,
            s.cost_kit_s_per_s
        );
    }

    // Group averages by genre label.
    let mut by_genre: BTreeMap<&str, Vec<&SongSummary>> = BTreeMap::new();
    for s in &summaries {
        by_genre.entry(s.genre.as_str()).or_default().push(s);
    }
    println!("\n==================== MEANS ====================");
    println!(
        "{:<16} {:>3} {:>6} {:>6} {:>7} {:>7} {:>8} {:>7} {:>7} {:>7}",
        "genre", "n", "vel_H", "same%", "drop2", "drop1", "air_dB", "full_x", "kit_x", "max_x"
    );
    for (g, list) in by_genre {
        let n = list.len() as f64;
        let avg = |f: fn(&SongSummary) -> f64| list.iter().map(|s| f(s)).sum::<f64>() / n;
        let sum_d2: usize = list.iter().map(|s| s.drop2).sum();
        let sum_d1: usize = list.iter().map(|s| s.drop1).sum();
        let max_x = list
            .iter()
            .map(|s| s.cost_full_s_per_s)
            .fold(0.0f64, f64::max);
        println!(
            "{:<16} {:>3} {:>6.2} {:>5.1}% {:>7} {:>7} {:>+8.2} {:>7.3} {:>7.3} {:>7.3}",
            g,
            list.len(),
            avg(|s| s.vel_entropy),
            avg(|s| s.vel_same_pct),
            sum_d2,
            sum_d1,
            avg(|s| s.symp_delta_db),
            avg(|s| s.cost_full_s_per_s),
            avg(|s| s.cost_kit_s_per_s),
            max_x,
        );
    }

    for (spec, kit_only) in &wavs {
        export_wav(spec, *kit_only)?;
    }

    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("kit bench: {e}");
            ExitCode::FAILURE
        }
    }
}
