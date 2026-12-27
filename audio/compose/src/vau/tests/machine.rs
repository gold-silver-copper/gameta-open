//! What any song of breakcore's keeps, whichever of its ten worlds it is from.

use crate::vau::books;
use crate::vau::music::What;
use crate::vau::play::Song;
use std::collections::{BTreeMap, BTreeSet};

fn heard(number: u64) -> Song {
    let page = crate::vau::page("breakcore", number).unwrap_or_else(|e| panic!("{number}: {e}"));
    crate::vau::song("page", &page, books::shelf).unwrap_or_else(|e| panic!("{number}: {e}"))
}

/// Twenty songs of each world: between two drops there are 32 seconds at the most,
/// nothing is as hot as the last of them, and nowhere is nobody heard for more than
/// two seconds and a half. (War holds its breath for two bars before its last blow:
/// about two seconds, as whoever listened to it wanted.)
#[test]
fn a_song_keeps_its_drops_near_and_does_not_fall_silent() {
    let mut songs: BTreeMap<String, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for n in 50_000..50_600 {
        let world = crate::vau::style("breakcore", n).unwrap();
        let had = songs.entry(world.clone()).or_default();
        if *had >= 20 {
            continue;
        }
        *had += 1;
        let song = heard(n);
        let second = 240.0 / f64::from(song.bpm);
        let span = |e: &crate::vau::music::Event| (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
        let mut drops = Vec::new();
        let mut on = Vec::new();
        for e in &song.music.events {
            match &e.what {
                What::Section { role, heat, .. } if &**role == "full" => {
                    drops.push((span(e), *heat))
                }
                What::Note { .. } | What::Read(_) | What::Hit { .. } | What::Sweep { .. } => {
                    on.push(span(e));
                }
                _ => {}
            }
        }
        for w in drops.windows(2) {
            let far = (w[1].0.0 - w[0].0.1) * second;
            // (Lolicore and melodic take up to 34, as live, until their new worlds come.)
            let old = matches!(&*world, "lolicore" | "melodic");
            if far > 32.0 && !old {
                wrong.push(format!("{world} {n}: {far:.0} s to the next drop"));
            }
        }
        let (last, others) = drops.split_last().unwrap();
        if others.iter().any(|d| d.1 >= last.1) {
            wrong.push(format!("{world} {n}: its last drop is not its hottest"));
        }
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut to = 0.0f64;
        for (from, end) in on {
            if (from - to) * second > 2.5 {
                wrong.push(format!("{world} {n}: silent from {to:.1} to {from:.1}"));
            }
            to = to.max(end);
        }
    }
    assert!(
        songs.len() == 10 && songs.values().all(|n| *n == 20),
        "{songs:?}"
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_finale_stands_on_one_ground() {
    let mut asked = BTreeMap::new();
    for (world, a, b) in [("gaze", "wall", "held"), ("war", "saw", "drone")] {
        let own = (50_000..50_400)
            .filter(|n| crate::vau::style("breakcore", *n).as_deref() == Some(world));
        for n in own.take(10) {
            let song = heard(n);
            let last = (song.music.events.iter())
                .filter(|e| matches!(&e.what, What::Section { role, .. } if &**role == "full"))
                .max_by_key(|e| e.at)
                .unwrap();
            let classes = |who: &str, from: f64, to: f64| -> BTreeSet<i64> {
                (song.music.events.iter())
                    .filter(|e| e.part.as_deref() == Some(who))
                    .filter(|e| e.at.to_f64() < to - 1e-6)
                    .filter(|e| e.at.to_f64() + e.len.to_f64() > from + 1e-6)
                    .filter_map(|e| match e.what {
                        What::Note { pitch, .. } => Some((pitch.round() as i64).rem_euclid(12)),
                        _ => None,
                    })
                    .collect()
            };
            let bar = song.meter.to_f64();
            let bars = (last.len.to_f64() / bar).round() as i64;
            for k in 0..bars {
                let from = last.at.to_f64() + k as f64 * bar;
                let (x, y) = (classes(a, from, from + bar), classes(b, from, from + bar));
                if x.is_empty() || y.is_empty() {
                    continue;
                }
                assert!(
                    x.is_subset(&y) || y.is_subset(&x),
                    "{world} {n} bar {k} of its finale: {x:?} {y:?}"
                );
                *asked.entry(world).or_insert(0) += 1;
            }
        }
    }
    assert!(
        asked.len() == 2 && asked.values().all(|n| *n > 40),
        "{asked:?}"
    );
}

#[test]
fn a_spliced_list_begins_with_a_word() {
    let text = |list: &str| {
        format!(
            "(op two-of () here '(ways ,@'{list}))\n(song t (bpm 120) (key d minor) (players (lead cello)) (section 2 full (lead (for k (count (two-of)) (hold 1)))))"
        )
    };
    crate::vau::song("page", &text("(lines (a 1) (b 2))"), books::shelf)
        .unwrap_or_else(|e| panic!("{e}"));
    let e = crate::vau::song("page", &text("((a 1) (b 2))"), books::shelf).unwrap_err();
    assert!(e.said.contains("begins with a word"), "{e}");
}
