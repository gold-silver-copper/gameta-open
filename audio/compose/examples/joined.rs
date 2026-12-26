//! Scratch: how often a bass is written a joined note, and how the note before
//! it ends: over it, on it, or before it.
use compose::pattern::score::{Part, Score, Voiced};
use compose::vau;
use std::collections::{BTreeMap, BTreeSet};
use synth::instruments::node::Band;

#[derive(Default)]
struct Tally {
    songs: u32,
    refused: u32,
    notes: u32,
    joined: u32,
    /// Ends on the frame the next begins, or less than 0.35 s before it.
    silent: u32,
    over: u32,
    with: BTreeSet<u64>,
    who: BTreeMap<String, u32>,
}

fn look(score: &Score, n: u64, t: &mut Tally) {
    t.songs += 1;
    let bar = 240.0 / score.chart.bpm.get();
    for (name, part) in score.parts() {
        let Part::Voiced { voice, .. } = part else {
            continue;
        };
        let Some(v) = voice.any().downcast_ref::<Voiced<Band>>() else {
            continue;
        };
        let sound = v.recipe.preset.name;
        if !(sound.contains("808") || sound.contains("reese") || sound.contains("lead")) {
            continue;
        }
        *t.who.entry(format!("{name}={sound}")).or_default() += 1;
        t.notes += v.notes.len() as u32;
        for w in v.notes.windows(2) {
            if !w[1].v.hit.legato {
                continue;
            }
            t.joined += 1;
            let gap = (w[1].at.to_f64() - w[0].at.to_f64() - w[0].len.to_f64()) * bar;
            if gap < 0.0 {
                t.over += 1;
            } else if gap < 0.35 {
                t.silent += 1;
                t.with.insert(n);
            }
        }
    }
}

fn said(what: &str, t: &Tally) {
    println!(
        "{what:<34} songs {:>3} refused {} notes {:>6} joined {:>4} over {:>4} SILENT {:>4} in {} songs {:?}  {:?}",
        t.songs,
        t.refused,
        t.notes,
        t.joined,
        t.over,
        t.silent,
        t.with.len(),
        t.with.iter().take(6).collect::<Vec<_>>(),
        t.who
    );
}

fn main() {
    for genre in vau::GENRES {
        let styles: BTreeSet<String> = (1..=80).filter_map(|n| vau::style(genre, n)).collect();
        for style in &styles {
            let mut t = Tally::default();
            for n in 98_000..98_040 {
                match vau::styled(genre, style, n) {
                    Ok(p) => look(&p.score, n, &mut t),
                    Err(_) => t.refused += 1,
                }
            }
            said(&format!("vau {genre} / {style}"), &t);
        }
        if let Some(g) = compose::pattern::Genre::named(genre) {
            let mut t = Tally::default();
            for n in 98_000..98_040 {
                match compose::pattern::write(g, n) {
                    Ok(s) => look(&s, n, &mut t),
                    Err(_) => t.refused += 1,
                }
            }
            said(&format!("old {genre}"), &t);
        }
    }
    // (The counter finds a joined note that is planted.)
    let text = "(song t (bpm 120) (key d minor) (players (sub 808-screw)) (section 2 full (sub (low (low (tune (1 4 hard) (5 4 joined)))))))";
    let song = vau::song("t", text, |_| None).unwrap_or_else(|e| panic!("{e}"));
    let score = vau::play::score(&song)
        .unwrap_or_else(|e| panic!("{}", e.0))
        .0;
    let mut t = Tally::default();
    look(&score, 1, &mut t);
    said("planted", &t);
}
