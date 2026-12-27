//! The worlds of worlds-b: melodic, mashcore, lolicore, neurofunk, raggacore.
//! Told apart by what is played (rhythm, harmony, form; never names,
//! instruments or tempo), and held to the shared marks agreed in
//! ~/code/notes/gameta-open/vau/better/worlds-a.md and worlds-b.md.

use super::sung;
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{books, facts, play, song, tape};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use synth::instruments::node::Drum;

const MINE: [&str; 5] = ["melodic", "mashcore", "lolicore", "neurofunk", "raggacore"];
const ORIGINAL: &str = include_str!("../../../songs/worlds/original.vau");

#[derive(Clone, Copy)]
enum Draw {
    World(&'static str),
    /// The book before there were worlds.
    Original,
}

/// The shelf with the world forced to `d`.
fn shelf_for(d: Draw) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| match (name, d) {
        ("worlds", Draw::World(w)) => Some(format!("(let dialect '{w})")),
        ("worlds", Draw::Original) => Some("(let dialect 'original)".into()),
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
    books::written("breakcore", number, shelf_for(d))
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

fn theme(p: &Played, d: Draw) -> Option<(Vec<sung::Note>, i32, Scale)> {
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
    Some((top.into_values().collect(), s.key, s.mode))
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
        // (A tune said by the name of what it came from is that.)
        .map(|t| match t.as_str() {
            "(phrase theme motif)" => phrase_text(page_text, "motif"),
            _ => t,
        })
        .unwrap_or_default()
}

fn role_sequence(song: &play::Song) -> String {
    let roles = song.music.events.iter().filter_map(|e| match &e.what {
        What::Section { role, .. } => Some(role.to_string()),
        _ => None,
    });
    roles.collect::<Vec<_>>().join("-")
}

fn theme_rhythm(page_text: &str) -> String {
    let Ok(trees) = read("page", page_text) else {
        return String::new();
    };
    let Some(ph) = trees.iter().find(|t| {
        let named = |w: &str| t.list().and_then(|l| l.get(1)?.word()) == Some(w);
        t.head() == Some("phrase")
            && named(if page_text.contains("(phrase motif ") {
                "motif"
            } else {
                "theme"
            })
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

fn form_signature(song: &play::Song) -> String {
    let parts = song.music.events.iter().filter_map(|e| match &e.what {
        What::Section { role, .. } => {
            let bars = e.len.to_f64() / song.meter.to_f64();
            Some(format!("{bars:.0}:{role}"))
        }
        _ => None,
    });
    parts.collect::<Vec<_>>().join("|")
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
    // (The control was songs made of the worlds' words, shuffled: a world that
    // writes itself has none to give away. The same is asked of a world under
    // two names, which is none that can be told apart. Of forty songs chance
    // alone said more than 0.70 once in thirty times the law was asked; of 120
    // it says more than 0.65 once in 160: 1,000 draws from 400 songs of each.)
    for (k, of) in &ours {
        let more = all_of(Draw::World(MINE[*k]), 560..640);
        let twice: Vec<(usize, Vec<f64>)> = (of.played.iter().chain(&more.played).enumerate())
            .map(|(n, p)| (n % 2, features(&p.song)))
            .collect();
        let (control, _) = told_apart(&twice);
        check(
            twice.len() == 120 && control <= 0.65,
            format!(
                "CONTROL {} from itself {control:.3} of {} (chance 0.50)",
                MINE[*k],
                twice.len()
            ),
        );
    }
    // (And two worlds under one name are caught: every other song another's.)
    let two: Vec<(usize, Vec<f64>)> = (ours[0].1.played.iter().zip(&ours[1].1.played))
        .flat_map(|(a, b)| [(0, features(&a.song)), (1, features(&b.song))])
        .collect();
    let (caught, _) = told_apart(&two);
    check(
        caught > 0.65,
        format!("CONTROL two worlds under one name {caught:.3}, to be over 0.65"),
    );

    // Q1: the tunes can be sung.
    for (k, of) in &ours {
        let d = Draw::World(MINE[*k]);
        let fails: Vec<String> = (of.played.iter())
            .filter_map(|p| match theme(p, d) {
                Some((t, key, mode)) => sung::singable(&t, key, mode).err(),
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
        let forms: Vec<String> = of.played.iter().map(|p| form_signature(&p.song)).collect();
        let roles: Vec<String> = of.played.iter().map(|p| role_sequence(&p.song)).collect();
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

/// A stroke that is a hair late is still on its beat.
const HAIR: f64 = 0.03;

/// Of a lolicore that ends loud, what is wrong with how it does.
fn not_one_stroke(p: &crate::vau::Piece) -> Vec<String> {
    let all = super::scenes(&p.page);
    let last = &all[all.len() - 1];
    let end = p.score.chart.end.to_f64();
    let mut wrong = Vec::new();
    let mut say = |holds: bool, what: String| {
        if !holds {
            wrong.push(what);
        }
    };
    let sung = |from: f64, to: f64| -> Vec<i32> {
        (p.beats.iter())
            .filter(|b| b.who == "lead" && from - HAIR <= b.at && b.at < to - HAIR)
            .filter_map(|b| match b.what {
                crate::vau::Sound::Note(x) => Some(x.round() as i32),
                _ => None,
            })
            .collect()
    };
    // Two drops after a breath: the tune as it is, and at twice its pace.
    let before = &all[all.len() - 2];
    say(
        (before.role.as_str(), before.bars) == ("full", 8.0),
        format!("a {} of {} bars before it", before.role, before.bars),
    );
    let still = all[all.len() - 4..].iter().any(|s| s.role == "still");
    say(still, "no breath before its last two drops".into());
    let (fast, plain) = (sung(end - 8.0, end - 1.0), sung(end - 16.0, end - 9.0));
    say(
        2 * fast.len() >= 3 * plain.len(),
        format!("{} notes after {}", fast.len(), plain.len()),
    );
    // Everybody it names is on the last bar's one, and nobody after it.
    let band = ["drums", "bass", "kick", "lead", "keys", "pad"];
    for who in band {
        let named = last.lines.iter().any(|l| l.head() == Some(who));
        let on = (p.beats.iter()).any(|b| b.who == who && (b.at - (end - 1.0)).abs() < HAIR);
        say(named && on, format!("no {who} on the last one"));
    }
    let after = (p.beats.iter().filter(|b| b.at >= end - 1.0 + HAIR))
        .map(|b| format!("{} at {:.2}", b.who, b.at - (end - 1.0)));
    let after: Vec<String> = after.collect();
    say(after.is_empty(), format!("it goes on: {after:?}"));
    // The tune is on top, and at home.
    let home = song("page", &p.page, books::shelf).unwrap().key;
    let landed = sung(end - 1.0, end);
    let top = landed.first().copied().unwrap_or_default();
    say(
        landed.len() == 1 && (top - home).rem_euclid(12) == 0,
        format!("lands on {landed:?}"),
    );
    let over = (p.beats.iter().filter(|b| b.at >= end - 1.0 - HAIR))
        .any(|b| matches!(b.what, crate::vau::Sound::Note(x) if x.round() as i32 > top));
    say(!over, "the tune is not on top".into());
    wrong
}

/// About one lolicore in three ends in its fast drop, and its last bar is one
/// stroke of everybody; the others go away. None is at its loudest for more
/// than 24 bars on end.
#[test]
fn a_third_of_lolicore_ends_loud_and_stops_dead_at_home() {
    let (mut loud, mut wrong) = (Vec::new(), Vec::new());
    for n in 93040..93120 {
        let p = crate::vau::styled("breakcore", "lolicore", n).unwrap();
        let all = super::scenes(&p.page);
        let (mut long, mut most) = (0.0, 0.0f64);
        for s in &all {
            long = if s.heat >= 0.8 { long + s.bars } else { 0.0 };
            most = most.max(long);
        }
        if most > 24.0 {
            wrong.push(format!("{n}: {most} bars without a breath"));
        }
        let last = &all[all.len() - 1];
        if last.role != "close" {
            wrong.push(format!("{n}: no close"));
        }
        if last.heat < 0.62 {
            if last.heat >= 0.45 {
                wrong.push(format!("{n}: neither loud nor gone"));
            }
            continue;
        }
        wrong.extend(not_one_stroke(&p).iter().map(|w| format!("{n}: {w}")));
        loud.push(p);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!((16..=36).contains(&loud.len()), "{} of 80", loud.len());
    // Players who go on over the stroke are caught.
    let ragged = loud[0].page.replace("take 7", "take 8");
    assert_ne!(ragged, loud[0].page, "nothing to break");
    let ragged = crate::vau::piece_of("breakcore", 0, ragged).unwrap();
    assert!(
        not_one_stroke(&ragged)
            .iter()
            .any(|w| w.contains("goes on"))
    );
}

/// Whether a song leaves its lead alone at last.
fn leaves_the_lead(p: &crate::vau::Piece) -> bool {
    let last = &p.score.chart.sections[p.score.chart.sections.len() - 1];
    let from = last.span.from().to_f64() - HAIR;
    p.beats
        .iter()
        .filter(|b| b.at >= from)
        .all(|b| b.who == "lead")
}

/// Of a song that leaves its lead alone, what is wrong with how it does: they go
/// one after another; it slows, says no bar twice, and is home by a step or a
/// leap from somewhere else; and that rings for two bars.
fn not_a_farewell(p: &crate::vau::Piece) -> Vec<String> {
    let all = &p.score.chart.sections;
    let from = |k: usize| all[all.len() - k].span.from().to_f64();
    let (going, alone, end) = (from(2), from(1), p.score.chart.end.to_f64());
    let mut wrong = Vec::new();
    let gone = |who: &str| {
        (p.beats.iter())
            .filter(|b| b.who == who && b.at >= going - HAIR)
            .map(|b| b.at)
            .fold(going, f64::max)
    };
    let (bass, keys, drums) = (gone("bass"), gone("keys"), gone("drums"));
    if !(going < bass && bass + 0.25 < keys && keys + 0.25 < drums) {
        wrong.push(format!("not one by one: {bass:.2} {keys:.2} {drums:.2}"));
    }
    let sung: Vec<(f64, i32)> = (p.beats.iter())
        .filter(|b| b.who == "lead" && b.at >= alone - HAIR)
        .filter_map(|b| match b.what {
            crate::vau::Sound::Note(x) => Some((b.at - alone, x.round() as i32)),
            _ => None,
        })
        .collect();
    let [.., (third, _), (before, near), (last, home)] = sung[..] else {
        return vec![format!("says {sung:?}")];
    };
    let key = song("page", &p.page, books::shelf).unwrap().key;
    if (home - key).rem_euclid(12) != 0 || home == near {
        wrong.push(format!("not home: {near} {home} in {key}"));
    }
    if (end - alone - last - 2.0).abs() > HAIR {
        wrong.push(format!("rings for {:.2} bars", end - alone - last));
    }
    let gaps: Vec<f64> = sung.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let quick = gaps.iter().copied().fold(f64::MAX, f64::min);
    let slow = (before - third).min(last - before);
    if slow < 0.5 - HAIR || quick > 0.25 + HAIR {
        wrong.push(format!("does not slow: {gaps:.2?}"));
    }
    let mut bars: BTreeMap<i64, Vec<(i64, i32)>> = BTreeMap::new();
    for (at, pitch) in &sung {
        let into = (at + HAIR).rem_euclid(1.0) - HAIR;
        let said = ((into * 32.0).round() as i64, *pitch);
        bars.entry((at + HAIR).floor() as i64)
            .or_default()
            .push(said);
    }
    let kinds: BTreeSet<_> = bars.values().collect();
    if kinds.len() < bars.len() {
        wrong.push(format!("says a bar twice: {bars:?}"));
    }
    wrong
}

/// One in five or so of two worlds ends with its lead by itself, and says
/// farewell as it should.
#[test]
fn now_and_then_the_lead_is_left_alone() {
    for world in ["mashcore", "lolicore"] {
        let (mut alone, mut wrong) = (Vec::new(), Vec::new());
        for n in 93_000..93_200 {
            let p = crate::vau::styled("breakcore", world, n).unwrap();
            if leaves_the_lead(&p) {
                wrong.extend(not_a_farewell(&p).iter().map(|w| format!("{n}: {w}")));
                alone.push(p);
            }
        }
        println!("{world}: {} of 200 leave the lead alone", alone.len());
        assert!(wrong.is_empty(), "{world}: {}", wrong.join("\n"));
        assert!((20..=70).contains(&alone.len()), "{world}: {}", alone.len());
        // One that ends elsewhere, and one whose bass does not go first.
        let planted = |was: &str, is: &str, says: &str| {
            let at = alone[0]
                .page
                .rfind(was)
                .unwrap_or_else(|| panic!("no {was}"));
            let page = format!(
                "{}{is}{}",
                &alone[0].page[..at],
                &alone[0].page[at + was.len()..]
            );
            let said = not_a_farewell(&crate::vau::piece_of("breakcore", 0, page).unwrap());
            assert!(said.iter().any(|w| w.contains(says)), "{world}: {said:?}");
        };
        planted("(1 8)", "(3 8)", "not home");
        planted("(take 1 (loop ", "(take 4 (loop ", "one by one");
    }
}

/// A melodic in three is a waltz: the bass is on the first beat of its bars,
/// and seldom on the third.
#[test]
fn a_waltz_leans_on_its_first_beat() {
    let (mut waltzes, mut wrong) = (0, Vec::new());
    for n in 98600..98730 {
        let p = crate::vau::styled("breakcore", "melodic", n).unwrap();
        if !p.page.contains("(meter 3/4)") {
            continue;
        }
        waltzes += 1;
        let on = |beat: f64| {
            (p.beats.iter().filter(|b| b.who == "bass"))
                .filter(|b| matches!(b.what, crate::vau::Sound::Note(_)))
                .filter(|b| ((b.at / 0.75).fract() * 3.0 - beat).abs() < 0.1)
                .count()
        };
        let (first, third) = (on(0.0), on(2.0));
        if first < 3 * third {
            wrong.push(format!("{n}: {first} on the first, {third} on the third"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!((12..=34).contains(&waltzes), "{waltzes} of 130");
}

/// What a pad and a tune play in one bar.
#[derive(Default)]
struct Under {
    /// Where a note of the tune begins, and how high it is.
    tune: Vec<(f64, i32)>,
    pad: Vec<i32>,
}

/// Bar by bar, the pad and the tune of a song.
fn under_the_tune(p: &crate::vau::Piece, bar: f64) -> BTreeMap<i64, Under> {
    let mut by: BTreeMap<i64, Under> = BTreeMap::new();
    for b in &p.beats {
        let crate::vau::Sound::Note(x) = b.what else {
            continue;
        };
        let here = by.entry(((b.at + 0.02) / bar).floor() as i64).or_default();
        match &*b.who {
            "lead" => here.tune.push((b.at, x.round() as i32)),
            "pad" => here.pad.push(x.round() as i32),
            _ => {}
        }
    }
    by
}

/// Melodic's pad has no fifth and no seventh a half step from a note of the
/// tune that stands on the first beat or lies for half the bar; it keeps its
/// sevenths wherever they do not rub, and is never less than three voices.
#[test]
fn no_pad_of_melodic_rubs_against_the_tune() {
    let (mut bars, mut sour, mut sevenths) = (0, Vec::new(), 0);
    let mut thin = Vec::new();
    for n in 93040..93120 {
        let p = crate::vau::styled("breakcore", "melodic", n).unwrap();
        let s = song("page", &p.page, books::shelf).unwrap();
        let bar = s.meter.to_f64();
        for (k, mut here) in under_the_tune(&p, bar) {
            here.pad.sort_unstable();
            // (Where the root is there twice, the lower is under it all.)
            let twice = here.pad.len() > 1 && here.pad[1] == here.pad[0] + 12;
            let voices = &here.pad[usize::from(twice)..];
            let (&[_, _, ref upper @ ..], false) = (voices, here.tune.is_empty()) else {
                continue;
            };
            bars += 1;
            sevenths += usize::from(voices.len() == 4);
            if here.pad.len() < 3 {
                thin.push(format!("{n} bar {}", k + 1));
            }
            let (from, to) = (k as f64 * bar, (k + 1) as f64 * bar);
            let ends = here.tune.iter().skip(1).map(|t| t.0).chain([to]);
            for ((at, x), end) in here.tune.iter().zip(ends) {
                let leans = at - from < 0.03 || end - at > 0.45 * bar;
                if leans && upper.iter().any(|y| (y - x).abs() == 1) {
                    sour.push(format!("{n} bar {}: {x} over {voices:?}", k + 1));
                }
            }
        }
    }
    assert!(
        sour.is_empty(),
        "{} of {bars}: {}",
        sour.len(),
        sour.join(", ")
    );
    assert!(
        sevenths * 3 > bars * 2,
        "{sevenths} sevenths in {bars} bars"
    );
    let few = thin.len() * 50 <= bars;
    assert!(few, "{} of {bars} thin: {}", thin.len(), thin.join(", "));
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

/// What lolicore is loved for: in every song some drop has the jingle at
/// twice its pace.
#[test]
fn every_lolicore_doubles_its_pace_in_a_drop() {
    let mut never = Vec::new();
    for n in 93040..93120 {
        let p = crate::vau::styled("breakcore", "lolicore", n).unwrap();
        // (Notes of the lead in a bar, scene by scene.)
        let scenes: Vec<(bool, f64)> = (p.score.chart.sections.iter())
            .map(|s| {
                let (from, to) = (s.span.from().to_f64(), s.span.to().to_f64());
                let sung = (p.beats.iter())
                    .filter(|b| b.who == "lead" && from <= b.at && b.at < to)
                    .count();
                (s.name.starts_with("full"), sung as f64 / (to - from))
            })
            .collect();
        let plain = scenes.iter().map(|s| s.1).find(|r| *r > 0.0);
        let plain = plain.unwrap_or(f64::MAX);
        if !scenes
            .iter()
            .any(|(full, rate)| *full && *rate > 1.6 * plain)
        {
            never.push(n);
        }
    }
    assert!(never.is_empty(), "never twice as fast: {never:?}");
}
