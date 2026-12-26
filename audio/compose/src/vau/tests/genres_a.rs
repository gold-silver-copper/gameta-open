//! The kinds of thall, black metal and dungeon synth, and baroque: each
//! kind told from the others of its genre by what is played (rhythm,
//! harmony, form; never names, instruments or tempo), and no worse played
//! for it; a fugue's entries are its subject. The marks were fixed before
//! any result was seen: ~/code/notes/gameta-open/vau/better/genres-a.md.

use super::sung;
use crate::pattern::time::Q;
use crate::pattern::tower::Scale;
use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::music::What;
use crate::vau::read::{Form, Node, page, read};
use crate::vau::{books, facts, play, song, tape};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Instant;
use synth::instruments::node::Drum;

mod black_metal;
mod curtain_and_craters;
mod thall;

/// A genre: the book, its kinds, the phrase that is its tune, and the
/// groups of a kind's words that are drawn together when they are shuffled.
struct Genre {
    book: &'static str,
    kinds: &'static [&'static str],
    tune: &'static str,
    old: Option<&'static str>,
    groups: &'static [&'static [&'static str]],
}

const METAL_GROUPS: &[&[&str]] = &[
    &["a-tempo"],
    &["a-meter"],
    &["a-key"],
    &["a-room"],
    // (One that writes its songs itself has all of these in one.)
    &[
        "whole-song",
        "themes",
        "a-band",
        "sections",
        "form",
        "walk",
        "kit",
        "plays",
    ],
];

/// (What is written is written for its metre.)
const DUNGEON_GROUPS: &[&[&str]] = &[
    &["a-tempo"],
    &["a-key"],
    &["a-room"],
    &["a-meter", "whole-song"],
];

const GENRES: [Genre; 4] = [
    Genre {
        book: "thall",
        kinds: &["void", "doom", "deathcore", "melodeath"],
        // (A kind that writes itself calls its tune `theme`: see `thall_tune_of`.)
        tune: "line",
        old: Some(include_str!("genres_a/old-thall.vau")),
        groups: METAL_GROUPS,
    },
    Genre {
        book: "dungeon-synth",
        kinds: &["procession", "crypt"],
        tune: "theme",
        old: Some(include_str!("genres_a/old-dungeon-synth.vau")),
        groups: DUNGEON_GROUPS,
    },
    Genre {
        book: "black-metal",
        kinds: &["depressive", "atmospheric", "raw"],
        tune: "theme",
        old: Some(include_str!("genres_a/old-black-metal.vau")),
        groups: METAL_GROUPS,
    },
    Genre {
        book: "baroque",
        kinds: &["fugue", "concerto"],
        tune: "subject",
        old: None,
        groups: &[
            &["a-tempo"],
            &["a-room"],
            // (What is written is written for its metre.)
            &[
                "a-meter",
                "a-plan",
                "themes",
                "a-band",
                "sections",
                "whole-song",
            ],
        ],
    },
];

#[derive(Clone, Copy)]
enum Draw {
    Kind(&'static str),
    /// Each group of words from a kind of its own, drawn by this number.
    Mixed(u64),
    /// The book before there were kinds.
    Old,
    /// The concerto as it was at 1db271b: some keys struck once a bar, and
    /// were silent under the second chord of a close.
    Bare,
}

fn op_name(n: &Node) -> Option<&str> {
    (n.head() == Some("op")).then(|| n.list()?.get(1)?.word())?
}

fn kind_text(g: &Genre, kind: &str) -> String {
    books::shelf(&format!("{}-{kind}", g.book)).unwrap_or_default()
}

/// Whether a kind writes its songs wholly itself: then its words are no
/// longer the others', and there is nothing to shuffle.
fn thall_writes_itself(g: &Genre, kind: &str) -> bool {
    kind_text(g, kind).contains("(op whole-song ")
}

/// What may be asked of a tune in its key, and what is wrong.
type TuneLaw = fn(&[sung::Note], i32, Scale) -> Result<(), String>;

/// Whether a tune can be followed, however it is built: something of it comes
/// again (three notes in one rhythm, going the same ways, at the same place in
/// the bar: of these tunes with their notes shuffled one in six has that at
/// most), it hardly leaps, it holds a note, and it is at its top once or twice.
fn thall_followed(t: &[sung::Note]) -> Result<(), String> {
    let steps: Vec<f32> = t.windows(2).map(|w| w[1].2 - w[0].2).collect();
    let leaps = steps.iter().filter(|x| x.abs() > 9.0).count();
    let in_bar = |at: Q| (at.num().rem_euclid(at.den()), at.den());
    let cells: Vec<_> = (t.windows(3).zip(steps.windows(2)))
        .map(|(n, w)| {
            let long: Vec<Q> = n.iter().map(|n| n.1).collect();
            let ways: Vec<i32> = w.iter().map(|x| x.total_cmp(&0.0) as i32).collect();
            (in_bar(n[0].0), long, ways)
        })
        .collect();
    let again = (0..cells.len()).any(|i| cells[i + 1..].contains(&cells[i]));
    let top = t.iter().map(|n| n.2).fold(f32::MIN, f32::max);
    let tops = t.iter().filter(|n| n.2 == top).count();
    let held = t.iter().any(|n| n.1 >= Q::ratio::<1, 4>());
    let mut no = Vec::new();
    if 10 * leaps > steps.len() {
        no.push(format!("{leaps} leaps"));
    }
    if !again {
        no.push("nothing comes again".into());
    }
    if !held {
        no.push("nothing held".into());
    }
    if tops > 2 {
        no.push(format!("{tops} tops"));
    }
    if no.is_empty() {
        Ok(())
    } else {
        Err(no.join(", "))
    }
}

/// Whether a tune can be sung: half of its moves are small steps at the least,
/// and a tenth of them leaps of more than a fifth at the most.
fn thall_steps(t: &[sung::Note]) -> Result<(), String> {
    let far: Vec<f32> = t.windows(2).map(|w| (w[1].2 - w[0].2).abs()).collect();
    let small = far.iter().filter(|x| **x <= 2.0).count();
    let leaps = far.iter().filter(|x| **x > 7.0).count();
    if 2 * small < far.len() || 10 * leaps > far.len() {
        return Err(format!(
            "{small} small steps and {leaps} leaps of {}",
            far.len()
        ));
    }
    Ok(())
}

/// In how many songs of a kind four notes come again, a step of the scale up
/// or down or where they were, at the least. (Of 200 of each: 0.59, 0.68, 0.51
/// and 0.88. A lament and a cry are three notes long.)
fn thall_says_again(kind: &str) -> f64 {
    match kind {
        "void" => 0.45,
        "doom" => 0.55,
        "deathcore" => 0.4,
        _ => 0.75,
    }
}

#[test]
fn a_thall_tune_that_only_leaps_is_caught() {
    let tune = |midi: &[f32]| -> Vec<sung::Note> {
        let at = |i: usize| Q::sixteenths(4 * i as i64);
        (midi.iter().enumerate())
            .map(|(i, m)| (at(i), Q::sixteenths(4), *m))
            .collect()
    };
    // (It comes again, holds its notes and is at its top twice: only that
    // nobody could sing it is wrong with it.)
    let leaping = tune(&[60.0, 69.0, 60.0, 69.0, 61.0, 70.0, 61.0, 70.0]);
    assert_eq!(
        thall_steps(&leaping).unwrap_err(),
        "0 small steps and 7 leaps of 7"
    );
    let fourths = tune(&[60.0, 65.0, 60.0, 65.0, 62.0, 67.0, 62.0, 67.0]);
    assert!(thall_steps(&fourths).is_err());
    let good = tune(&[60.0, 62.0, 63.0, 62.0, 67.0, 65.0, 63.0, 60.0]);
    assert_eq!(thall_steps(&good), Ok(()));
}

#[test]
fn a_thall_tune_that_cannot_be_followed_is_caught() {
    let tune = |notes: &[(i64, f32)]| {
        let mut at = 0;
        let mut all = Vec::new();
        for (long, midi) in notes {
            all.push((Q::sixteenths(at), Q::sixteenths(*long), *midi));
            at += long;
        }
        thall_followed(&all).err().unwrap_or_default()
    };
    let cell = [(4, 60.0), (2, 62.0), (2, 63.0), (8, 62.0)];
    let higher = cell.map(|(l, m)| (l, m + 3.0));
    let good = [cell, higher].concat();
    assert_eq!(tune(&good), "");
    let leaping: Vec<_> = (good.iter().enumerate())
        .map(|(i, (l, m))| (*l, m + 12.0 * (i % 2) as f32))
        .collect();
    assert!(tune(&leaping).contains("leaps"));
    let rambling = [
        (4, 60.0),
        (2, 62.0),
        (3, 61.0),
        (8, 63.0),
        (1, 65.0),
        (6, 64.0),
        (5, 60.0),
        (2, 59.0),
        (7, 62.0),
    ];
    assert_eq!(tune(&rambling), "nothing comes again");
    let twice = [good.clone(), good.clone()].concat();
    let hurried: Vec<_> = twice.iter().map(|(_, m)| (2, *m)).collect();
    assert_eq!(tune(&hurried), "nothing held");
    assert_eq!(tune(&[cell, cell, cell].concat()), "3 tops");
}

/// The phrase that is a kind's tune.
fn thall_tune_of(g: &Genre, kind: &str) -> &'static str {
    match thall_writes_itself(g, kind) && g.tune == "line" {
        true => "theme",
        false => g.tune,
    }
}

/// A kind made of the others' words.
fn mixed(g: &'static Genre, draw: u64) -> String {
    let kinds: Vec<Vec<Node>> = (g.kinds.iter())
        .map(|k| read(k, &kind_text(g, k)).unwrap())
        .collect();
    let contract: Vec<&str> = g.groups.iter().flat_map(|w| w.iter().copied()).collect();
    let mut out = Vec::new();
    for forms in &kinds {
        for f in forms {
            // (With the books they are written in.)
            if f.head() == Some("use") || op_name(f).is_some_and(|n| !contract.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    for (k, words) in g.groups.iter().enumerate() {
        let at = seed::mix(draw, k as u64) % kinds.len() as u64;
        for f in &kinds[at as usize] {
            if op_name(f).is_some_and(|n| words.contains(&n)) {
                out.push(f.to_string());
            }
        }
    }
    out.join("\n")
}

/// The shelf with the kind drawn already.
fn shelf_for(g: &'static Genre, d: Draw) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    let styles = format!("{}-styles", g.book);
    let mixed_name = format!("{}-mixed", g.book);
    move |name: &str| match d {
        Draw::Kind(k) if name == styles => Some(format!("(let style '{k})")),
        Draw::Mixed(_) if name == styles => Some("(let style 'mixed)".into()),
        Draw::Mixed(n) if name == mixed_name => Some(mixed(g, n)),
        Draw::Bare if name == styles => Some("(let style 'concerto)".into()),
        Draw::Bare if name == "baroque-concerto" => books::shelf(name).map(|t| {
            let struck = |s: &str| format!("\"x-x-x-x-x-x-x-x-\" \"{s}\" \"--x---x---x---x-\"");
            t.replace(&struck("x-------x-------"), &struck("x---------------"))
        }),
        Draw::Old if name == g.book => g.old.map(str::to_owned),
        _ => books::shelf(name),
    }
}

/// The page song `number` is when its kind is drawn so, and how many steps it
/// took to write.
fn written(g: &'static Genre, d: Draw, number: u64) -> Result<(String, u32), String> {
    written_from(g, shelf_for(g, d), number)
}

fn written_from(
    g: &'static Genre,
    shelf: impl Fn(&str) -> Option<String> + 'static,
    number: u64,
) -> Result<(String, u32), String> {
    let text = shelf(g.book).ok_or("no book")?;
    let genre = g.book.replace('-', " ");
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text(&genre), number);
    ev.number = number;
    ev.book = seed::from_text(&genre);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let told = |f: crate::vau::read::Fault| format!("{number}: {f}");
    ev.learn(crate::vau::WORDS, &here).map_err(told)?;
    ev.text(g.book, &text, &here).map_err(told)?;
    let whole = here.names.get("whole-song").is_some();
    let call = if whole { "(whole-song)" } else { "(write)" };
    let call = read(g.book, call).map_err(told)?;
    match ev.eval(&call[0], &here).map_err(told)? {
        Value::Code(c) => {
            // (A player may be named in a phrase alone.)
            let all = c.list().and_then(|l| l.get(1..)).unwrap_or_default();
            let hired = all.iter().map(|n| books::hired(n, all));
            let page = page(&crate::vau::metre::fitted(hired.collect()));
            Ok((page, ev.steps()))
        }
        other => Err(format!("{number}: wrote {}", other.kind())),
    }
}

struct Played {
    page: String,
    song: play::Song,
    said: Vec<String>,
    /// Whose part the engine had to move by octaves.
    moved: Vec<String>,
    seconds: f64,
    /// What its page took to write.
    steps: u32,
}

fn played(g: &'static Genre, d: Draw, number: u64) -> Result<Played, String> {
    let (page, steps) = written(g, d, number)?;
    let s = song("page", &page, shelf_for(g, d)).map_err(|e| format!("{number}: {e}"))?;
    play::MOVED.lock().unwrap().clear();
    let (score, said) = play::score(&s).map_err(|e| format!("{number}: {}", e.0))?;
    let mut moved = std::mem::take(&mut *play::MOVED.lock().unwrap());
    moved.retain(|m| m.contains("is played"));
    let seconds = score.chart.end.to_f64() * 240.0 / score.chart.bpm.get();
    Ok(Played {
        page,
        song: s,
        said,
        moved,
        seconds,
        steps,
    })
}

fn tick(t: Q) -> i64 {
    (t.to_f64() * 3840.0).round() as i64
}

// ---- What is heard, without names (as worlds_a) ---------------------------

fn strikes(drums: &[Drum], m: &crate::vau::music::Music) -> Vec<usize> {
    let text = tape::struck(drums, m).unwrap_or_default().replace('|', "");
    (text.chars().enumerate())
        .filter(|(_, c)| *c != '-')
        .map(|(i, _)| i)
        .collect()
}

/// The notes of each player: (start, length, pitch).
fn parts(s: &play::Song) -> BTreeMap<String, Vec<(Q, Q, f32)>> {
    let mut parts: BTreeMap<String, Vec<(Q, Q, f32)>> = BTreeMap::new();
    for e in &s.music.events {
        if let What::Note { pitch, .. } = e.what {
            let who = e.part.as_deref().unwrap_or("").to_owned();
            parts.entry(who).or_default().push((e.at, e.len, pitch));
        }
    }
    for v in parts.values_mut() {
        v.sort_by(|a, b| (tick(a.0), a.2).partial_cmp(&(tick(b.0), b.2)).unwrap());
    }
    parts
}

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
    let parts = parts(s);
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
        let d: Vec<f32> = v.windows(2).map(|w| (w[1].2 - w[0].2).abs()).collect();
        let k = d.len().max(1) as f64;
        (
            d.iter().filter(|x| **x <= 2.0).count() as f64 / k,
            d.iter().filter(|x| **x > 7.0).count() as f64 / k,
        )
    });
    out.push(steps);
    out.push(leaps);
    let sections = sections_of(s);
    let share = |r: &str| {
        sections
            .iter()
            .filter(|x| x.0 == r)
            .map(|x| x.2 - x.1)
            .sum::<f64>()
            / bars
    };
    let mut roles: Vec<&str> = sections.iter().map(|x| &*x.0).collect();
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

/// The longest a player is silent within a section, in bars: what it struck
/// rings on, and where everyone holds their breath is no silence of its own.
fn silence_of(s: &play::Song, who: &str) -> f64 {
    let sounding = |e: &&crate::vau::music::Event| match e.what {
        What::Note { .. } => e.part.as_deref() == Some(who),
        What::Hush => true,
        _ => false,
    };
    let mut heard: Vec<(f64, f64)> = (s.music.events.iter().filter(sounding))
        .map(|e| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64()))
        .collect();
    heard.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut longest = 0.0f64;
    for (_, from, to) in sections_of(s) {
        let mut upto = from;
        for (at, end) in heard.iter().filter(|h| h.1 > from && h.0 < to) {
            longest = longest.max(at - upto);
            upto = upto.max(*end);
        }
        longest = longest.max(to - upto);
    }
    longest
}

/// Each section: its role, from and to (bars).
fn sections_of(s: &play::Song) -> Vec<(String, f64, f64)> {
    (s.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Section { role, .. } => Some((
                role.to_string(),
                e.at.to_f64(),
                e.at.to_f64() + e.len.to_f64(),
            )),
            _ => None,
        })
        .collect()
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
    let kinds = rows.iter().map(|r| r.0).max().map_or(0, |m| m + 1);
    let (mut right, mut per, mut of) = (0usize, vec![0.0f64; kinds], vec![0.0f64; kinds]);
    for (i, (label, _)) in rows.iter().enumerate() {
        let mut near: Vec<(f64, usize)> = (rows.iter().enumerate())
            .filter(|(j, _)| *j != i)
            .map(|(j, r)| {
                let d: f64 = (z[i].iter().zip(&z[j])).map(|(a, b)| (a - b).powi(2)).sum();
                (d, r.0)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut votes = vec![0usize; kinds];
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

// ---- Quality ---------------------------------------------------------------

/// A phrase of a page alone, one note at a time (the top of a chord).
fn alone(
    p: &Played,
    g: &'static Genre,
    d: Draw,
    phrase: &str,
) -> Option<(Vec<sung::Note>, i32, Scale)> {
    let start = p.page.find("(song ")?;
    let key = p.page[start..].find("(key ")?;
    let end = p.page[start + key..].find(')')?;
    let key = &p.page[start + key..start + key + end + 1];
    let text = format!(
        "{}\n(song t (bpm 120) {key} (players (lead cello) (saw cello)) (section 16 full (lead {phrase})))",
        &p.page[..start]
    );
    let s = song("t", &text, shelf_for(g, d)).ok()?;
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

fn song_sections(page: &str) -> Vec<Node> {
    (super::scenes(page).into_iter())
        .map(|s| s.written)
        .collect()
}

/// The lines a section names that never sound, and the players that never
/// play.
fn silent(p: &Played) -> Vec<String> {
    let players: Vec<&str> = p.song.players.iter().map(|x| &*x.name).collect();
    let mut out = Vec::new();
    for (k, s) in song_sections(&p.page).iter().enumerate() {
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
    out.extend(p.said.iter().filter(|s| s.contains("never plays")).cloned());
    out
}

fn leans_on_the_chord(p: &Played, g: &'static Genre, d: Draw) -> bool {
    let Ok(f) = facts::facts("page", &p.page, shelf_for(g, d)) else {
        return false;
    };
    let Ok(claims) = facts::judge(crate::vau::CLAIMS, f) else {
        return false;
    };
    (claims.iter()).any(|c| c.said == "whoever leans, leans on the chord" && c.holds)
}

/// Notes out of reach, and where a pitched player's written notes lie.
fn reach(p: &Played) -> Vec<String> {
    let mut out: Vec<String> = (p.said.iter())
        .filter(|s| s.contains("could not play"))
        .cloned()
        .collect();
    for (who, notes) in parts(&p.song) {
        let low = notes.iter().map(|n| n.2).fold(f32::MAX, f32::min);
        let chair = p.song.players.iter().find(|x| *x.name == *who);
        let bass = chair.is_some_and(|c| c.chair == synth::instruments::Kind::Bass);
        // (B-flat under a bass's open string: as low as they are tuned.)
        if bass && low < 22.0 {
            out.push(format!("{who} down to {low}"));
        }
    }
    out
}

// ---- A fugue's own marks -------------------------------------------------

/// The notes of one voice, its top note at each start.
fn line_of(notes: &[(Q, Q, f32)]) -> Vec<(Q, Q, f32)> {
    let mut top: BTreeMap<i64, (Q, Q, f32)> = BTreeMap::new();
    for n in notes {
        let x = top.entry(tick(n.0)).or_insert(*n);
        if n.2 > x.2 {
            *x = *n;
        }
    }
    top.into_values().collect()
}

/// Where in `line` the subject's rhythm and its steps (each within a
/// semitone) are said, not overlapping.
fn entries(line: &[(Q, Q, f32)], subject: &[(Q, Q, f32)]) -> Vec<(Q, f32)> {
    let n = subject.len();
    let mut out = Vec::new();
    let mut i = 0;
    while n > 1 && i + n <= line.len() {
        let w = &line[i..i + n];
        let rhythm = (0..n - 1).all(|k| {
            let a = w[k + 1].0.to_f64() - w[k].0.to_f64();
            let b = subject[k + 1].0.to_f64() - subject[k].0.to_f64();
            (a - b).abs() < 1e-6
        });
        let steps = (0..n - 1).all(|k| {
            let a = w[k + 1].2 - w[k].2;
            let b = subject[k + 1].2 - subject[k].2;
            (a - b).abs() <= 1.0
        });
        if rhythm && steps {
            out.push((w[0].0, w[0].2));
            i += n;
        } else {
            i += 1;
        }
    }
    out
}

/// Each voice's sounding pitch at each beat.
fn beats(voices: &[Vec<(Q, Q, f32)>], bars: f64) -> Vec<Vec<Option<f32>>> {
    let n = (bars * 4.0) as usize;
    (0..n)
        .map(|b| {
            let t = b as f64 / 4.0 + 1e-6;
            (voices.iter())
                .map(|v| {
                    v.iter()
                        .filter(|x| x.0.to_f64() <= t && x.0.to_f64() + x.1.to_f64() > t)
                        .map(|x| x.2)
                        .fold(None, |a: Option<f32>, p| Some(a.map_or(p, |a| a.max(p))))
                })
                .collect()
        })
        .collect()
}

/// Share of moving pairs of voices that move in parallel fifths or octaves,
/// and share of pairs sounding a dissonance, beat by beat.
fn motion(grid: &[Vec<Option<f32>>]) -> (f64, f64) {
    let (mut par, mut moving, mut sour, mut pairs) = (0, 0, 0, 0);
    for (k, now) in grid.iter().enumerate() {
        for i in 0..now.len() {
            for j in i + 1..now.len() {
                let (Some(a), Some(b)) = (now[i], now[j]) else {
                    continue;
                };
                pairs += 1;
                let ic = ((a - b).abs().round() as i64) % 12;
                sour += usize::from(matches!(ic, 1 | 2 | 6 | 10 | 11));
                let Some(before) = k.checked_sub(1).and_then(|p| grid.get(p)) else {
                    continue;
                };
                let (Some(x), Some(y)) = (before[i], before[j]) else {
                    continue;
                };
                if x == a || y == b {
                    continue;
                }
                moving += 1;
                let was = ((x - y).abs().round() as i64) % 12;
                let same_way = (a - x).signum() == (b - y).signum();
                par += usize::from(same_way && was == ic && matches!(ic, 0 | 7));
            }
        }
    }
    (
        par as f64 / f64::from(moving.max(1) as u32),
        sour as f64 / f64::from(pairs.max(1) as u32),
    )
}

/// The same voices, each one's pitches shuffled among its own notes.
fn shuffled(voices: &[Vec<(Q, Q, f32)>], draw: u64) -> Vec<Vec<(Q, Q, f32)>> {
    (voices.iter().enumerate())
        .map(|(k, v)| {
            let mut pitches: Vec<f32> = v.iter().map(|x| x.2).collect();
            for i in (1..pitches.len()).rev() {
                let j = (seed::mix(draw, (k * 100_000 + i) as u64) % (i as u64 + 1)) as usize;
                pitches.swap(i, j);
            }
            v.iter().zip(pitches).map(|(x, p)| (x.0, x.1, p)).collect()
        })
        .collect()
}

struct Fugue {
    expected: usize,
    found: usize,
    exposition_ok: bool,
    parallels: f64,
    parallels_control: f64,
    sour: f64,
    sour_control: f64,
    home: bool,
    /// What the subject had become in each scene, and what is wrong with it.
    ways: Vec<&'static str>,
    wrong: Vec<String>,
    /// Whether it is itself, at home, when it is said for the last time.
    last_at_home: bool,
    /// Beats of a flat sixth standing over the held fifth.
    grating: usize,
}

/// What a phrase is as bar `at` begins: on the page, or as last rewritten.
fn as_it_is(p: &Played, name: &str, at: f64) -> Option<Node> {
    let mut versions = p.song.versions.iter();
    let last = versions.rfind(|v| v.phrase == name && v.from <= at + 1e-6);
    if let Some(v) = last {
        return read("v", &v.text).ok()?.into_iter().next();
    }
    let trees = read("page", &p.page).ok()?;
    let is = |t: &&Node| {
        t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some(name)
    };
    trees.iter().find(is)?.list()?.get(2).cloned()
}

/// A tune's key, and its degrees and their beats.
type InKey = (i32, Vec<(i64, f64)>);

/// A written tune: its key (that of the song, if it says none), its degrees
/// and their beats. Read here, so that the edits are not judged by themselves.
fn written_tune(n: &Node, key: i32) -> Option<InKey> {
    let list = n.list()?;
    if n.head() == Some("with") {
        let word = list.get(1)?.list()?.get(1)?.word()?;
        return written_tune(list.last()?, crate::vau::prims::tonic(word)?);
    }
    let note = |n: &Node| -> Option<(i64, f64)> {
        let Some(l) = n.list() else {
            return Some((n.to_string().parse().ok()?, 1.0));
        };
        let beats = match &l.get(1)?.form {
            Form::Num(q, _) => q.to_f64(),
            _ => return None,
        };
        Some((l.first()?.to_string().parse().ok()?, beats))
    };
    (n.head() == Some("tune")).then_some(())?;
    Some((key, list[1..].iter().map(note).collect::<Option<_>>()?))
}

/// A line of several tunes, one after another, `(seq (with ...) (tune ...))`.
fn written_line(n: &Node, key: i32) -> Option<Vec<InKey>> {
    match n.list() {
        Some([_, all @ ..]) if n.head() == Some("seq") => {
            all.iter().map(|x| written_tune(x, key)).collect()
        }
        _ => Some(vec![written_tune(n, key)?]),
    }
}

/// How `who` from bar `from` on differs from a written line, if it does: every
/// note there is time for in this metre, when it is written, up where it goes
/// up and down where it goes down, and its tonic its key's. (A rest is `-`.)
fn sung_as_written(who: &[(Q, Q, f32)], from: f64, keep: f64, line: &[InKey]) -> Option<String> {
    let mut at = 0.0;
    for (key, tune) in line {
        let mut before: Option<(i64, f32)> = None;
        for (d, beats) in tune {
            let (bar, beat) = ((at / 4.0 + 1e-9_f64).floor(), at.rem_euclid(4.0));
            // (Three thirds of a beat are a beat.)
            at = ((at + beats) * 48.0).round() / 48.0;
            if beat > 4.0 * keep - 1e-6 && beat < 4.0 - 1e-6 {
                continue;
            }
            let time = from + bar * keep + beat / 4.0;
            let Some(n) = who.iter().find(|n| (n.0.to_f64() - time).abs() < 1e-6) else {
                return Some(format!("nothing at {time:.3} for {d}"));
            };
            let home = d.rem_euclid(7) != 1 || (n.2.round() as i32 - key).rem_euclid(12) == 0;
            let same = before.is_none_or(|b| {
                let heard = (n.2 - b.1).partial_cmp(&0.0);
                heard == (d - b.0).partial_cmp(&0)
            });
            if !home || !same {
                return Some(format!("{} at {time:.3} for {d}", n.2));
            }
            before = Some((*d, n.2));
        }
    }
    None
}

/// A solo in numbers: its intervals and how many of them are a step, whether
/// its last bar is a run, whether it goes by threes or off the beat, its bars,
/// how many are like the one before (as long and as high in turn, or the same
/// notes coming back in the same order) and how long such a row is at most.
struct Solo {
    intervals: usize,
    steps: usize,
    /// How its last bar leads into the band.
    leads: Option<&'static str>,
    swings: bool,
    bars: usize,
    alike: usize,
    longest: usize,
}

/// How a solo's last bar (when and how high, to `keep`) leads into what comes: a
/// run by step, `up` or `down`; a `trill`, two notes by turns; a chord
/// `broken`, most of it by thirds and wider; or a `long` note, two beats of it.
fn leads_in(bar: &[(f64, f32)], keep: f64) -> Option<&'static str> {
    let (first, last) = (bar.first()?, bar.last()?);
    let far = |w: &[(f64, f32)]| (w[1].1 - w[0].1).abs();
    let all = bar.len() - 1;
    let steps = bar.windows(2).filter(|w| (1.0..=2.0).contains(&far(w)));
    let steps = steps.count();
    // (The same two by turns, six notes or more: a run comes back on itself once.)
    let by_turns = (bar.windows(6)).any(|w| w.windows(3).all(|w| w[0].1 == w[2].1));
    match () {
        () if keep - last.0 >= 0.5 - 1e-3 => Some("long"),
        () if all < 5 => None,
        () if 2 * steps <= all => Some("broken"),
        () if 5 * steps < 4 * all => None,
        () if by_turns => Some("trill"),
        () if last.1 > first.1 => Some("up"),
        () => Some("down"),
    }
}

fn solo_of(line: &[(Q, Q, f32)], (from, to): (f64, f64), keep: f64) -> Solo {
    let count = ((to - from) / keep).round() as usize;
    let bars: Vec<Vec<(f64, f32)>> = (0..count)
        .map(|k| {
            let a = from + k as f64 * keep - 1e-6;
            let notes = line.iter().map(|n| (n.0.to_f64() - a, n.2));
            notes.filter(|n| (0.0..keep).contains(&n.0)).collect()
        })
        .collect();
    let step = |a: f32, b: f32| (1.0..=2.0).contains(&(b - a).abs());
    let of = |bar: &[(f64, f32)]| bar.windows(2).filter(|w| step(w[0].1, w[1].1)).count();
    let all: Vec<(f64, f32)> = bars.iter().flatten().copied().collect();
    let last = bars.last().map_or(&[][..], Vec::as_slice);
    // (In sixteenths: a third of a beat is none, and off the beat is where most
    // of its notes are when they begin on none.)
    let swings = bars.iter().any(|b| {
        let at: Vec<f64> = b.iter().map(|n| (n.0 - 1e-6) * 16.0).collect();
        let threes = at.iter().any(|x| (x - x.round()).abs() > 0.1);
        let on = |by: i64| at.iter().filter(|x| x.round() as i64 % 4 == by).count();
        threes || (on(2) >= 3 || keep < 1.0 && on(2) >= 2) && on(0) <= 1
    });
    let when =
        |b: &[(f64, f32)]| -> Vec<i64> { b.iter().map(|n| (n.0 * 960.0).round() as i64).collect() };
    let way = |b: &[(f64, f32)]| -> Vec<i8> {
        let up = |w: &[(f64, f32)]| (w[1].1 > w[0].1) as i8 - (w[1].1 < w[0].1) as i8;
        b.windows(2).map(up).collect()
    };
    let order = |b: &[(f64, f32)]| -> Vec<usize> {
        let mut seen: Vec<f32> = Vec::new();
        let place = |n: &(f64, f32)| match seen.iter().position(|p| *p == n.1) {
            Some(k) => k,
            None => {
                seen.push(n.1);
                seen.len() - 1
            }
        };
        b.iter().map(place).collect()
    };
    let (mut alike, mut row, mut longest) = (0, 1, 1);
    for w in bars.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let same = when(a) == when(b) && (way(a) == way(b) || order(a) == order(b));
        alike += usize::from(same);
        row = if same { row + 1 } else { 1 };
        longest = longest.max(row);
    }
    Solo {
        intervals: all.len().saturating_sub(1),
        steps: of(&all),
        leads: leads_in(last, keep),
        swings,
        bars: bars.len(),
        alike,
        longest,
    }
}

struct Concerto {
    wrong: Vec<String>,
    /// Notes their players do not have.
    outside: Vec<String>,
    /// The ritornello: whole at home first and last, and elsewhere between.
    round: bool,
    /// How many different lists of ways its solos go by.
    figures: usize,
    /// Its solos after what they quote, in numbers.
    solos: Vec<Solo>,
    /// Leaps of more than an octave within a solo or a tutti.
    leaps: Vec<f32>,
}

fn concerto(p: &Played) -> Concerto {
    let lines = parts(&p.song);
    let keep = p.song.meter.to_f64();
    let none = Vec::new();
    let of = |who: &str| line_of(lines.get(who).unwrap_or(&none));
    let (solo, violins) = (of("solo"), of("violins"));
    let page = as_it_is(p, "ritornello", -1.0);
    let whole = page.as_ref().map(ToString::to_string);
    let (mut wrong, mut leaps) = (Vec::new(), Vec::new());
    let (mut tuttis, mut figures) = (Vec::new(), std::collections::BTreeSet::new());
    let mut solos = Vec::new();
    // (Its last bars are drawn out: they are not measured.)
    let scenes = super::scenes(&p.page);
    for s in &scenes[..scenes.len() - 1] {
        let said = s.written.to_string();
        let (who, phrase) = match () {
            () if said.contains("(solo (free flight))") => (&solo, "flight"),
            () if said.contains("(solo (high (free flight)))") => (&solo, "flight"),
            () if said.contains("(violins (sung-by") => (&violins, "ritornello"),
            // (The two bars before the first tutti.)
            () => continue,
        };
        let now = as_it_is(p, phrase, s.from);
        let line = now.as_ref().and_then(|n| written_line(n, p.song.key));
        match line.map(|l| sung_as_written(who, s.from, keep, &l)) {
            Some(None) => {}
            Some(Some(w)) => wrong.push(format!("{phrase}: {w}")),
            None => wrong.push(format!("{phrase} is no tune")),
        }
        if phrase == "ritornello" {
            tuttis.push(now.map(|n| n.to_string()));
        } else {
            figures.insert(as_it_is(p, "ways", s.from).map(|n| n.to_string()));
            let from = s.from + 2.0 * keep;
            let to = s.from + s.bars * keep;
            solos.push(solo_of(&solo, (from, to), keep));
        }
        let (from, to) = (s.from - 1e-6, s.from + s.bars * keep - 1e-6);
        let own: Vec<f32> = (who.iter())
            .filter(|n| (from..to).contains(&n.0.to_f64()))
            .map(|n| n.2)
            .collect();
        let far = own.windows(2).map(|w| w[1] - w[0]);
        leaps.extend(far.filter(|x| x.abs() > 12.0));
    }
    let away = (tuttis.iter().flatten()).any(|t| t.starts_with("(with (key "));
    play::REACHED.lock().unwrap().clear();
    let _ = play::score(&p.song);
    let written = std::mem::take(&mut *play::REACHED.lock().unwrap());
    let outside = (written.iter())
        .filter(|(who, ..)| who != "keys")
        .filter_map(|(who, (lo, hi), _, line)| {
            let out = line.iter().filter(|n| !(*lo..=*hi).contains(&n.2));
            let n = out.count();
            (n > 0).then(|| format!("{who} {n} of {} not in {lo}..{hi}", line.len()))
        })
        .collect();
    Concerto {
        wrong,
        outside,
        round: tuttis.first() == Some(&whole) && tuttis.last() == Some(&whole) && away,
        figures: figures.len(),
        solos,
        leaps,
    }
}

/// How a tune is built: a letter for each `beats` of its first four, the same
/// one for the same rhythm.
fn scheme(tune: &[(i64, f64)], beats: f64) -> String {
    let mut parts: Vec<Vec<i64>> = vec![Vec::new(); 4];
    let mut at = 0.0;
    for (_, len) in tune {
        let k = ((at + 1e-9) / beats) as usize;
        if let Some(part) = parts.get_mut(k) {
            part.extend([at - k as f64 * beats, *len].map(|x| (x * 48.0).round() as i64));
        }
        at += len;
    }
    let mut seen: Vec<&Vec<i64>> = Vec::new();
    let mut letter = |p| match seen.iter().position(|s| *s == p) {
        Some(k) => k,
        None => {
            seen.push(p);
            seen.len() - 1
        }
    };
    parts
        .iter()
        .map(|p| (b'A' + letter(p) as u8) as char)
        .collect()
}

/// How many ways the tunes of forty songs are built, and how much of them the
/// commonest is.
fn schemes(played: &[Played], phrase: &str, beats: f64) -> (usize, f64, BTreeMap<String, usize>) {
    let mut all: BTreeMap<String, usize> = BTreeMap::new();
    for p in played.iter().take(40) {
        let tune = as_it_is(p, phrase, -1.0).and_then(|n| written_tune(&n, p.song.key));
        *all.entry(tune.map_or_else(String::new, |t| scheme(&t.1, beats)))
            .or_default() += 1;
    }
    let of = all.values().sum::<usize>().max(1);
    let most = all.values().max().copied().unwrap_or(0);
    (all.len(), most as f64 / of as f64, all)
}

/// The notes of bar `k` of a tune (from 0), one that goes over its edge cut.
fn bar_of(t: &[(i64, f64)], k: usize) -> Vec<(i64, f64)> {
    let (from, to) = (4.0 * k as f64, 4.0 * k as f64 + 4.0);
    let mut at = 0.0;
    let mut out = Vec::new();
    for (d, len) in t {
        let (a, b) = (f64::max(at, from), f64::min(at + len, to));
        if b > a + 1e-9 {
            out.push((*d, b - a));
        }
        at += len;
    }
    out
}

/// How a tune is made of the subject, if it is.
fn made_of(t: &[(i64, f64)], subject: &[(i64, f64)]) -> Option<&'static str> {
    let same = |a: &[(i64, f64)], b: &[(i64, f64)], turn: i64, pace: f64| {
        a.len() == b.len()
            && a.iter().zip(b).all(|(x, y)| {
                (x.1 - y.1 * pace).abs() < 1e-9 && x.0 - a[0].0 == turn * (y.0 - b[0].0)
            })
    };
    for (way, turn, pace) in [
        ("itself", 1, 1.0),
        ("mirror", -1, 1.0),
        ("slow", 1, 2.0),
        ("slow mirror", -1, 2.0),
    ] {
        if same(t, subject, turn, pace) {
            return Some(way);
        }
    }
    let units = [
        ("sequence", bar_of(subject, 0), 1.0),
        ("sequence", bar_of(subject, 1), 1.0),
        ("quick sequence", bar_of(subject, 0), 0.5),
    ];
    units.into_iter().find_map(|(way, unit, pace)| {
        let whole = t.len() > unit.len() && t.len().is_multiple_of(unit.len());
        let all = t.chunks(unit.len()).all(|c| same(c, &unit, 1, pace));
        (whole && all).then_some(way)
    })
}

/// Each scene of a fugue: what the subject has become by then is made of it,
/// and whoever has it in the cast sings that, note for note; whoever else is
/// in the cast, and does not rest, is heard.
fn followed(p: &Played, scenes: &[super::Scene]) -> (Vec<&'static str>, Vec<String>) {
    let (mut ways, mut wrong) = (Vec::new(), Vec::new());
    let lines = parts(&p.song);
    let seed = as_it_is(p, "subject", -1.0).and_then(|n| written_tune(&n, p.song.key));
    let Some((_, first)) = seed else {
        return (ways, vec!["no subject".into()]);
    };
    for s in scenes {
        let bar = s.from + 1.0;
        let Some(cast) = as_it_is(p, "cast", s.from) else {
            wrong.push(format!("bar {bar}: no cast"));
            continue;
        };
        for c in cast.list().unwrap_or_default().iter().skip(1) {
            let l = c.list().unwrap_or_default();
            let (who, does) = (l[0].to_string(), l[1].to_string());
            // (Its last notes may be drawn out: a song slows at its end.)
            let sung: Vec<_> = (lines.get(&who).into_iter())
                .flat_map(|v| line_of(v))
                .filter(|n| {
                    let at = n.0.to_f64();
                    s.from - 1e-6 <= at && at < s.from + s.bars - 1e-6
                })
                .collect();
            if sung.is_empty() != (does == "rests") {
                wrong.push(format!("bar {bar}: {who} {does}: {} notes", sung.len()));
            }
            if does != "subject" {
                continue;
            }
            let now = as_it_is(p, "subject", s.from).and_then(|n| written_tune(&n, p.song.key));
            let Some((key, tune)) = now else {
                wrong.push(format!("bar {bar}: no tune to read"));
                continue;
            };
            match made_of(&tune, &first) {
                Some(way) => ways.push(way),
                None => wrong.push(format!("bar {bar}: not of the subject: {tune:?}")),
            }
            let mut at = s.from;
            for (k, (d, beats)) in tune.iter().enumerate() {
                let Some(n) = sung.get(k) else {
                    wrong.push(format!("bar {bar}: {who} stops at note {k}"));
                    break;
                };
                let on_time = (n.0.to_f64() - at).abs() < 1e-6;
                at += beats / 4.0;
                let Some((d0, n0)) = tune.first().zip(sung.first()) else {
                    break;
                };
                let (up, heard) = (d - d0.0, n.2 - n0.2);
                let same = (up.signum() as f32 - if heard == 0.0 { 0.0 } else { heard.signum() })
                    .abs()
                    < 0.5;
                // (Its tonic is its key's, whatever its mode.)
                let home = d.rem_euclid(7) != 1 || (n.2.round() as i32 - key).rem_euclid(12) == 0;
                if !(on_time && same && home) {
                    wrong.push(format!("bar {bar}: {who} note {k} is {} for {d}", n.2));
                    break;
                }
            }
        }
    }
    (ways, wrong)
}

/// Notes of a beat or more a half tone over the fifth the bass is holding.
fn grating(p: &Played, scenes: &[super::Scene]) -> usize {
    let lines = parts(&p.song);
    let held = |s: &super::Scene| {
        as_it_is(p, "cast", s.from).is_some_and(|c| c.to_string().contains("(bass pedal)"))
    };
    let mut out = 0;
    for s in scenes.iter().filter(|s| held(s)) {
        for (_, notes) in lines.iter().filter(|l| l.0 != "bass") {
            out += (notes.iter())
                .filter(|n| s.from - 1e-6 <= n.0.to_f64() && n.0.to_f64() < s.from + s.bars - 1e-6)
                .filter(|n| n.1.to_f64() > 0.249)
                .filter(|n| (n.2.round() as i32 - p.song.key).rem_euclid(12) == 8)
                .count();
        }
    }
    out
}

fn fugue(p: &Played, g: &'static Genre, d: Draw, number: u64) -> Option<Fugue> {
    let subject = alone(p, g, d, "subject")?.0;
    let voices: Vec<Vec<(Q, Q, f32)>> = (parts(&p.song).into_iter())
        .filter(|(who, _)| matches!(&**who, "treble" | "alto" | "tenor" | "bass"))
        .map(|(_, v)| line_of(&v))
        .collect();
    let scenes = super::scenes(&p.page);
    let (ways, wrong) = followed(p, &scenes);
    let expected = ways.iter().filter(|w| **w == "itself").count();
    let mut all: Vec<(Q, f32)> = voices.iter().flat_map(|v| entries(v, &subject)).collect();
    all.sort_by_key(|x| tick(x.0));
    let found = all.len();
    let voiced = voices
        .iter()
        .filter(|v| !entries(v, &subject).is_empty())
        .count();
    let fifth = all.get(1).zip(all.first()).is_some_and(|(b, a)| {
        let ic = ((b.1 - a.1).round() as i64).rem_euclid(12);
        matches!(ic, 5 | 7)
    });
    let bars = p.song.music.len.0.to_f64();
    let (parallels, sour) = motion(&beats(&voices, bars));
    let (parallels_control, sour_control) = motion(&beats(&shuffled(&voices, number), bars));
    let bass = parts(&p.song).get("bass").and_then(|b| b.last().copied());
    let tonic = bass.is_some_and(|b| (b.2.round() as i32 - p.song.key).rem_euclid(12) == 0);
    let moved = |n: Option<Node>| n.is_some_and(|n| n.head() == Some("with"));
    let away = (p.song.versions.iter())
        .any(|v| v.phrase == "subject" && v.text.contains("(mode ") && v.from > 0.0);
    Some(Fugue {
        expected,
        found,
        exposition_ok: found >= 3 && voiced >= 2 && fifth,
        parallels,
        parallels_control,
        sour,
        sour_control,
        home: !moved(as_it_is(p, "ground", bars)) && tonic && away,
        ways,
        wrong,
        last_at_home: {
            let mut all = scenes.iter().rev();
            let sung = |c: Node| c.to_string().contains(" subject)");
            let last = all.find(|s| as_it_is(p, "cast", s.from).is_some_and(sung));
            let then = last.and_then(|s| as_it_is(p, "subject", s.from));
            let of = |n: Option<Node>| n.and_then(|n| written_tune(&n, p.song.key));
            of(then).is_some_and(|t| Some(t) == of(as_it_is(p, "subject", -1.0)))
        },
        grating: grating(p, &scenes),
    })
}

// ---- The marks ---------------------------------------------------------------

const NUMBERS: std::ops::Range<u64> = 500..540;
const ALL: std::ops::Range<u64> = 500..560;

/// The steps half the songs of a kind are written in, at the most. (The dearest
/// is thall's melodeath with 190,000 of the 2,000,000 any song may take.)
const STEPS: f64 = 250_000.0;

struct Of {
    played: Vec<Played>,
    faults: Vec<String>,
    secs: f64,
}

fn all_of(g: &'static Genre, d: Draw, numbers: impl Iterator<Item = u64>) -> Of {
    let t = Instant::now();
    let mut of = Of {
        played: Vec::new(),
        faults: Vec::new(),
        secs: 0.0,
    };
    for n in numbers {
        match played(g, d, n) {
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

fn share<T>(of: &[T], ok: impl Fn(&T) -> bool) -> f64 {
    of.iter().filter(|x| ok(x)).count() as f64 / of.len().max(1) as f64
}

/// How many different ones of each of a kind's songs there are, and how
/// much of them the commonest is.
fn sameness(g: &'static Genre, kind: &'static str, all: &[Played]) -> Vec<(String, usize, f64)> {
    let d = Draw::Kind(kind);
    let count = |what: &str, of: Vec<String>| {
        let n = of.len().max(1);
        let mut tally: BTreeMap<String, usize> = BTreeMap::new();
        for x in of {
            *tally.entry(x).or_default() += 1;
        }
        let most = tally.values().max().copied().unwrap_or(0);
        (what.to_owned(), tally.len(), most as f64 / n as f64)
    };
    let forms = all.iter().map(|p| {
        // (Scenes that are phrases, as they are played.)
        if p.page.contains("(rewrite ") {
            let all = super::scenes(&p.page).into_iter();
            let s: Vec<String> = all.map(|s| format!("{} {}", s.role, s.bars)).collect();
            return s.join(" ");
        }
        let s: Vec<String> = (song_sections(&p.page).iter())
            .map(|t| {
                let l = t.list().unwrap_or_default();
                let at = |k: usize| l.get(k).map(ToString::to_string).unwrap_or_default();
                format!("{} {}", at(2), at(1))
            })
            .collect();
        s.join(" ")
    });
    let kicks = all.iter().map(|p| {
        let head = p.page.split("(song ").next().unwrap_or_default().to_owned();
        let k: Vec<String> = (head.split("(kick \"").skip(1))
            .map(|x| x.split('"').next().unwrap_or_default().to_owned())
            .collect();
        k.join(" ")
    });
    let loops = all.iter().map(|p| {
        let trees = read("page", &p.page).unwrap_or_default();
        (trees.iter())
            .find(|t| {
                t.head() == Some("phrase") && t.list().and_then(|l| l.get(1)?.word()) == Some("way")
            })
            .map(ToString::to_string)
            .unwrap_or_default()
    });
    let rhythms = all.iter().map(|p| {
        let t = alone(p, g, d, thall_tune_of(g, kind)).map_or(Vec::new(), |t| t.0);
        let l: Vec<String> = t
            .iter()
            .map(|x| format!("{}", x.1.to_f64() * 4.0))
            .collect();
        l.join(" ")
    });
    let tunes = all.iter().map(|p| {
        let t = alone(p, g, d, thall_tune_of(g, kind)).map_or(Vec::new(), |t| t.0);
        let l: Vec<String> = t
            .windows(2)
            .map(|x| format!("{}", x[1].2 - x[0].2))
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
    vec![
        count("forms", forms.collect()),
        count("kick bars", kicks.collect()),
        count("chord loops", loops.collect()),
        count("tune rhythms", rhythms.collect()),
        count("tune steps", tunes.collect()),
        count("bass first full", bass.collect()),
    ]
}

/// Every mark of a genre, as a table, and whether each holds.
fn marks(g: &'static Genre) -> (Vec<String>, Vec<String>) {
    let (mut said, mut failed) = (Vec::new(), Vec::new());
    let mut check = |ok: bool, line: String| {
        if !ok {
            failed.push(line.clone());
        }
        said.push(format!(
            "{} {} {line}",
            if ok { "ok  " } else { "FAIL" },
            g.book
        ));
    };
    let ours: Vec<(usize, Of)> = (g.kinds.iter().enumerate())
        .map(|(k, w)| (k, all_of(g, Draw::Kind(w), ALL)))
        .collect();
    for (k, of) in &ours {
        check(
            of.faults.is_empty(),
            format!(
                "P {} plays {}/60 {:?}",
                g.kinds[*k],
                of.played.len(),
                of.faults.first()
            ),
        );
    }
    let drawn: Vec<String> = ALL
        .filter_map(|n| crate::vau::piece(&g.book.replace('-', " "), n).err())
        .collect();
    check(
        drawn.is_empty(),
        format!("P drawn 60: {} faults {:?}", drawn.len(), drawn.first()),
    );
    if g.kinds.len() > 1 {
        let rows: Vec<(usize, Vec<f64>)> = (ours.iter())
            .flat_map(|(k, of)| (of.played.iter().take(40)).map(|p| (*k, features(&p.song))))
            .collect();
        let (acc, recall) = told_apart(&rows);
        let chance = 1.0 / g.kinds.len() as f64;
        let bar = if g.kinds.len() == 2 { 0.85 } else { 0.7 };
        check(
            acc >= bar && recall.iter().all(|r| *r >= 0.5),
            format!("M told apart {acc:.3} (chance {chance:.2}), recall {recall:.2?}"),
        );
        let mut shuffled = Vec::new();
        let mut refused = 0;
        // (Of kinds that write themselves the songs change names instead:
        // what tells them apart must not tell those.)
        let own = g.kinds.iter().any(|k| thall_writes_itself(g, k));
        if own {
            for (i, (_, row)) in rows.iter().enumerate() {
                let any = seed::mix(seed::from_text(g.book), i as u64) % g.kinds.len() as u64;
                shuffled.push((any as usize, row.clone()));
            }
        }
        for (k, kind) in g.kinds.iter().enumerate().filter(|_| !own) {
            for n in NUMBERS {
                let draw = seed::mix(seed::from_text(kind), n);
                match played(g, Draw::Mixed(draw), n) {
                    Ok(p) => shuffled.push((k, features(&p.song))),
                    Err(_) => refused += 1,
                }
            }
        }
        let (control, _) = told_apart(&shuffled);
        let most = if g.kinds.len() == 2 {
            0.65
        } else {
            chance + 0.15
        };
        check(
            control <= most && refused == 0,
            format!(
                "C shuffled words told apart {control:.3} of {} songs, {refused} refused",
                shuffled.len()
            ),
        );
    }
    let old = g.old.map(|_| all_of(g, Draw::Old, NUMBERS));
    for (k, of) in &ours {
        let kind = g.kinds[*k];
        let d = Draw::Kind(kind);
        if of.played.is_empty() {
            check(false, format!("{kind}: nothing played to mark"));
            continue;
        }
        let own = g.book == "thall" && thall_writes_itself(g, kind);
        let by = |law: TuneLaw| -> Vec<String> {
            (of.played.iter())
                .filter_map(|p| match alone(p, g, d, thall_tune_of(g, kind)) {
                    Some((t, key, mode)) => law(&t, key, mode).err(),
                    None => Some("no tune".into()),
                })
                .collect()
        };
        let without = |fails: &[String]| 1.0 - fails.len() as f64 / of.played.len().max(1) as f64;
        let fails = by(sung::singable);
        let sing = without(&fails);
        // (A concerto's tune is in its tutti; the void's is hardly one.)
        let least = match kind {
            "concerto" => 0.0,
            "void" => 0.3,
            "fugue" => 0.2,
            _ => 0.8,
        };
        if own {
            // (`singable` asks for four notes said again exactly: it was made
            // of one bar said three times, and every thall came to be that.)
            let fails = by(|t, _, _| thall_steps(t));
            check(
                without(&fails) >= 0.8,
                format!(
                    "Q1 {kind} goes by steps {:.2} {:?}",
                    without(&fails),
                    fails.first()
                ),
            );
            let fails = by(|t, key, mode| {
                let again = sung::said_twice(t, key, mode);
                again.then_some(()).ok_or("no idea said twice".into())
            });
            check(
                without(&fails) >= thall_says_again(kind),
                format!("Q1 {kind} says four notes again {:.2}", without(&fails)),
            );
            // (Whether it is at its top once is taste: it is told, not asked.)
            let fails = by(|t, _, _| {
                let top = t.iter().map(|n| n.2).fold(f32::MIN, f32::max);
                let once = t.iter().filter(|n| n.2 == top).count() == 1;
                once.then_some(()).ok_or("more tops than one".into())
            });
            check(
                true,
                format!("Q1 {kind} is at its top once {:.2}", without(&fails)),
            );
            let fails = by(|t, _, _| thall_followed(t));
            check(
                without(&fails) >= 0.9,
                format!(
                    "Q1 {kind} can be followed {:.2} (singable, as others are asked: {sing:.2}) {:?}",
                    without(&fails),
                    fails.first()
                ),
            );
        } else {
            check(
                sing >= least,
                format!("Q1 {kind} singable {sing:.2} {:?}", fails.first()),
            );
        }
        if let (Some(old), Some(_)) = (&old, g.old) {
            let was = share(&old.played, |p| leans_on_the_chord(p, g, Draw::Old));
            let now = share(&of.played, |p| leans_on_the_chord(p, g, d));
            check(
                now >= was - 0.05,
                format!("Q2 {kind} leans on the chord {now:.2} (old {was:.2})"),
            );
            let size = |of: &Of| median(of.played.iter().map(|p| p.page.len() as f64).collect());
            check(
                // (Scenes that are not one another take writing: as long as a
                // breakcore song's page at the most.)
                size(of) <= (1.5 * size(old)).max(9_000.0),
                format!(
                    "Q7 {kind} page {:.0} bytes (old {:.0})",
                    size(of),
                    size(old)
                ),
            );
            // (What it costs to write is counted in steps: a clock tells as
            // much of who else is on the machine, and is only read out.)
            let steps = median(of.played.iter().map(|p| f64::from(p.steps)).collect());
            check(
                steps <= STEPS,
                format!(
                    "Q7 {kind} takes {steps:.0} steps to write, {:.2} s for 40 (old {:.2})",
                    of.secs * 40.0 / 60.0,
                    old.secs
                ),
            );
            let slows = |of: &Of| share(&of.played, |p| p.page.contains("(slows 1)"));
            check(
                (slows(of) - slows(old)).abs() <= 0.1 || slows(of) > slows(old),
                format!(
                    "Q8 {kind} slows at the end {:.2} (old {:.2})",
                    slows(of),
                    slows(old)
                ),
            );
        }
        let quiet: Vec<String> = of.played.iter().flat_map(silent).collect();
        check(
            quiet.is_empty(),
            format!("Q3 {kind} silent {} {:?}", quiet.len(), quiet.first()),
        );
        let far: Vec<String> = of.played.iter().flat_map(reach).collect();
        check(
            far.is_empty(),
            format!("Q4 {kind} out of reach {} {:?}", far.len(), far.first()),
        );
        let lengths: Vec<f64> = of.played.iter().map(|p| p.seconds).collect();
        let (lo, hi) = (
            lengths.iter().copied().fold(f64::MAX, f64::min),
            lengths.iter().copied().fold(0.0, f64::max),
        );
        check(
            lo >= 85.0 && hi <= 215.0,
            format!(
                "Q5 {kind} {lo:.0}..{hi:.0} s, median {:.0}",
                median(lengths)
            ),
        );
        let table = sameness(g, kind, &of.played[..of.played.len().min(40)]);
        for (what, n, most) in table {
            // (Told, not asked: a style may be made of one rhythm. But half
            // of all concertos had one bass and one form.)
            if kind == "concerto" && matches!(&*what, "forms" | "bass first full") {
                check(most <= 0.4, format!("V {kind} {what}: commonest {most:.2}"));
            }
            if kind == "fugue" && what == "forms" {
                check(n >= 36, format!("V {kind} {n} forms, commonest {most:.2}"));
            }
            println!("V {kind} {what}: {n} different, commonest {most:.2}");
        }
        if g.book == "baroque" {
            // (Two ways and three were there, the commonest of them 0.72 and 0.68
            // of the songs. A subject goes by half bars.)
            let (phrase, beats) = match kind {
                "fugue" => ("subject", 2.0),
                _ => ("ritornello", 4.0),
            };
            let (ways, most, all) = schemes(&of.played, phrase, beats);
            check(
                ways >= 5 && most <= 1.0 / 3.0,
                format!("T {kind}: {phrase} built in {ways} ways, commonest {most:.2}: {all:?}"),
            );
            let moved = share(&of.played, |p| !p.moved.is_empty());
            let first = of.played.iter().find_map(|p| p.moved.first());
            // (A soloist's phrase may be; a voice among others crowds one.)
            check(
                kind == "concerto" || moved <= 0.05,
                format!("Q4 {kind} parts moved by octaves in {moved:.2} {first:?}"),
            );
        }
        if g.book == "baroque" {
            // (A ground shorter than its section leaves it bare; one longer
            // loses its last chord.)
            let ends = share(&of.played, |p| {
                let chords = p.song.music.events.iter().filter_map(|e| match e.what {
                    What::Stands(c) => Some((e.at, c.root)),
                    _ => None,
                });
                let last = chords.max_by_key(|c| c.0);
                last.is_some_and(|c| (c.1 - p.song.key).rem_euclid(12) == 0)
            });
            check(
                ends == 1.0,
                format!("B6 {kind} stands on its tonic at the end {ends:.2}"),
            );
            const HALF: Q = Q::ratio::<1, 2>();
            let mut loose = Vec::new();
            for (p, song) in of.played.iter().zip(ALL) {
                for (who, notes) in parts(&p.song) {
                    // (The soloist is done before the last tutti.)
                    if who == "solo" {
                        continue;
                    }
                    // (Keys strike their last chord again and again.)
                    let long = who == "keys" || notes.last().is_some_and(|n| n.1 >= HALF);
                    let Some(n) = notes.last() else { continue };
                    let on = (n.2.round() as i32 - p.song.key).rem_euclid(12);
                    if !matches!(on, 0 | 3 | 4 | 7) || !long {
                        let tail: Vec<(f64, f64, f32)> = (notes.iter().rev().take(4))
                            .map(|n| (n.0.to_f64(), n.1.to_f64(), n.2))
                            .collect();
                        loose.push(format!("{song} {who} {on}: {tail:?}"));
                    }
                }
            }
            check(
                loose.is_empty(),
                format!("B8 {kind} ends holding its tonic chord, but {loose:?}"),
            );
        }
        if kind == "concerto" {
            let all: Vec<Concerto> = of.played.iter().map(concerto).collect();
            let wrong: Vec<String> = (all.iter().zip(ALL))
                .flat_map(|(c, n)| c.wrong.iter().map(move |w| format!("{n} {w}")))
                .collect();
            check(
                wrong.is_empty(),
                format!(
                    "K1 what is sung is what the ritornello has become: {} wrong {:?}",
                    wrong.len(),
                    wrong.iter().take(12).collect::<Vec<_>>()
                ),
            );
            let outside: Vec<String> = (all.iter().zip(ALL))
                .flat_map(|(c, n)| c.outside.iter().map(move |w| format!("{n} {w}")))
                .collect();
            check(
                outside.is_empty(),
                format!(
                    "K5 notes a player does not have, in {} parts: {:?}",
                    outside.len(),
                    outside.iter().take(12).collect::<Vec<_>>()
                ),
            );
            let round = share(&all, |c| c.round);
            check(
                round == 1.0,
                format!("K2 whole at home, elsewhere, and whole at home {round:.2}"),
            );
            let grows = share(&all, |c| c.figures >= 2);
            check(
                grows == 1.0,
                format!("K3 no solo is spun like the one before {grows:.2}"),
            );
            // (In brackets the concertos before this one, 13 of them: solos
            // written out, chord after chord.)
            let solos: Vec<&Solo> = all.iter().flat_map(|c| &c.solos).collect();
            let sum = |of: fn(&Solo) -> usize| solos.iter().map(|s| of(s)).sum::<usize>() as f64;
            let steps = sum(|s| s.steps) / sum(|s| s.intervals).max(1.0);
            check(
                steps >= 0.4,
                format!("K6 steps in the solos {steps:.2} (0.23)"),
            );
            let alike = sum(|s| s.alike) / sum(|s| s.bars).max(1.0);
            let row = solos.iter().map(|s| s.longest).max().unwrap_or(0);
            check(
                alike < 0.1 && row <= 3,
                format!("K7 bars of a solo like the one before {alike:.3} (0.01), {row} in a row"),
            );
            // (A solo leads into the band in one of five ways, no way comes twice
            // in a song, and the last runs up.)
            let leads = share(&solos, |s| s.leads.is_some());
            let once = share(&all, |c| {
                let ways: Vec<_> = c.solos.iter().filter_map(|s| s.leads).collect();
                let other = |k: usize| !ways[..k].contains(&ways[k]);
                (0..ways.len()).all(other)
            });
            let up = share(&all, |c| {
                c.solos.last().is_some_and(|s| s.leads == Some("up"))
            });
            check(
                leads >= 0.95 && once >= 0.95 && up >= 0.95,
                format!(
                    "K8 solos that lead into the band {leads:.2}, no way twice {once:.2}, the last a run up {up:.2}"
                ),
            );
            let swing = share(&all, |c| c.solos.iter().any(|s| s.swings));
            check(
                swing == 1.0,
                format!("K9 songs with threes or notes off the beat {swing:.2} (0.23)"),
            );
            let early: Vec<u64> = (of.played.iter().zip(ALL))
                .filter(|(p, _)| p.song.versions.iter().any(|v| v.from <= 0.0))
                .map(|(_, n)| n)
                .collect();
            check(
                early.is_empty(),
                format!("K10 written again before it is heard: {early:?}"),
            );
            // (7 of 19 when each was written out.)
            let far = share(&all, |c| !c.leaps.is_empty());
            let first = all.iter().find_map(|c| c.leaps.first());
            check(
                far <= 0.1,
                format!("K4 leaps over an octave in {far:.2} {first:?}"),
            );
            // (A beat: the keys may come in after one, and no pattern of
            // theirs leaves more.)
            let bare = |of: &Of| -> Vec<String> {
                (of.played.iter().zip(ALL))
                    .map(|(p, n)| (n, silence_of(&p.song, "keys")))
                    .filter(|(_, gap)| *gap > 0.25 + 1e-3)
                    .map(|(n, gap)| format!("{n}: {gap:.2}"))
                    .collect()
            };
            let now = bare(of);
            check(
                now.is_empty(),
                format!("B7 concertos whose keys are silent over a beat: {now:?}"),
            );
            let was = bare(&all_of(g, Draw::Bare, ALL));
            check(
                !was.is_empty(),
                format!("B7 the same law on the keys of 1db271b finds {was:?}"),
            );
            let home = share(&of.played, |p| {
                let bass = parts(&p.song).get("bass").and_then(|b| b.last().copied());
                bass.is_some_and(|b| (b.2.round() as i32 - p.song.key).rem_euclid(12) == 0)
            });
            check(
                home == 1.0,
                format!("B6 a concerto's last bass note is home {home:.2}"),
            );
        }
        if g.book == "baroque" && kind == "fugue" {
            let f: Vec<Fugue> = (of.played.iter().zip(ALL))
                .filter_map(|(p, n)| fugue(p, g, d, n))
                .collect();
            let (e, x) = (
                f.iter().map(|x| x.expected).sum::<usize>(),
                f.iter().map(|x| x.found.min(x.expected)).sum::<usize>(),
            );
            check(
                f.len() == of.played.len() && x as f64 >= 0.95 * e as f64,
                format!(
                    "B2 entries that are the subject {x} of {e} in {} fugues",
                    f.len()
                ),
            );
            let wrong: Vec<String> = (f.iter().zip(ALL))
                .flat_map(|(x, n)| x.wrong.iter().map(move |w| format!("{n} {w}")))
                .collect();
            check(
                wrong.is_empty(),
                format!(
                    "B2 what is sung is what the subject has become: {} wrong {:?}",
                    wrong.len(),
                    wrong.iter().take(12).collect::<Vec<_>>()
                ),
            );
            let home = share(&f, |x| x.last_at_home);
            check(
                home == 1.0,
                format!("B4 the subject itself, at home, when it is last said {home:.2}"),
            );
            // (4 of 21, when each voice had the whole song written at once.)
            let grates = share(&f, |x| x.grating > 0);
            check(
                grates <= 0.1,
                format!("B10 a flat sixth stands over the held fifth in {grates:.2}"),
            );
            let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
            for w in f.iter().flat_map(|x| &x.ways) {
                *kinds.entry(w).or_default() += 1;
            }
            let of_three = share(&f, |x| {
                x.ways
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    >= 3
            });
            check(
                of_three == 1.0,
                format!("B9 at least three ways of the subject in {of_three:.2}: {kinds:?}"),
            );
            check(
                f.iter().all(|x| x.exposition_ok),
                format!(
                    "B2 exposition: 3 entries, 2 voices, answered at a fifth: {}/{}",
                    f.iter().filter(|x| x.exposition_ok).count(),
                    f.len()
                ),
            );
            let mean = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
            let (par, par_c) = (
                mean(f.iter().map(|x| x.parallels).collect()),
                mean(f.iter().map(|x| x.parallels_control).collect()),
            );
            check(
                // (Voices written against each other: 0.001 in twenty; 0.112
                // when each was given a phrase of its own.)
                par < 0.01,
                format!("B3 parallel fifths/octaves {par:.5} (shuffled {par_c:.3})"),
            );
            check(
                f.iter().all(|x| x.home),
                format!(
                    "B4 away and home, the bass ending on the tonic {}/{}",
                    f.iter().filter(|x| x.home).count(),
                    f.len()
                ),
            );
            let (sour, sour_c) = (
                mean(f.iter().map(|x| x.sour).collect()),
                mean(f.iter().map(|x| x.sour_control).collect()),
            );
            check(
                sour <= sour_c - 0.05,
                format!("B5 dissonant pairs on the beat {sour:.3} (shuffled {sour_c:.3})"),
            );
        }
    }
    (said, failed)
}

#[test]
fn thall_kinds_are_told_apart_and_lose_nothing() {
    let (said, failed) = marks(&GENRES[0]);
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

#[test]
fn dungeon_synth_kinds_are_told_apart_and_lose_nothing() {
    let (said, failed) = marks(&GENRES[1]);
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

#[test]
fn black_metal_kinds_are_told_apart_and_lose_nothing() {
    let (said, failed) = marks(&GENRES[2]);
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

#[test]
fn baroque_kinds_are_told_apart_and_a_fugue_is_one() {
    let (said, failed) = marks(&GENRES[3]);
    assert!(failed.is_empty(), "{}", said.join("\n"));
}

/// Who is given a note that its instrument does not have, and which: it would
/// be played an octave off, and the line it is in another line.
fn not_theirs(p: &Played) -> Vec<String> {
    play::REACHED.lock().unwrap().clear();
    play::score(&p.song).unwrap();
    let written = std::mem::take(&mut *play::REACHED.lock().unwrap());
    assert!(!written.is_empty(), "nobody's reach is known");
    let mut out = Vec::new();
    for (who, (lo, hi), _, line) in written {
        for (at, _, pitch) in line.iter().filter(|n| !(lo..=hi).contains(&n.2)) {
            let bar = at.to_f64() + 1.0;
            out.push(format!("{who} {pitch} at {bar:.2}, has {lo}..{hi}"));
        }
    }
    out
}

/// (93079, an oboe's entry: its last note was seated an octave under the rest.)
/// (And 93046: its first bar wrote again what was sung as it was.)
/// (An oboe's in 93053, a flute's in 93145 and a tuba's in 93464 fitted in no octave
/// that all who might be hired have, though in one that they have; an oboe's in 93296
/// in none at all.)
#[test]
fn every_voice_of_a_fugue_has_every_note_it_is_given() {
    let g = &GENRES[3];
    let all = (700..899).chain([93_053, 93_079, 93_145, 93_296, 93_464]);
    let wrong: Vec<String> = all
        .flat_map(|n| {
            let p = played(g, Draw::Kind("fugue"), n).unwrap_or_else(|e| panic!("{e}"));
            let mut of = not_theirs(&p);
            of.truncate(3);
            // (Nor is anything written again before a note of it was heard.)
            if let Some(v) = p.song.versions.iter().find(|v| v.from <= 0.0) {
                of.push(format!("bar 1: {}", v.said));
            }
            of.into_iter().map(move |w| format!("{n}: {w}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    // Sung two octaves up it is caught.
    let page = written(g, Draw::Kind("fugue"), 700).unwrap().0;
    let up = page.replacen("(over ground) weave", "(high (high weave))", 1);
    assert_ne!(up, page);
    let s = song("page", &up, books::shelf).unwrap();
    let high = Played {
        page: up,
        song: s,
        said: Vec::new(),
        moved: Vec::new(),
        seconds: 0.0,
        steps: 0,
    };
    assert!(!not_theirs(&high).is_empty());
}

/// The notes a page holds over into another scene: how many, and those that were
/// not a beat long and in accord before, rub against nobody, or do not fall by a
/// step a beat later to where nobody rubs.
fn held_over(page: &str) -> (usize, Vec<String>) {
    let song = super::as_written("page", page, books::shelf).unwrap_or_else(|e| panic!("{e}"));
    let mut notes: Vec<(&str, f64, f64, f32, bool)> = Vec::new();
    for e in &song.music.events {
        if let What::Note { pitch, joined, .. } = e.what {
            let who = e.part.as_deref().unwrap_or("");
            let at = e.at.to_f64();
            notes.push((who, at, at + e.len.to_f64(), pitch, joined));
        }
    }
    const HAIR: f64 = 1e-3;
    let (mut all, mut wrong) = (0, Vec::new());
    for n in notes.iter().filter(|n| n.4) {
        all += 1;
        let (who, at, pitch) = (n.0, n.1, n.3);
        // How far from it the others are, at a time.
        let apart = |t: f64, pitch: f32| -> Vec<i32> {
            let there = notes.iter().filter(|o| o.0 != who && o.1 <= t && t < o.2);
            there
                .map(|o| (pitch - o.3).round().rem_euclid(12.0) as i32)
                .collect()
        };
        // (A fourth hangs over the lowest, and a fifth under anyone does not.)
        let hangs = |t: f64, pitch: f32| {
            let there = notes.iter().filter(|o| o.0 != who && o.1 <= t && t < o.2);
            let there: Vec<i32> = there.map(|o| (pitch - o.3).round() as i32).collect();
            let over_the_lowest = there.iter().max().copied();
            there.iter().any(|x| {
                matches!(x.rem_euclid(12), 1 | 2 | 6 | 10 | 11)
                    || Some(*x) == over_the_lowest && *x > 0 && x % 12 == 5
            })
        };
        let own = |t: f64| notes.iter().find(|o| o.0 == who && (o.1 - t).abs() < HAIR);
        let before = (notes.iter()).find(|o| {
            o.0 == who && (o.2 - at).abs() < HAIR && o.3 == pitch && o.2 - o.1 >= 0.25 - HAIR
        });
        let sour = |x: &i32| matches!(x, 1 | 2 | 10 | 11);
        let after = own(at + 0.25).filter(|o| (1.0..=2.0).contains(&(pitch - o.3)));
        let why = match (before, after) {
            (None, _) => "it was not there a beat before",
            _ if apart(at - HAIR, pitch).iter().any(sour) => "it was in no accord",
            _ if !hangs(at + HAIR, pitch) => "nothing hangs",
            (_, None) => "it does not fall",
            (_, Some(o))
                if notes
                    .iter()
                    .any(|x| x.0 != who && x.1 <= o.1 + HAIR && o.1 + HAIR < x.2 && x.3 == o.3) =>
            {
                "it falls onto another's note"
            }
            (_, Some(o)) if apart(o.1 + HAIR, o.3).iter().any(|x| matches!(x, 1 | 11)) => {
                "it falls into a half step"
            }
            _ => continue,
        };
        wrong.push(format!("{who} {pitch} at {:.2}: {why}", at + 1.0));
    }
    (all, wrong)
}

/// A voice may hold its note over where another comes in: prepared, and it falls.
#[test]
fn what_is_held_over_was_prepared_and_falls() {
    let g = &GENRES[3];
    let (mut all, mut with, mut wrong) = (0, 0, Vec::new());
    for n in 700..900 {
        let page = written(g, Draw::Kind("fugue"), n)
            .unwrap_or_else(|e| panic!("{e}"))
            .0;
        let (some, those) = held_over(&page);
        all += some;
        with += usize::from(some > 0);
        wrong.extend(those.into_iter().map(|r| format!("{n}: {r}")));
    }
    println!("{all} held over, in {with} of 200 fugues");
    assert!(wrong.is_empty(), "{} of {all}: {wrong:#?}", wrong.len());
    assert!(all >= 40, "only {all} held over");
    // A fourth held over a G, that falls to its third; and the same with each fault.
    let page = |before: &str, after: &str| {
        format!(
            "(song t (bpm 60) (key c major) (players (alto viola) (bass cello))
(section 1 still 0.4 (alto {before}) (bass (low (tune (4 4)))))
(section 1 full 0.6 (alto {after}) (bass (low (tune (5 4))))))"
        )
    };
    let onto = page("(tune (3 2) (1 2))", "(tune (1 1 joined) (0 3))")
        .replace("(bass cello))", "(bass cello) (tenor viola))")
        .replace("0.6 (alto", "0.6 (tenor (tune (- 1) (0 3))) (alto");
    assert!(held_over(&onto).1[0].contains("onto another's note"));
    // A fifth under another and an octave over the bass hangs from nobody.
    let chord = page("(tune (3 2) (1 2))", "(tune (1 1 joined) (0 3))")
        .replace("(bass cello))", "(bass cello) (tenor viola))")
        .replace(
            "(bass (low (tune (5 4))))",
            "(tenor (tune (5 4))) (bass (low (tune (1 4))))",
        );
    assert!(held_over(&chord).1[0].contains("nothing hangs"));
    let (ready, falls) = ("(tune (3 2) (1 2))", "(tune (1 1 joined) (0 3))");
    assert_eq!(held_over(&page(ready, falls)), (1, Vec::new()));
    for (before, after, why) in [
        ("(tune (3 2) (2 2))", falls, "it was not there"),
        ("(tune (3 7/2) (1 1/2))", falls, "it was not there"),
        (
            "(tune (4 2) (3 2))",
            "(tune (3 1 joined) (2 3))",
            "in no accord",
        ),
        (ready, "(tune (1 4 joined))", "does not fall"),
        (ready, "(tune (1 2 joined) (0 2))", "does not fall"),
        (ready, "(tune (1 1 joined) (2 3))", "does not fall"),
        (ready, "(tune (1 1 joined) (-2 3))", "does not fall"),
        (
            "(tune (3 2) (2 2))",
            "(tune (2 1 joined) (1 3))",
            "nothing hangs",
        ),
    ] {
        let (_, wrong) = held_over(&page(before, after));
        assert!(
            wrong.len() == 1 && wrong[0].contains(why),
            "{before} {after}: {wrong:?}"
        );
    }
}

/// Of a solo's last note, where it is two beats long or more: how many notes are
/// under it, and who is in its way: on it, over it, or a half step from it.
fn under_the_held(page: &str, song: &play::Song) -> (usize, Vec<String>) {
    let lines = parts(song);
    let solo = line_of(lines.get("solo").map_or(&[][..], Vec::as_slice));
    let (mut all, mut wrong) = (0, Vec::new());
    for s in super::scenes(page).iter().filter(|s| s.role == "quiet") {
        let end = s.from + s.bars * song.meter.to_f64() - 1e-3;
        let Some(held) = solo.iter().rfind(|n| n.0.to_f64() < end) else {
            continue;
        };
        let from = held.0.to_f64() + 1e-3;
        if end - from < 0.5 - 3e-3 {
            continue;
        }
        for (who, line) in lines.iter().filter(|l| l.0 != "solo") {
            let sounds =
                |n: &&(Q, Q, f32)| n.0.to_f64() < end && n.0.to_f64() + n.1.to_f64() > from;
            for n in line.iter().filter(sounds) {
                all += 1;
                let apart = (n.2 - held.2).round().rem_euclid(12.0);
                if n.2 >= held.2 || apart == 1.0 || apart == 11.0 {
                    let bar = n.0.to_f64() + 1.0;
                    wrong.push(format!("{who} {} by {} at {bar:.2}", n.2, held.2));
                }
            }
        }
    }
    (all, wrong)
}

/// While a soloist holds a long note everyone else is under it, and nobody rubs
/// against it.
#[test]
fn nobody_is_in_the_way_of_a_held_note() {
    let g = &GENRES[3];
    let (mut all, mut wrong) = (0, Vec::new());
    // (95014 and 95095 were crossed, 95006 and 95175 rubbed.)
    for n in (700..896).chain([95_006, 95_014, 95_095, 95_175]) {
        let p = played(g, Draw::Kind("concerto"), n).unwrap_or_else(|e| panic!("{e}"));
        let (some, those) = under_the_held(&p.page, &p.song);
        all += some;
        wrong.extend(those.into_iter().map(|r| format!("{n}: {r}")));
    }
    assert!(all > 400, "only {all} notes under a held one");
    assert!(wrong.is_empty(), "{} of {all}: {wrong:#?}", wrong.len());
    // Under a held D: from a C sharp, a tune that is over it, and chords up to it.
    let heard = |line: &str| {
        let page = format!(
            "(use \"baroque-concerto\")
(phrase flight (seq (tune (1 4)) (tune (3 1) (2 1) (1 2))))
(song t (bpm 90) (key d harmonic) (players (solo oboe) (other viola))
(section 2 quiet 0.4 (solo (free flight)) (other {line})))"
        );
        let song = song("page", &page, books::shelf).unwrap_or_else(|e| panic!("{e}"));
        let found = under_the_held(&page, &song);
        let pitches: Vec<f32> = parts(&song)["other"].iter().map(|n| n.2).collect();
        (found, pitches)
    };
    let tune = |notes: &str| format!("(tune (- 6) {notes})");
    let rubs = tune("(-2 1/2) (0 1/2) (-4 1)");
    let over = tune("(3 1/2) (5 1/2) (1 1)");
    for (line, faults, down) in [(&rubs, 1, [0.0, 1.0 - 12.0, 0.0]), (&over, 3, [-12.0; 3])] {
        let ((all, wrong), was) = heard(&format!("(free {line})"));
        assert_eq!((all, wrong.len()), (3, faults), "{line}: {wrong:?} {was:?}");
        let ((all, wrong), now) = heard(&format!("(stays-under flight harmonic {line})"));
        assert_eq!((all, wrong.len()), (3, 0), "{line}: {wrong:?}");
        let moved: Vec<f32> = now.iter().zip(&was).map(|(a, b)| a - b).collect();
        assert_eq!(moved, down, "{line}");
    }
    let chords = "(low (chords (4 2)))";
    let ((_, wrong), _) = heard(chords);
    assert!(!wrong.is_empty());
    let ((all, wrong), _) = heard(&format!("(drops-under flight harmonic 4 {chords})"));
    assert!(all > 0 && wrong.is_empty(), "{wrong:?}");
}

/// The marks and a page of each kind, for whoever is writing them.
#[test]
#[ignore = "a report, run by hand"]
fn genres_a_report() {
    let mut out = Vec::new();
    for g in &GENRES {
        for k in g.kinds {
            let n = 500;
            match played(g, Draw::Kind(k), n) {
                Ok(p) => out.push(format!(
                    "==== {} {k} {n} ({:.0} s) said {:?}\n{}",
                    g.book, p.seconds, p.said, p.page
                )),
                Err(e) => out.push(format!("==== {} {k} {n}: {e}", g.book)),
            }
        }
    }
    for g in &GENRES {
        out.extend(marks(g).0);
    }
    panic!("{}", out.join("\n"));
}

// ---- Dungeon synth that writes itself ----------------------------------

/// Its styles that do.
const WRITING: &[&str] = &["procession", "crypt"];
const FORTY: std::ops::Range<u64> = 93_100..93_140;

/// The share of a song's bars in which that player begins a note.
fn bars_with(p: &crate::vau::Piece, who: &str) -> f64 {
    let three = p.page.contains("(meter 3/4)");
    let keep = if three { 0.75 } else { 1.0 };
    let bar = |at: f64| (at / keep + 1e-6).floor() as i64;
    let of = p.beats.iter().filter(|b| b.who == who).map(|b| bar(b.at));
    let bars: std::collections::BTreeSet<i64> = of.collect();
    bars.len() as f64 / (p.score.chart.end.to_f64() / keep).max(1.0)
}

/// The sound of the genre: the old players are all in every song, from early
/// on, and nobody sings alone for long; the march gathers weight, and leaves.
fn wrong_band(
    p: &crate::vau::Piece,
    song: &play::Song,
    scenes: &[super::Scene],
    say: &mut impl FnMut(bool, String),
) {
    use crate::vau::Beat;
    let march = p.beats.iter().any(|b| &*b.who == "drums");
    let meter = song.meter.to_f64();
    let secs = |bars: f64| bars * 240.0 / p.score.chart.bpm.get();
    let whole = song.music.len.0.to_f64();
    let first = |who: &str| p.beats.iter().find(|b| b.who == who).map(|b| b.at);
    let organ = first("organ").map_or(f64::MAX, secs);
    let bell = first("bell").map_or(f64::MAX, secs);
    say(bell <= 20.5, format!("no bell for {bell:.0} s"));
    say(first("monks").is_some(), "no monks".into());
    if march {
        say(organ <= 60.0, format!("no organ for {organ:.0} s"));
    } else {
        say(first("organ").is_some(), "no organ".into());
        say(first("harp").is_some(), "no harp".into());
    }
    let mut with_organ = 0.0;
    let mut hardest = 0.0f64;
    for s in scenes {
        let to = s.from + s.bars * meter;
        let here = |b: &&Beat| s.from <= b.at && b.at < to - 1e-6;
        let who: std::collections::BTreeSet<&str> =
            (p.beats.iter().filter(here)).map(|b| &*b.who).collect();
        with_organ += if who.contains("organ") {
            s.bars * meter
        } else {
            0.0
        };
        let (bar, bars) = (s.from / meter + 1.0, s.bars);
        // (A lament may stand alone for a verse or two; a march is no place
        // for it.)
        let least = if march || bars > 8.0 { 2 } else { 1 };
        say(who.len() >= least, format!("bar {bar}: {who:?} alone"));
        if s.role == "full" {
            say(who.contains("lead"), format!("bar {bar}: no lead"));
        }
        let drums = |from: f64, to: f64| {
            let all = p.beats.iter().filter(|b| &*b.who == "drums");
            let n = all.filter(|b| from <= b.at && b.at < to - 1e-6).count();
            n as f64 / ((to - from) / meter)
        };
        if march && s.role == "full" {
            hardest = hardest.max(drums(s.from, to));
        }
        if march && s.role == "close" {
            let last = drums(to - 2.0 * meter, to);
            say(
                2.0 * last <= hardest,
                format!("it does not leave: {last:.0} strokes a bar"),
            );
        }
    }
    if march {
        say(hardest <= 18.5, format!("{hardest:.1} strokes a bar"));
        let share = with_organ / whole;
        say(share >= 0.5, format!("the organ in {share:.2} of it"));
    }
}

/// Everybody is given only what they can play: no note is moved alone.
#[test]
fn nobody_in_a_dungeon_is_asked_for_what_they_have_not() {
    let (mut wrong, mut asked) = (Vec::new(), 0);
    for style in WRITING {
        for n in 93_200..93_300 {
            play::REACHED.lock().unwrap().clear();
            if let Err(e) = crate::vau::styled("dungeon synth", style, n) {
                wrong.push(format!("{style} {e}"));
                continue;
            }
            for (who, (lo, hi), _, line) in play::REACHED.lock().unwrap().iter() {
                asked += 1;
                let out: Vec<f32> = (line.iter().map(|n| n.2))
                    .filter(|x| !(lo..=hi).contains(&x))
                    .collect();
                if let Some(x) = out.first() {
                    let of = line.len();
                    let n_out = out.len();
                    wrong.push(format!(
                        "{style} {n}: {who} has {lo} to {hi}, and {n_out} of {of} are not, {x} first"
                    ));
                }
            }
        }
    }
    assert!(asked > 1_000, "{asked} parts");
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// What is wrong with a song that is to write itself, if anything is.
fn not_itself(p: &crate::vau::Piece) -> Vec<String> {
    use super::{engines::contour, rewriting::never_said, rewriting::unheard};
    use crate::vau::Sound;
    let mut wrong = Vec::new();
    let mut say = |holds: bool, what: String| {
        if !holds {
            wrong.push(what);
        }
    };
    let trees = read("page", &p.page).unwrap();
    say(!p.page.contains("other-"), "a way ready in advance".into());
    let never = never_said(&trees);
    say(never.is_empty(), format!("never said: {never:?}"));
    // The tune heard is the tune written, a bar at a time, and comes home.
    let (sung, off) = contour(p);
    say(sung >= 20, format!("{sung} notes of a tune"));
    let first = off.first();
    say(
        off.is_empty(),
        format!("{} not as written: {first:?}", off.len()),
    );
    let of = |name: &str| -> Vec<&crate::vau::Version> {
        p.versions.iter().filter(|v| v.phrase == name).collect()
    };
    let laid = |t: &str| read("t", t).unwrap()[0].to_string();
    let motif = (trees.iter())
        .filter_map(Node::list)
        .find(|l| l.get(1).and_then(Node::word) == Some("motif"))
        .map(|l| l[2].to_string());
    let theme = of("theme");
    let last = theme.last().map(|v| laid(&v.text));
    say(
        theme.len() >= 3,
        format!("{} versions of the tune", theme.len()),
    );
    say(last == motif, "the tune never comes home".into());
    // Its chords are written anew as it goes, and are home at the end.
    let way = of("way");
    let home = way
        .last()
        .is_some_and(|v| laid(&v.text).ends_with(" (1 1))"));
    say(
        way.len() >= 2 && home,
        format!("{} ways, home {home}", way.len()),
    );
    let bpm = p.score.chart.bpm.get();
    let secs = |bars: f64| bars * 240.0 / bpm;
    // It ends on its first degree, whoever sings, over its first chord.
    let song = crate::vau::as_written("page", &p.page, books::shelf).unwrap();
    let home = |pitch: i32| (pitch - song.key).rem_euclid(12) == 0;
    let stands = song.music.events.iter().rev().find_map(|e| match e.what {
        What::Stands(c) => Some(c.root),
        _ => None,
    });
    say(stands.is_some_and(home), format!("ends over {stands:?}"));
    let end = p
        .beats
        .iter()
        .rfind(|b| &*b.who == "lead" || &*b.who == "second");
    let sung_last = end.and_then(|b| match b.what {
        Sound::Note(x) => Some(x.round() as i32),
        _ => None,
    });
    say(
        sung_last.is_some_and(home),
        format!("ends on {sung_last:?}"),
    );
    // Something happens in it early; and no scene of it is another again.
    let scenes = super::scenes(&p.page);
    let second = scenes.get(1).map_or(f64::MAX, |s| s.from);
    let change = p.versions.first().map_or(f64::MAX, |v| v.from);
    let early = secs(second.min(change));
    say(early <= 33.0, format!("nothing happens for {early:.0} s"));
    let mut played = std::collections::BTreeSet::new();
    for s in &scenes {
        let to = s.from + s.bars * song.meter.to_f64();
        let here = |b: &&crate::vau::Beat| s.from <= b.at && b.at < to - 1e-6;
        let step = |b: f64| ((b - s.from) * 16.0 + 0.1).floor() as i64;
        let mut all: Vec<String> = (p.beats.iter().filter(here))
            .map(|b| format!("{} {} {:?}", step(b.at), b.who, b.what))
            .collect();
        all.sort();
        say(
            played.insert(all),
            format!("bar {}: said again as it was", s.from),
        );
        let drums = |b: &crate::vau::Beat| &*b.who == "drums";
        let alone = p.beats.iter().filter(here).all(drums);
        say(!alone, format!("bar {}: the drum alone", s.from));
    }
    // (Skin, side drum and the great drum: one taken up is not taken up again.)
    let mut struck: BTreeMap<i64, usize> = BTreeMap::new();
    for b in p.beats.iter().filter(|b| &*b.who == "drums") {
        *struck.entry((b.at * 16.0).round() as i64).or_default() += 1;
    }
    let most = struck.values().max().copied().unwrap_or(0);
    say(most <= 3, format!("{most} strokes on the drums at once"));
    // Nothing the tune becomes, but home, is what it was before.
    let mut was = std::collections::BTreeSet::new();
    for v in &theme {
        let now = laid(&v.text);
        let home = Some(&now) == motif.as_ref();
        let bar = v.from / song.meter.to_f64() + 1.0;
        say(
            home || was.insert(now),
            format!("bar {bar}: the tune again as it was"),
        );
    }
    wrong_band(p, &song, &scenes, &mut say);
    // From its second minute most of what is sung stands in rewritten text.
    let late: Vec<&crate::vau::Beat> = (p.beats.iter())
        .filter(|b| secs(b.at) >= 60.0 && matches!(b.what, Sound::Note(_)))
        .collect();
    let new = late.iter().filter(|b| {
        (p.lit.iter()).any(|l| {
            l.version.is_some() && (l.from - b.at).abs() < 1e-6 && l.who.as_deref() == Some(&b.who)
        })
    });
    let share = new.count() as f64 / late.len().max(1) as f64;
    say(
        share >= 0.5,
        format!("{share:.2} of it from rewritten text"),
    );
    let (edits, idle) = unheard(p);
    say(edits >= 5, format!("{edits} edits"));
    say(idle.is_empty(), format!("nobody hears {idle:?}"));
    wrong
}

#[test]
fn a_dungeon_song_writes_itself_and_comes_home() {
    let mut wrong = Vec::new();
    for style in WRITING {
        let mut forms = std::collections::BTreeSet::new();
        let mut there: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for n in FORTY {
            let p = match crate::vau::styled("dungeon synth", style, n) {
                Ok(p) => p,
                Err(e) => {
                    wrong.push(format!("{style} {e}"));
                    continue;
                }
            };
            forms.insert(format!("{:?}", super::shape(&p.page)));
            for who in ["organ", "bell", "monks", "harp", "lead", "second", "bass"] {
                there.entry(who).or_default().push(bars_with(&p, who));
            }
            wrong.extend(
                not_itself(&p)
                    .into_iter()
                    .map(|w| format!("{style} {n}: {w}")),
            );
        }
        println!("{style}: {} forms of 40", forms.len());
        for (who, of) in &there {
            let songs = of.iter().filter(|x| **x > 0.0).count();
            let bars = 100.0 * of.iter().sum::<f64>() / of.len().max(1) as f64;
            println!("{style}: {who} in {songs} songs, a stroke in {bars:.0} % of their bars");
        }
        if forms.len() < 36 {
            wrong.push(format!("{style}: {} forms of 40", forms.len()));
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    // (The same page with its way home taken out is caught.)
    let page = crate::vau::page_as("dungeon synth", WRITING[0], FORTY.start).unwrap();
    let lost = page.replace("(rewrite theme (back-to motif))", "");
    assert_ne!(page, lost);
    let p = crate::vau::piece_of("dungeon synth", 0, lost).unwrap();
    let said = not_itself(&p);
    assert!(
        said.iter().any(|w| w.contains("never comes home")),
        "{said:?}"
    );
}
