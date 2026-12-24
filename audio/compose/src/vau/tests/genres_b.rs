//! Development marks and structural laws for dubstep & trap styles (genres-b).
//! Fixed in `notes/gameta-open/vau/better/genres-b.md` before results.

use super::super::books::{self, DUBSTEP_STYLES, TRAP_STYLES};
use super::super::eval::{Eval, Here, Names, Value, World};
use super::super::music::What;
use super::super::read::{Form, Node, page, read};
use super::super::{Song, play, song};
use crate::pattern::time::Q;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn shelf_with(overrides: BTreeMap<String, String>) -> impl Fn(&str) -> Option<String> + 'static {
    move |name: &str| {
        if let Some(v) = overrides.get(name) {
            return Some(v.clone());
        }
        books::shelf(name)
    }
}

fn hired(s: &Node) -> Node {
    let Some(lines) = s.list().filter(|_| s.head() == Some("song")) else {
        return s.clone();
    };
    fn says(n: &Node, who: &str) -> bool {
        n.word() == Some(who) || n.list().is_some_and(|l| l.iter().any(|x| says(x, who)))
    }
    let plays = |p: &Node| {
        let sections = lines.iter().filter(|l| l.head() == Some("section"));
        p.head()
            .is_none_or(|who| sections.clone().any(|s| says(s, who)))
    };
    let with = |n: &Node, l: Vec<Node>| Node {
        at: n.at.clone(),
        form: Form::List(l.into()),
    };
    let kept = |l: &Node| match l.list() {
        Some(all) if l.head() == Some("players") => {
            with(l, all.iter().filter(|p| plays(p)).cloned().collect())
        }
        _ => l.clone(),
    };
    with(s, lines.iter().map(kept).collect())
}

fn write_style(genre: &str, style: &str, number: u64) -> Result<(String, Song), String> {
    let mut ov = BTreeMap::new();
    let key = match genre {
        "dubstep" => "dubstep-styles",
        "trap" => "trap-styles",
        _ => return Err(format!("unknown genre {genre}")),
    };
    ov.insert(key.to_owned(), format!("(let dialect '{style})"));
    let shelf = shelf_with(ov);
    let text = shelf(genre).ok_or_else(|| format!("no book {genre}"))?;
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text(genre), number);
    ev.number = number;
    ev.book = seed::from_text(genre);
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    ev.learn(super::super::WORDS, &here)
        .map_err(|f| format!("{genre}/{style} {number}: {f}"))?;
    ev.text(genre, &text, &here)
        .map_err(|f| format!("{genre}/{style} {number}: {f}"))?;
    let call = read(genre, "(write)").map_err(|f| format!("{f}"))?;
    let pg = match ev
        .eval(&call[0], &here)
        .map_err(|f| format!("{genre}/{style} {number}: {f}"))?
    {
        Value::Code(c) => {
            let all: Vec<Node> = c.list().unwrap_or_default().iter().skip(1).map(hired).collect();
            page(&super::super::metre::fitted(all))
        }
        other => return Err(format!("wrote {}", other.kind())),
    };
    let s = song("page", &pg, books::shelf)
        .map_err(|f| format!("{genre}/{style} {number} eval: {f}\n{pg}"))?;
    Ok((pg, s))
}

fn duration_secs(s: &Song) -> f64 {
    s.music.len.0.to_f64() * 4.0 * 60.0 / f64::from(s.bpm)
}

/// L2: verify bass players never have pitches below MIDI 24 or above MIDI 60.
fn check_bass_floor(s: &Song, bass_names: &[&str]) -> Result<(), String> {
    for e in &s.music.events {
        let Some(part) = e.part.as_deref() else {
            continue;
        };
        if !bass_names.contains(&part) {
            continue;
        }
        if let What::Note { pitch, .. } = e.what {
            if !(24.0..=60.0).contains(&pitch) {
                return Err(format!("bass {part} pitch {pitch} outside 24..=60 at {:?}", e.at));
            }
        }
    }
    Ok(())
}

/// L4: dubstep drop-gap law: before every `full` section preceded by a non-`full`
/// section, the last >= 0.5 bar of the preceding section has <= 1 quiet player
/// (and NO drums, sub, wub, growl, or tape).
fn dubstep_drop_gap_ok(s: &Song) -> Result<(usize, usize), String> {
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
    for w in secs.windows(2) {
        let (prev_from, prev_to, prev_role) = &w[0];
        let (_, _, next_role) = &w[1];
        if next_role != "full" || prev_role == "full" {
            continue;
        }
        drops += 1;
        let gap_start = prev_to.minus(half_bar).unwrap().max(*prev_from);
        let hushed = hushes
            .iter()
            .any(|(a, b)| *a <= gap_start && *b >= *prev_to);
        if hushed {
            with_gap += 1;
            continue;
        }
        let mut active: BTreeSet<&str> = BTreeSet::new();
        for e in &s.music.events {
            let Some(part) = e.part.as_deref() else {
                continue;
            };
            if !matches!(
                e.what,
                What::Note { .. } | What::Hit { .. } | What::Read(_) | What::Sweep { .. }
            ) {
                continue;
            }
            let end = e.at.plus(e.len).unwrap();
            if e.at < *prev_to && end > gap_start {
                active.insert(part);
            }
        }
        let loud = active
            .iter()
            .any(|p| matches!(*p, "drums" | "sub" | "wub" | "growl" | "tape"));
        if active.len() <= 1 && !loud {
            with_gap += 1;
        } else {
            return Err(format!(
                "drop at {:?} after {prev_role} has active players in last 1/2 bar: {active:?}",
                prev_to
            ));
        }
    }
    Ok((drops, with_gap))
}

/// L5: trap hook-rest conversation law: in `full` sections with `lead`,
/// check `lead` rest share, `low808` attacks & pitch changes during `lead` rests,
/// and `other`/`keys` notes during `lead` rests.
fn trap_conversation_stats(s: &Song) -> (f64, bool, bool) {
    let mut full_spans: Vec<(Q, Q)> = Vec::new();
    for e in &s.music.events {
        if let What::Section { role, .. } = &e.what {
            if &**role == "full" {
                full_spans.push((e.at, e.at.plus(e.len).unwrap()));
            }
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
            if e.part.as_deref() != Some("lead") {
                continue;
            }
            if !matches!(e.what, What::Note { .. }) {
                continue;
            }
            let end = e.at.plus(e.len).unwrap();
            if end <= from || e.at >= to {
                continue;
            }
            any_lead = true;
            let a = (((e.at.max(from).minus(from).unwrap()).to_f64() * 16.0).floor() as usize)
                .min(n_slots);
            let b = (((end.min(to).minus(from).unwrap()).to_f64() * 16.0).ceil() as usize)
                .min(n_slots);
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
            let slot = (((e.at.minus(from).unwrap()).to_f64() * 16.0).floor() as usize)
                .min(n_slots - 1);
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
    (rest_share, bass_moves, other_fills)
}

#[test]
fn genres_b_milestone1_pages_and_laws() {
    for &(style, _) in DUBSTEP_STYLES {
        let mut drops_total = 0;
        let mut drops_gapped = 0;
        let mut min_sec = f64::INFINITY;
        let mut max_sec = 0.0f64;
        for n in 500..540u64 {
            let (pg, s) = write_style("dubstep", style, n).unwrap();
            if n == 500 {
                println!("=== DUBSTEP/{style} PAGE 500 ===\n{pg}\n=== END DUBSTEP/{style} ===");
            }
            let (sc, said) = play::score(&s).unwrap();
            assert!(said.is_empty(), "dubstep/{style} {n} score warnings: {said:?}");
            let _ = sc;
            let secs = duration_secs(&s);
            min_sec = min_sec.min(secs);
            max_sec = max_sec.max(secs);
            assert!(
                (105.0..=210.0).contains(&secs),
                "dubstep/{style} {n} duration {secs:.1}s out of 105..=210"
            );
            check_bass_floor(&s, &["sub", "wub", "growl"]).unwrap();
            let (d, g) = dubstep_drop_gap_ok(&s).unwrap();
            drops_total += d;
            drops_gapped += g;
        }
        println!(
            "dubstep/{style}: 40/40 ok, dur {min_sec:.1}..{max_sec:.1}s, drop-gaps {drops_gapped}/{drops_total}"
        );
        assert!(drops_total > 0 && drops_gapped == drops_total);
    }

    for &(style, _) in TRAP_STYLES {
        let mut min_sec = f64::INFINITY;
        let mut max_sec = 0.0f64;
        let mut bass_ok = 0usize;
        let mut other_ok = 0usize;
        let mut rest_sum = 0.0f64;
        for n in 500..540u64 {
            let (pg, s) = write_style("trap", style, n).unwrap();
            if n == 500 {
                println!("=== TRAP/{style} PAGE 500 ===\n{pg}\n=== END TRAP/{style} ===");
            }
            let (sc, said) = play::score(&s).unwrap();
            assert!(said.is_empty(), "trap/{style} {n} score warnings: {said:?}");
            let _ = sc;
            let secs = duration_secs(&s);
            min_sec = min_sec.min(secs);
            max_sec = max_sec.max(secs);
            assert!(
                (105.0..=210.0).contains(&secs),
                "trap/{style} {n} duration {secs:.1}s out of 105..=210"
            );
            check_bass_floor(&s, &["low808"]).unwrap();
            let (rest, bm, of) = trap_conversation_stats(&s);
            rest_sum += rest;
            assert!(rest >= 0.20, "trap/{style} {n} lead rest share {rest:.2} < 0.20");
            if bm {
                bass_ok += 1;
            }
            if of {
                other_ok += 1;
            }
        }
        println!(
            "trap/{style}: 40/40 ok, dur {min_sec:.1}..{max_sec:.1}s, avg lead rest {:.2}, bass-moves {bass_ok}/40, other-fills {other_ok}/40",
            rest_sum / 40.0
        );
        assert!(bass_ok >= 36, "trap/{style}: bass_ok {bass_ok}/40");
        assert!(other_ok >= 36, "trap/{style}: other_ok {other_ok}/40");
    }
}
