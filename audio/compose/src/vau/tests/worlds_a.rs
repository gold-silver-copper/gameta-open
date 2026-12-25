//! The worlds of worlds-a: each a kind of song, told from the others by
//! what is played (rhythm, harmony, form; never names, instruments or
//! tempo), and no worse played for it. The marks were fixed before any
//! result was seen: ~/code/notes/gameta-open/vau/better/worlds-a.md.

use crate::pattern::time::Q;
use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::music::What;
use crate::vau::read::{Node, page, read};
use crate::vau::{books, facts, play, song, tape};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;
use synth::instruments::node::Drum;

const MINE: [&str; 5] = ["metal", "gaze", "war", "witch", "dark"];
const ORIGINAL: &str = include_str!("../../../songs/worlds/original.vau");
/// The words of the contract, in the groups that are drawn together when
/// they are shuffled among the worlds.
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
    /// Each group of words from a world of its own, drawn by this number.
    Mixed(u64),
    /// The book before there were worlds.
    Original,
}

fn op_name(n: &Node) -> Option<&str> {
    (n.head() == Some("op")).then(|| n.list()?.get(1)?.word())?
}

/// A world made of the others' words.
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

/// The shelf with the world drawn already.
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

/// The page breakcore song `number` is when its world is drawn so.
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
    /// What the players could not do.
    said: Vec<String>,
    /// How long it plays.
    secs: f64,
}

fn played(d: Draw, number: u64) -> Result<Played, String> {
    let page = written(d, number)?;
    let s = song("page", &page, shelf_for(d)).map_err(|e| format!("{number}: {e}"))?;
    let (score, said) = play::score(&s).map_err(|e| format!("{number}: {}", e.0))?;
    let secs = score.chart.end.to_f64() * 240.0 / score.chart.bpm.get();
    Ok(Played {
        page,
        song: s,
        said,
        secs,
    })
}

/// A time as a whole number of small ticks, to be sorted and grouped by.
fn tick(t: Q) -> i64 {
    (t.to_f64() * 3840.0).round() as i64
}

// ---- What is heard, without names ----------------------------------------

fn strikes(drums: &[Drum], m: &crate::vau::music::Music) -> Vec<usize> {
    let text = tape::struck(drums, m).unwrap_or_default().replace('|', "");
    (text.chars().enumerate())
        .filter(|(_, c)| *c != '-')
        .map(|(i, _)| i)
        .collect()
}

/// Rhythm, harmony and form of a song: no player's name, no instrument,
/// no tempo (section lengths only as shares, since bars follow the tempo).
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
    // Notes: who plays them is only a number.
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
    // The highest voice that sings much: how it moves.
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
    // Form.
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

/// Leave-one-out, three nearest, z-scored: the share told right.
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
    let (mut right, mut per, mut of) = (0usize, vec![0.0f64; worlds], vec![0.0f64; worlds]);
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
        // (A tie goes to the nearest of those tied.)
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

// ---- Quality ---------------------------------------------------------------

/// The theme of a page alone, one note at a time (the top of a chord).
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

/// Steps, few leaps, a held note, an idea said twice, one peak.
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

/// The lines a section names that never sound.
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

// ---- The marks ---------------------------------------------------------------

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

/// Every mark, as a table, and whether each holds.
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
    // Q4: every song writes and plays.
    for (k, of) in &ours {
        let ok = of.faults.is_empty();
        check(
            ok,
            format!(
                "Q4 {} plays {}/40 {:?}",
                MINE[*k],
                of.played.len(),
                of.faults.first()
            ),
        );
    }
    // Main: told apart, and not when the words are shuffled.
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
    // (Not a mark: how much each kind of feature tells alone.)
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
        control <= 0.35,
        format!(
            "CONTROL shuffled words told apart {control:.3} of {} songs",
            shuffled.len()
        ),
    );
    // Q1: the tunes can be sung.
    for (k, of) in &ours {
        if MINE[*k] == "war" {
            continue;
        }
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
            // second each is the budget, not what a book without it took. On a
            // machine busy with other tests that is ten times the first book's
            // time beside it.)
            of.secs <= (0.25 * 40.0f64).max(10.0 * was_secs),
            format!(
                "Q6 {} {:.2} s for 40 (original {was_secs:.2})",
                MINE[*k], of.secs
            ),
        );
    }
    said.extend(aside);
    (said, failed)
}

#[test]
fn worlds_a_are_told_apart_by_what_is_played_and_lose_nothing() {
    let (said, failed) = marks();
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

/// How many different ones of each of a world's 60 songs there are, and
/// how much of them the commonest is.
fn variety(w: &'static str) -> Vec<String> {
    let d = Draw::World(w);
    let all: Vec<Played> = (500..560).filter_map(|n| played(d, n).ok()).collect();
    let count = |of: Vec<String>| -> String {
        let n = of.len().max(1);
        let mut tally: BTreeMap<String, usize> = BTreeMap::new();
        for x in of {
            *tally.entry(x).or_default() += 1;
        }
        let most = tally.values().max().copied().unwrap_or(0);
        format!(
            "{} distinct, commonest {:.2}",
            tally.len(),
            most as f64 / n as f64
        )
    };
    let trees = |p: &Played| read("page", &p.page).unwrap_or_default();
    let sections = |p: &Played| -> Vec<(String, String)> {
        (trees(p).iter())
            .filter(|t| t.head() == Some("song"))
            .flat_map(|t| t.list().unwrap_or_default().to_vec())
            .filter(|t| t.head() == Some("section"))
            .map(|t| {
                let l = t.list().unwrap_or_default();
                let at = |k: usize| l.get(k).map(ToString::to_string).unwrap_or_default();
                (at(2), at(1))
            })
            .collect()
    };
    let kinds = all.iter().map(|p| {
        let s: Vec<String> = sections(p).into_iter().map(|x| x.0).collect();
        s.join(" ")
    });
    let forms = all.iter().map(|p| {
        let s: Vec<String> = sections(p)
            .into_iter()
            .map(|x| format!("{} {}", x.0, x.1))
            .collect();
        s.join(" ")
    });
    let kicks: Vec<String> = (all.iter())
        .flat_map(|p| {
            let head = p.page.split("(song ").next().unwrap_or_default().to_owned();
            let k: Vec<String> = (head.split("(kick \"").skip(1))
                .map(|x| x.split('"').next().unwrap_or_default().to_owned())
                .collect();
            k
        })
        .collect();
    let loops = all.iter().map(|p| {
        (trees(p).iter())
            .find(|t| {
                t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some("way")
            })
            .map(ToString::to_string)
            .unwrap_or_default()
    });
    let rhythms = all.iter().map(|p| {
        let t = theme(p, d).unwrap_or_default();
        let l: Vec<String> = t
            .iter()
            .map(|x| format!("{}", x.1.to_f64() * 4.0))
            .collect();
        l.join(" ")
    });
    let bass = all.iter().map(|p| {
        let m = &p.song.music;
        let full = m
            .events
            .iter()
            .find(|e| matches!(&e.what, What::Section { role, .. } if &**role == "full"));
        let from = full.map_or(0.0, |e| e.at.to_f64());
        let mut at: Vec<i64> = (m.events.iter())
            .filter(|e| e.part.as_deref() == Some("bass") && matches!(e.what, What::Note { .. }))
            .map(|e| ((e.at.to_f64() - from) * 16.0).round() as i64)
            .filter(|x| (0..32).contains(x))
            .collect();
        at.sort_unstable();
        at.dedup();
        format!("{at:?}")
    });
    let reach = |who: &str| {
        let lines = all.iter().flat_map(|p| p.said.iter());
        let out: Vec<&String> = lines
            .filter(|l| l.contains(&format!(" {who} could not play")))
            .collect();
        format!("{} reports, e.g. {:?}", out.len(), out.first())
    };
    let mut secs: Vec<f64> = all.iter().map(|p| p.secs).collect();
    secs.sort_by(f64::total_cmp);
    let q = |f: f64| {
        secs.get(((secs.len().max(1) - 1) as f64 * f) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    // The three hard jobs: whether the first switch, assault and finale of a
    // song differ in their break, their bass and what is done with the theme.
    let jobs = |p: &Played| -> bool {
        let t = trees(p);
        let phrases: Vec<String> = (t.iter())
            .filter(|n| n.head() == Some("phrase"))
            .filter_map(|n| n.list()?.get(1)?.word().map(str::to_owned))
            .collect();
        let secs: Vec<Vec<String>> = (t.iter())
            .filter(|n| n.head() == Some("song"))
            .flat_map(|n| n.list().unwrap_or_default().to_vec())
            .filter(|n| n.head() == Some("section"))
            .map(|n| {
                n.list()
                    .unwrap_or_default()
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            })
            .collect();
        let line = |s: &Vec<String>, who: &str| -> String {
            (s.iter().find(|l| l.starts_with(&format!("({who} "))))
                .cloned()
                .unwrap_or_default()
        };
        let find = |kind: &str| -> Option<&Vec<String>> {
            secs.iter().find(|s| {
                let d = line(s, "drums");
                let full = s.get(2).is_some_and(|r| r == "full");
                match kind {
                    "assault" => full && d.contains("(cut-up "),
                    k => d.contains(&format!("(develop {k} ")),
                }
            })
        };
        let (Some(a), Some(b), Some(c)) = (find("switch"), find("assault"), find("finale")) else {
            return false;
        };
        let brk = |s: &Vec<String>| -> Vec<String> {
            let d = line(s, "drums");
            phrases
                .iter()
                .filter(|p| d.contains(&format!(" {p})")) || d.contains(&format!(" {p} ")))
                .cloned()
                .collect()
        };
        let three =
            |f: &dyn Fn(&Vec<String>) -> String| f(a) != f(b) && f(b) != f(c) && f(a) != f(c);
        three(&|s| format!("{:?}", brk(s)))
            && three(&|s| line(s, "bass"))
            && three(&|s| line(s, "deck"))
    };
    let differ = all.iter().filter(|p| jobs(p)).count();
    // Seconds into the song of the first quiet place after the first hard one.
    let quiet: Vec<f64> = (all.iter())
        .filter_map(|p| {
            let m = &p.song.music;
            let s: Vec<(&str, f64)> = (m.events.iter())
                .filter_map(|e| match &e.what {
                    What::Section { role, .. } => Some((&**role, e.at.to_f64())),
                    _ => None,
                })
                .collect();
            let hard = s.iter().position(|x| x.0 == "full")?;
            let calm = s
                .iter()
                .skip(hard)
                .find(|x| x.0 == "quiet" || x.0 == "still")?;
            Some(calm.1 * 240.0 / f64::from(p.song.bpm))
        })
        .collect();
    let mut q2 = quiet.clone();
    q2.sort_by(f64::total_cmp);
    let within = quiet.iter().filter(|x| **x <= 80.0).count();
    vec![
        format!("  {w}: {} songs", all.len()),
        format!(
            "    three hard jobs differ in break, bass and theme: {differ} of {}",
            all.len()
        ),
        format!(
            "    first quiet after the first hard: median {:.0} s, by 80 s in {within} of {}",
            q2.get(q2.len() / 2).copied().unwrap_or(0.0),
            all.len()
        ),
        format!(
            "    seconds: least {:.0}, quarter {:.0}, median {:.0}, three quarters {:.0}, most {:.0}",
            q(0.0),
            q(0.25),
            q(0.5),
            q(0.75),
            q(1.0)
        ),
        format!(
            "    bass notes out of reach (folded an octave) {}",
            reach("bass")
        ),
        format!(
            "    anyone's notes out of reach {}",
            (all.iter().flat_map(|p| p.said.iter()))
                .filter(|l| l.contains("could not play"))
                .count()
        ),
        format!("    section kinds in order  {}", count(kinds.collect())),
        format!("    forms (kinds, bars)     {}", count(forms.collect())),
        format!("    kick bars written       {}", count(kicks)),
        format!("    chord loops             {}", count(loops.collect())),
        format!("    theme rhythms           {}", count(rhythms.collect())),
        format!("    bass, first full 2 bars {}", count(bass.collect())),
    ]
}

/// The marks and a page of each world, for whoever is writing them.
#[test]
#[ignore = "a report, run by hand"]
fn worlds_a_report() {
    let (said, _) = marks();
    let mut out = said;
    out.push("VARIETY over 60 songs a world (500..559)".into());
    for w in MINE {
        out.extend(variety(w));
    }
    for w in MINE {
        match played(Draw::World(w), 500) {
            Ok(p) => out.push(format!("==== {w} 500\n{}", p.page)),
            Err(e) => out.push(format!("==== {w} 500: {e}")),
        }
    }
    panic!("{}", out.join("\n"));
}
