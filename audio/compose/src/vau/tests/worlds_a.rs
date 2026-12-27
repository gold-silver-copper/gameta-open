//! The worlds of worlds-a: each a kind of song, told from the others by
//! what is played (rhythm, harmony, form; never names, instruments or
//! tempo), and no worse played for it. The marks were fixed before any
//! result was seen: ~/code/notes/gameta-open/vau/better/worlds-a.md.

use super::apart::{features, median, tick, told_apart};
use super::sung;
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use crate::vau::music::What;
use crate::vau::read::{Node, read};
use crate::vau::{books, facts, play, song};
use std::collections::BTreeMap;
use std::time::Instant;

const MINE: [&str; 5] = ["metal", "gaze", "war", "witch", "dark"];

/// The shelf with the world drawn already.
pub(super) fn shelf_for(world: &'static str) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| match name {
        "worlds" => Some(format!("(let dialect '{world})")),
        _ => books::shelf(name),
    }
}

/// The page breakcore song `number` is when its world is drawn so.
pub(super) fn written(d: &'static str, number: u64) -> Result<String, String> {
    books::written("breakcore", number, shelf_for(d))
}

pub(super) struct Played {
    pub(super) page: String,
    pub(super) song: play::Song,
    /// What the players could not do.
    pub(super) said: Vec<String>,
    /// How long it plays.
    pub(super) secs: f64,
}

pub(super) fn played(d: &'static str, number: u64) -> Result<Played, String> {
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

// ---- Quality ---------------------------------------------------------------

/// The theme of a page alone, one note at a time (the top of a chord).
pub(super) fn theme(p: &Played, d: &'static str) -> Option<(Vec<sung::Note>, i32, Scale)> {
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

fn leans_on_the_chord(p: &Played, d: &'static str) -> bool {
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

pub(super) struct Of {
    pub(super) played: Vec<Played>,
    pub(super) faults: Vec<String>,
    pub(super) secs: f64,
}

pub(super) fn all_of(d: &'static str, numbers: impl Iterator<Item = u64>) -> Of {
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

/// Every mark, as a table, and whether each holds.
pub(super) fn marks(mine: &[&'static str]) -> (Vec<Of>, Vec<String>, Vec<String>) {
    let (mut said, mut failed) = (Vec::new(), Vec::new());
    let mut check = |ok: bool, line: String| {
        if !ok {
            failed.push(line.clone());
        }
        said.push(format!("{} {line}", if ok { "ok  " } else { "FAIL" }));
    };
    let ours: Vec<(usize, Of)> = (mine.iter().enumerate())
        .map(|(k, &w)| (k, all_of(w, NUMBERS)))
        .collect();
    // Q4: every song writes and plays (500..540, plus 540..560).
    for (k, of) in &ours {
        let extra = all_of(mine[*k], 540..560);
        let ok = of.faults.is_empty() && extra.faults.is_empty();
        check(
            ok,
            format!(
                "Q4 {} plays {}/60 {:?}",
                mine[*k],
                of.played.len() + extra.played.len(),
                of.faults.first().or(extra.faults.first())
            ),
        );
    }
    // Main: told apart, and not when the names are shuffled.
    let rows: Vec<(usize, Vec<f64>)> = (ours.iter())
        .flat_map(|(k, of)| of.played.iter().map(|p| (*k, features(&p.song))))
        .collect();
    let (acc, recall) = told_apart(&rows);
    let recall_s: Vec<String> = (mine.iter().zip(&recall))
        .map(|(w, r)| format!("{w} {r:.2}"))
        .collect();
    check(
        acc >= 0.7 && recall.iter().all(|r| *r >= 0.5),
        format!(
            "MAIN told apart {acc:.3} (chance 0.20), recall {}",
            recall_s.join(" ")
        ),
    );
    // Shuffle just the names: the same songs and forty of each name remain.
    // Even the best of sixteen draws must lose the distinction.
    let mut best = 0.0_f64;
    for trial in 0..16 {
        let mut shuffled = rows.clone();
        for i in (1..shuffled.len()).rev() {
            let j = seed::mix(trial, i as u64) as usize % (i + 1);
            (shuffled[i].0, shuffled[j].0) = (shuffled[j].0, shuffled[i].0);
        }
        best = best.max(told_apart(&shuffled).0);
    }
    check(
        best <= 0.35,
        format!("CONTROL shuffled names best of 16 {best:.3} (chance 0.20)"),
    );
    // (Not a mark: how much each kind of feature tells alone.)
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
        let more = all_of(mine[*k], 560..640);
        let twice: Vec<(usize, Vec<f64>)> = (of.played.iter().chain(&more.played).enumerate())
            .map(|(n, p)| (n % 2, features(&p.song)))
            .collect();
        let (control, _) = told_apart(&twice);
        check(
            twice.len() == 120 && control <= 0.65,
            format!(
                "CONTROL {} from itself {control:.3} of {} (chance 0.50)",
                mine[*k],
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
        if mine[*k] == "war" {
            continue;
        }
        let d = mine[*k];
        let fails: Vec<String> = (of.played.iter())
            .filter_map(|p| match theme(p, d) {
                Some((t, key, mode)) => sung::singable(&t, key, mode).err(),
                None => Some("no theme".into()),
            })
            .collect();
        let share = 1.0 - fails.len() as f64 / of.played.len().max(1) as f64;
        check(
            share >= 0.8,
            format!("Q1 {} singable {share:.2} {:?}", mine[*k], fails.first()),
        );
    }
    // Q2: no clashes.
    let rate = |of: &Of, d: &'static str| {
        of.played
            .iter()
            .filter(|p| leans_on_the_chord(p, d))
            .count() as f64
            / of.played.len().max(1) as f64
    };
    for (k, of) in &ours {
        let r = rate(of, mine[*k]);
        check(
            r >= 0.95,
            format!("Q2 {} leans on the chord {r:.2}", mine[*k]),
        );
    }
    // Q3: nobody named is silent.
    for (k, of) in &ours {
        let quiet: Vec<String> = of.played.iter().flat_map(silent).collect();
        check(
            quiet.is_empty(),
            format!(
                "Q3 {} silent lines {} {:?}",
                mine[*k],
                quiet.len(),
                quiet.first()
            ),
        );
    }
    // Q5, Q6: readable pages, quickly written.
    let size = |of: &Of| median(of.played.iter().map(|p| p.page.len() as f64).collect());
    for (k, of) in &ours {
        let s = size(of);
        check(s <= 8_698.0, format!("Q5 {} page {s:.0} bytes", mine[*k]));
        check(
            // (The editor thinks for a tenth of a second a song, and the radio
            // writes the next one while minutes of this one play: a quarter of a
            // second each is the budget, and a little for who else is on the
            // machine.)
            of.secs <= 11.6,
            format!("Q6 {} {:.2} s for 40", mine[*k], of.secs),
        );
    }
    said.extend(aside);
    (ours.into_iter().map(|x| x.1).collect(), said, failed)
}

#[test]
fn worlds_a_are_told_apart_by_what_is_played_and_lose_nothing() {
    let (_, said, failed) = marks(&MINE);
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

/// How many different ones of each of a world's 60 songs there are, and
/// how much of them the commonest is.
fn variety(w: &'static str) -> Vec<String> {
    let d = w;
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
        let t = theme(p, d).map_or(Vec::new(), |t| t.0);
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
        match played(w, 500) {
            Ok(p) => out.push(format!("==== {w} 500\n{}", p.page)),
            Err(e) => out.push(format!("==== {w} 500: {e}")),
        }
    }
    panic!("{}", out.join("\n"));
}
