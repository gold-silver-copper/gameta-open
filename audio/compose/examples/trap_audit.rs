//! Throwaway trap bar-by-bar inspector and structural audit (remove before last commit).

use compose::pattern::time::Q;
use compose::vau::ground::name as pitch_name;
use compose::vau::music::{Music, What};
use compose::vau::play::Song;
use compose::vau::{self, tape};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use synth::instruments::node::Drum;

const STYLES: [&str; 5] = ["atlanta", "ukdrill", "phonk", "pluggnb", "rage"];

fn phrase_line(page: &str, name: &str) -> String {
    let key1 = format!("(phrase {name} ");
    let key2 = format!("(phrase {name}\n");
    let Some(i) = page.find(&key1).or_else(|| page.find(&key2)) else {
        return "-".into();
    };
    let rest = &page[i..];
    let mut depth = 0i32;
    let mut end = rest.len();
    for (idx, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = idx + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fmt_q(q: f64) -> String {
    let r = (q * 4.0).round() / 4.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else if (r * 2.0 - (r * 2.0).round()).abs() < 1e-6 {
        format!("{:.1}", r)
    } else {
        format!("{:.2}", r)
    }
}

fn drum_grid_for_bar(s: &Song, bar: usize, drums: &[Drum], hat_mode: bool) -> String {
    let from = Q::bars(bar as i64);
    let to = Q::bars((bar + 1) as i64);
    let mut counts = [0u32; 16];
    let mut open = [false; 16];
    let mut accent = [false; 16];
    for e in &s.music.events {
        if e.at < from || e.at >= to {
            continue;
        }
        if let What::Hit { drum, vel, .. } = e.what
            && drums.contains(&drum)
        {
            let step =
                (((e.at.to_f64() - bar as f64) * 16.0).floor() as isize).clamp(0, 15) as usize;
            counts[step] += 1;
            if drum == Drum::OpenHat {
                open[step] = true;
            }
            if vel >= 0.88 {
                accent[step] = true;
            }
        }
    }
    let mut out = String::with_capacity(16);
    for i in 0..16 {
        let ch = if counts[i] == 0 {
            '-'
        } else if hat_mode && counts[i] >= 2 {
            char::from_digit(counts[i].min(9), 10).unwrap_or('9')
        } else if hat_mode && open[i] {
            'o'
        } else if accent[i] {
            'X'
        } else {
            'x'
        };
        out.push(ch);
    }
    out
}

fn notes_in_bar(s: &Song, bar: usize, part: &str) -> Vec<(f64, f32, f64, f32)> {
    let from = Q::bars(bar as i64);
    let to = Q::bars((bar + 1) as i64);
    let mut out = Vec::new();
    for e in &s.music.events {
        if e.part.as_deref() != Some(part) || e.at < from || e.at >= to {
            continue;
        }
        if let What::Note { pitch, bend, .. } = e.what {
            let beat = (e.at.to_f64() - bar as f64) * 4.0;
            let dur = e.len.to_f64() * 4.0;
            out.push((beat, pitch, dur, bend));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    out
}

fn fmt_notes(notes: &[(f64, f32, f64, f32)]) -> String {
    if notes.is_empty() {
        return "-".into();
    }
    notes
        .iter()
        .map(|&(beat, pitch, dur, bend)| {
            let name = pitch_name(pitch.round() as i32);
            if bend.abs() >= 0.5 {
                format!("{}@{}:{}(b{:+.0})", fmt_q(beat), name, fmt_q(dur), bend)
            } else {
                format!("{}@{}:{}", fmt_q(beat), name, fmt_q(dur))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn chord_at_bar(s: &Song, bar: usize) -> String {
    let at = Q::bars(bar as i64);
    let mut found = None;
    for e in &s.music.events {
        if let What::Stands(ch) = e.what
            && e.at <= at
        {
            found = Some(ch);
        }
    }
    found.map_or_else(|| "?".into(), |c| c.to_string())
}

fn tape_hits_in_bar(s: &Song, bar: usize) -> usize {
    let from = Q::bars(bar as i64);
    let to = Q::bars((bar + 1) as i64);
    let mut hits = 0usize;
    for e in &s.music.events {
        if e.part.as_deref() != Some("tape") {
            continue;
        }
        if matches!(e.what, What::Read(_)) {
            if let Ok(Some(w)) = e.within(from, to) {
                let mut m = Music::rest(s.music.len.0);
                m.events.push(w);
                if let Ok(st) = tape::strokes(&m) {
                    hits += st.len();
                }
            }
        }
    }
    hits
}

fn inspect_song(n: u64, style: &str) -> Result<(), String> {
    let piece = vau::piece("trap", n)?;
    let s = vau::song("page", &piece.page, vau::shelf).map_err(|f| format!("{f}"))?;
    let total_bars = s.music.len.0.floor() as usize;
    let secs = s.music.len.0.to_f64() * 4.0 * 60.0 / f64::from(s.bpm);
    println!(
        "\n=== SONG {n} [{style}] \"{}\" bpm={} swing={:.0} key={}/{:?} bars={} ({:.1}s) ===",
        piece.name,
        s.bpm,
        s.swing * 100.0,
        pitch_name(s.key + 60),
        s.mode,
        total_bars,
        secs
    );
    println!("  way:       {}", phrase_line(&piece.page, "way"));
    println!("  other-way: {}", phrase_line(&piece.page, "other-way"));

    let mut sections: Vec<(usize, usize, String, f32)> = Vec::new();
    for e in &s.music.events {
        if let What::Section { role, heat } = &e.what {
            let a = e.at.floor() as usize;
            let b = e.at.plus(e.len).map_err(|e| e.0)?.floor() as usize;
            sections.push((a, b, role.to_string(), *heat));
        }
    }

    for (idx, (a, b, role, heat)) in sections.iter().enumerate() {
        let from = Q::bars(*a as i64);
        let to = Q::bars(*b as i64);
        let mut active: BTreeSet<String> = BTreeSet::new();
        let mut hushes: Vec<String> = Vec::new();
        for e in &s.music.events {
            if e.at < from || e.at >= to {
                continue;
            }
            match &e.what {
                What::Note { .. } | What::Hit { .. } | What::Read(_) => {
                    if let Some(p) = e.part.as_deref() {
                        active.insert(p.to_owned());
                    }
                }
                What::Hush => {
                    hushes.push(format!("HUSH@{:.2}({:.2})", e.at.to_f64(), e.len.to_f64()))
                }
                What::Out(who) => {
                    let names: Vec<&str> = who.iter().map(|x| &**x).collect();
                    hushes.push(format!(
                        "OUT[{}]@{:.2}({:.2})",
                        names.join(","),
                        e.at.to_f64(),
                        e.len.to_f64()
                    ));
                }
                _ => {}
            }
        }
        let who: Vec<String> = active.into_iter().collect();
        let tail = if hushes.is_empty() {
            String::new()
        } else {
            format!("  fx=[{}]", hushes.join(" "))
        };
        println!(
            "  SEC {idx} bars {a}..{b} ({}b) role={role} heat={heat:.2} who=[{}]{tail}",
            b - a,
            who.join(",")
        );
        for bar in *a..*b {
            let ch = chord_at_bar(&s, bar);
            let k = drum_grid_for_bar(&s, bar, &[Drum::Kick], false);
            let sn = drum_grid_for_bar(&s, bar, &[Drum::Snare, Drum::Clap], false);
            let h = drum_grid_for_bar(&s, bar, &[Drum::Hat, Drum::OpenHat], true);
            let bass = fmt_notes(&notes_in_bar(&s, bar, "low808"));
            let lead = fmt_notes(&notes_in_bar(&s, bar, "lead"));
            let other = fmt_notes(&notes_in_bar(&s, bar, "other"));
            let keys_n = notes_in_bar(&s, bar, "keys").len();
            let held_n = notes_in_bar(&s, bar, "held").len();
            let tape_n = tape_hits_in_bar(&s, bar);
            let mut bg = Vec::new();
            if keys_n > 0 {
                bg.push(format!("keys={keys_n}"));
            }
            if held_n > 0 {
                bg.push(format!("held={held_n}"));
            }
            if tape_n > 0 {
                bg.push(format!("tape={tape_n}"));
            }
            let bg_s = if bg.is_empty() {
                String::new()
            } else {
                format!(" BG:{}", bg.join(","))
            };
            println!(
                "    b{bar:02}[{ch:<4}] K:{k} S:{sn} H:{h} | 808:{bass} | L:{lead} | O:{other}{bg_s}"
            );
        }
    }
    Ok(())
}

#[derive(Default)]
struct StyleStats {
    n: usize,
    chord1_bars: usize,
    total_way_bars: usize,
    alt_home_songs: usize,
    hook_shapes: BTreeSet<String>,
    peak_bars: BTreeMap<usize, usize>,
    bass_bends: usize,
    bass_distinct_pitches_sum: usize,
    bass_bar4_turns: usize,
    hat_bar4_turns: usize,
    hat_bar8_turns: usize,
    kick_bar4_turns: usize,
    kick_bar8_turns: usize,
    full_sections: usize,
    drop2_diff_hook: usize,
    drop2_diff_drums: usize,
    finale_diff_from_drop2_rhythm: usize,
    finale_has_held: usize,
    finale_has_keys: usize,
    bridge_has_held: usize,
    open_has_other: usize,
    close_cut: usize,
    close_fade: usize,
    lead_rest_sum: f64,
    lead_rest_min: f64,
    hook_rhythms: BTreeMap<String, usize>,
    bass_rhythms: BTreeMap<String, usize>,
    bass_min_pitch: i32,
    bass_max_pitch: i32,
    odd_drum_hits_sum: usize,
}

fn parse_way_chords(way: &str) -> Vec<i64> {
    // Parse `(phrase way (chords (1 2) (6 2) ...))` into 8 chord-degree bars.
    let mut bars = Vec::new();
    let Some(i) = way.find("(chords ") else {
        return bars;
    };
    let rest = &way[i + 8..];
    let mut chars = rest.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '(' {
            let mut inner = String::new();
            for ch in chars.by_ref() {
                if ch == ')' {
                    break;
                }
                inner.push(ch);
            }
            let parts: Vec<&str> = inner.split_whitespace().collect();
            if parts.len() >= 2
                && let (Ok(deg), Ok(len)) = (parts[0].parse::<i64>(), parts[1].parse::<usize>())
            {
                for _ in 0..len {
                    bars.push(deg);
                }
            }
        }
    }
    bars
}

fn hook_contour(s: &Song) -> (String, usize) {
    // Look at first 8 bars of the first full section where lead plays.
    for e in &s.music.events {
        let What::Section { role, .. } = &e.what else {
            continue;
        };
        if &**role != "full" {
            continue;
        }
        let a = e.at.floor() as usize;
        let b = (e.at.plus(e.len).map(|q| q.floor() as usize).unwrap_or(a)).min(a + 8);
        let mut pts: Vec<(f64, f32)> = Vec::new();
        for bar in a..b {
            for (beat, pitch, _, _) in notes_in_bar(s, bar, "lead") {
                pts.push(((bar - a) as f64 + beat / 4.0, pitch));
            }
        }
        if pts.len() < 4 {
            continue;
        }
        let mut peak_bar = 0usize;
        let mut peak_p = f32::NEG_INFINITY;
        for &(t, p) in &pts {
            if p > peak_p {
                peak_p = p;
                peak_bar = t.floor() as usize;
            }
        }
        let q_avg = |lo: f64, hi: f64| -> f32 {
            let vals: Vec<f32> = pts
                .iter()
                .filter(|&&(t, _)| t >= lo && t < hi)
                .map(|&(_, p)| p)
                .collect();
            if vals.is_empty() {
                0.0
            } else {
                vals.iter().sum::<f32>() / vals.len() as f32
            }
        };
        let q1 = q_avg(0.0, 2.0);
        let q2 = q_avg(2.0, 4.0);
        let q3 = q_avg(4.0, 6.0);
        let q4 = q_avg(6.0, 8.0);
        let dir = |x: f32, y: f32| {
            if y - x > 1.5 {
                'U'
            } else if x - y > 1.5 {
                'D'
            } else {
                'F'
            }
        };
        let shape = format!(
            "{}{}{}-pk{}",
            dir(q1, q2),
            dir(q2, q3),
            dir(q3, q4),
            peak_bar + 1
        );
        return (shape, peak_bar + 1);
    }
    ("none".into(), 0)
}

fn summary(from: u64, to: u64) -> Result<(), String> {
    let mut by_style: BTreeMap<String, StyleStats> = BTreeMap::new();
    for st in STYLES {
        let mut ss = StyleStats::default();
        ss.lead_rest_min = 1.0;
        ss.bass_min_pitch = 127;
        by_style.insert(st.to_owned(), ss);
    }
    let mut refused = 0usize;
    let mut total = 0usize;
    for n in from..=to {
        total += 1;
        let piece = match vau::piece("trap", n) {
            Ok(p) => p,
            Err(e) => {
                println!("REFUSED trap {n}: {e}");
                refused += 1;
                continue;
            }
        };
        if piece.beats.is_empty() {
            println!("EMPTY BEATS trap {n}");
            refused += 1;
            continue;
        }
        let style = vau::style("trap", n).unwrap_or_else(|| "?".into());
        let s = vau::song("page", &piece.page, vau::shelf).map_err(|f| format!("{f}"))?;
        let st = by_style.entry(style).or_default();
        st.n += 1;

        let way_bars = parse_way_chords(&phrase_line(&piece.page, "way"));
        st.total_way_bars += way_bars.len();
        let c1 = way_bars.iter().filter(|&&d| d == 1).count();
        st.chord1_bars += c1;
        let alt_home = way_bars.len() >= 8
            && ((way_bars[0] == 1
                && way_bars[4] == 1
                && (way_bars[1] == 1 || way_bars[2] == 1 || way_bars[5] == 1))
                || c1 >= 4
                || way_bars
                    .windows(3)
                    .filter(|w| w[0] == 1 && w[2] == 1)
                    .count()
                    >= 2);
        if alt_home {
            st.alt_home_songs += 1;
        }

        let (shape, pk) = hook_contour(&s);
        st.hook_shapes.insert(shape);
        *st.peak_bars.entry(pk).or_default() += 1;

        // Capture first 4 bars of lead rhythm & low808 rhythm in full sections (uniqueness audit).
        let mut got_lead_r = false;
        let mut got_bass_r = false;
        for e in &s.music.events {
            let What::Section { role, .. } = &e.what else {
                continue;
            };
            if &**role != "full" {
                continue;
            }
            let a = e.at.floor() as usize;
            let b = (e.at.plus(e.len).map(|q| q.floor() as usize).unwrap_or(a)).min(a + 4);
            if !got_lead_r {
                let sig: Vec<String> = (a..b)
                    .map(|bar| {
                        notes_in_bar(&s, bar, "lead")
                            .iter()
                            .map(|&(bt, _, d, _)| format!("{}:{}", fmt_q(bt), fmt_q(d)))
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .collect();
                if sig.iter().any(|x| !x.is_empty()) {
                    *st.hook_rhythms.entry(sig.join("|")).or_default() += 1;
                    got_lead_r = true;
                }
            }
            if !got_bass_r {
                let sig: Vec<String> = (a..b)
                    .map(|bar| {
                        notes_in_bar(&s, bar, "low808")
                            .iter()
                            .map(|&(bt, _, d, _)| format!("{}:{}", fmt_q(bt), fmt_q(d)))
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .collect();
                if sig.iter().any(|x| !x.is_empty()) {
                    *st.bass_rhythms.entry(sig.join("|")).or_default() += 1;
                    got_bass_r = true;
                }
            }
        }

        // Collect sections
        let mut secs: Vec<(usize, usize, String)> = Vec::new();
        for e in &s.music.events {
            if let What::Section { role, .. } = &e.what {
                let a = e.at.floor() as usize;
                let b = e.at.plus(e.len).map_err(|e| e.0)?.floor() as usize;
                secs.push((a, b, role.to_string()));
            }
        }
        let fulls: Vec<(usize, usize)> = secs
            .iter()
            .filter(|x| x.2 == "full")
            .map(|x| (x.0, x.1))
            .collect();

        // Bass stats across full sections
        let mut bass_pitches: BTreeSet<i32> = BTreeSet::new();
        let mut song_bends = 0usize;
        let mut bass_turn = false;
        for &(a, b) in &fulls {
            st.full_sections += 1;
            let len = b - a;
            for bar in a..b {
                for &(_, p, _, bend) in &notes_in_bar(&s, bar, "low808") {
                    let pi = p.round() as i32;
                    bass_pitches.insert(pi);
                    if pi < st.bass_min_pitch {
                        st.bass_min_pitch = pi;
                    }
                    if pi > st.bass_max_pitch {
                        st.bass_max_pitch = pi;
                    }
                    if bend.abs() >= 0.5 {
                        song_bends += 1;
                    }
                }
                let hg = drum_grid_for_bar(
                    &s,
                    bar,
                    &[
                        Drum::Hat,
                        Drum::OpenHat,
                        Drum::Kick,
                        Drum::Snare,
                        Drum::Clap,
                    ],
                    true,
                );
                st.odd_drum_hits_sum += hg
                    .chars()
                    .enumerate()
                    .filter(|&(i, c)| i % 2 == 1 && c != '-')
                    .count();
            }
            if len >= 4 {
                let b1 = notes_in_bar(&s, a, "low808");
                let b3 = notes_in_bar(&s, a + 2, "low808");
                let b4 = notes_in_bar(&s, a + 3, "low808");
                if b4 != b1 && b4 != b3 {
                    bass_turn = true;
                }
                let h1 = drum_grid_for_bar(&s, a, &[Drum::Hat, Drum::OpenHat], true);
                let h2 = drum_grid_for_bar(&s, a + 1, &[Drum::Hat, Drum::OpenHat], true);
                let h4 = drum_grid_for_bar(&s, a + 3, &[Drum::Hat, Drum::OpenHat], true);
                if h4 != h1 && h4 != h2 {
                    st.hat_bar4_turns += 1;
                }
                let k1 = drum_grid_for_bar(&s, a, &[Drum::Kick], false);
                let k2 = drum_grid_for_bar(&s, a + 1, &[Drum::Kick], false);
                let k4 = drum_grid_for_bar(&s, a + 3, &[Drum::Kick], false);
                if k4 != k1 && k4 != k2 {
                    st.kick_bar4_turns += 1;
                }
            }
            if len >= 8 {
                let h4 = drum_grid_for_bar(&s, a + 3, &[Drum::Hat, Drum::OpenHat], true);
                let h8 = drum_grid_for_bar(&s, a + 7, &[Drum::Hat, Drum::OpenHat], true);
                let h2 = drum_grid_for_bar(&s, a + 1, &[Drum::Hat, Drum::OpenHat], true);
                if h8 != h4 && h8 != h2 {
                    st.hat_bar8_turns += 1;
                }
                let k4 = drum_grid_for_bar(&s, a + 3, &[Drum::Kick], false);
                let k8 = drum_grid_for_bar(&s, a + 7, &[Drum::Kick], false);
                let k2 = drum_grid_for_bar(&s, a + 1, &[Drum::Kick], false);
                if k8 != k4 && k8 != k2 {
                    st.kick_bar8_turns += 1;
                }
            }
        }
        st.bass_bends += song_bends;
        st.bass_distinct_pitches_sum += bass_pitches.len();
        if bass_turn {
            st.bass_bar4_turns += 1;
        }

        // Check drop-1 vs drop-2 vs finale differences
        if fulls.len() >= 3 {
            let (d1a, _) = fulls[0];
            let (d2a, _) = fulls[1];
            let (fa, fb) = fulls[fulls.len() - 1];
            let d1_l: Vec<_> = (0..4).map(|k| notes_in_bar(&s, d1a + k, "lead")).collect();
            let d2_l: Vec<_> = (0..4).map(|k| notes_in_bar(&s, d2a + k, "lead")).collect();
            if d1_l != d2_l {
                st.drop2_diff_hook += 1;
            }
            let d1_d: Vec<_> = (0..4)
                .map(|k| {
                    (
                        drum_grid_for_bar(&s, d1a + k, &[Drum::Kick], false),
                        drum_grid_for_bar(&s, d1a + k, &[Drum::Hat, Drum::OpenHat], true),
                    )
                })
                .collect();
            let d2_d: Vec<_> = (0..4)
                .map(|k| {
                    (
                        drum_grid_for_bar(&s, d2a + k, &[Drum::Kick], false),
                        drum_grid_for_bar(&s, d2a + k, &[Drum::Hat, Drum::OpenHat], true),
                    )
                })
                .collect();
            if d1_d != d2_d {
                st.drop2_diff_drums += 1;
            }
            let fin_d: Vec<_> = (0..4)
                .map(|k| {
                    (
                        drum_grid_for_bar(&s, fa + k, &[Drum::Kick], false),
                        drum_grid_for_bar(&s, fa + k, &[Drum::Hat, Drum::OpenHat], true),
                    )
                })
                .collect();
            if fin_d != d2_d {
                st.finale_diff_from_drop2_rhythm += 1;
            }
            if (fa..fb).any(|bar| !notes_in_bar(&s, bar, "held").is_empty()) {
                st.finale_has_held += 1;
            }
            if (fa..fb).any(|bar| !notes_in_bar(&s, bar, "keys").is_empty()) {
                st.finale_has_keys += 1;
            }
        }
        // Check optional voices in bridge and open
        for &(a, b, ref role) in &secs {
            if role == "quiet" && (a..b).any(|bar| !notes_in_bar(&s, bar, "held").is_empty()) {
                st.bridge_has_held += 1;
            }
            if role == "open" && (a..b).any(|bar| !notes_in_bar(&s, bar, "other").is_empty()) {
                st.open_has_other += 1;
            }
            if role == "close" {
                let from = Q::bars(a as i64);
                let to = Q::bars(b as i64);
                let has_hush = s
                    .music
                    .events
                    .iter()
                    .any(|e| e.what == What::Hush && e.at >= from && e.at < to);
                if has_hush {
                    st.close_cut += 1;
                } else {
                    st.close_fade += 1;
                }
            }
        }

        // Lead rest share in full sections with lead
        let mut total_slots = 0usize;
        let mut rest_slots = 0usize;
        for &(a, b) in &fulls {
            let from = Q::bars(a as i64);
            let to = Q::bars(b as i64);
            let n_slots = (b - a) * 16;
            let mut on = vec![false; n_slots];
            let mut any = false;
            for e in &s.music.events {
                if e.part.as_deref() != Some("lead") || !matches!(e.what, What::Note { .. }) {
                    continue;
                }
                let end = e.at.plus(e.len).map_err(|e| e.0)?;
                if end <= from || e.at >= to {
                    continue;
                }
                any = true;
                let lo =
                    (((e.at.max(from).to_f64() - a as f64) * 16.0).floor() as usize).min(n_slots);
                let hi = (((end.min(to).to_f64() - a as f64) * 16.0).ceil() as usize).min(n_slots);
                for slot in &mut on[lo..hi] {
                    *slot = true;
                }
            }
            if any {
                total_slots += n_slots;
                rest_slots += on.iter().filter(|&&x| !x).count();
            }
        }
        if total_slots > 0 {
            let r = rest_slots as f64 / total_slots as f64;
            st.lead_rest_sum += r;
            if r < st.lead_rest_min {
                st.lead_rest_min = r;
            }
        }
    }

    println!("\n=== SUMMARY trap {from}..={to} (total={total}, refused={refused}) ===");
    for st_name in STYLES {
        let Some(st) = by_style.get(st_name) else {
            continue;
        };
        let n = st.n.max(1);
        let f = st.full_sections.max(1);
        let top_hook_r = st.hook_rhythms.values().copied().max().unwrap_or(0);
        let top_bass_r = st.bass_rhythms.values().copied().max().unwrap_or(0);
        println!(
            "{st_name:<8} n={:>2} | c1={:.2} altHome={:>2}/{:>2} | hookShapes={:>2} peaks={:?} | maxSameRhy(hook={}/{},808={}/{}) | 808bends/song={:.1} 808pitches={:.1} range={}..{} b4turn={}/{} | hat4={}/{} hat8={}/{} kick4={}/{} kick8={}/{} | d2Hook={}/{} d2Drums={}/{} finRhy={}/{} | opt(finHeld={} finKeys={} brHeld={} opOth={}) | close(fade={},cut={}) | leadRest={:.2}(min {:.2}) odd16={}",
            st.n,
            st.chord1_bars as f64 / st.total_way_bars.max(1) as f64,
            st.alt_home_songs,
            st.n,
            st.hook_shapes.len(),
            st.peak_bars,
            top_hook_r,
            st.n,
            top_bass_r,
            st.n,
            st.bass_bends as f64 / n as f64,
            st.bass_distinct_pitches_sum as f64 / n as f64,
            st.bass_min_pitch,
            st.bass_max_pitch,
            st.bass_bar4_turns,
            st.n,
            st.hat_bar4_turns,
            f,
            st.hat_bar8_turns,
            f,
            st.kick_bar4_turns,
            f,
            st.kick_bar8_turns,
            f,
            st.drop2_diff_hook,
            st.n,
            st.drop2_diff_drums,
            st.n,
            st.finale_diff_from_drop2_rhythm,
            st.n,
            st.finale_has_held,
            st.finale_has_keys,
            st.bridge_has_held,
            st.open_has_other,
            st.close_fade,
            st.close_cut,
            st.lead_rest_sum / n as f64,
            st.lead_rest_min,
            st.odd_drum_hits_sum / f,
        );
    }
    if refused > 0 {
        return Err(format!("{refused} songs refused"));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = (|| -> Result<(), String> {
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--inspect" if i + 3 < args.len() => {
                    let from: u64 = args[i + 1].parse().map_err(|e| format!("{e}"))?;
                    let to: u64 = args[i + 2].parse().map_err(|e| format!("{e}"))?;
                    let per: usize = args[i + 3].parse().map_err(|e| format!("{e}"))?;
                    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
                    for n in from..=to {
                        let style = vau::style("trap", n).unwrap_or_else(|| "?".into());
                        let count = seen.entry(style.clone()).or_default();
                        if *count < per {
                            *count += 1;
                            inspect_song(n, &style)?;
                        }
                        if STYLES
                            .iter()
                            .all(|s| seen.get(*s).copied().unwrap_or(0) >= per)
                        {
                            break;
                        }
                    }
                    i += 4;
                }
                "--summary" if i + 2 < args.len() => {
                    let from: u64 = args[i + 1].parse().map_err(|e| format!("{e}"))?;
                    let to: u64 = args[i + 2].parse().map_err(|e| format!("{e}"))?;
                    summary(from, to)?;
                    i += 3;
                }
                other => return Err(format!("unknown arg: {other}")),
            }
        }
        Ok(())
    })();
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
