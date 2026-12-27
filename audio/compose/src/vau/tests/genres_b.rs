//! Development marks, 3-job hard-section audit, and structural laws for
//! dubstep & trap styles (genres-b). Pre-registered in
//! `~/code/notes/gameta-open/vau/better/genres-b.md` before results.

use crate::pattern::score::{Part, Score};
use crate::pattern::time::Q;
use crate::vau::books::{self, DUBSTEP_STYLES, TRAP_STYLES};
use crate::vau::eval::{Eval, Here, Names, World};
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{CLAIMS, Song, facts, play, song, tape};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use synth::instruments::node::{Drum, sung};

const DUBSTEP_GROUPS: [&[&str]; 5] = [
    &["a-tempo"],
    &["a-key"],
    &["form"],
    &["a-band"],
    &["themes", "plays"],
];

const TRAP_GROUPS: [&[&str]; 5] = [
    &["a-tempo", "a-swing"],
    &["a-key"],
    &["form"],
    &["a-band"],
    &["themes", "plays"],
];

fn op_name(n: &Node) -> Option<&str> {
    (n.head() == Some("op")).then(|| n.list()?.get(1)?.word())?
}

/// Build a shuffled-contract style book for control testing.
fn mixed_style(genre: &str, draw: u64) -> String {
    let (styles, groups): (&[(&str, &str)], &[&[&str]]) = match genre {
        "dubstep" => (DUBSTEP_STYLES, &DUBSTEP_GROUPS),
        "trap" => (TRAP_STYLES, &TRAP_GROUPS),
        _ => panic!("no styles of {genre}"),
    };
    // (A style that writes its songs itself has no parts to be mixed.)
    let parsed: Vec<(&str, Vec<Node>)> = styles
        .iter()
        .filter(|(name, _)| !dubstep_writes_itself(genre, name))
        .map(|(name, text)| (*name, read(name, text).unwrap()))
        .collect();
    let contract: Vec<&str> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let mut out = Vec::new();
    // Keep non-contract helpers from every style (they have style-prefixed names).
    for (_, forms) in &parsed {
        for f in forms {
            if op_name(f).is_some_and(|n| !contract.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    // Keep a-band + themes + plays coupled ONLY if needed? No — wait:
    // Every style's `plays` uses players declared in `a-band` and phrases in `themes`.
    // Wait: `a-band` differs across styles (e.g., deep has no `growl`, phonk has `tape`).
    // To keep control 100% runnable (zero missing-player refusals), shuffle the 4
    // independent groups (`a-tempo`(+`a-swing`), `a-key`, `form`, `a-band`+`themes`+`plays`),
    // plus a 5th split inside `form` vs `themes`! Wait: check `a-band` union:
    // If we pair `a-band` with `themes`+`plays` (just like worlds_b.rs does!),
    // let's check our 5 groups:
    // In worlds_b.rs: `["a-tempo"], ["a-meter"], ["a-key"], ["form"], ["themes", "a-band", "kit", "plays", "cut"]`!
    // Every single song in worlds_b control is 100% runnable because `a-band`+`themes`+`plays` stay together!
    let safe_groups: [&[&str]; 4] = match genre {
        "dubstep" => [
            &["a-tempo"],
            &["a-key"],
            &["form"],
            &["a-band", "themes", "plays"],
        ],
        "trap" => [
            &["a-tempo", "a-swing"],
            &["a-key"],
            &["form"],
            &["a-band", "themes", "plays"],
        ],
        _ => panic!("no styles of {genre}"),
    };
    for (g, words) in safe_groups.iter().enumerate() {
        let k = seed::mix(draw, g as u64) % parsed.len() as u64;
        let (_, forms) = &parsed[k as usize];
        for f in forms {
            if op_name(f).is_some_and(|n| words.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    out.join("\n")
}

/// Build a job-shuffled control style where `(drop-1, drop-2, finale)` are
/// permuted randomly by `draw`, plus a flat-jobs control where all 3 repeat `drop-1`.
fn shuffled_jobs_style(genre: &str, style: &str, draw: u64) -> String {
    let styles = match genre {
        "dubstep" => DUBSTEP_STYLES,
        "trap" => TRAP_STYLES,
        _ => panic!("no styles of {genre}"),
    };
    let text = styles.iter().find(|(k, _)| *k == style).unwrap().1;
    const PERMS: [[&str; 3]; 6] = [
        ["drop-1", "drop-2", "finale"],
        ["drop-1", "finale", "drop-2"],
        ["drop-2", "drop-1", "finale"],
        ["drop-2", "finale", "drop-1"],
        ["finale", "drop-1", "drop-2"],
        ["finale", "drop-2", "drop-1"],
    ];
    let p = PERMS[(seed::mix(draw, 0x70B5) % 6) as usize];
    text.replace("(scene drop-1 ", "(scene __D1__ ")
        .replace("(scene drop-2 ", "(scene __D2__ ")
        .replace("(scene finale ", "(scene __D3__ ")
        .replace("(scene __D1__ ", &format!("(scene {} ", p[0]))
        .replace("(scene __D2__ ", &format!("(scene {} ", p[1]))
        .replace("(scene __D3__ ", &format!("(scene {} ", p[2]))
}

fn flat_jobs_style(genre: &str, style: &str) -> String {
    let styles = match genre {
        "dubstep" => DUBSTEP_STYLES,
        "trap" => TRAP_STYLES,
        _ => panic!("no styles of {genre}"),
    };
    let text = styles.iter().find(|(k, _)| *k == style).unwrap().1;
    text.replace("(scene drop-2 ", "(scene drop-1 ")
        .replace("(scene finale ", "(scene drop-1 ")
}

#[derive(Clone, Copy)]
enum Mode {
    Style(&'static str),
    Mixed(u64),
    FlatJobs(&'static str),
    ShuffledJobs(&'static str, u64),
}

fn shelf_for(genre: &'static str, mode: Mode) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| {
        let styles_key = match genre {
            "dubstep" => "dubstep-styles",
            "trap" => "trap-styles",
            _ => "",
        };
        let prefix = match genre {
            "dubstep" => "style-dubstep-",
            "trap" => "style-trap-",
            _ => "",
        };
        if name == styles_key {
            return Some(match mode {
                Mode::Style(s) => format!("(let dialect '{s})"),
                Mode::Mixed(_) => "(let dialect 'mixed)".into(),
                Mode::FlatJobs(_) => "(let dialect 'flat)".into(),
                Mode::ShuffledJobs(_, _) => "(let dialect 'shufjobs)".into(),
            });
        }
        if name == format!("{prefix}mixed")
            && let Mode::Mixed(draw) = mode
        {
            return Some(mixed_style(genre, draw));
        }
        if name == format!("{prefix}flat")
            && let Mode::FlatJobs(s) = mode
        {
            return Some(flat_jobs_style(genre, s));
        }
        if name == format!("{prefix}shufjobs")
            && let Mode::ShuffledJobs(s, draw) = mode
        {
            return Some(shuffled_jobs_style(genre, s, draw));
        }
        books::shelf(name)
    }
}

/// Whether a style writes its songs wholly itself, scenes and all.
fn dubstep_writes_itself(genre: &str, style: &str) -> bool {
    let book = books::shelf(&books::kind_book(genre, style)).unwrap_or_default();
    book.contains("(op whole-song ")
}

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

fn write_mode(genre: &'static str, mode: Mode, number: u64) -> Result<(String, Song), String> {
    let (mode, still) = match mode {
        Mode::FlatJobs(s) if dubstep_writes_itself(genre, s) => (Mode::Style(s), true),
        // (Its drops are put in another order where they are counted.)
        Mode::ShuffledJobs(s, _) if dubstep_writes_itself(genre, s) => (Mode::Style(s), false),
        other => (other, false),
    };
    let shelf = shelf_for(genre, mode);
    let mut pg = books::written(genre, number, shelf.clone())?;
    if still {
        pg = dubstep_unrewritten(&pg);
    }
    let s = song("page", &pg, shelf).map_err(|f| format!("{genre} {number} eval: {f}\n{pg}"))?;
    Ok((pg, s))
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

fn told_apart(rows: &[(usize, Vec<f64>)]) -> (f64, Vec<f64>) {
    let dims = rows.first().map_or(0, |r| r.1.len());
    let n = rows.len() as f64;
    let mut z: Vec<Vec<f64>> = rows.iter().map(|r| r.1.clone()).collect();
    for d in 0..dims {
        let mean = rows.iter().map(|r| r.1[d]).sum::<f64>() / n;
        let sd = (rows.iter().map(|r| (r.1[d] - mean).powi(2)).sum::<f64>() / n).sqrt();
        for row in &mut z {
            row[d] = if sd > 1e-9 { (row[d] - mean) / sd } else { 0.0 };
        }
    }
    let classes = rows.iter().map(|r| r.0).max().map_or(0, |m| m + 1);
    let (mut right, mut per, mut of) = (0usize, vec![0.0_f64; classes], vec![0.0_f64; classes]);
    for (i, (label, _)) in rows.iter().enumerate() {
        let mut near: Vec<(f64, usize)> = (rows.iter().enumerate())
            .filter(|(j, _)| *j != i)
            .map(|(j, r)| {
                let d: f64 = (z[i].iter().zip(&z[j])).map(|(a, b)| (a - b).powi(2)).sum();
                (d, r.0)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut votes = vec![0usize; classes];
        for x in near.iter().take(3) {
            votes[x.1] += 1;
        }
        let best = *votes.iter().max().unwrap();
        let guess = near.iter().take(3).find(|x| votes[x.1] == best).unwrap().1;
        of[*label] += 1.0;
        if guess == *label {
            right += 1;
            per[*label] += 1.0;
        }
    }
    let recall = per
        .iter()
        .zip(&of)
        .map(|(r, o)| r / o.max(1.0_f64))
        .collect();
    (right as f64 / n, recall)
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
                    if matches!(part, "sub" | "wub" | "growl" | "low808") {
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
            let most = if matches!(part, "wub" | "growl") {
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
        match part {
            Part::Wobble(w) => {
                for n in &w.notes {
                    let p = n.v.pitch.get();
                    if !(24..=72).contains(&p) {
                        return Err(format!("score wobble {name} pitch {p} outside 24..=72"));
                    }
                }
            }
            Part::Voiced { .. } => {}
            _ => {}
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
    let one = asks.len() == 1 && asks.iter().all(|w| matches!(*w, "growl" | "wub"));
    if !one || asks.iter().any(|w| begins.contains(w)) {
        return Err(format!("{asks:?} ask at {line:?}, and {begins:?} begin"));
    }
    Ok(())
}

/// L4: dubstep drop-gap law (100% of drops preceded by >= 0.5 bar with <= 1 quiet player).
/// But where the page itself says that one of the two basses asks before a drop,
/// `(asks 4 growl wub)`: there nobody is heard for as long but that one, who is
/// not the one that begins.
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
    let half_bar = Q::ratio::<1, 2>();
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
        let gap_start = prev_to.minus(half_bar).unwrap().max(*prev_from);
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
            .any(|p| matches!(*p, "drums" | "sub" | "wub" | "growl" | "tape"));
        if active.len() <= 1 && !loud {
            with_gap += 1;
        } else {
            return Err(format!(
                "drop at {:?} after {prev_role} active in last 1/2 bar: {active:?}",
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

fn phrase_text(pg: &str, name: &str) -> String {
    let key = format!("(phrase {name} ");
    let Some(i) = pg.find(&key) else {
        return String::new();
    };
    let rest = &pg[i..];
    rest.split("\n\n").next().unwrap_or("").to_owned()
}

fn form_sig(pg: &str) -> String {
    // (As it is played: a scene can be written in the song, or have a name.)
    super::scenes(pg)
        .iter()
        .map(|s| {
            let mut who: Vec<&str> = (s.lines.iter().filter_map(|l| l.head()))
                .filter(|h| !matches!(*h, "over" | "out" | "breath" | "at"))
                .collect();
            who.sort_unstable();
            format!("{}:{}:{}", s.bars, s.role, who.join(","))
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn run_genre_suite(
    genre: &'static str,
    styles: &'static [(&'static str, &'static str)],
    tune_name: &str,
    bass_names: &[&str],
) -> String {
    let mut log = String::new();
    let mut rows: Vec<(usize, Vec<f64>)> = Vec::new();
    let mut ctrl_rows: Vec<(usize, Vec<f64>)> = Vec::new();
    let mut singable_ok = 0usize;
    let mut lean_ok = 0usize;
    let mut sung_count = 0usize;
    let mut three_jobs_ok = 0usize;
    let mut arc_ok = 0usize;
    let mut flat_jobs_ok = 0usize;
    let mut shuf_arc_ok = 0usize;
    let (mut arc_as_before, mut arc_whole) = (0usize, 0usize);
    let mut drops_total = 0usize;
    let mut drops_gapped = 0usize;
    let mut trap_bass_ok = 0usize;
    let mut trap_other_ok = 0usize;
    let mut trap_leaves_ok = 0usize;
    let mut min_dur = f64::INFINITY;
    let mut max_dur = 0.0f64;

    for (idx, &(style, _)) in styles.iter().enumerate() {
        let mut ways: BTreeMap<String, usize> = BTreeMap::new();
        let mut tunes: BTreeMap<String, usize> = BTreeMap::new();
        let mut forms: BTreeMap<String, usize> = BTreeMap::new();
        let mut s_three = 0usize;
        let mut s_arc = 0usize;
        let mut s_sing = 0usize;
        let mut s_dur_min = f64::INFINITY;
        let mut s_dur_max = 0.0f64;

        for n in 500..560u64 {
            let (pg, s) = write_mode(genre, Mode::Style(style), n)
                .unwrap_or_else(|e| panic!("{genre}/{style} {n}: {e}"));
            let (sc, said) =
                play::score(&s).unwrap_or_else(|e| panic!("{genre}/{style} {n} score: {e:?}"));
            assert!(
                said.is_empty(),
                "{genre}/{style} {n} score warnings: {said:?}"
            );
            let secs = duration_secs(&s);
            min_dur = min_dur.min(secs);
            max_dur = max_dur.max(secs);
            s_dur_min = s_dur_min.min(secs);
            s_dur_max = s_dur_max.max(secs);
            assert!(
                (95.0..=215.0).contains(&secs),
                "{genre}/{style} {n} duration {secs:.1}s out of 95..=215"
            );
            check_bass_floor(&s, &sc, bass_names)
                .unwrap_or_else(|e| panic!("{genre}/{style} {n}: {e}"));

            if n < 540 {
                rows.push((idx, features(&s)));
                // (A style that writes itself calls its tune `theme`.)
                let whole = dubstep_writes_itself(genre, style);
                let tune_name = if whole { "theme" } else { tune_name };
                if main_tune_singable(&pg, tune_name) {
                    singable_ok += 1;
                    s_sing += 1;
                }
                if uses_sung_voice(&pg) {
                    sung_count += 1;
                }
                let f = facts::facts("page", &pg, books::shelf).unwrap();
                let judged = facts::judge(CLAIMS, f).unwrap();
                if judged
                    .iter()
                    .find(|c| c.said == "whoever leans, leans on the chord")
                    .is_some_and(|c| c.holds)
                {
                    lean_ok += 1;
                }
                let (d3, mut a3) = has_three_different_jobs_and_arc(&s);
                let drops = dubstep_jobs_in(&s, &dubstep_hard_spans(&s, true));
                if whole {
                    arc_as_before += usize::from(a3);
                    arc_whole += 1;
                    a3 = dubstep_drops_pay_off(&drops);
                }
                if d3 {
                    three_jobs_ok += 1;
                    s_three += 1;
                }
                if a3 {
                    arc_ok += 1;
                    s_arc += 1;
                }
                // DubstepJob controls (first 10 per style = 50 per genre).
                if n < 510 {
                    let (_, sf) = write_mode(genre, Mode::FlatJobs(style), n).unwrap();
                    if has_three_different_jobs_and_arc(&sf).0 {
                        flat_jobs_ok += 1;
                    }
                    let (_, sh) =
                        write_mode(genre, Mode::ShuffledJobs(style, (idx as u64) * 100 + n), n)
                            .unwrap();
                    let shuffled = if whole {
                        let mut other: Vec<(u64, DubstepJob)> = (drops.iter().enumerate())
                            .map(|(k, j)| (seed::mix(seed::mix(n, 0x70B5), k as u64), j.clone()))
                            .collect();
                        other.sort_by_key(|o| o.0);
                        dubstep_drops_pay_off(&other.into_iter().map(|o| o.1).collect::<Vec<_>>())
                    } else {
                        has_three_different_jobs_and_arc(&sh).1
                    };
                    if shuffled {
                        shuf_arc_ok += 1;
                    }
                }
                if genre == "dubstep" {
                    let (d, g) = dubstep_drop_gap_ok(&s, &pg)
                        .unwrap_or_else(|e| panic!("dubstep/{style} {n}: {e}"));
                    drops_total += d;
                    drops_gapped += g;
                } else {
                    let (rest, bm, of, leaves) = trap_conversation_stats(&s);
                    assert!(
                        rest >= 0.20,
                        "trap/{style} {n} lead rest share {rest:.2} < 0.20"
                    );
                    if bm {
                        trap_bass_ok += 1;
                    }
                    if of {
                        trap_other_ok += 1;
                    }
                    if leaves {
                        trap_leaves_ok += 1;
                    }
                }
                *ways.entry(phrase_text(&pg, "way")).or_default() += 1;
                *tunes.entry(phrase_text(&pg, tune_name)).or_default() += 1;
                *forms.entry(form_sig(&pg)).or_default() += 1;

                // Shuffled-contract control song. (Where every style writes
                // its songs wholly itself there are no parts to mix: the same
                // songs, each under a style dealt to it.)
                let draw = (idx as u64) * 1000 + n;
                if styles.iter().all(|(s, _)| dubstep_writes_itself(genre, s)) {
                    let dealt = (seed::mix(draw, 0xDEA1) % styles.len() as u64) as usize;
                    ctrl_rows.push((dealt, features(&s)));
                } else {
                    let (_, sc_ctrl) = write_mode(genre, Mode::Mixed(draw), n)
                        .unwrap_or_else(|e| panic!("{genre} ctrl {draw}: {e}"));
                    ctrl_rows.push((idx, features(&sc_ctrl)));
                }
            }
        }
        let max_share =
            |m: &BTreeMap<String, usize>| m.values().copied().max().unwrap_or(0) as f64 / 40.0;
        log.push_str(&format!(
            "  {style:<10} sing={s_sing:>2}/40 3jobs={s_three:>2}/40 arc={s_arc:>2}/40 dur={s_dur_min:.0}..{s_dur_max:.0}s uniq(way={}/{:.2},tune={}/{:.2},form={}/{:.2})\n",
            ways.len(),
            max_share(&ways),
            tunes.len(),
            max_share(&tunes),
            forms.len(),
            max_share(&forms),
        ));
    }

    let (acc, recalls) = told_apart(&rows);
    let (ctrl_acc, _) = told_apart(&ctrl_rows);
    let rec_str: Vec<String> = styles
        .iter()
        .zip(&recalls)
        .map(|((name, _), r)| format!("{name}={r:.2}"))
        .collect();
    log.push_str(&format!(
        "{genre} SUMMARY: acc={acc:.3} [{}] ctrl_acc={ctrl_acc:.3} sing={singable_ok}/200 lean={lean_ok}/200 sung={sung_count}/200 3jobs={three_jobs_ok}/200 arc={arc_ok}/200 (flat_ctrl={flat_jobs_ok}/50, shuf_arc_ctrl={shuf_arc_ok}/50) dur={min_dur:.1}..{max_dur:.1}s\n",
        rec_str.join(", ")
    ));
    if arc_whole > 0 {
        log.push_str(&format!(
            "  of the {arc_whole} songs written whole, by hard sections and not drops: arc={arc_as_before}\n"
        ));
    }
    if genre == "dubstep" {
        log.push_str(&format!(
            "  dubstep drop-gaps: {drops_gapped}/{drops_total}\n"
        ));
    } else {
        log.push_str(&format!(
            "  trap conv: bass_moves={trap_bass_ok}/200 other_fills={trap_other_ok}/200 hook_leaves={trap_leaves_ok}/200\n"
        ));
    }
    println!("{log}");

    // Assertions (pre-registered marks in genres-b.md):
    assert!(acc >= 0.70, "{genre} acc {acc:.3} < 0.70\n{log}");
    for ((name, _), &r) in styles.iter().zip(&recalls) {
        assert!(r >= 0.50, "{genre}/{name} recall {r:.3} < 0.50\n{log}");
    }
    assert!(
        ctrl_acc <= 0.35,
        "{genre} ctrl_acc {ctrl_acc:.3} > 0.35\n{log}"
    );
    assert!(
        singable_ok >= 160,
        "{genre} singable {singable_ok}/200 < 160\n{log}"
    );
    assert!(
        sung_count <= 33,
        "{genre} sung {sung_count}/200 > 33\n{log}"
    );
    assert!(
        three_jobs_ok >= 180,
        "{genre} 3-jobs {three_jobs_ok}/200 < 180\n{log}"
    );
    assert!(
        arc_ok >= 180,
        "{genre} payoff-arc {arc_ok}/200 < 180\n{log}"
    );
    assert!(
        flat_jobs_ok <= 2,
        "{genre} flat-jobs control {flat_jobs_ok}/50 > 2\n{log}"
    );
    assert!(
        shuf_arc_ok <= 20,
        "{genre} shuf-arc control {shuf_arc_ok}/50 > 20\n{log}"
    );
    if genre == "dubstep" {
        assert!(drops_total > 0 && drops_gapped == drops_total, "{log}");
    } else {
        assert!(
            trap_bass_ok >= 180,
            "trap bass_moves {trap_bass_ok}/200\n{log}"
        );
        assert!(
            trap_other_ok >= 180,
            "trap other_fills {trap_other_ok}/200\n{log}"
        );
        assert!(
            trap_leaves_ok == 200,
            "trap hook_leaves {trap_leaves_ok}/200\n{log}"
        );
    }
    log
}

#[test]
fn genres_b_dubstep_marks_and_laws() {
    run_genre_suite("dubstep", DUBSTEP_STYLES, "voice", &["sub", "wub", "growl"]);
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
        let question = "(seam climb drop (asks 4 growl wub)";
        if !text.contains(question) {
            continue;
        }
        asked += 1;
        let bare = super::seams::without(&text, None).0;
        let company = text.replace(question, "(seam climb drop (already 4 growl)");
        let refused = |wrong: &str| dubstep_drop_gap_ok(&of(wrong), wrong).is_err();
        assert!(refused(&bare) && refused(&company), "{n}\n{text}");
        // (One of the two begins, and asks in vain.)
        let by = |who: &str| text.replace(question, &format!("(seam climb drop (asks 4 {who})"));
        assert!(refused(&by("growl")) || refused(&by("wub")), "{n}\n{text}");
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
                    && matches!(e.part.as_deref(), Some("wub" | "growl")) =>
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
    // (A hole: a beat and more of nobody at all, right before a scene.)
    let holes = seams.iter().filter(|(at, ..)| {
        let from = at.minus(Q::ratio::<1, 4>()).unwrap();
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

/// Whether a style writes its songs itself, and what its tune is called.
fn trap_tune(style: &str) -> (bool, &'static str) {
    let text = TRAP_STYLES.iter().find(|s| s.0 == style).unwrap().1;
    let own = text.contains("(op whole-song ");
    (own, if own { "theme" } else { "hook" })
}

fn trap_song(style: &str, n: u64) -> (String, Song) {
    let pg = books::write_as("trap", style, n).unwrap_or_else(|e| panic!("trap/{style} {n}: {e}"));
    let s = song("page", &pg, books::shelf).unwrap_or_else(|e| panic!("trap/{style} {n}: {e}"));
    (pg, s)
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
        let (own, tune) = trap_tune(style);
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
            sing += usize::from(main_tune_singable(&pg, tune));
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
            "  {style:<10} own={own} sing={sing} 3jobs={three} arc={arc} bass={bass} other={other} leaves={leaves} forms={} {shortest:.0}..{longest:.0}s\n",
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
        if own {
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
            log +=
                &format!("  {style:<10} caught with its drops left as they are: {caught} of 10\n");
            if caught < 8 {
                wrong.push(format!("{style}: a drop without a job is not caught"));
            }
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
    out.push_str(&run_genre_suite(
        "dubstep",
        DUBSTEP_STYLES,
        "voice",
        &["sub", "wub", "growl"],
    ));
    out.push('\n');
    out.push_str(&trap_marks());
    panic!("{out}");
}
