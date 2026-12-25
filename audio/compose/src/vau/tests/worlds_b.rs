//! The worlds of worlds-b: melodic, mashcore, lolicore, neurofunk, raggacore.
//! Told apart by what is played (rhythm, harmony, form; never names,
//! instruments or tempo), and held to the shared marks agreed in
//! ~/code/notes/gameta-open/vau/better/worlds-a.md and worlds-b.md.

use crate::pattern::time::Q;
use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{books, facts, play, song, tape};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Instant;
use synth::instruments::node::Drum;

const MINE: [&str; 5] = ["melodic", "mashcore", "lolicore", "neurofunk", "raggacore"];
const ORIGINAL: &str = include_str!("../../../songs/worlds/original.vau");

/// The nine contract words in the five groups shuffled together for the control.
const GROUPS: [&[&str]; 5] = [
    &["a-tempo"],
    &["a-meter"],
    &["a-key"],
    &["form"],
    &["themes", "a-band", "kit", "plays", "cut"],
];

#[derive(Clone, Copy)]
enum Draw {
    World(&'static str),
    /// Each group of words drawn from one of the five worlds by this number.
    Mixed(u64),
    /// The book before there were worlds.
    Original,
}

fn op_name(n: &Node) -> Option<&str> {
    (n.head() == Some("op")).then(|| n.list()?.get(1)?.word())?
}

/// A world assembled by shuffling the five contract-word groups across MINE.
fn mixed(draw: u64) -> String {
    let worlds: Vec<(&str, Vec<Node>)> = (books::WORLDS.iter())
        .filter(|(w, _)| MINE.contains(w))
        .map(|(w, text)| (*w, read(w, text).unwrap()))
        .collect();
    let contract: Vec<&str> = GROUPS.iter().flat_map(|g| g.iter().copied()).collect();
    let mut out = Vec::new();
    for (_, forms) in &worlds {
        for f in forms {
            if op_name(f).is_some_and(|n| !contract.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    for (g, words) in GROUPS.iter().enumerate() {
        let k = seed::mix(draw, g as u64) % worlds.len() as u64;
        let (_, forms) = &worlds[k as usize];
        for f in forms {
            if op_name(f).is_some_and(|n| words.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    out.join("\n")
}

/// The shelf with the world forced to `d`.
fn shelf_for(d: Draw) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| match (name, d) {
        ("worlds", Draw::World(w)) => Some(format!("(let dialect '{w})")),
        ("worlds", Draw::Mixed(_)) => Some("(let dialect 'mixed)".into()),
        ("worlds", Draw::Original) => Some("(let dialect 'original)".into()),
        ("world-mixed", Draw::Mixed(n)) => Some(mixed(n)),
        ("world-original", Draw::Original) => Some(ORIGINAL.into()),
        ("breakcore", Draw::Original) => books::shelf("breakcore").map(|t| {
            t.replace("(use \"scene\")\n", "")
                .replace("(scenes bpm meter)", "(scenes meter)")
        }),
        _ => books::shelf(name),
    }
}

/// The page breakcore song `number` writes when its world is forced to `d`.
fn written(d: Draw, number: u64) -> Result<String, String> {
    let shelf = shelf_for(d);
    let text = shelf("breakcore").ok_or("no breakcore")?;
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text("breakcore"), number);
    ev.number = number;
    ev.book = seed::from_text("breakcore");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let told = |f: crate::vau::read::Fault| format!("{number}: {f}");
    ev.learn(crate::vau::WORDS, &here).map_err(told)?;
    ev.text("breakcore", &text, &here).map_err(told)?;
    let call = read("breakcore", "(write)").map_err(told)?;
    match ev.eval(&call[0], &here).map_err(told)? {
        Value::Code(c) => {
            let all = c.list().unwrap_or_default().iter().skip(1).cloned();
            Ok(page(&crate::vau::metre::fitted(all.collect())))
        }
        other => Err(format!("{number}: wrote {}", other.kind())),
    }
}

struct Played {
    page: String,
    song: play::Song,
}

fn played(d: Draw, number: u64) -> Result<Played, String> {
    let page = written(d, number)?;
    let s = song("page", &page, shelf_for(d)).map_err(|e| format!("{number}: {e}"))?;
    play::score(&s).map_err(|e| format!("{number}: {}", e.0))?;
    Ok(Played { page, song: s })
}

fn tick(t: Q) -> i64 {
    (t.to_f64() * 3840.0).round() as i64
}

// ---- Blinded feature vector (no names, instruments, or tempo) ---------------

fn strikes(drums: &[Drum], m: &crate::vau::music::Music) -> Vec<usize> {
    let text = tape::struck(drums, m).unwrap_or_default().replace('|', "");
    (text.chars().enumerate())
        .filter(|(_, c)| *c != '-')
        .map(|(i, _)| i)
        .collect()
}

/// Rhythm, harmony and form of a song: matches worlds_a.rs exactly.
fn features(s: &play::Song) -> Vec<f64> {
    let m = &s.music;
    let bars = m.len.0.to_f64().max(1.0);
    let kick = strikes(&[Drum::Kick], m);
    let snare = strikes(&[Drum::Snare], m);
    let all = strikes(
        &[
            Drum::Kick,
            Drum::Snare,
            Drum::Ghost,
            Drum::Clap,
            Drum::Hat,
            Drum::OpenHat,
            Drum::Ride,
            Drum::Crash,
            Drum::China,
            Drum::HighTom,
            Drum::MidTom,
            Drum::FloorTom,
            Drum::Timpani,
        ],
        m,
    );
    let at = |i: &usize, k: usize| i % 16 == k;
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

/// Leave-one-out, three nearest, z-scored: overall accuracy and per-world recall.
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
    let worlds = rows.iter().map(|r| r.0).max().map_or(0, |m| m + 1);
    let (mut right, mut per, mut of) = (0usize, vec![0.0_f64; worlds], vec![0.0_f64; worlds]);
    for (i, (label, _)) in rows.iter().enumerate() {
        let mut near: Vec<(f64, usize)> = (rows.iter().enumerate())
            .filter(|(j, _)| *j != i)
            .map(|(j, r)| {
                let d: f64 = (z[i].iter().zip(&z[j])).map(|(a, b)| (a - b).powi(2)).sum();
                (d, r.0)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut votes = vec![0usize; worlds];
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

// ---- Quality marks ----------------------------------------------------------

fn theme(p: &Played, d: Draw) -> Option<Vec<(Q, Q, f32)>> {
    let start = p.page.find("(song ")?;
    let key = p.page[start..].find("(key ")?;
    let end = p.page[start + key..].find(')')?;
    let key = &p.page[start + key..start + key + end + 1];
    let text = format!(
        "{}\n(song t (bpm 120) {key} (players (lead cello) (saw cello)) (section 16 full (lead theme)))",
        &p.page[..start]
    );
    let s = song("t", &text, shelf_for(d)).ok()?;
    let mut top: BTreeMap<i64, (Q, Q, f32)> = BTreeMap::new();
    for e in &s.music.events {
        if let What::Note { pitch, .. } = e.what {
            let x = top.entry(tick(e.at)).or_insert((e.at, e.len, pitch));
            if pitch > x.2 {
                *x = (e.at, e.len, pitch);
            }
        }
    }
    Some(top.into_values().collect())
}

fn singable(t: &[(Q, Q, f32)]) -> Result<(), String> {
    let d: Vec<f32> = t.windows(2).map(|w| w[1].2 - w[0].2).collect();
    let k = d.len().max(1) as f64;
    let steps = d.iter().filter(|x| x.abs() <= 2.0).count() as f64 / k;
    let leaps = d.iter().filter(|x| x.abs() > 7.0).count() as f64 / k;
    let held = t
        .iter()
        .any(|x| x.1 >= Q::bars(1).over(Q::bars(4)).unwrap());
    let cells: Vec<String> = (0..t.len().saturating_sub(3))
        .map(|i| {
            let w = &t[i..i + 4];
            let iv: Vec<String> = w
                .windows(2)
                .map(|p| format!("{}", p[1].2 - p[0].2))
                .collect();
            let ls: Vec<String> = w.iter().map(|x| format!("{}", x.1.to_f64())).collect();
            format!("{iv:?}{ls:?}")
        })
        .collect();
    let twice = cells
        .iter()
        .enumerate()
        .any(|(i, c)| cells[i + 1..].contains(c));
    let peak = t.iter().map(|x| x.2).fold(f32::MIN, f32::max);
    let peaks = t.iter().filter(|x| x.2 == peak).count();
    let mut no = Vec::new();
    if steps < 0.5 {
        no.push(format!("steps {steps:.2}"));
    }
    if leaps > 0.1 {
        no.push(format!("leaps {leaps:.2}"));
    }
    if !held {
        no.push("nothing held".into());
    }
    if !twice {
        no.push("no idea said twice".into());
    }
    if peaks != 1 {
        no.push(format!("{peaks} peaks"));
    }
    if no.is_empty() {
        Ok(())
    } else {
        Err(no.join(", "))
    }
}

fn silent(p: &Played) -> Vec<String> {
    let Ok(trees) = read("page", &p.page) else {
        return vec!["unreadable".into()];
    };
    let players: Vec<&str> = p.song.players.iter().map(|x| &*x.name).collect();
    let sections: Vec<&Node> = (trees.iter())
        .filter(|t| t.head() == Some("song"))
        .flat_map(|t| t.list().unwrap_or_default())
        .filter(|t| t.head() == Some("section"))
        .collect();
    let mut out = Vec::new();
    for (k, s) in sections.iter().enumerate() {
        for l in s.list().unwrap_or_default() {
            if !l.head().is_some_and(|h| players.contains(&h)) {
                continue;
            }
            let heard = p.song.music.events.iter().any(|e| {
                e.line.as_ref() == Some(&l.at)
                    && matches!(e.what, What::Note { .. } | What::Hit { .. } | What::Read(_))
            });
            if !heard {
                out.push(format!("section {} {}", k + 1, l.head().unwrap_or("")));
            }
        }
    }
    out
}

fn leans_on_the_chord(p: &Played, d: Draw) -> bool {
    let Ok(f) = facts::facts("page", &p.page, shelf_for(d)) else {
        return false;
    };
    let Ok(claims) = facts::judge(crate::vau::CLAIMS, f) else {
        return false;
    };
    (claims.iter()).any(|c| c.said == "whoever leans, leans on the chord" && c.holds)
}

fn phrase_text(page_text: &str, name: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    trees
        .iter()
        .find(|t| {
            t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some(name)
        })
        .map(ToString::to_string)
        .unwrap_or_default()
}

fn role_sequence(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    let Some(song_node) = trees.iter().find(|t| t.head() == Some("song")) else {
        return String::new();
    };
    song_node
        .list()
        .unwrap_or_default()
        .iter()
        .filter(|n| n.head() == Some("section"))
        .map(|s| {
            s.list()
                .unwrap_or_default()
                .get(2)
                .map(ToString::to_string)
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join("-")
}

fn theme_rhythm(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    let Some(ph) = trees.iter().find(|t| {
        t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some("theme")
    }) else {
        return String::new();
    };
    let Some(tune) = ph.list().and_then(|l| l.get(2)) else {
        return String::new();
    };
    tune.list()
        .unwrap_or_default()
        .iter()
        .skip(1)
        .map(|n| match n.list() {
            Some(l) => {
                let kind = if l.first().and_then(Node::word) == Some("-") {
                    "-"
                } else {
                    "N"
                };
                let len = l
                    .get(1)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "1".into());
                format!("{kind}:{len}")
            }
            None => "N:1".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn drum_phrases(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    trees
        .iter()
        .filter(|t| t.head() == Some("phrase") && t.to_string().contains("(grid"))
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" | ")
}

fn max_share(items: &[String]) -> (usize, f64) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for x in items {
        *counts.entry(x.as_str()).or_default() += 1;
    }
    let top = counts.values().copied().max().unwrap_or(0);
    (counts.len(), top as f64 / items.len().max(1) as f64)
}

fn form_signature(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    let Some(song_node) = trees.iter().find(|t| t.head() == Some("song")) else {
        return String::new();
    };
    song_node
        .list()
        .unwrap_or_default()
        .iter()
        .filter(|n| n.head() == Some("section"))
        .map(|s| {
            let l = s.list().unwrap_or_default();
            let bars = l.get(1).map(ToString::to_string).unwrap_or_default();
            let role = l.get(2).map(ToString::to_string).unwrap_or_default();
            format!("{bars}:{role}")
        })
        .collect::<Vec<_>>()
        .join("|")
}

// ---- The marks --------------------------------------------------------------

const NUMBERS: std::ops::Range<u64> = 500..540;

struct Of {
    played: Vec<Played>,
    faults: Vec<String>,
    secs: f64,
}

fn all_of(d: Draw, numbers: impl Iterator<Item = u64>) -> Of {
    let t = Instant::now();
    let mut of = Of {
        played: Vec::new(),
        faults: Vec::new(),
        secs: 0.0,
    };
    for n in numbers {
        match played(d, n) {
            Ok(p) => of.played.push(p),
            Err(e) => of.faults.push(e),
        }
    }
    of.secs = t.elapsed().as_secs_f64();
    of
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn marks() -> (Vec<String>, Vec<String>) {
    let (mut said, mut failed) = (Vec::new(), Vec::new());
    let mut check = |ok: bool, line: String| {
        if !ok {
            failed.push(line.clone());
        }
        said.push(format!("{} {line}", if ok { "ok  " } else { "FAIL" }));
    };
    let original = all_of(Draw::Original, NUMBERS);
    let ours: Vec<(usize, Of)> = (MINE.iter().enumerate())
        .map(|(k, w)| (k, all_of(Draw::World(w), NUMBERS)))
        .collect();

    // Q4: every song writes and plays (500..540, plus 540..560).
    for (k, of) in &ours {
        let extra = all_of(Draw::World(MINE[*k]), 540..560);
        let ok = of.faults.is_empty() && extra.faults.is_empty();
        check(
            ok,
            format!(
                "Q4 {} plays {}/60 {:?}",
                MINE[*k],
                of.played.len() + extra.played.len(),
                of.faults.first().or(extra.faults.first())
            ),
        );
    }

    // Main: told apart, and not when the contract words are shuffled.
    let rows: Vec<(usize, Vec<f64>)> = (ours.iter())
        .flat_map(|(k, of)| of.played.iter().map(|p| (*k, features(&p.song))))
        .collect();
    let (acc, recall) = told_apart(&rows);
    let recall_s: Vec<String> = (MINE.iter().zip(&recall))
        .map(|(w, r)| format!("{w} {r:.2}"))
        .collect();
    check(
        acc >= 0.7 && recall.iter().all(|r| *r >= 0.5),
        format!(
            "MAIN told apart {acc:.3} (chance 0.20), recall {}",
            recall_s.join(" ")
        ),
    );
    let mut aside = Vec::new();
    for (what, from, to) in [("rhythm", 0, 7), ("harmony", 7, 23), ("form", 23, 29)] {
        let part: Vec<(usize, Vec<f64>)> = (rows.iter())
            .map(|(k, f)| (*k, f.get(from..to).unwrap_or_default().to_vec()))
            .collect();
        aside.push(format!("     {what} alone {:.3}", told_apart(&part).0));
    }
    let mut shuffled = Vec::new();
    for (k, _) in MINE.iter().enumerate() {
        for n in NUMBERS {
            let draw = seed::mix(seed::from_text(MINE[k]), n);
            if let Ok(p) = played(Draw::Mixed(draw), n) {
                shuffled.push((k, features(&p.song)));
            }
        }
    }
    let (control, _) = told_apart(&shuffled);
    check(
        control <= 0.35 && shuffled.len() == 200,
        format!(
            "CONTROL shuffled words told apart {control:.3} of {} songs",
            shuffled.len()
        ),
    );

    // Q1: the tunes can be sung.
    for (k, of) in &ours {
        let d = Draw::World(MINE[*k]);
        let fails: Vec<String> = (of.played.iter())
            .filter_map(|p| match theme(p, d) {
                Some(t) => singable(&t).err(),
                None => Some("no theme".into()),
            })
            .collect();
        let share = 1.0 - fails.len() as f64 / of.played.len().max(1) as f64;
        check(
            share >= 0.8,
            format!("Q1 {} singable {share:.2} {:?}", MINE[*k], fails.first()),
        );
    }

    // Q2: no more clashes than the original.
    let rate = |of: &Of, d: Draw| {
        of.played
            .iter()
            .filter(|p| leans_on_the_chord(p, d))
            .count() as f64
            / of.played.len().max(1) as f64
    };
    let was = rate(&original, Draw::Original);
    for (k, of) in &ours {
        let r = rate(of, Draw::World(MINE[*k]));
        check(
            r >= was - 0.05,
            format!(
                "Q2 {} leans on the chord {r:.2} (original {was:.2})",
                MINE[*k]
            ),
        );
    }

    // Q3: nobody named is silent.
    for (k, of) in &ours {
        let quiet: Vec<String> = of.played.iter().flat_map(silent).collect();
        check(
            quiet.is_empty(),
            format!(
                "Q3 {} silent lines {} {:?}",
                MINE[*k],
                quiet.len(),
                quiet.first()
            ),
        );
    }

    // Q5, Q6: readable pages, no slower to write.
    let size = |of: &Of| median(of.played.iter().map(|p| p.page.len() as f64).collect());
    let (was_size, was_secs) = (size(&original), original.secs);
    for (k, of) in &ours {
        let s = size(of);
        check(
            s <= 1.5 * was_size,
            format!("Q5 {} page {s:.0} bytes (original {was_size:.0})", MINE[*k]),
        );
        check(
            // (The editor thinks for a tenth of a second a song, and the radio
            // writes the next one while minutes of this one play: a quarter of a
            // second each is the budget, not what a book without it took.)
            // (As in worlds_a: on a busy machine, against the first book's time
            // beside it.)
            of.secs <= (0.25 * 40.0f64).max(10.0 * was_secs),
            format!(
                "Q6 {} {:.2} s for 40 (original {was_secs:.2})",
                MINE[*k], of.secs
            ),
        );
    }

    // Q7: two songs of one world differ in tune, chords, and form.
    for (k, of) in &ours {
        let ways: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "way"))
            .collect();
        let themes: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "theme"))
            .collect();
        let forms: Vec<String> = of.played.iter().map(|p| form_signature(&p.page)).collect();
        let roles: Vec<String> = of.played.iter().map(|p| role_sequence(&p.page)).collect();
        let drums: Vec<String> = of.played.iter().map(|p| drum_phrases(&p.page)).collect();
        let trhy: Vec<String> = of.played.iter().map(|p| theme_rhythm(&p.page)).collect();
        let bass: Vec<String> = of
            .played
            .iter()
            .map(|p| phrase_text(&p.page, "deep"))
            .collect();
        let uniq = |v: &[String]| v.iter().collect::<BTreeSet<_>>().len();
        let diff = |v: &[String]| v.windows(2).filter(|w| w[0] != w[1]).count();
        let (uw, ut, uf) = (uniq(&ways), uniq(&themes), uniq(&forms));
        let (dw, dt, df) = (diff(&ways), diff(&themes), diff(&forms));
        check(
            uw >= 25 && ut >= 25 && dw >= 32 && dt >= 32 && df >= 25,
            format!(
                "Q7 {} variety uniq(way/theme/form)={uw}/{ut}/{uf} adj_diff={dw}/{dt}/{df}/39",
                MINE[*k]
            ),
        );
        let (nf, sf) = max_share(&forms);
        let (nr, sr) = max_share(&roles);
        let (nd, sd) = max_share(&drums);
        let (nw, sw) = max_share(&ways);
        let (nt, st) = max_share(&trhy);
        let (nb, sb) = max_share(&bass);
        aside.push(format!(
            "     DIV {:<9} forms={nf}({sf:.2}) roles={nr}({sr:.2}) drums={nd}({sd:.2}) chords={nw}({sw:.2}) theme_rhy={nt}({st:.2}) bass_rhy={nb}({sb:.2})",
            MINE[*k]
        ));
    }

    // Voices hired across all 200 songs (every sung preset in synth).
    let voice_names: BTreeSet<String> = synth::instruments::node::sung::PRESETS
        .iter()
        .map(|p| p.name.replace(' ', "-"))
        .collect();
    let mut voice_by_world = Vec::new();
    let mut total_voices = 0usize;
    for (k, of) in &ours {
        let count = of
            .played
            .iter()
            .filter(|p| hired_voice(&p.page, &voice_names).is_some())
            .count();
        total_voices += count;
        voice_by_world.push(format!("{}={count}", MINE[*k]));
    }
    check(
        total_voices <= 33,
        format!(
            "VOICES hired {total_voices}/200 ({})",
            voice_by_world.join(" ")
        ),
    );

    said.extend(aside);
    (said, failed)
}

fn hired_voice(page_text: &str, voice_names: &BTreeSet<String>) -> Option<String> {
    let trees = read("page", page_text).ok()?;
    let song_node = trees.iter().find(|t| t.head() == Some("song"))?;
    let players = song_node
        .list()?
        .iter()
        .find(|n| n.head() == Some("players"))?;
    for p in players.list()?.iter().skip(1) {
        if let Some(inst) = p.list()?.get(1).and_then(|n| n.word())
            && voice_names.contains(inst)
        {
            return Some(inst.to_owned());
        }
    }
    None
}

fn rewrite_where_bass(node: &Node, mode: &str) -> Node {
    if node.head() == Some("where")
        && let Some(items) = node.list()
        && items.len() == 4
        && items[1].to_string() == "(edits any (their drums))"
    {
        return match mode {
            "plain" => items[3].clone(),
            "down12" => {
                let mut next = items.to_vec();
                next[2] = read("x", "(transpose -12)").unwrap().remove(0);
                Node {
                    at: node.at.clone(),
                    form: Form::List(next.into()),
                }
            }
            _ => node.clone(),
        };
    }
    match &node.form {
        Form::List(items) => Node {
            at: node.at.clone(),
            form: Form::List(
                items
                    .iter()
                    .map(|c| rewrite_where_bass(c, mode))
                    .collect::<Vec<_>>()
                    .into(),
            ),
        },
        _ => node.clone(),
    }
}

fn bass_notes(page_text: &str, d: Draw) -> Result<Vec<(Q, Q, i32)>, String> {
    let s = song("page", page_text, shelf_for(d)).map_err(|e| e.to_string())?;
    let (sc, _) = play::score(&s).map_err(|e| e.0)?;
    for (name, p) in sc.parts() {
        if *name == "bass"
            && let crate::pattern::score::Part::Voiced { voice, .. } = p
        {
            if let Some(v) = voice
                .any()
                .downcast_ref::<crate::pattern::score::Voiced<synth::instruments::node::Band>>()
            {
                return Ok(v
                    .notes
                    .iter()
                    .map(|n| (n.at, n.len, n.v.hit.pitch.round() as i32))
                    .collect());
            }
            return Ok(voice
                .placed()
                .into_iter()
                .map(|(at, len, _)| (at, len, -1))
                .collect());
        }
    }
    Err("no bass part".into())
}

fn check_assault_bass(w: &'static str, n: u64) -> String {
    let d = Draw::World(w);
    let Ok(cur_page) = written(d, n) else {
        return format!("BASS-CHECK {w} {n}: write failed");
    };
    let Ok(trees) = read("page", &cur_page) else {
        return format!("BASS-CHECK {w} {n}: parse failed");
    };
    let plain_page = page(
        &trees
            .iter()
            .map(|t| rewrite_where_bass(t, "plain"))
            .collect::<Vec<_>>(),
    );
    let down12_page = page(
        &trees
            .iter()
            .map(|t| rewrite_where_bass(t, "down12"))
            .collect::<Vec<_>>(),
    );
    let (Ok(plain), Ok(down12), Ok(cur)) = (
        bass_notes(&plain_page, d),
        bass_notes(&down12_page, d),
        bass_notes(&cur_page, d),
    ) else {
        return format!("BASS-CHECK {w} {n}: score failed");
    };
    let diff = |a: &[(Q, Q, i32)], b: &[(Q, Q, i32)]| -> (bool, usize, usize) {
        let same = a == b;
        let a_set: BTreeSet<_> = a.iter().copied().collect();
        let b_set: BTreeSet<_> = b.iter().copied().collect();
        let changed = a_set.symmetric_difference(&b_set).count();
        let pitch_diff = a
            .iter()
            .zip(b.iter())
            .filter(|(x, y)| x.0 == y.0 && x.2 != y.2)
            .count();
        (same, changed, pitch_diff)
    };
    let (d_same, d_chg, d_p) = diff(&plain, &down12);
    let (c_same, c_chg, c_p) = diff(&plain, &cur);
    let p_min = plain.iter().map(|x| x.2).min().unwrap_or(0);
    let c_max = cur.iter().map(|x| x.2).max().unwrap_or(0);
    format!(
        "BASS-CHECK {w} {n}: plain={} (min_midi={p_min}); down12_same={d_same} (sym_diff={d_chg}, pitch_diff={d_p}); cur_same={c_same} (sym_diff={c_chg}, pitch_diff={c_p}, cur_len={}, max_midi={c_max})",
        plain.len(),
        cur.len()
    )
}

#[test]
fn worlds_b_are_told_apart_by_what_is_played_and_lose_nothing() {
    let (said, failed) = marks();
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

/// The marks and a page of each world, for reporting.
#[test]
#[ignore = "a report, run by hand"]
fn worlds_b_report() {
    let (said, _) = marks();
    let mut out = said;
    for w in ["neurofunk", "raggacore"] {
        for n in [500, 501] {
            out.push(check_assault_bass(w, n));
        }
    }
    for w in MINE {
        match played(Draw::World(w), 500) {
            Ok(p) => out.push(format!("==== {w} 500\n{}", p.page)),
            Err(e) => out.push(format!("==== {w} 500: {e}")),
        }
    }
    panic!("{}", out.join("\n"));
}
