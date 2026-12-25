//! Throwaway inspection tool for dubstep songs: bar-by-bar sections, players,
//! notes, drums, drop gaps, wub/growl call-and-answer, bass evolution, builds,
//! melody contour, and endings.

use compose::vau::music::What;
use compose::vau::{self, Sound};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

#[derive(Default)]
struct StyleStats {
    songs: usize,
    ways: BTreeSet<String>,
    voices: BTreeSet<String>,
    calls: BTreeSet<String>,
    answers: BTreeSet<String>,
    forms: BTreeSet<String>,
    drops_after_nondrop: usize,
    gap_zero_players: usize,
    gap_one_quiet: usize,
    gap_broken: usize,
    gap_silent_beats_sum: f64,
    drops_total: usize,
    drop_lands_b1: usize,
    drop_wub_only_bars: usize,
    drop_growl_only_bars: usize,
    drop_both_wg_bars: usize,
    drop_neither_wg_bars: usize,
    drop_wg_step_overlap: usize,
    drop_wg_total_steps: usize,
    sub_drop_pats: BTreeSet<String>,
    drop_riff_uniq_sum: f64,
    drop_riff_count: usize,
    build_bar_hits: [f64; 4],
    build_bar_vels: [f64; 4],
    build_count: usize,
    melody_range_sum: f64,
    melody_rest_sum: f64,
    melody_peak_bar_hist: BTreeMap<usize, usize>,
    melody_count: usize,
    close_kinds: BTreeMap<String, usize>,
    drop2_vs_drop1_diff_drums: usize,
    drop2_vs_drop1_diff_cast: usize,
    drop2_pairs: usize,
    drops_mult8: usize,
    finale_hottest: usize,
    finale_lead_diff: usize,
    finale_tape_bars: usize,
    finale_tape_snare3: usize,
    wg_sub_clashes: usize,
    wg_sub_pairs: usize,
}

fn extract_phrase(page: &str, name: &str) -> String {
    let key_sp = format!("(phrase {name} ");
    let key_nl = format!("(phrase {name}\n");
    let start = page.find(&key_sp).or_else(|| page.find(&key_nl));
    let Some(start) = start else {
        return String::new();
    };
    let rest = &page[start..];
    let mut depth = 0i32;
    let mut end = rest.len();
    for (i, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_sections_text(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel) = page[pos..].find("(section ") {
        let start = pos + rel;
        let rest = &page[start..];
        let mut depth = 0i32;
        let mut end = rest.len();
        for (i, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push(rest[..end].split_whitespace().collect::<Vec<_>>().join(" "));
        pos = start + end;
    }
    out
}

fn midi_name(p: f32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let n = p.round() as i32;
    let pc = n.rem_euclid(12) as usize;
    let oct = n.div_euclid(12) - 1;
    format!("{}{}", NAMES[pc], oct)
}

fn step_of(at_in_bar: f64) -> usize {
    ((at_in_bar * 16.0).round() as isize).clamp(0, 15) as usize
}

fn bar_signature(beats: &[&vau::Beat], bar: usize, who: &str) -> String {
    let mut parts = Vec::new();
    for b in beats {
        if b.who != who {
            continue;
        }
        let s = step_of(b.at - bar as f64);
        match b.what {
            Sound::Note(p) => parts.push(format!("{s}:{}", p.round() as i32)),
            Sound::Kick => parts.push(format!("{s}:K")),
            Sound::Snare => parts.push(format!("{s}:S")),
            Sound::Drum => parts.push(format!("{s}:D")),
        }
    }
    parts.join(",")
}

fn inspect_range(start: u64, end: u64, detail_per_style: usize) -> Result<(), String> {
    let mut stats: BTreeMap<String, StyleStats> = BTreeMap::new();
    let mut printed_per_style: BTreeMap<String, usize> = BTreeMap::new();
    let mut refused = Vec::new();

    for n in start..=end {
        let piece = match vau::piece("dubstep", n) {
            Ok(p) => p,
            Err(e) => {
                refused.push((n, e));
                continue;
            }
        };
        let style = vau::style("dubstep", n).unwrap_or_else(|| "unknown".into());
        let song = vau::song("page", &piece.page, vau::shelf)
            .map_err(|e| format!("dubstep {n} song: {e}"))?;

        let st = stats.entry(style.clone()).or_default();
        st.songs += 1;
        st.ways.insert(extract_phrase(&piece.page, "way"));
        st.voices.insert(extract_phrase(&piece.page, "voice"));
        st.calls.insert(extract_phrase(&piece.page, "call"));
        st.answers.insert(extract_phrase(&piece.page, "answer"));

        let mut secs: Vec<(usize, usize, String, f32)> = Vec::new();
        for e in &song.music.events {
            if let What::Section { role, heat } = &e.what {
                let a = e.at.to_f64().round() as usize;
                let b = (e.at.to_f64() + e.len.to_f64()).round() as usize;
                secs.push((a, b, role.to_string(), *heat));
            }
        }
        let form_sig: String = secs
            .iter()
            .map(|(a, b, r, _)| format!("{r}({})", b - a))
            .collect::<Vec<_>>()
            .join("-");
        st.forms.insert(form_sig.clone());

        let total_bars = secs.last().map_or(0, |s| s.1);
        let dur = total_bars as f64 * 4.0 * 60.0 / f64::from(song.bpm);

        // Index beats by integer bar
        let mut by_bar: Vec<Vec<&vau::Beat>> = vec![Vec::new(); total_bars.max(1)];
        for b in &piece.beats {
            let idx = b.at.floor().max(0.0) as usize;
            if idx < by_bar.len() {
                by_bar[idx].push(b);
            }
        }

        // Index sweeps by bar
        let mut sweeps_by_bar: Vec<Vec<(f64, bool)>> = vec![Vec::new(); total_bars.max(1)];
        let mut hushes: Vec<(f64, f64)> = Vec::new();
        for e in &song.music.events {
            match e.what {
                What::Sweep { up, .. } => {
                    let a = e.at.to_f64();
                    let b = a + e.len.to_f64();
                    let ba = a.floor().max(0.0) as usize;
                    let bb = (b - 1e-6).floor().max(0.0) as usize;
                    for bar in ba..=bb.min(sweeps_by_bar.len().saturating_sub(1)) {
                        sweeps_by_bar[bar].push((a, up));
                    }
                }
                What::Hush => {
                    let a = e.at.to_f64();
                    hushes.push((a, a + e.len.to_f64()));
                }
                _ => {}
            }
        }

        // Analyze pre-drop gaps using ACTUAL sounding events (beats + notes + sweeps + hushes)
        let is_hushed = |t: f64| hushes.iter().any(|(a, b)| *a <= t + 1e-6 && t < *b - 1e-6);

        let mut full_secs: Vec<(usize, usize)> = Vec::new();
        for (idx, &(a, b, ref role, _)) in secs.iter().enumerate() {
            if role == "full" {
                full_secs.push((a, b));
                st.drops_total += 1;
                if (b - a) % 8 == 0 {
                    st.drops_mult8 += 1;
                }
                // Check bar `a` beat 1 landing (within first sixteenth of bar `a`)
                let b1_beats = by_bar.get(a).map_or(&[][..], Vec::as_slice);
                let has_kick = b1_beats
                    .iter()
                    .any(|x| x.who == "drums" && x.what == Sound::Kick && (x.at - a as f64) < 0.07);
                let has_sub = b1_beats
                    .iter()
                    .any(|x| x.who == "sub" && (x.at - a as f64) < 0.07);
                let has_bass = b1_beats
                    .iter()
                    .any(|x| (x.who == "wub" || x.who == "growl") && (x.at - a as f64) < 0.07);
                if has_kick && has_sub && has_bass {
                    st.drop_lands_b1 += 1;
                }

                // Wub/growl bar stats & riff evolution inside this drop
                let mut two_bar_sigs: BTreeSet<String> = BTreeSet::new();
                for bar in a..b {
                    let bs = by_bar.get(bar).map_or(&[][..], Vec::as_slice);
                    let w = bs.iter().any(|x| x.who == "wub");
                    let g = bs.iter().any(|x| x.who == "growl");
                    let w_steps: BTreeSet<usize> = bs
                        .iter()
                        .filter(|x| x.who == "wub")
                        .map(|x| step_of(x.at - bar as f64))
                        .collect();
                    let g_steps: BTreeSet<usize> = bs
                        .iter()
                        .filter(|x| x.who == "growl")
                        .map(|x| step_of(x.at - bar as f64))
                        .collect();
                    st.drop_wg_step_overlap += w_steps.intersection(&g_steps).count();
                    st.drop_wg_total_steps += w_steps.union(&g_steps).count();
                    // Check semitone clashes between wub/growl and sounding sub in this bar
                    let sub_pcs: Vec<i32> = bs
                        .iter()
                        .filter_map(|x| {
                            if x.who == "sub" {
                                if let Sound::Note(p) = x.what {
                                    return Some((p.round() as i32).rem_euclid(12));
                                }
                            }
                            None
                        })
                        .collect();
                    if let Some(&sp) = sub_pcs.first() {
                        for x in bs {
                            if x.who == "wub" || x.who == "growl" {
                                if let Sound::Note(p) = x.what {
                                    let d = ((p.round() as i32) - sp).rem_euclid(12);
                                    st.wg_sub_pairs += 1;
                                    if d == 1 || d == 11 {
                                        st.wg_sub_clashes += 1;
                                    }
                                }
                            }
                        }
                    }
                    match (w, g) {
                        (true, false) => st.drop_wub_only_bars += 1,
                        (false, true) => st.drop_growl_only_bars += 1,
                        (true, true) => st.drop_both_wg_bars += 1,
                        (false, false) => st.drop_neither_wg_bars += 1,
                    }
                    if (bar - a) % 2 == 0 && bar + 1 < b {
                        let b0 = by_bar.get(bar).map_or(&[][..], Vec::as_slice);
                        let b1 = by_bar.get(bar + 1).map_or(&[][..], Vec::as_slice);
                        let sig = format!(
                            "W[{}|{}]G[{}|{}]",
                            bar_signature(b0, bar, "wub"),
                            bar_signature(b1, bar + 1, "wub"),
                            bar_signature(b0, bar, "growl"),
                            bar_signature(b1, bar + 1, "growl"),
                        );
                        two_bar_sigs.insert(sig);
                    }
                }
                if !two_bar_sigs.is_empty() {
                    st.drop_riff_uniq_sum += two_bar_sigs.len() as f64;
                    st.drop_riff_count += 1;
                }

                // Pre-drop gap check if preceded by non-full section
                if idx > 0 && secs[idx - 1].2 != "full" {
                    st.drops_after_nondrop += 1;
                    let drop_at = a as f64;
                    let gap_from = (drop_at - 0.5).max(secs[idx - 1].0 as f64);
                    // Count trailing silent beats (0 drums/sub/wub/growl) in last 1 bar
                    let mut trailing_quiet_beats = 0.0;
                    for q in 0..4 {
                        let bt_from = drop_at - 0.25 * (q + 1) as f64;
                        let bt_to = drop_at - 0.25 * q as f64;
                        if bt_from < secs[idx - 1].0 as f64 - 1e-6 {
                            break;
                        }
                        let mut active_loud = false;
                        if !is_hushed(bt_from + 0.01) {
                            for b_ev in &piece.beats {
                                if b_ev.at >= bt_from - 1e-6
                                    && b_ev.at < bt_to - 1e-6
                                    && matches!(
                                        b_ev.who.as_str(),
                                        "drums" | "sub" | "wub" | "growl" | "tape"
                                    )
                                {
                                    active_loud = true;
                                    break;
                                }
                            }
                        }
                        if !active_loud {
                            trailing_quiet_beats += 1.0;
                        } else {
                            break;
                        }
                    }
                    st.gap_silent_beats_sum += trailing_quiet_beats;

                    // Active players in last 0.5 bar from song events (respecting Hush)
                    if is_hushed(gap_from + 0.01) && is_hushed(drop_at - 0.01) {
                        st.gap_zero_players += 1;
                    } else {
                        let mut active: BTreeSet<&str> = BTreeSet::new();
                        for ev in &song.music.events {
                            let Some(part) = ev.part.as_deref() else {
                                continue;
                            };
                            if !matches!(
                                ev.what,
                                What::Note { .. }
                                    | What::Hit { .. }
                                    | What::Read(_)
                                    | What::Sweep { .. }
                            ) {
                                continue;
                            }
                            let ea = ev.at.to_f64();
                            let eb = ea + ev.len.to_f64();
                            if ea < drop_at - 1e-6 && eb > gap_from + 1e-6 {
                                active.insert(part);
                            }
                        }
                        let loud = active
                            .iter()
                            .any(|p| matches!(*p, "drums" | "sub" | "wub" | "growl" | "tape"));
                        if active.is_empty() {
                            st.gap_zero_players += 1;
                        } else if active.len() == 1 && !loud {
                            st.gap_one_quiet += 1;
                        } else {
                            st.gap_broken += 1;
                        }
                    }
                }
            }

            // Build-up bar-by-bar density & velocity
            if role == "rise" && b - a >= 4 {
                st.build_count += 1;
                for k in 0..4 {
                    let bar = a + k;
                    let cnt = by_bar.get(bar).map_or(0, Vec::len);
                    st.build_bar_hits[k] += cnt as f64;
                    let mut vsum = 0.0;
                    let mut vcnt = 0usize;
                    for ev in &song.music.events {
                        let ea = ev.at.to_f64();
                        if ea >= bar as f64 - 1e-6 && ea < (bar + 1) as f64 - 1e-6 {
                            match ev.what {
                                What::Note { vel, .. } | What::Hit { vel, .. } => {
                                    vsum += f64::from(vel);
                                    vcnt += 1;
                                }
                                _ => {}
                            }
                        }
                    }
                    if vcnt > 0 {
                        st.build_bar_vels[k] += vsum / vcnt as f64;
                    }
                }
            }
        }

        // Drop-1 vs Drop-2 comparison & sub drop-1 rhythm uniqueness
        if let Some(&(a1, b1)) = full_secs.first() {
            let mut sub_sig = Vec::new();
            for bar in a1..(a1 + 8).min(b1) {
                let bs = by_bar.get(bar).map_or(&[][..], Vec::as_slice);
                let steps: Vec<String> = bs
                    .iter()
                    .filter(|x| x.who == "sub")
                    .map(|x| step_of(x.at - bar as f64).to_string())
                    .collect();
                sub_sig.push(steps.join(","));
            }
            st.sub_drop_pats.insert(sub_sig.join("|"));
        }
        if full_secs.len() >= 2 {
            st.drop2_pairs += 1;
            let (a1, b1) = full_secs[0];
            let (a2, b2) = full_secs[1];
            let cast = |a: usize, b: usize| -> BTreeSet<String> {
                let mut c = BTreeSet::new();
                for bar in a..b {
                    if let Some(bs) = by_bar.get(bar) {
                        for x in bs {
                            c.insert(x.who.clone());
                        }
                    }
                }
                c
            };
            if cast(a1, b1) != cast(a2, b2) {
                st.drop2_vs_drop1_diff_cast += 1;
            }
            let d1 = bar_signature(by_bar.get(a1).map_or(&[][..], Vec::as_slice), a1, "drums");
            let d2 = bar_signature(by_bar.get(a2).map_or(&[][..], Vec::as_slice), a2, "drums");
            if d1 != d2 {
                st.drop2_vs_drop1_diff_drums += 1;
            }
        }
        // Finale heat rank, finale lead != drop-2 lead, and tape snare-on-3 check
        let full_heats: Vec<f32> = secs.iter().filter(|s| s.2 == "full").map(|s| s.3).collect();
        if full_heats.len() >= 3 {
            let fin_h = *full_heats.last().unwrap();
            if full_heats[..full_heats.len() - 1]
                .iter()
                .all(|&h| fin_h > h)
            {
                st.finale_hottest += 1;
            }
        }
        if full_secs.len() >= 3 {
            let (a2, b2) = full_secs[1];
            let (af, bf) = *full_secs.last().unwrap();
            let lead_sig = |a: usize, b: usize| -> String {
                (a..(a + 8).min(b))
                    .map(|bar| {
                        bar_signature(by_bar.get(bar).map_or(&[][..], Vec::as_slice), bar, "lead")
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            };
            if lead_sig(a2, b2) != lead_sig(af, bf) {
                st.finale_lead_diff += 1;
            }
            let has_tape = (af..bf).any(|bar| {
                by_bar
                    .get(bar)
                    .is_some_and(|bs| bs.iter().any(|x| x.who == "tape"))
            });
            if has_tape {
                for bar in af..bf {
                    st.finale_tape_bars += 1;
                    let has_s3 = by_bar.get(bar).is_some_and(|bs| {
                        bs.iter().any(|x| {
                            x.what == Sound::Snare
                                && (step_of(x.at - bar as f64) as isize - 8).abs() <= 2
                        })
                    });
                    if has_s3 {
                        st.finale_tape_snare3 += 1;
                    }
                }
            }
        }

        // Melody (`lead`) analysis from first 8-bar full or open statement of voice
        let voice_notes: Vec<(f64, f64, f32)> = song
            .music
            .events
            .iter()
            .filter_map(|e| {
                if e.part.as_deref() == Some("lead") {
                    if let What::Note { pitch, .. } = e.what {
                        return Some((e.at.to_f64(), e.len.to_f64(), pitch));
                    }
                }
                None
            })
            .collect();
        if let Some((a, b)) = full_secs
            .get(1)
            .copied()
            .or_else(|| full_secs.first().copied())
        {
            let span_end = (a + 8).min(b) as f64;
            let mut seg: Vec<(f64, f64, f32)> = voice_notes
                .iter()
                .copied()
                .filter(|(t, _, _)| *t >= a as f64 - 1e-6 && *t < span_end - 1e-6)
                .collect();
            if seg.len() >= 4 {
                seg.sort_by(|x, y| x.0.total_cmp(&y.0));
                let lo = seg.iter().map(|x| x.2).fold(f32::INFINITY, f32::min);
                let hi = seg.iter().map(|x| x.2).fold(f32::NEG_INFINITY, f32::max);
                let peak_t = seg
                    .iter()
                    .max_by(|x, y| x.2.total_cmp(&y.2))
                    .map_or(a as f64, |x| x.0);
                let peak_bar = ((peak_t - a as f64).floor() as usize).min(7) + 1;
                let sounded: f64 = seg.iter().map(|x| x.1).sum();
                let span_len = (span_end - a as f64).max(1.0);
                st.melody_range_sum += f64::from(hi - lo);
                st.melody_rest_sum += (1.0 - sounded / span_len).clamp(0.0, 1.0);
                *st.melody_peak_bar_hist.entry(peak_bar).or_default() += 1;
                st.melody_count += 1;
            }
        }

        // Ending stats
        if let Some(&(a, b, ref role, heat)) = secs.last() {
            let last_bar_who: BTreeSet<&str> = by_bar
                .get(b.saturating_sub(1))
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|x| x.who.as_str())
                .collect();
            let has_hush = hushes
                .iter()
                .any(|(ha, hb)| *ha >= a as f64 - 1e-6 && *hb <= b as f64 + 1e-6);
            let label = if has_hush {
                format!("{role}/cut(hush)")
            } else if heat > 0.6 {
                format!("{role}/loud")
            } else if last_bar_who.len() <= 1 {
                format!("{role}/sparse")
            } else {
                format!("{role}/fade({})", last_bar_who.len())
            };
            *st.close_kinds.entry(label).or_default() += 1;
        }

        // Detailed bar-by-bar printout for up to `detail_per_style` songs per style
        let count_printed = printed_per_style.entry(style.clone()).or_default();
        if *count_printed < detail_per_style {
            *count_printed += 1;
            println!("\n========================================================================");
            println!(
                "SONG {n} [{style}] \"{}\" bpm={} key={}/{:?} bars={total_bars} ({dur:.1}s) form={form_sig}",
                piece.name, song.bpm, song.key, song.mode
            );
            println!("  way:    {}", extract_phrase(&piece.page, "way"));
            println!("  other:  {}", extract_phrase(&piece.page, "other-way"));
            println!("  call:   {}", extract_phrase(&piece.page, "call"));
            println!("  answer: {}", extract_phrase(&piece.page, "answer"));
            println!("  voice:  {}", extract_phrase(&piece.page, "voice"));

            let sec_texts = extract_sections_text(&piece.page);
            for (sidx, &(a, b, ref role, heat)) in secs.iter().enumerate() {
                let mut who_set: BTreeSet<&str> = BTreeSet::new();
                for bar in a..b {
                    if let Some(bs) = by_bar.get(bar) {
                        for x in bs {
                            who_set.insert(x.who.as_str());
                        }
                    }
                    if !sweeps_by_bar.get(bar).map_or(true, Vec::is_empty) {
                        who_set.insert("wind");
                    }
                }
                println!(
                    "\n  -- S{:02} {role:<5} bars {:02}..{:02} ({} bars) heat={heat:.2} active=[{}] --",
                    sidx + 1,
                    a + 1,
                    b,
                    b - a,
                    who_set.into_iter().collect::<Vec<_>>().join(",")
                );
                if let Some(txt) = sec_texts.get(sidx) {
                    println!("     src: {txt}");
                }
                for bar in a..b {
                    let bs = by_bar.get(bar).map_or(&[][..], Vec::as_slice);
                    let mut ks = Vec::new();
                    let mut ss = Vec::new();
                    let mut dcnt = 0usize;
                    let mut per_p: BTreeMap<&str, Vec<String>> = BTreeMap::new();
                    for x in bs {
                        let stp = step_of(x.at - bar as f64);
                        if x.who == "drums" {
                            match x.what {
                                Sound::Kick => ks.push(format!("{stp}")),
                                Sound::Snare => ss.push(format!("{stp}")),
                                Sound::Drum => dcnt += 1,
                                Sound::Note(p) => per_p
                                    .entry("drums")
                                    .or_default()
                                    .push(format!("{stp}:{}", midi_name(p))),
                            }
                        } else {
                            let tok = match x.what {
                                Sound::Note(p) => format!("{stp}:{}", midi_name(p)),
                                Sound::Kick => format!("{stp}:K"),
                                Sound::Snare => format!("{stp}:S"),
                                Sound::Drum => format!("{stp}:D"),
                            };
                            per_p.entry(x.who.as_str()).or_default().push(tok);
                        }
                    }
                    let mut cols = Vec::new();
                    if !ks.is_empty() || !ss.is_empty() || dcnt > 0 {
                        cols.push(format!(
                            "drm[K:{} S:{} +{}]",
                            ks.join(","),
                            ss.join(","),
                            dcnt
                        ));
                    }
                    for p in ["tape", "sub", "wub", "growl", "lead", "held", "keys"] {
                        if let Some(v) = per_p.get(p) {
                            let s = if v.len() > 10 {
                                format!("{}..({})", v[..8].join(" "), v.len())
                            } else {
                                v.join(" ")
                            };
                            cols.push(format!("{p}[{s}]"));
                        }
                    }
                    if let Some(sw) = sweeps_by_bar.get(bar) {
                        if !sw.is_empty() {
                            let dir = if sw[0].1 { "up" } else { "dn" };
                            cols.push(format!("wind[{dir}]"));
                        }
                    }
                    let bar_hush = hushes
                        .iter()
                        .any(|(ha, hb)| *ha < (bar + 1) as f64 - 1e-6 && *hb > bar as f64 + 1e-6);
                    if bar_hush {
                        cols.push("HUSH".into());
                    }
                    if cols.is_empty() {
                        cols.push("<SILENT>".into());
                    }
                    println!(
                        "     b{:02}(+{:02}): {}",
                        bar + 1,
                        bar - a + 1,
                        cols.join(" | ")
                    );
                }
            }
        }
    }

    println!("\n########################################################################");
    println!(
        "SUMMARY {start}..={end} (total={}, refused={})",
        end - start + 1,
        refused.len()
    );
    for (n, e) in &refused {
        println!("  REFUSED {n}: {e}");
    }
    for (style, st) in &stats {
        let wg_tot = (st.drop_wub_only_bars
            + st.drop_growl_only_bars
            + st.drop_both_wg_bars
            + st.drop_neither_wg_bars)
            .max(1) as f64;
        let avg_gap_beats = if st.drops_after_nondrop > 0 {
            st.gap_silent_beats_sum / st.drops_after_nondrop as f64
        } else {
            0.0
        };
        let avg_riff_uniq = if st.drop_riff_count > 0 {
            st.drop_riff_uniq_sum / st.drop_riff_count as f64
        } else {
            0.0
        };
        let bc = st.build_count.max(1) as f64;
        let mc = st.melody_count.max(1) as f64;
        println!("\n  [{style}] n={}", st.songs);
        println!(
            "    uniq: ways={} voices={} calls={} answers={} forms={} sub_rhy={}",
            st.ways.len(),
            st.voices.len(),
            st.calls.len(),
            st.answers.len(),
            st.forms.len(),
            st.sub_drop_pats.len(),
        );
        println!(
            "    pre-drop gaps ({}): zero_players={} one_quiet={} BROKEN={} avg_quiet_beats={:.2}",
            st.drops_after_nondrop,
            st.gap_zero_players,
            st.gap_one_quiet,
            st.gap_broken,
            avg_gap_beats
        );
        println!(
            "    drop b1 landing: {}/{} ({:.0}%)",
            st.drop_lands_b1,
            st.drops_total,
            100.0 * st.drop_lands_b1 as f64 / st.drops_total.max(1) as f64
        );
        println!(
            "    wub/growl drop bars: wub_only={:.0}% growl_only={:.0}% both={:.0}% neither={:.0}% | step_overlap={:.1}% | avg_uniq_2bar_patterns_per_drop={:.2}",
            100.0 * st.drop_wub_only_bars as f64 / wg_tot,
            100.0 * st.drop_growl_only_bars as f64 / wg_tot,
            100.0 * st.drop_both_wg_bars as f64 / wg_tot,
            100.0 * st.drop_neither_wg_bars as f64 / wg_tot,
            100.0 * st.drop_wg_step_overlap as f64 / st.drop_wg_total_steps.max(1) as f64,
            avg_riff_uniq
        );
        println!(
            "    drop2 vs drop1 ({}): diff_cast={} diff_drums={}",
            st.drop2_pairs, st.drop2_vs_drop1_diff_cast, st.drop2_vs_drop1_diff_drums
        );
        println!(
            "    builds ({}): avg_hits=[{:.1}, {:.1}, {:.1}, {:.1}] avg_vel=[{:.2}, {:.2}, {:.2}, {:.2}]",
            st.build_count,
            st.build_bar_hits[0] / bc,
            st.build_bar_hits[1] / bc,
            st.build_bar_hits[2] / bc,
            st.build_bar_hits[3] / bc,
            st.build_bar_vels[0] / bc,
            st.build_bar_vels[1] / bc,
            st.build_bar_vels[2] / bc,
            st.build_bar_vels[3] / bc,
        );
        println!(
            "    melody ({}): avg_range={:.1}st avg_rest={:.0}% peak_bar_hist={:?}",
            st.melody_count,
            st.melody_range_sum / mc,
            100.0 * st.melody_rest_sum / mc,
            st.melody_peak_bar_hist
        );
        println!(
            "    breaker: mult8={}/{} fin_hot={}/{} fin_lead_diff={}/{} tape_snare3={}/{} wg_sub_clash={:.1}%",
            st.drops_mult8,
            st.drops_total,
            st.finale_hottest,
            st.songs,
            st.finale_lead_diff,
            st.songs,
            st.finale_tape_snare3,
            st.finale_tape_bars,
            100.0 * st.wg_sub_clashes as f64 / st.wg_sub_pairs.max(1) as f64,
        );
        println!("    endings: {:?}", st.close_kinds);
    }

    if !refused.is_empty() {
        return Err(format!(
            "{} songs refused in {start}..={end}",
            refused.len()
        ));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.as_slice() {
        [] => inspect_range(52000, 52059, 4).and_then(|()| inspect_range(52200, 52259, 0)),
        [a, b, d] => {
            let Ok(start) = a.parse::<u64>() else {
                eprintln!("bad start");
                return ExitCode::FAILURE;
            };
            let Ok(end) = b.parse::<u64>() else {
                eprintln!("bad end");
                return ExitCode::FAILURE;
            };
            let Ok(det) = d.parse::<usize>() else {
                eprintln!("bad detail");
                return ExitCode::FAILURE;
            };
            inspect_range(start, end, det)
        }
        _ => Err("usage: dubstep_inspect [START END DETAIL_PER_STYLE]".into()),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERR: {e}");
            ExitCode::FAILURE
        }
    }
}
