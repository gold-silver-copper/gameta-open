//! Development marks, 3-job hard-section audit, and structural laws for
//! dubstep & trap styles (genres-b). Pre-registered in
//! `~/code/notes/gameta-open/vau/better/genres-b.md` before results.

use super::apart::told_apart;
use crate::pattern::measure;
use crate::pattern::score::{Score, Wobble};
use crate::pattern::time::Q;
use crate::vau::books::{self, DUBSTEP_STYLES, TRAP_STYLES};
use crate::vau::eval::{Eval, Here, Names, World};
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{Song, play, song, tape};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use synth::instruments::node::{Drum, sung};

/// A page whose scenes are said again as they were: nothing is rewritten
/// between two of them.
fn dubstep_unrewritten(pg: &str) -> String {
    // (Nor does it go from scene to scene by seams, which are changes too.)
    // (But for a scene that rewrites something of its own as it goes, and has
    // it put back before it is said again: a build would go on for ever.)
    let resets = |l: &Node| l.to_string().ends_with(" as-written)");
    let still = |n: &Node| match n.list().filter(|_| n.head() == Some("song")) {
        Some(lines) => Node {
            at: n.at.clone(),
            form: Form::List(
                (lines.iter())
                    .filter(|l| {
                        l.head() != Some("seam") && (l.head() != Some("rewrite") || resets(l))
                    })
                    .cloned()
                    .collect(),
            ),
        },
        None => n.clone(),
    };
    let trees: Vec<Node> = read("page", pg).unwrap().iter().map(still).collect();
    page(&trees)
}

fn tick(t: Q) -> i64 {
    (t.to_f64() * 16.0).round() as i64
}

fn duration_secs(s: &Song) -> f64 {
    s.music.len.0.to_f64() * 4.0 * 60.0 / f64::from(s.bpm)
}

/// Blinded 29-feature vector (rhythm 7, harmony 16, form 6) — identical family to worlds_b.
fn features(s: &Song) -> Vec<f64> {
    let m = &s.music;
    let bars = m.len.0.to_f64().max(1.0);
    let mut kick = BTreeSet::new();
    let mut snare = BTreeSet::new();
    let mut all = BTreeSet::new();
    for e in &m.events {
        match &e.what {
            What::Hit { drum, .. } => {
                let t = tick(e.at);
                all.insert(t);
                if *drum == Drum::Kick {
                    kick.insert(t);
                }
                if matches!(drum, Drum::Snare | Drum::Clap) {
                    snare.insert(t);
                }
            }
            What::Read(_) => {
                let mut one = crate::vau::music::Music::rest(m.len.0);
                one.events.push(e.clone());
                let mark = |d: &[Drum], dst: &mut BTreeSet<i64>| {
                    if let Ok(pat) = tape::struck(d, &one) {
                        for (i, c) in pat.chars().filter(|c| *c != '|').enumerate() {
                            if c != '-' && c != '.' {
                                dst.insert(i as i64);
                            }
                        }
                    }
                };
                mark(&[Drum::Kick], &mut kick);
                mark(&[Drum::Snare, Drum::Clap], &mut snare);
                mark(
                    &[
                        Drum::Kick,
                        Drum::Snare,
                        Drum::Clap,
                        Drum::Hat,
                        Drum::OpenHat,
                        Drum::Ride,
                        Drum::Crash,
                        Drum::China,
                    ],
                    &mut all,
                );
            }
            _ => {}
        }
    }
    let at = |i: &&i64, step: i64| i.rem_euclid(16) == step;
    let on3 = snare.iter().filter(|i| at(i, 8)).count() as f64;
    let on24 = snare.iter().filter(|i| at(i, 4) || at(i, 12)).count() as f64;
    let odd = all.iter().filter(|i| *i % 2 == 1).count() as f64;
    let mut out = vec![
        kick.len() as f64 / bars,
        snare.len() as f64 / bars,
        all.len() as f64 / bars,
        on3 / (on3 + on24 + 1.0),
        odd / (all.len() as f64 + 1.0),
    ];
    let mut parts: BTreeMap<String, Vec<(Q, Q, f32)>> = BTreeMap::new();
    for e in &m.events {
        if let What::Note { pitch, .. } = e.what {
            let who = e.part.as_deref().unwrap_or("").to_owned();
            parts.entry(who).or_default().push((e.at, e.len, pitch));
        }
    }
    let notes: Vec<(Q, Q, f32)> = parts.values().flatten().copied().collect();
    let n = notes.len().max(1) as f64;
    out.push(notes.len() as f64 / bars);
    let mut lens: Vec<f64> = notes.iter().map(|x| x.1.to_f64()).collect();
    lens.sort_by(f64::total_cmp);
    out.push(lens.get(lens.len() / 2).copied().unwrap_or(0.0));
    let mut classes = [0.0; 12];
    for x in &notes {
        let pc = (x.2.round() as i64 - i64::from(s.key)).rem_euclid(12);
        classes[pc as usize] += 1.0 / n;
    }
    out.extend(classes);
    out.push(notes.iter().filter(|x| x.2 < 48.0).count() as f64 / n);
    let mut at_once: BTreeMap<i64, Vec<f32>> = BTreeMap::new();
    for x in &notes {
        at_once.entry(tick(x.0)).or_default().push(x.2);
    }
    let chords: Vec<&Vec<f32>> = at_once.values().filter(|p| p.len() > 1).collect();
    let thirds = chords.iter().filter(|p| {
        p.iter().any(|a| {
            p.iter().any(|b| {
                let ic = ((a - b).abs().round() as i64) % 12;
                matches!(ic, 3 | 4 | 8 | 9)
            })
        })
    });
    out.push(thirds.count() as f64 / (chords.len() as f64 + 1.0));
    let mean =
        |v: &Vec<(Q, Q, f32)>| v.iter().map(|x| f64::from(x.2)).sum::<f64>() / v.len() as f64;
    let top = (parts.values().filter(|v| v.len() >= 16)).max_by(|a, b| mean(a).total_cmp(&mean(b)));
    let (steps, leaps) = top.map_or((0.0, 0.0), |v| {
        let mut v = v.clone();
        v.sort_by_key(|x| tick(x.0));
        let d: Vec<f32> = v.windows(2).map(|w| (w[1].2 - w[0].2).abs()).collect();
        let k = d.len().max(1) as f64;
        (
            d.iter().filter(|x| **x <= 2.0).count() as f64 / k,
            d.iter().filter(|x| **x > 7.0).count() as f64 / k,
        )
    });
    out.push(steps);
    out.push(leaps);
    let sections: Vec<(&str, f64)> = (m.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, .. } => Some((&**role, e.len.to_f64())),
            _ => None,
        })
        .collect();
    let share = |r: &str| {
        sections
            .iter()
            .filter(|x| x.0 == r)
            .map(|x| x.1)
            .sum::<f64>()
            / bars
    };
    let mut roles: Vec<&str> = sections.iter().map(|x| x.0).collect();
    roles.sort_unstable();
    roles.dedup();
    let first_full = (sections.iter())
        .position(|x| x.0 == "full")
        .map_or(1.0, |k| k as f64 / sections.len().max(1) as f64);
    out.extend([
        sections.len() as f64,
        share("full"),
        share("still") + share("quiet"),
        roles.len() as f64,
        first_full,
        s.meter.to_f64(),
    ]);
    out
}

/// Evaluate the named main tune (`voice` or `hook`) in isolation and test Q1 singability.
fn main_tune_singable(pg: &str, tune_name: &str) -> bool {
    let Some(start) = pg.find("(song ") else {
        return false;
    };
    let Some(key_i) = pg[start..].find("(key ") else {
        return false;
    };
    let Some(key_end) = pg[start + key_i..].find(')') else {
        return false;
    };
    let key = &pg[start + key_i..start + key_i + key_end + 1];
    let text = format!(
        "{}\n(song t (bpm 120) {key} (players (lead cello)) (section 16 full (lead {tune_name})))",
        &pg[..start]
    );
    let Ok(s) = song("t", &text, books::shelf) else {
        return false;
    };
    let mut top: BTreeMap<i64, (Q, Q, f32)> = BTreeMap::new();
    for e in &s.music.events {
        if let What::Note { pitch, .. } = e.what {
            let x = top.entry(tick(e.at)).or_insert((e.at, e.len, pitch));
            if pitch > x.2 {
                *x = (e.at, e.len, pitch);
            }
        }
    }
    let t: Vec<(Q, Q, f32)> = top.into_values().collect();
    if t.len() < 8 {
        return false;
    }
    super::sung::singable(&t, s.key, s.mode).is_ok()
}

/// Hard-section job signature from `Song` events: active cast + drum density bucket +
/// foreground highest pitched player + bass onset count bucket.
fn hard_section_jobs(s: &Song) -> Vec<DubstepJob> {
    dubstep_jobs_in(s, &dubstep_hard_spans(s, false))
}

/// Its voices in the middle, that call and answer.
const DUBSTEP_BASSES: [&str; 4] = ["wub", "growl", "snarl", "bark"];

/// What one hard stretch of a song does.
type DubstepJob = (Vec<String>, Option<String>, usize, usize);

/// The hard sections of a song; or its drops, those that follow each other
/// one drop.
fn dubstep_hard_spans(s: &Song, drops: bool) -> Vec<(Q, Q)> {
    let mut all: Vec<(Q, Q)> = Vec::new();
    for sec in &s.music.events {
        if !matches!(&sec.what, What::Section { role, .. } if &**role == "full") {
            continue;
        }
        let to = sec.at.plus(sec.len).unwrap();
        match all.last_mut() {
            Some(last) if drops && last.1 == sec.at => last.1 = to,
            _ => all.push((sec.at, to)),
        }
    }
    all
}

/// Of drops: the first has no tune, one before the last brings it, the last
/// has it, and nobody plays in another who is missing there.
fn dubstep_drops_pay_off(jobs: &[DubstepJob]) -> bool {
    let sings = |j: &DubstepJob| j.0.iter().any(|p| p == "lead");
    let [first, middle @ .., last] = jobs else {
        return false;
    };
    !sings(first)
        && middle.iter().any(sings)
        && sings(last)
        && last.0.len() > first.0.len()
        && middle.iter().all(|m| m.0.len() <= last.0.len())
}

fn dubstep_jobs_in(s: &Song, spans: &[(Q, Q)]) -> Vec<DubstepJob> {
    let mut jobs = Vec::new();
    for &(from, to) in spans {
        let bars = to.minus(from).unwrap().to_f64().max(1.0);
        let mut active: BTreeSet<String> = BTreeSet::new();
        let mut pitched_sum: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        let mut drum_hits = 0usize;
        let mut bass_hits = 0usize;
        for e in &s.music.events {
            let Some(part) = e.part.as_deref() else {
                continue;
            };
            if e.at < from || e.at >= to {
                continue;
            }
            match e.what {
                What::Note { pitch, .. } => {
                    active.insert(part.to_owned());
                    let entry = pitched_sum.entry(part.to_owned()).or_default();
                    entry.0 += f64::from(pitch);
                    entry.1 += 1;
                    if matches!(part, "sub" | "low808") || DUBSTEP_BASSES.contains(&part) {
                        bass_hits += 1;
                    }
                }
                What::Hit { .. } | What::Read(_) => {
                    active.insert(part.to_owned());
                    drum_hits += 1;
                }
                _ => {}
            }
        }
        let fg = pitched_sum
            .into_iter()
            .filter(|(_, (_, c))| *c >= 4)
            .max_by(|a, b| (a.1.0 / a.1.1 as f64).total_cmp(&(b.1.0 / b.1.1 as f64)))
            .map(|(k, _)| k);
        let drum_bucket = ((drum_hits as f64 / bars) / 4.0).round() as usize;
        let bass_bucket = ((bass_hits as f64 / bars) / 2.0).round() as usize;
        jobs.push((active.into_iter().collect(), fg, drum_bucket, bass_bucket));
    }
    jobs
}

/// True if a song has at least 3 `full` sections with 3 pairwise distinct jobs
/// AND payoff arc order (drop 1 missing `lead`, drop 2 bringing `lead`, and
/// last drop having strictly more players than drop 1 or uniting `lead` with the fuller band).
fn has_three_different_jobs_and_arc(s: &Song) -> (bool, bool) {
    three_different_jobs_and_arc(&hard_section_jobs(s))
}

fn three_different_jobs_and_arc(jobs: &[DubstepJob]) -> (bool, bool) {
    let distinct = {
        let unique: BTreeSet<_> = jobs.iter().cloned().collect();
        unique.len() >= 3
    };
    let arc = if jobs.len() >= 3 {
        let first = &jobs[0].0;
        let second = &jobs[1].0;
        let last = &jobs[jobs.len() - 1].0;
        !first.iter().any(|p| p == "lead")
            && second.iter().any(|p| p == "lead")
            && last.iter().any(|p| p == "lead")
            && last.len() >= second.len()
            && last.len() > first.len()
    } else {
        false
    };
    (distinct, arc)
}

/// L2: check bass notes in BOTH raw `Song` AND compiled `Score` stay in 24..=60.
fn check_bass_floor(s: &Song, sc: &Score, bass_names: &[&str]) -> Result<(), String> {
    for e in &s.music.events {
        let Some(part) = e.part.as_deref() else {
            continue;
        };
        if !bass_names.contains(&part) {
            continue;
        }
        if let What::Note { pitch, .. } = e.what {
            // (A wobble that calls and answers is a voice in the middle.)
            let most = if DUBSTEP_BASSES.contains(&part) {
                72.0
            } else {
                60.0
            };
            if !(24.0..=most).contains(&pitch) {
                return Err(format!(
                    "song bass {part} pitch {pitch} outside 24..={most}"
                ));
            }
        }
    }
    for (name, part) in sc.parts() {
        let base = name.split(' ').next().unwrap_or(*name);
        if !bass_names.contains(&base) {
            continue;
        }
        for n in part.voice::<Wobble>().iter().flat_map(|w| &w.notes) {
            let p = n.v.pitch.get();
            if !(24..=72).contains(&p) {
                return Err(format!("score wobble {name} pitch {p} outside 24..=72"));
            }
        }
    }
    Ok(())
}

/// L1: check if song hires any preset from `sung::PRESETS`.
fn uses_sung_voice(pg: &str) -> bool {
    let voices: Vec<String> = sung::PRESETS
        .iter()
        .map(|p| p.name.replace(' ', "-"))
        .collect();
    // (The band, and nothing after it: a song need not have a section written
    // among its lines.)
    let Some(start) = pg.find("(players") else {
        return false;
    };
    let mut deep = 0;
    let end = pg[start..].find(|c| {
        deep += i32::from(c == '(') - i32::from(c == ')');
        deep == 0
    });
    let block = &pg[start..end.map_or(pg.len(), |e| start + e)];
    voices.iter().any(|v| block.contains(&format!(" {v}")))
}

/// How many beats a bass asks for in this seam, if one does.
fn dubstep_asked(seam: &str) -> Option<i64> {
    let rest = seam.split_once("(asks ")?.1;
    rest.split_whitespace().next()?.parse().ok()
}

/// How many beats a loop comes near for in this seam, if one does.
fn dubstep_near(seam: &str) -> Option<i64> {
    let rest = seam.split_once("(comes-near ")?.1;
    rest.split_whitespace().next()?.parse().ok()
}

/// A loop that is there before the drop it begins, `(comes-near 4 wub)`: nobody
/// but it and the tune is heard for as long; it goes on in the drop; and until
/// then it is far off, growing, or the drop would bring nothing.
fn dubstep_comes_near(s: &Song, line: Q, beats: i64) -> Result<(), String> {
    use crate::vau::music::Joint;
    let from = line
        .minus(Q::ratio::<1, 4>().times(beats).unwrap())
        .unwrap();
    let to = line.plus(Q::BAR).unwrap();
    let mut there = BTreeSet::new();
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut grows = false;
    for e in &s.music.events {
        let Some(who) = e.part.as_deref() else {
            continue;
        };
        let end = e.at.plus(e.len).unwrap();
        grows |= who == "wub" && e.what == What::Joins(Joint::Grown) && end == line;
        let near = e.at < line && end > from;
        match e.what {
            What::Note { vel, .. } if who == "wub" => {
                if near && e.at >= from {
                    before.push(vel);
                } else if e.at >= line && e.at < to {
                    after.push(vel);
                }
            }
            What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. } => {}
            _ => continue,
        }
        if near {
            there.insert(who);
        }
    }
    there.remove("lead");
    if there != BTreeSet::from(["wub"]) {
        return Err(format!("{there:?} come near at {line:?}"));
    }
    if after.is_empty() {
        return Err(format!("what comes near does not go on at {line:?}"));
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    if !grows || mean(&before) >= 0.9 * mean(&after) {
        return Err(format!(
            "no nearer in the drop at {line:?}: {before:?} {after:?}"
        ));
    }
    Ok(())
}

/// Whoever asks before a line is alone there, and does not begin after it.
fn dubstep_question(s: &Song, line: Q, beats: i64) -> Result<(), String> {
    let from = line
        .minus(Q::ratio::<1, 4>().times(beats).unwrap())
        .unwrap();
    let (mut asks, mut begins) = (BTreeSet::new(), BTreeSet::new());
    for e in &s.music.events {
        let Some(who) = e.part.as_deref() else {
            continue;
        };
        let note = matches!(e.what, What::Note { .. });
        if !note
            && !matches!(
                e.what,
                What::Hit { .. } | What::Read(_) | What::Sweep { .. }
            )
        {
            continue;
        }
        if e.at < line && e.at.plus(e.len).unwrap() > from {
            asks.insert(who);
        }
        let after = e.at.minus(line).unwrap();
        if note && after >= Q::ZERO && after < Q::ratio::<1, 32>() {
            begins.insert(who);
        }
    }
    asks.remove("lead");
    let one = asks.len() == 1 && asks.iter().all(|w| DUBSTEP_BASSES.contains(w));
    if !one || asks.iter().any(|w| begins.contains(w)) {
        return Err(format!("{asks:?} ask at {line:?}, and {begins:?} begin"));
    }
    Ok(())
}

/// L4: right before a drop that no drop comes before there is nobody, or one who is
/// quiet: for half a beat at the least, and never for a whole bar nobody at all. (A
/// beat of nothing hits, as a listener said; in more than one the hall rings on.)
/// But where the page itself says that one of the two basses asks before a drop,
/// `(asks 4 growl wub)`, nobody is heard for as long but that one, who is not the
/// one that begins.
fn dubstep_drop_gap_ok(s: &Song, page: &str) -> Result<(usize, usize), String> {
    let mut secs: Vec<(Q, Q, String)> = Vec::new();
    for e in &s.music.events {
        if let What::Section { role, .. } = &e.what {
            secs.push((e.at, e.at.plus(e.len).unwrap(), role.to_string()));
        }
    }
    let mut hushes: Vec<(Q, Q)> = Vec::new();
    for e in &s.music.events {
        if e.what == What::Hush {
            hushes.push((e.at, e.at.plus(e.len).unwrap()));
        }
    }
    let half_beat = Q::ratio::<1, 8>();
    let mut drops = 0usize;
    let mut with_gap = 0usize;
    let heard = |from: Q, to: Q| -> BTreeSet<&str> {
        (s.music.events.iter())
            .filter(|e| {
                matches!(
                    e.what,
                    What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. }
                )
            })
            .filter(|e| e.at < to && e.at.plus(e.len).unwrap() > from)
            .filter_map(|e| e.part.as_deref())
            .collect()
    };
    for (k, w) in secs.windows(2).enumerate() {
        let (prev_from, prev_to, prev_role) = &w[0];
        let (_, _, next_role) = &w[1];
        if next_role != "full" || prev_role == "full" {
            continue;
        }
        drops += 1;
        let gap_start = prev_to.minus(half_beat).unwrap().max(*prev_from);
        if hushes
            .iter()
            .any(|(a, b)| *a <= gap_start && *b >= *prev_to)
        {
            with_gap += 1;
            continue;
        }
        let seam = super::seams::seam_before(page, k + 1).unwrap_or_default();
        let bar = prev_to.minus(Q::BAR).unwrap().max(*prev_from);
        if heard(bar, *prev_to).is_empty() {
            return Err(format!("a bar of nothing before {prev_to:?}: {seam}"));
        }
        if let Some(beats) = dubstep_asked(&seam) {
            dubstep_question(s, *prev_to, beats).map_err(|e| format!("{e}: {seam}"))?;
            with_gap += 1;
            continue;
        }
        if let Some(beats) = dubstep_near(&seam) {
            dubstep_comes_near(s, *prev_to, beats).map_err(|e| format!("{e}: {seam}"))?;
            with_gap += 1;
            continue;
        }
        let active = heard(gap_start, *prev_to);
        let loud = active
            .iter()
            .any(|p| matches!(*p, "drums" | "sub" | "tape") || DUBSTEP_BASSES.contains(p));
        if active.len() <= 1 && !loud {
            with_gap += 1;
        } else {
            return Err(format!(
                "drop at {:?} after {prev_role} active in the last half beat: {active:?}",
                prev_to
            ));
        }
    }
    Ok((drops, with_gap))
}

/// L5: trap hook-rest conversation law (`lead` rests >= 20%, `low808` moves in rests,
/// `other`/`keys` fill rests, AND `lead` leaves at least one section so it can return!).
fn trap_conversation_stats(s: &Song) -> (f64, bool, bool, bool) {
    let mut full_spans: Vec<(Q, Q)> = Vec::new();
    let mut all_spans: Vec<(Q, Q)> = Vec::new();
    for e in &s.music.events {
        if let What::Section { role, .. } = &e.what {
            let sp = (e.at, e.at.plus(e.len).unwrap());
            all_spans.push(sp);
            if &**role == "full" {
                full_spans.push(sp);
            }
        }
    }
    let mut sections_without_lead = 0usize;
    for &(from, to) in &all_spans {
        let has_lead = s.music.events.iter().any(|e| {
            e.part.as_deref() == Some("lead")
                && matches!(e.what, What::Note { .. })
                && e.at >= from
                && e.at < to
        });
        if !has_lead {
            sections_without_lead += 1;
        }
    }

    let mut total_slots = 0usize;
    let mut rest_slots = 0usize;
    let mut bass_rest_pitches: BTreeSet<i32> = BTreeSet::new();
    let mut bass_rest_attacks = 0usize;
    let mut other_rest_notes = 0usize;

    for (from, to) in full_spans {
        let n_slots = ((to.minus(from).unwrap()).to_f64() * 16.0).round() as usize;
        if n_slots == 0 {
            continue;
        }
        let mut lead_on = vec![false; n_slots];
        let mut any_lead = false;
        for e in &s.music.events {
            if e.part.as_deref() != Some("lead") || !matches!(e.what, What::Note { .. }) {
                continue;
            }
            let end = e.at.plus(e.len).unwrap();
            if end <= from || e.at >= to {
                continue;
            }
            any_lead = true;
            let a = (((e.at.max(from).minus(from).unwrap()).to_f64() * 16.0).floor() as usize)
                .min(n_slots);
            let b =
                (((end.min(to).minus(from).unwrap()).to_f64() * 16.0).ceil() as usize).min(n_slots);
            for slot in &mut lead_on[a..b] {
                *slot = true;
            }
        }
        if !any_lead {
            continue;
        }
        total_slots += n_slots;
        rest_slots += lead_on.iter().filter(|&&on| !on).count();
        for e in &s.music.events {
            let Some(part) = e.part.as_deref() else {
                continue;
            };
            let What::Note { pitch, .. } = e.what else {
                continue;
            };
            if e.at < from || e.at >= to {
                continue;
            }
            let slot =
                (((e.at.minus(from).unwrap()).to_f64() * 16.0).floor() as usize).min(n_slots - 1);
            if !lead_on[slot] {
                if part == "low808" {
                    bass_rest_attacks += 1;
                    bass_rest_pitches.insert(pitch.round() as i32);
                } else if matches!(part, "other" | "keys") {
                    other_rest_notes += 1;
                }
            }
        }
    }
    let rest_share = if total_slots == 0 {
        0.0
    } else {
        rest_slots as f64 / total_slots as f64
    };
    let bass_moves = bass_rest_attacks >= 4 && bass_rest_pitches.len() >= 2;
    let other_fills = other_rest_notes >= 4;
    let hook_leaves = sections_without_lead >= 1;
    (rest_share, bass_moves, other_fills, hook_leaves)
}

/// The marks of the five styles, each asked of its own songs, and of songs
/// that are at fault.
fn dubstep_marks() -> String {
    let mut log = String::new();
    let mut rows: Vec<(usize, Vec<f64>)> = Vec::new();
    let (mut sing, mut sung, mut three, mut arc) = (0, 0, 0, 0);
    let (mut flat_jobs, mut shuffled_arcs, mut drops_gapped) = (0, 0, 0);
    for (idx, &(style, _)) in DUBSTEP_STYLES.iter().enumerate() {
        let (mut shortest, mut longest) = (f64::INFINITY, 0.0f64);
        for n in 500..560u64 {
            let pg =
                books::write_as("dubstep", style, n).unwrap_or_else(|e| panic!("{style} {n}: {e}"));
            let s = song("page", &pg, books::shelf).unwrap_or_else(|e| panic!("{style} {n}: {e}"));
            let (sc, said) = play::score(&s).unwrap();
            assert!(said.is_empty(), "dubstep/{style} {n}: {said:?}");
            check_bass_floor(&s, &sc, &["sub", "wub", "growl", "snarl", "bark"])
                .unwrap_or_else(|e| panic!("dubstep/{style} {n}: {e}"));
            let secs = duration_secs(&s);
            (shortest, longest) = (shortest.min(secs), longest.max(secs));
            if n >= 540 {
                continue;
            }
            rows.push((idx, features(&s)));
            sing += usize::from(main_tune_singable(&pg, "theme"));
            sung += usize::from(uses_sung_voice(&pg));
            let drops = dubstep_jobs_in(&s, &dubstep_hard_spans(&s, true));
            three += usize::from(has_three_different_jobs_and_arc(&s).0);
            arc += usize::from(dubstep_drops_pay_off(&drops));
            drops_gapped += dubstep_drop_gap_ok(&s, &pg)
                .unwrap_or_else(|e| panic!("dubstep/{style} {n}: {e}"))
                .1;
            if n >= 510 {
                continue;
            }
            // (Never rewritten, its drops all have one job.)
            let still = song("page", &dubstep_unrewritten(&pg), books::shelf).unwrap();
            flat_jobs += usize::from(has_three_different_jobs_and_arc(&still).0);
            // (In another order, few of them pay off.)
            let mut other: Vec<(u64, DubstepJob)> = (drops.into_iter().enumerate())
                .map(|(k, j)| (seed::mix(seed::mix(n, 0x70B5), k as u64), j))
                .collect();
            other.sort_by_key(|o| o.0);
            let other: Vec<DubstepJob> = other.into_iter().map(|o| o.1).collect();
            shuffled_arcs += usize::from(dubstep_drops_pay_off(&other));
        }
        assert!(
            shortest >= 95.0 && longest <= 215.0,
            "dubstep/{style}: {shortest:.0} to {longest:.0} s"
        );
        log += &format!("  {style:<10} {shortest:.0}..{longest:.0}s\n");
    }
    let (acc, each) = told_apart(&rows);
    // (The same songs, their names dealt out: they are not told apart.)
    let dealt: Vec<(usize, Vec<f64>)> = (rows.iter().enumerate())
        .map(|(k, r)| {
            let name = seed::mix(7, k as u64) as usize % DUBSTEP_STYLES.len();
            (name, r.1.clone())
        })
        .collect();
    let (control, _) = told_apart(&dealt);
    log += &format!(
        "dubstep told apart {acc:.3} {each:.2?}, dealt {control:.3}; of 200: sing={sing} sung={sung} 3jobs={three} arc={arc}; of 50: 3jobs={flat_jobs} never rewritten, arc={shuffled_arcs} shuffled; {drops_gapped} drops after a gap\n"
    );
    assert!(acc >= 0.70 && each.iter().all(|r| *r >= 0.50), "{log}");
    assert!(control <= 0.35, "{log}");
    assert!(sing >= 160 && sung <= 33, "{log}");
    assert!(three >= 180 && arc >= 180, "{log}");
    assert!(flat_jobs <= 2 && shuffled_arcs <= 20, "{log}");
    assert!(drops_gapped > 0, "{log}");
    log
}

#[test]
fn genres_b_dubstep_marks_and_laws() {
    println!("{}", dubstep_marks());
}

/// The ideas of how a drop begins, and their ways (`ideas-of-a-drop`,
/// songs/bending.vau).
const DROP_IDEAS: &[(&str, &[&str])] = &[
    ("the sub first", &["all-on-two", "snare-on-two"]),
    ("straight", &["straight"]),
    ("a break", &["break-over"]),
    ("a fall", &["long-fall"]),
    ("another leads", &["other-leads"]),
    ("in front", &["chord-in-front", "held-in-front"]),
    ("driven", &["crash-driven"]),
    ("carried over", &["roll-over", "wash-over"]),
];

/// How each drop of a page's song is told to begin.
fn dubstep_begins(text: &str) -> Vec<String> {
    let (mut now, mut all) = ("straight".to_owned(), Vec::new());
    for line in super::seams::lines(text) {
        if line == "drop" {
            all.push(now.clone());
        } else if line.starts_with("(rewrite drop ") {
            if line.contains(" as-written") {
                now = "straight".into();
            }
            if let Some((_, way)) = line.split_once("(begins ") {
                now = way.split(')').next().unwrap().into();
            }
        }
    }
    all
}

/// What is missing on the first stroke of a drop, from bar `from` on: all of it is
/// there; or the sub is, and by the third beat a bass with it.
fn dubstep_begins_without(
    p: &super::super::Piece,
    from: f64,
    way: &str,
    style: &str,
) -> Option<String> {
    use super::super::Sound;
    // (In sixteenths from the line; a hand is a little early or late.)
    let first = |who: &[&str], kick: bool| {
        let there = p.beats.iter().filter(|b| who.contains(&b.who.as_str()));
        let there = there.filter(|b| !kick || matches!(b.what, Sound::Kick));
        let at = there.map(|b| (b.at - from) * 16.0).filter(|t| *t > -0.4);
        at.fold(f64::INFINITY, f64::min)
    };
    let (bass, sub, kick) = (
        first(&DUBSTEP_BASSES, false),
        first(&["sub"], false),
        first(&["drums"], true),
    );
    let there = match DROP_IDEAS[0].1.contains(&way) {
        true => sub < 0.5 && (3.5..8.5).contains(&bass) && kick < 8.5,
        // (Deep's bass swells after the one by itself.)
        false => sub < 0.5 && kick < 0.5 && (bass < 0.5 || style == "deep"),
    };
    (!there).then(|| format!("{way} at {from}: bass {bass:.1}, sub {sub:.1}, kick {kick:.1}"))
}

/// What is wrong with how a style's songs begin their drops.
fn dubstep_begins_alike(all: &[Vec<String>], style: &str) -> Vec<String> {
    let idea = |way: &String| {
        (DROP_IDEAS.iter().position(|i| i.1.contains(&way.as_str())))
            .unwrap_or_else(|| panic!("{way} is no way to begin a drop"))
    };
    let all: Vec<Vec<usize>> = all.iter().map(|s| s.iter().map(idea).collect()).collect();
    let mut wrong = Vec::new();
    for (n, song) in all.iter().enumerate() {
        if song.windows(2).any(|w| w[0] == w[1]) {
            wrong.push(format!("song {n}: two drops on end are one idea: {song:?}"));
        }
        let others: Vec<_> = song.iter().filter(|i| **i > 0).collect();
        let different: BTreeSet<_> = others.iter().collect();
        // (A seam may forbid what is left; and deep, that stays calm, has three of them.)
        let ideas = if style == "deep" {
            3
        } else {
            DROP_IDEAS.len() - 1
        };
        if different.len() + 1 < others.len().min(ideas) {
            wrong.push(format!("song {n}: ideas come again: {song:?}"));
        }
    }
    let drops: Vec<usize> = all.iter().flatten().copied().collect();
    for (k, (name, _)) in DROP_IDEAS.iter().enumerate() {
        let many = drops.iter().filter(|d| **d == k).count();
        let first = all.iter().filter(|s| s.first() == Some(&k)).count();
        // (The sub first in about a third; of the others none in more than a quarter.)
        let good = match k {
            0 => 5 * many >= drops.len() && 5 * many <= 2 * drops.len(),
            _ if style == "deep" => 3 * many <= drops.len(),
            _ => 4 * many <= drops.len(),
        };
        if !good || 5 * first > 2 * all.len() {
            let (of, songs) = (drops.len(), all.len());
            wrong.push(format!(
                "{name}: {many} of {of} drops, first in {first} of {songs} songs"
            ));
        }
    }
    wrong
}

/// Its drops begin in ways of their own, and all of a drop is there at once.
#[test]
fn the_drops_of_dubstep_begin_in_ways_of_their_own() {
    for (style, _) in DUBSTEP_STYLES {
        let (mut told, mut wrong) = (Vec::new(), Vec::new());
        for n in 93_040..93_080 {
            let p = super::super::styled("dubstep", style, n).unwrap();
            let ways = dubstep_begins(&p.page);
            let full = (p.score.chart.sections.iter()).filter(|s| s.name.starts_with("full"));
            let from: Vec<f64> = full.map(|s| s.span.from().to_f64()).collect();
            assert_eq!(from.len(), ways.len(), "{style} {n}");
            for (from, way) in from.iter().zip(&ways) {
                let fault = dubstep_begins_without(&p, *from, way, style);
                wrong.extend(fault.map(|w| format!("{style} {n}: {w}")));
            }
            // Planted: told to have the sub first, and all of it is there; and the other
            // way about.
            let other = if DROP_IDEAS[0].1.contains(&ways[0].as_str()) {
                "straight"
            } else {
                "all-on-two"
            };
            if *style != "deep" {
                assert!(dubstep_begins_without(&p, from[0], other, style).is_some());
            }
            told.push(ways);
        }
        wrong.extend(dubstep_begins_alike(&told, style));
        assert!(wrong.is_empty(), "{style}: {wrong:#?}");
        // Planted: every drop as it was before it could be told how to begin.
        let same: Vec<Vec<String>> = (told.iter())
            .map(|s| vec!["straight".to_owned(); s.len()])
            .collect();
        assert!(dubstep_begins_alike(&same, style).len() > 40);
    }
}

/// Under a drop's first two bars, 100 ms at a time: how far (dB) the lowest of them is
/// under the drop's own third to eighth bar; and how long (beats) its sub is away at
/// the longest. `skip` beats are not asked how loud they are.
fn dubstep_floor(audio: &[f32], at: f64, bpm: f64, skip: f64) -> (f64, f64) {
    let rate = crate::pattern::lower::RATE as f32;
    let bar = |b: f64| measure::frame(at + b, bpm, rate);
    let mono: Vec<f64> = (audio[2 * bar(0.0)..2 * bar(8.0)].chunks(2))
        .map(|x| f64::from(x[0] + x[1]) / 2.0)
        .collect();
    // (Two poles at 90 Hz, twice.)
    let by = 1.0 - (-std::f64::consts::TAU * 90.0 / f64::from(rate)).exp();
    let mut held = [0.0; 4];
    let sub: Vec<f64> = (mono.iter())
        .map(|x| {
            held.iter_mut().fold(*x, |x, h| {
                *h += by * (x - *h);
                *h
            })
        })
        .collect();
    let (step, two) = (rate as usize / 20, bar(2.0) - bar(0.0));
    let db = |x: &[f64]| {
        let power = x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64;
        10.0 * power.max(1e-10).log10()
    };
    let under = |x: &[f64]| -> Vec<f64> {
        let own = db(&x[two..]);
        (0..(two / step).saturating_sub(1))
            .map(|k| db(&x[k * step..(k + 2) * step]) - own)
            .collect()
    };
    let beat = 60.0 / bpm / 0.05;
    let asked = (skip * beat).ceil() as usize;
    let lowest = (under(&mono).into_iter().skip(asked)).fold(0.0, f64::min);
    let (mut away, mut longest) = (0, 0);
    for l in under(&sub) {
        away = if l < -12.0 { away + 1 } else { 0 };
        longest = longest.max(away);
    }
    (lowest, f64::from(longest) / beat)
}

/// What a listener called a fault in every song that had it: "one hit, then the floor
/// pulled out". A drop as it is written goes down by six dB at the most, and is
/// without its sub for no more than half a beat; or, as in deep, where it rests, by
/// what it does by itself (`plain`), and three more. (No two drops are struck alike:
/// as it is written one goes down by five here and by eight there. What he heard as
/// holes went down by eleven to twenty-three.)
fn dubstep_falls_through(floor: (f64, f64), plain: (f64, f64)) -> bool {
    floor.0 < plain.0.min(-6.0) - 3.0 || floor.1 > plain.1.max(0.4) + 0.1
}

/// However a drop begins, its floor is there: every way of every style, in one song.
#[test]
fn a_drop_of_dubstep_never_falls_through() {
    let mut wrong = Vec::new();
    for (style, _) in DUBSTEP_STYLES {
        // (Songs whose drop, as it is, rests nowhere in its first bars.)
        let n = match *style {
            "brostep" => 93_044,
            "riddim" => 93_041,
            "tearout" => 93_045,
            "colorbass" => 93_046,
            _ => 93_050,
        };
        let text = dubstep_plain(&crate::vau::page_as("dubstep", style, n).unwrap());
        let front = match *style {
            "riddim" => "held-in-front",
            _ => "chord-in-front",
        };
        let ways: Vec<&str> = match *style {
            "deep" => vec!["all-on-two", "long-fall", "wash-over"],
            _ => (DROP_IDEAS.iter().flat_map(|i| i.1))
                .filter(|w| **w != "straight" && (!w.ends_with("-in-front") || **w == front))
                .copied()
                .collect(),
        };
        // (Planted: half a bar of nobody after the first stroke; and of the drums alone.)
        let floorless = "(op floorless (m) here (item-by-item (vau (l k all) there
            (if (if (count l) (says '(w sub wub growl held) (called l)) 0)
              '(,(called l) (begun 3 (rest 3) ,(nth l 1))) l)) m)) ";
        let holes = ["(joined-by (at 1.25 (silence 2)))", "floorless"];
        let mut song_of = String::from(" (rewrite drop as-written) drop");
        for w in &ways {
            let noise = match *w {
                "wash-over" => " (joined-by (wind (just-for 2 (fall 2))))",
                _ => "",
            };
            song_of += &format!(" (rewrite drop as-written (begins {w}){noise}) drop");
        }
        for h in holes {
            song_of += &format!(" (rewrite drop as-written {h}) drop");
        }
        let text = format!(
            "{floorless}{}{song_of})",
            text.trim_end().strip_suffix(')').unwrap()
        );
        let s = song("page", &text, books::shelf).unwrap_or_else(|e| panic!("{e}\n{text}"));
        let audio = measure::render(&play::score(&s).unwrap().0, 1.0).unwrap();
        let floor =
            |k: usize, skip: f64| dubstep_floor(&audio, k as f64 * 8.0, f64::from(s.bpm), skip);
        let plain = floor(0, 0.0);
        for (k, w) in ways.iter().enumerate() {
            // (Where the sub is first it is all there is for a beat.)
            let skip = f64::from(u8::from(DROP_IDEAS[0].1.contains(w)));
            let own = floor(k + 1, skip);
            println!("{style} {w}: {own:.1?}, plain {plain:.1?}");
            if dubstep_falls_through(own, plain) {
                wrong.push(format!("{style} {w}: {own:.1?}, plain {plain:.1?}"));
            }
        }
        for (k, h) in holes.iter().enumerate() {
            let own = floor(ways.len() + 1 + k, 0.0);
            println!("{style} {h}: {own:.1?}");
            assert!(dubstep_falls_through(own, plain), "{style}: {h} is {own:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A page with its song's band and nothing it plays; with a noise in it, if it had none.
fn dubstep_plain(text: &str) -> String {
    let bare: Vec<&str> = (text.lines()).filter(|l| !l.starts_with(';')).collect();
    let noise = read("noise", "(wind noise (level -7) (room -12))").unwrap();
    let head = [
        "bpm", "key", "seed", "hall", "press", "world", "style", "players",
    ];
    let trees: Vec<Node> = (read("page", &bare.join("\n")).unwrap().iter())
        .map(|n| {
            let Some(l) = n.list().filter(|_| n.head() == Some("song")) else {
                return n.clone();
            };
            let said = |x: &&Node| x.head().is_some_and(|h| head.contains(&h));
            let all = l[..2].iter().chain(l[2..].iter().filter(said));
            let all = all.map(|x| match x.list() {
                Some(band)
                    if x.head() == Some("players")
                        && !band.iter().any(|p| p.head() == Some("wind")) =>
                {
                    let more = band.iter().chain(&noise).cloned().collect();
                    Node {
                        at: x.at.clone(),
                        form: Form::List(more),
                    }
                }
                _ => x.clone(),
            });
            Node {
                at: n.at.clone(),
                form: Form::List(all.collect()),
            }
        })
        .collect();
    let text = page(&trees);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The seams of a song with where they stand, and from what to what they go.
fn dubstep_seams(text: &str, s: &Song) -> Vec<(Q, String, String)> {
    let at = s.music.events.iter();
    let lines = at.filter(|e| matches!(e.what, What::Section { .. }));
    (lines.enumerate())
        .filter_map(|(k, e)| {
            let seam = super::seams::seam_before(text, k)?;
            let to = seam.split_whitespace().nth(2)?.to_owned();
            Some((e.at, to, seam))
        })
        .collect()
}

/// Before a drop whoever asks is alone and does not begin; not so if nothing is
/// said there, or in company, or by whoever begins.
#[test]
fn a_question_before_a_drop_is_asked_alone() {
    let mut asked = 0;
    for n in 93_040..93_080 {
        let text = crate::vau::page_as("dubstep", "brostep", n).unwrap();
        let of = |text: &str| song("page", text, books::shelf).unwrap();
        let s = of(&text);
        assert_eq!(dubstep_drop_gap_ok(&s, &text).map(|_| ()), Ok(()), "{n}");
        for (at, to, seam) in dubstep_seams(&text, &s) {
            if let Some(beats) = dubstep_asked(&seam).filter(|_| to == "drop") {
                assert_eq!(dubstep_question(&s, at, beats), Ok(()), "{n} {seam}");
            }
        }
        let asking = ["growl", "snarl"].map(|w| (w, format!("(seam climb drop (asks 4 {w} wub)")));
        let Some((who, question)) = asking.iter().find(|q| text.contains(&q.1)) else {
            continue;
        };
        asked += 1;
        let bare = super::seams::without(&text, None).0;
        let company = text.replace(question, &format!("(seam climb drop (already 4 {who})"));
        let refused = |wrong: &str| dubstep_drop_gap_ok(&of(wrong), wrong).is_err();
        assert!(refused(&bare) && refused(&company), "{n}\n{text}");
        // (One of the two begins, and asks in vain.)
        let by = |who: &str| text.replace(question, &format!("(seam climb drop (asks 4 {who})"));
        assert!(refused(&by(who)) || refused(&by("wub")), "{n}\n{text}");
    }
    assert!(asked >= 5, "{asked} songs have a question");
}

/// A bass that is alone before a drop says something: most questions, and most
/// loops that come near, have more than one note. (On the root of the chord, as a
/// bass under a band is, every one of them had one, and all laws held.)
#[test]
fn a_bass_alone_before_a_drop_says_something() {
    let says = |s: &Song, line: Q| {
        let from = line.minus(Q::BAR).unwrap();
        let notes = s.music.events.iter().filter_map(|e| match e.what {
            What::Note { pitch, .. }
                if (from..line).contains(&e.at)
                    && e.part
                        .as_deref()
                        .is_some_and(|p| DUBSTEP_BASSES.contains(&p)) =>
            {
                Some((pitch.round() as i32).rem_euclid(12))
            }
            _ => None,
        });
        notes.collect::<BTreeSet<i32>>().len() > 1
    };
    for (style, way) in [("brostep", "(asks "), ("riddim", "(comes-near ")] {
        let (mut all, mut said) = (0, 0);
        for n in 93_040..93_080 {
            let text = crate::vau::page_as("dubstep", style, n).unwrap();
            let s = song("page", &text, books::shelf).unwrap();
            // (Planted: the same strokes on one note.)
            let mut flat = s.clone();
            for e in &mut flat.music.events {
                if let What::Note { pitch, .. } = &mut e.what {
                    *pitch = 36.0;
                }
            }
            for (line, _, seam) in dubstep_seams(&text, &s) {
                if seam.contains(way) {
                    all += 1;
                    said += usize::from(says(&s, line));
                    assert!(!says(&flat, line), "{style} {n}");
                }
            }
        }
        println!("{style}: {said} of {all} say something");
        assert!(all >= 10 && 2 * said > all, "{style}: {said} of {all}");
    }
}

/// What is wrong with how a song leaves its drops, and how often it stops.
fn dubstep_exits(text: &str, s: &Song) -> Option<String> {
    let seams = dubstep_seams(text, s);
    let ways = |seam: &str| seam.splitn(4, ' ').nth(3).unwrap_or_default().to_owned();
    let exits: Vec<String> = (seams.iter())
        .filter(|(_, to, seam)| seam.starts_with("(seam drop ") && to != "drop")
        .map(|x| ways(&x.2))
        .collect();
    if let Some(w) = exits.windows(2).find(|w| w[0] == w[1]) {
        return Some(format!("{} twice running", w[0]));
    }
    let often = |of: &dyn Fn(&&String) -> bool| exits.iter().filter(of).count();
    if let Some(w) = exits.iter().find(|w| often(&|x| x == w) > 2) {
        return Some(format!("{w} more than twice"));
    }
    if often(&|x| x.contains("(runs-down ")) > 2 {
        return Some("the last word runs down more than twice".into());
    }
    // (A hole: more than a beat of nobody at all, right before a scene. One beat hits.)
    let holes = seams.iter().filter(|(at, ..)| {
        let from = at.minus(Q::ratio::<3, 8>()).unwrap();
        (s.music.events.iter())
            .any(|e| e.what == What::Hush && e.at <= from && e.at.plus(e.len).unwrap() >= *at)
    });
    let holes = holes.count();
    (holes > 3).then(|| format!("{holes} holes"))
}

#[test]
fn brostep_leaves_its_drops_in_ways_of_their_own() {
    let of = |text: &str| song("page", text, books::shelf).unwrap();
    let mut wrong = Vec::new();
    for n in 93_040..93_080 {
        let text = crate::vau::page_as("dubstep", "brostep", n).unwrap();
        wrong.extend(dubstep_exits(&text, &of(&text)).map(|e| format!("{n}: {e}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Planted: every drop left alike.
    let text = crate::vau::page_as("dubstep", "brostep", 93_040).unwrap();
    let mut alike = text.clone();
    for (_, to, seam) in dubstep_seams(&text, &of(&text)) {
        if seam.starts_with("(seam drop ") && to != "drop" {
            alike = alike.replace(&seam, &format!("(seam drop {to} (lands 8 drums))"));
        }
    }
    assert!(dubstep_exits(&alike, &of(&alike)).is_some(), "{alike}");
}

/// What a listener asked of riddim's lines: out of its drops into a calm that has
/// no loop of its own it goes far once at least, and twice at most; before one
/// drop at least that has been built to the loop comes near; and no drop falls out
/// of a calm in which the tune only holds a note.
fn riddim_never_stops(text: &str, s: &Song) -> Vec<String> {
    let mut wrong = Vec::new();
    let seams = dubstep_seams(text, s);
    let far = |seam: &str| seam.starts_with("(seam drop ") && seam.contains("(goes-far ");
    let far = seams.iter().filter(|x| far(&x.2)).count();
    if !(1..=2).contains(&far) {
        wrong.push(format!("it goes far {far} times"));
    }
    let built = |x: &&(Q, String, String)| x.2.starts_with("(seam climb drop ");
    let built: Vec<_> = seams.iter().filter(built).collect();
    if !built.is_empty() && !built.iter().any(|x| x.2.contains("(comes-near ")) {
        wrong.push("no drop that is built to has the loop before it".into());
    }
    let secs: Vec<(Q, &str)> = (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, .. } => Some((e.at, &**role)),
            _ => None,
        })
        .collect();
    for w in secs.windows(2) {
        let (line, beat) = (w[1].0, Q::ratio::<1, 4>());
        if w[1].1 != "full" || matches!(w[0].1, "full" | "rise") {
            continue;
        }
        let led = seams.iter().any(|x| x.0 == line);
        if !led {
            wrong.push(format!("nothing leads into the drop at {line:?}"));
        }
        let end = line.minus(Q::ratio::<1, 8>()).unwrap();
        let hushed = |e: &crate::vau::music::Event| {
            e.what == What::Hush && e.at <= end && e.at.plus(e.len).unwrap() >= line
        };
        let holds = |e: &crate::vau::music::Event| {
            matches!(e.what, What::Note { .. })
                && e.part.as_deref() == Some("lead")
                && e.at <= line.minus(beat).unwrap()
                && e.at.plus(e.len).unwrap() > end
        };
        if !s.music.events.iter().any(hushed) && s.music.events.iter().any(holds) {
            wrong.push(format!("a held note into the drop at {line:?}"));
        }
    }
    wrong
}

#[test]
fn riddims_loop_has_not_stopped_for_the_ear() {
    let of = |text: &str| song("page", text, books::shelf).unwrap();
    let (mut wrong, mut held) = (Vec::new(), 0);
    for n in 93_040..93_080 {
        let text = crate::vau::page_as("dubstep", "riddim", n).unwrap();
        wrong.extend((riddim_never_stops(&text, &of(&text)).iter()).map(|w| format!("{n}: {w}")));
        // Planted: nowhere far, and nowhere near; and no breath before a drop.
        let bare = super::seams::without(&text, None).0;
        assert!(!riddim_never_stops(&bare, &of(&bare)).is_empty(), "{n}");
        let on = text.replace(" (breath 1/2)", "").replace(" (breath 1)", "");
        let on = riddim_never_stops(&on, &of(&on));
        held += usize::from(on.iter().any(|w| w.starts_with("a held note")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        held >= 10,
        "a held note is caught in {held} of forty without a breath"
    );
}

/// Riddim's loop comes near before some drops, and not before them all; and it is
/// alone, goes on, and was far off.
#[test]
fn a_loop_that_comes_near_is_an_event() {
    let of = |text: &str| song("page", text, books::shelf).unwrap();
    let (mut near, mut wrong) = (0, Vec::new());
    for n in 93_040..93_080 {
        let text = crate::vau::page_as("dubstep", "riddim", n).unwrap();
        let s = of(&text);
        let into: Vec<_> = (dubstep_seams(&text, &s).into_iter())
            .filter(|(_, to, seam)| to == "drop" && !seam.starts_with("(seam drop "))
            .collect();
        let comes: Vec<_> = (into.iter())
            .filter_map(|(at, _, seam)| Some((*at, dubstep_near(seam)?, seam)))
            .collect();
        let nears: Vec<bool> = (into.iter().map(|x| dubstep_near(&x.2).is_some())).collect();
        let running = nears.windows(2).any(|w| w[0] && w[1]);
        if running || comes.len() > 2 || (into.len() > 1 && comes.len() == into.len()) {
            wrong.push(format!(
                "{n}: before {} of {} drops",
                comes.len(),
                into.len()
            ));
        }
        for (at, beats, seam) in comes {
            near += 1;
            if let Err(e) = dubstep_comes_near(&s, at, beats) {
                wrong.push(format!("{n}: {e}: {seam}"));
                continue;
            }
            // Planted, in the notes themselves: the drums let in with it; no loop
            // in the drop; and one that is there as loud as it will be.
            let bar = at.plus(Q::BAR).unwrap();
            let early = at.minus(Q::ratio::<1, 4>()).unwrap();
            let (mut with, mut stops, mut loud) = (s.clone(), s.clone(), s.clone());
            let hit = (s.music.events.iter())
                .find(|e| matches!(e.what, What::Hit { .. }) && e.part.as_deref() == Some("drums"));
            let mut hit = hit.unwrap().clone();
            hit.at = early;
            with.music.events.push(hit);
            stops
                .music
                .events
                .retain(|e| e.part.as_deref() != Some("wub") || e.at < at || e.at >= bar);
            for e in &mut loud.music.events {
                if let What::Note { vel, .. } = &mut e.what
                    && e.part.as_deref() == Some("wub")
                {
                    *vel = 1.0;
                }
            }
            for (what, planted) in [("company", with), ("a stop", stops), ("loud", loud)] {
                assert!(
                    dubstep_comes_near(&planted, at, beats).is_err(),
                    "{n} {what}"
                );
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(near >= 10, "it comes near {near} times in forty songs");
}

/// Which bass a loud close breaks off, at the end of its page: as loud there as
/// before, and held until there is no more. (A note that touches the one before is
/// as loud as that; and a wobble is as loud however it is struck.)
fn dubstep_breaks_off(s: &Song) -> Option<String> {
    let close = (s.music.events.iter()).rfind(|e| matches!(e.what, What::Section { .. }))?;
    let end = close.at.plus(close.len).unwrap();
    if !matches!(close.what, What::Section { heat, .. } if heat >= 0.45) {
        return None;
    }
    let notes = |who: &str| -> Vec<(Q, f32)> {
        let theirs = s
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some(who));
        let own = theirs.filter_map(|e| match e.what {
            What::Note { vel, .. } if e.at >= close.at => {
                Some((e.at, e.at.plus(e.len).unwrap(), vel))
            }
            _ => None,
        });
        let mut own: Vec<(Q, Q, f32)> = own.collect();
        if DUBSTEP_BASSES.contains(&who) {
            own.iter_mut().for_each(|n| n.2 = 1.0);
        }
        own.sort_by_key(|n| n.0);
        let mut heard: Vec<(Q, f32)> = Vec::new();
        for (at, to, vel) in own {
            let goes_on = heard.last().filter(|l| at <= l.0).map_or(0.0, |l| l.1);
            heard.push((to, vel.max(goes_on)));
        }
        heard
    };
    let late = end.minus(Q::ratio::<1, 8>()).unwrap();
    // (And it is not over at once: somebody strikes a chord there.)
    if notes("toll").is_empty() {
        return Some("nothing rings after the blow".into());
    }
    (DUBSTEP_BASSES.iter().chain(&["sub"])).find_map(|who| {
        let all = notes(who);
        let loudest = all.iter().map(|n| n.1).fold(0.0, f32::max);
        let held = all.iter().find(|n| n.0 > late && n.1 > loudest / 4.0)?;
        Some(format!(
            "{who} breaks off at {end:?}, {:.2} of {loudest:.2}",
            held.1
        ))
    })
}

#[test]
fn no_close_of_dubstep_breaks_off() {
    let (mut wrong, mut caught) = (Vec::new(), 0);
    for (style, _) in DUBSTEP_STYLES {
        for n in 93_040..93_080 {
            let text = crate::vau::page_as("dubstep", style, n).unwrap();
            let mut s = song("page", &text, books::shelf).unwrap();
            wrong.extend(dubstep_breaks_off(&s).map(|w| format!("{style} {n}: {w}")));
            // (Planted: whoever strikes at last holds it to the end of the page.)
            let end = s.music.len.0;
            for e in &mut s.music.events {
                let low = |p: &&str| DUBSTEP_BASSES.contains(p) || *p == "sub";
                if e.part.as_deref().is_some_and(|p| low(&p))
                    && e.at >= end.minus(Q::bars(2)).unwrap()
                {
                    e.len = end.minus(e.at).unwrap();
                }
            }
            caught += usize::from(dubstep_breaks_off(&s).is_some());
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(caught >= 20, "{caught} of 200 are caught");
}

/// A song's page on one line, and nothing of the song in it but its close.
fn dubstep_close_alone(text: &str) -> String {
    let bare: Vec<&str> = (text.lines()).filter(|l| !l.starts_with(';')).collect();
    let trees = read("page", &bare.join("\n")).unwrap();
    let only = |n: &Node| match n.list().filter(|_| n.head() == Some("song")) {
        Some(l) => {
            let scenes = ["rewrite", "seam", "section"];
            let said = |x: &&Node| x.head().is_some_and(|h| !scenes.contains(&h));
            let (first, last) = (l[..2].iter(), l.last().into_iter());
            let all = first
                .chain(l[2..l.len() - 1].iter().filter(said))
                .chain(last);
            Form::List(all.cloned().collect())
        }
        None => n.form.clone(),
    };
    let trees: Vec<Node> = (trees.iter())
        .map(|n| Node {
            at: n.at.clone(),
            form: only(n),
        })
        .collect();
    let text = page(&trees);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fall of a close after its blow, two bars before its end: how loud (dB) each
/// quarter of a second is, until nobody hears it.
fn dubstep_fall(close: &str) -> Vec<f64> {
    let s = song("page", close, books::shelf).unwrap_or_else(|e| panic!("{e}\n{close}"));
    let audio = measure::render(&play::score(&s).unwrap().0, 3.0).unwrap();
    let rate = crate::pattern::lower::RATE as f32;
    let blow = measure::frame(s.music.len.0.to_f64() - 2.0, f64::from(s.bpm), rate);
    // (The short strokes are over by then, and the chord is alone.)
    let from = 2 * (blow + rate as usize * 3 / 4);
    let loud = audio[from..].chunks(2 * (rate as usize / 4)).map(|x| {
        let power = x.iter().map(|v| f64::from(v * v)).sum::<f64>() / x.len() as f64;
        10.0 * power.max(1e-10).log10()
    });
    loud.take_while(|l| *l > -65.0).collect()
}

/// What a listener called a fault in a fall: it comes up again, or breaks off. (What
/// he called a cut was 36 dB and more; a dry hall alone goes down by 13.)
fn dubstep_fall_is_broken(fall: &[f64]) -> Option<String> {
    let (mut least, mut up) = (f64::INFINITY, 0.0f64);
    for l in fall {
        least = least.min(*l);
        up = up.max(l - least);
    }
    let step = (fall.windows(2)).fold(0.0f64, |s, w| s.max(w[0] - w[1]));
    let said: Vec<String> = fall.iter().map(|l| format!("{l:.0}")).collect();
    let said = said.join(" ");
    if up > 2.5 {
        return Some(format!("up again by {up:.1} dB: {said}"));
    }
    (step > 14.0).then(|| format!("down by {step:.0} dB at once: {said}"))
}

/// After the last blow a song only falls, and does not break off. (A listener heard
/// a chord go to -42 dB and come up again by five over a second: a pad held it, and
/// struck it twice; and others fall by forty at the end of their page.)
#[test]
fn a_loud_close_of_dubstep_only_falls() {
    let (mut wrong, mut caught) = (Vec::new(), [0, 0]);
    for (style, _) in DUBSTEP_STYLES {
        let closes = (93_040..93_080u64).filter_map(|n| {
            let text = dubstep_close_alone(&crate::vau::page_as("dubstep", style, n).unwrap());
            let heat = text.split_once("(section 8 close ")?.1.split(' ').next()?;
            (heat.parse::<f64>().ok()? >= 0.45).then_some((n, text))
        });
        for (n, close) in closes.take(3) {
            let fall = dubstep_fall(&close);
            println!("{style} {n}: {fall:.0?}");
            wrong.extend(dubstep_fall_is_broken(&fall).map(|w| format!("{style} {n}: {w}")));
            // (Planted: the chord is struck twice, and held to the end of the page.)
            for (k, chord) in ["(chords (1 1) (1 1))", "(chords (1 2))"]
                .iter()
                .enumerate()
            {
                let other = close.replace("(chords (1 1))) (rest 4)", &format!("{chord})"));
                let other = other.replace("(chords (1 1)) (rest 4)", chord);
                // (Held, and in no more of a hall than anybody.)
                let other = match k {
                    0 => other,
                    _ => other.replace("(room 14)", "(room -8)"),
                };
                caught[k] += usize::from(dubstep_fall_is_broken(&dubstep_fall(&other)).is_some());
            }
        }
    }
    println!("caught: struck twice {}, held {}", caught[0], caught[1]);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(caught.iter().all(|c| *c >= 5), "{caught:?} are caught");
}

/// The most full scenes on end.
fn dubstep_full_on_end(roles: &[&str]) -> usize {
    let runs = roles.split(|r| *r != "full");
    runs.map(<[&str]>::len).max().unwrap_or(0)
}

/// Two drops on end are a surge; three are a wall, and the last of them is
/// heard as more of the same. And a close is named by the chord it stands on.
#[test]
fn dubstep_breathes_before_a_third_drop_and_ends_at_home() {
    assert_eq!(
        dubstep_full_on_end(&["rise", "full", "full", "still", "full"]),
        2
    );
    assert_eq!(
        dubstep_full_on_end(&["open", "full", "full", "full", "close"]),
        3
    );
    let mut faults = Vec::new();
    for (style, _) in DUBSTEP_STYLES {
        for n in 93_040..93_080 {
            let text = crate::vau::page_as("dubstep", style, n).unwrap();
            // (And its headline is there: what is done to a page can lose it.)
            if !text.starts_with(&format!("; {style}: ")) {
                faults.push(format!("{style} {n}: no headline"));
            }
            let all = super::scenes(&text);
            let roles: Vec<&str> = all.iter().map(|s| s.role.as_str()).collect();
            let most = dubstep_full_on_end(&roles);
            if most > 2 {
                faults.push(format!("{style} {n}: {most} full scenes on end"));
            }
            let s = song("page", &text, books::shelf).unwrap();
            let named = (s.music.events.iter()).filter_map(|e| match &e.what {
                What::Stands(c) => Some((e.at, c.root)),
                _ => None,
            });
            let last = named.max_by_key(|x| x.0).unwrap().1;
            if (last - s.key).rem_euclid(12) != 0 {
                faults.push(format!(
                    "{style} {n}: its close is named {last}, in {}",
                    s.key
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn trap_song(style: &str, n: u64) -> (String, Song) {
    let pg = books::write_as("trap", style, n).unwrap_or_else(|e| panic!("trap/{style} {n}: {e}"));
    let s = song("page", &pg, books::shelf).unwrap_or_else(|e| panic!("trap/{style} {n}: {e}"));
    (pg, s)
}

/// The scenes of song `n` of each style, one after another; `alike`, all styles set
/// out from the same order.
fn trap_scenes(n: u64, alike: bool) -> Vec<Vec<(String, Q)>> {
    const FROM: &str = "(mod (+ n (where-it-starts)) 7)";
    let of = |style: &'static str| {
        let page = books::written("trap", n, move |name| match name {
            "trap-styles" => Some(format!("(let dialect '{style})")),
            "trap" if alike => {
                let text = books::shelf(name)?;
                assert!(text.contains(FROM), "the plant finds nothing to change");
                Some(text.replace(FROM, "(mod n 7)"))
            }
            _ => books::shelf(name),
        });
        let page = page.unwrap_or_else(|e| panic!("trap/{style} {n}: {e}"));
        let s = song("page", &page, books::shelf).unwrap();
        (s.music.events.iter())
            .filter_map(|e| match &e.what {
                What::Section { role, .. } => Some((role.to_string(), e.len)),
                _ => None,
            })
            .collect()
    };
    TRAP_STYLES.iter().map(|s| of(s.0)).collect()
}

/// No two styles of trap give one number the same scenes in the same order, however
/// it opens. (They share the lines that write a song, and once shared what was drawn
/// there: 32 of 40 numbers had one form in all five.)
#[test]
fn no_number_of_trap_has_one_form_in_two_styles() {
    let alike = |n: u64, same: bool| {
        let all = trap_scenes(n, same);
        let from_the_drop = |s: &[(String, Q)]| {
            let first = s.iter().position(|x| x.0 == "full").unwrap();
            format!("{:?}", &s[first..])
        };
        let forms: BTreeSet<String> = all.iter().map(|s| from_the_drop(s)).collect();
        forms.len() < all.len()
    };
    let wrong: Vec<u64> = (93_040..93_080).filter(|n| alike(*n, false)).collect();
    assert!(wrong.is_empty(), "one form in two styles: {wrong:?}");
    let caught = (93_040..93_050).filter(|n| alike(*n, true)).count();
    assert_eq!(caught, 10, "setting out alike is not caught");
    // (And a style has all seven orders in its songs.)
    let mut forms = vec![BTreeSet::new(); TRAP_STYLES.len()];
    for n in 93_040..93_080 {
        for (seen, s) in forms.iter_mut().zip(trap_scenes(n, false)) {
            seen.insert(format!("{s:?}"));
        }
    }
    let least = forms.iter().map(BTreeSet::len).min().unwrap();
    assert!(least >= 7, "{least} forms in 40 songs of a style");
}

/// How many of 200 songs of a style may hire a singer: one in six.
const TRAP_SUNG: usize = 33;

/// How many of these pages hire one, and what is wrong with that.
fn trap_sung(style: &str, pages: &[String]) -> (usize, Option<String>) {
    let sung = pages.iter().filter(|p| uses_sung_voice(p)).count();
    let wrong = (sung > TRAP_SUNG).then(|| {
        format!(
            "{style}: {sung} of {} songs hire a singer, over {TRAP_SUNG}",
            pages.len()
        )
    });
    (sung, wrong)
}

/// The same page with a choir in the place of whoever holds its chords.
fn trap_with_a_choir(page: &str) -> String {
    // (In the band: a scene has a line of that name too.)
    let (before, band) = page.split_once("(players").expect("no band");
    let (others, held) = band.split_once("(held ").expect("nobody holds the chords");
    let (_, after) = held.split_once(' ').unwrap();
    format!("{before}(players{others}(held choir {after}")
}

/// The marks of the five styles, each asked of forty of its own songs: as they
/// were asked of all two hundred, now of every style alone.
fn trap_marks() -> String {
    let mut log = String::new();
    let mut wrong = Vec::new();
    let mut rows: Vec<(usize, Vec<f64>)> = Vec::new();
    let (mut flat_jobs, mut shuffled_arcs) = (0, 0);
    for (idx, &(style, _)) in TRAP_STYLES.iter().enumerate() {
        let (mut sing, mut three, mut arc) = (0, 0, 0);
        let (mut bass, mut other, mut leaves) = (0, 0, 0);
        let (mut shortest, mut longest) = (f64::INFINITY, 0.0f64);
        let mut forms = BTreeSet::new();
        for n in 500..540u64 {
            let (pg, s) = trap_song(style, n);
            let (sc, said) = play::score(&s).unwrap();
            if !said.is_empty() {
                wrong.push(format!("{style} {n}: {said:?}"));
            }
            if let Err(e) = check_bass_floor(&s, &sc, &["low808"]) {
                wrong.push(format!("{style} {n}: {e}"));
            }
            let secs = duration_secs(&s);
            (shortest, longest) = (shortest.min(secs), longest.max(secs));
            rows.push((idx, features(&s)));
            sing += usize::from(main_tune_singable(&pg, "theme"));
            let (d, a) = has_three_different_jobs_and_arc(&s);
            three += usize::from(d);
            arc += usize::from(a);
            let (rest, b, o, l) = trap_conversation_stats(&s);
            if rest < 0.20 {
                wrong.push(format!("{style} {n}: the lead rests {rest:.2}"));
            }
            bass += usize::from(b);
            other += usize::from(o);
            leaves += usize::from(l);
            let shape: Vec<String> = (s.music.events.iter())
                .filter_map(|e| match &e.what {
                    What::Section { role, .. } => Some(format!("{role}{:?}", e.len)),
                    _ => None,
                })
                .collect();
            forms.insert(format!("{shape:?} {:?}", hard_section_jobs(&s)));
        }
        log += &format!(
            "  {style:<10} sing={sing} 3jobs={three} arc={arc} bass={bass} other={other} leaves={leaves} forms={} {shortest:.0}..{longest:.0}s\n",
            forms.len()
        );
        if sing < 32 || three < 36 || arc < 36 || bass < 36 || other < 36 || leaves < 40 {
            wrong.push(format!("{style}: its marks"));
        }
        if shortest < 95.0 || longest > 215.0 {
            wrong.push(format!("{style}: {shortest:.0} to {longest:.0} s"));
        }
        // (Singers, over 200 songs; and a style where every fifth song that has
        // none is given one is caught.)
        let pages: Vec<String> = (500..700u64)
            .map(|n| books::write_as("trap", style, n).unwrap())
            .collect();
        let (sung, too_many) = trap_sung(style, &pages);
        wrong.extend(too_many);
        let planted: Vec<String> = (pages.iter().enumerate())
            .map(|(k, p)| match k % 5 {
                0 => trap_with_a_choir(p),
                _ => p.clone(),
            })
            .collect();
        let (more, caught) = trap_sung(style, &planted);
        log += &format!("  {style:<10} sung={sung}/200, with a choir in every fifth {more}/200\n");
        if caught.is_none() {
            wrong.push(format!(
                "{style}: {more} singers in 200 songs are not caught"
            ));
        }
        // (The drops of ten songs in another order: how many still pay off.)
        let shuffled = (500..510u64).filter(|n| {
            let (_, s) = trap_song(style, *n);
            let mut jobs: Vec<(u64, DubstepJob)> = (hard_section_jobs(&s).into_iter().enumerate())
                .map(|(k, j)| (seed::mix(seed::mix(*n, 0x70B5), k as u64), j))
                .collect();
            jobs.sort_by_key(|j| j.0);
            let jobs: Vec<DubstepJob> = jobs.into_iter().map(|j| j.1).collect();
            three_different_jobs_and_arc(&jobs).1
        });
        shuffled_arcs += shuffled.count();
        // (Its drops never rewritten, all of them have one job, and are caught.)
        let caught = (500..510u64).filter(|n| {
            let (pg, _) = trap_song(style, *n);
            let trees = read("page", &pg).unwrap();
            let still: Vec<Node> = trees.iter().map(trap_unrewritten).collect();
            let s = song("page", &page(&still), books::shelf).unwrap();
            let (d, a) = has_three_different_jobs_and_arc(&s);
            flat_jobs += usize::from(d);
            !d && !a
        });
        let caught = caught.count();
        log += &format!("  {style:<10} caught with its drops left as they are: {caught} of 10\n");
        if caught < 8 {
            wrong.push(format!("{style}: a drop without a job is not caught"));
        }
    }
    let (acc, each) = told_apart(&rows);
    // (The same songs, their names dealt out: they are not told apart.)
    let dealt: Vec<(usize, Vec<f64>)> = (rows.iter().enumerate())
        .map(|(k, r)| {
            (
                seed::mix(7, k as u64) as usize % TRAP_STYLES.len(),
                r.1.clone(),
            )
        })
        .collect();
    let (control, _) = told_apart(&dealt);
    log += &format!(
        "trap: three jobs in {flat_jobs}/50 with their drops left as they are, a payoff in {shuffled_arcs}/50 with them shuffled\n"
    );
    log += &format!("trap told apart {acc:.3} {each:.2?}, dealt {control:.3}\n");
    if acc < 0.70 || each.iter().any(|r| *r < 0.50) || control > 0.35 {
        wrong.push("told apart".into());
    }
    assert!(wrong.is_empty(), "{log}{}", wrong.join("\n"));
    log
}

/// A page whose drops nobody rewrites between two sayings of them, nor what
/// the 808, the kick and the hats have there; and none that breaks off.
fn trap_unrewritten(n: &Node) -> Node {
    let form = match n.list().filter(|_| n.head() == Some("song")) {
        Some(l) => {
            let drop = |x: &&Node| {
                x.word() == Some("feint")
                    || x.head() == Some("rewrite")
                        && matches!(
                            x.list().and_then(|l| l.get(1)).and_then(Node::word),
                            Some("drop" | "low-line" | "hat-bars" | "hat-line" | "tick" | "claps")
                        )
            };
            Form::List(l.iter().filter(|x| !drop(x)).cloned().collect())
        }
        None => n.form.clone(),
    };
    Node {
        at: n.at.clone(),
        form,
    }
}

#[test]
fn genres_b_trap_marks_and_laws() {
    println!("{}", trap_marks());
}

/// Every looped/tagged trap phrase is 1, 2, 4 or 8 bars exact (never 9 or a beat short),
/// every 8-bar drop cycle puts its clap fill in bar 8 with kick and hats,
/// every 4-bar build grows bar by bar in clap+hats strokes, and closes are 8 or 16 bars.
#[test]
fn genres_b_trap_phrases_and_builds() {
    let valid_bars = [Q::bars(1), Q::bars(2), Q::bars(4), Q::bars(8)];
    for &(style, _) in TRAP_STYLES {
        for n in 500..540u64 {
            let (pg, s) = trap_song(style, n);
            let trees = read("page", &pg).unwrap();
            let mut ev = Eval::new(Box::new(books::shelf));
            let base = Here {
                names: Rc::new(Names::default()),
                world: Rc::new(World::default()),
            };
            ev.learn(crate::vau::WORDS, &base).unwrap();
            let preamble = pg.split("(song ").next().unwrap();
            ev.text("page", preamble, &base).unwrap();

            // Build harmonic ground from `way` so chord-relative phrases (^1, ^5, ...) evaluate.
            let way_node = trees
                .iter()
                .find(|t| {
                    t.head() == Some("phrase")
                        && t.list().and_then(|l| l.get(1)).and_then(Node::word) == Some("way")
                })
                .and_then(|t| t.list()?.get(2))
                .expect("trap song missing way");
            let way_music = ev.music(way_node, &base).unwrap();
            assert!(
                valid_bars.contains(&way_music.len.0),
                "trap/{style} {n} phrase way len {:?} not in 1/2/4/8 bars",
                way_music.len.0
            );
            let w = &base.world;
            let ground =
                crate::vau::ground::Ground::of(&way_music, Q::ZERO, w.key, w.mode).unwrap();
            let with_ground = crate::vau::eval::changed(&base, |w| {
                w.ground = Some(Rc::new(ground));
            });

            // 1. Every looped/tagged phrase has exact period in {1, 2, 4, 8} bars.
            for t in &trees {
                if t.head() != Some("phrase") {
                    continue;
                }
                let l = t.list().unwrap();
                let name = l[1].word().unwrap();
                if matches!(name, "song-bpm" | "comp-keys" | "tape-line") {
                    continue;
                }
                let mut expr = &l[2];
                // (A scene, a rule, a text: no phrase of music.)
                if matches!(expr.head(), Some("section" | "then" | "join")) {
                    continue;
                }
                // (Nor is a player's sound.)
                if expr.head().is_some_and(|w| play::instrument(w).is_some()) {
                    continue;
                }
                if expr.head() == Some("pocket") {
                    expr = &expr.list().unwrap()[4];
                }
                if expr.head() == Some("loop") {
                    expr = &expr.list().unwrap()[1];
                }
                let m = ev
                    .music(expr, &with_ground)
                    .unwrap_or_else(|e| panic!("trap/{style} {n} phrase {name}: {e}"));
                assert!(
                    valid_bars.contains(&m.len.0),
                    "trap/{style} {n} phrase {name} len {:?} not in 1/2/4/8 bars",
                    m.len.0
                );
            }

            // Collect sections from the rendered song.
            let secs: Vec<(&str, Q, Q)> = s
                .music
                .events
                .iter()
                .filter_map(|e| match &e.what {
                    What::Section { role, .. } => Some((&**role, e.at, e.len)),
                    _ => None,
                })
                .collect();

            // 2. Clap fill lands in bar 8 of every 8-bar cycle in the finale, with kick and hats.
            let &(_, fin_at, fin_len) = secs
                .iter()
                .rev()
                .find(|(r, _, _)| *r == "full")
                .expect("trap song missing finale");
            let fin_bars = fin_len.to_f64().round() as i64;
            assert_eq!(fin_bars % 8, 0, "trap/{style} {n} finale {fin_bars} bars");
            let count_hits = |who: &str, bar_start: Q| -> usize {
                let bar_end = bar_start.plus(Q::bars(1)).unwrap();
                s.music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_deref() == Some(who)
                            && matches!(e.what, What::Hit { .. })
                            && e.at >= bar_start
                            && e.at < bar_end
                    })
                    .count()
            };
            for blk in 0..(fin_bars / 8) {
                let b1 = fin_at.plus(Q::bars(blk * 8)).unwrap();
                let b8 = fin_at.plus(Q::bars(blk * 8 + 7)).unwrap();
                let c1 = count_hits("clap", b1);
                let c8 = count_hits("clap", b8);
                let k8 = count_hits("kick", b8);
                let h8 = count_hits("hats", b8);
                assert!(
                    c8 > c1 && k8 > 0 && h8 > 0,
                    "trap/{style} {n} finale blk {blk}: clap b1={c1} b8={c8}, kick b8={k8}, hats b8={h8}"
                );
            }

            // 3. Every 4-bar build grows bar-by-bar in clap+hats strokes.
            let mut builds = 0usize;
            for &(role, at, len) in &secs {
                if role == "rise" {
                    builds += 1;
                    assert_eq!(len, Q::bars(4), "trap/{style} {n} build len {len:?}");
                    let c: [usize; 4] = std::array::from_fn(|i| {
                        let b = at.plus(Q::bars(i as i64)).unwrap();
                        count_hits("clap", b) + count_hits("hats", b)
                    });
                    assert!(
                        c[0] < c[1] && c[1] < c[2] && c[2] < c[3],
                        "trap/{style} {n} build strokes did not grow: {c:?}"
                    );
                }
                // 4. Closes are 8 or 16 bars (never 12).
                if role == "close" {
                    assert!(
                        len == Q::bars(8) || len == Q::bars(16),
                        "trap/{style} {n} close len {len:?} not 8 or 16"
                    );
                }
            }
            assert!(builds >= 1, "trap/{style} {n} has no build");
        }
    }
}

/// Full report of all marks, controls, sameness table, and 3-job counts, run by hand.
#[test]
#[ignore = "a report, run by hand"]
fn genres_b_report() {
    let mut out = String::new();
    out.push_str(&dubstep_marks());
    out.push('\n');
    out.push_str(&trap_marks());
    panic!("{out}");
}
