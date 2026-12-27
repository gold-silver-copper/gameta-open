//! Scratch: on palmed guitars, long strokes with no hand on them among short ones: how
//! many, in which styles, how high.
use compose::pattern::tower::genre::Sound;
use compose::vau::{self, music::What, play::Instrument};
use std::collections::BTreeMap;

const ALL_STYLES: &[(&str, &[&str])] = &[
    (
        "dubstep",
        &["brostep", "riddim", "tearout", "deep", "colorbass"],
    ),
    ("trap", &["atlanta", "ukdrill", "phonk", "pluggnb", "rage"]),
    (
        "breakcore",
        &[
            "metal",
            "gaze",
            "war",
            "witch",
            "dark",
            "melodic",
            "mashcore",
            "lolicore",
            "neurofunk",
            "raggacore",
        ],
    ),
    ("black metal", &["depressive", "atmospheric", "raw"]),
    ("thall", &["void", "doom", "deathcore", "melodeath"]),
    ("dungeon synth", &["procession", "crypt"]),
    ("baroque", &["fugue", "concerto"]),
    ("witch house", &["drag", "chapel", "static", "hex"]),
    ("living", &["razor", "weight", "night", "tide", "iron"]),
];

const CHUGS: [&str; 4] = ["thall", "eight string", "baritone", "djent"];

fn main() -> Result<(), String> {
    for (genre, styles) in ALL_STYLES {
        for style in *styles {
            // (By height: under C3, C3 to A#3, B3 to D5, over D5.)
            let mut lone = [0usize; 4];
            let (mut songs, mut palmed, mut with, mut notes) = (0, 0, 0, 0);
            let mut first: BTreeMap<usize, String> = BTreeMap::new();
            for n in 0..200u64 {
                if songs == 40 {
                    break;
                }
                let page = if *genre == "living" {
                    match vau::style(genre, n) {
                        Some(s) if s == *style => vau::page(genre, n)?,
                        _ => continue,
                    }
                } else {
                    vau::page_as(genre, style, n)?
                };
                let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
                songs += 1;
                let beat = 60.0 / f64::from(song.bpm);
                let (mut any, mut high) = (false, false);
                for p in &song.players {
                    let Instrument::Sound(Sound::Guitar(g)) = p.instrument else {
                        continue;
                    };
                    if !CHUGS.contains(&g.name) {
                        continue;
                    }
                    any = true;
                    let own: Vec<_> = song
                        .music
                        .events
                        .iter()
                        .filter(|e| e.part.as_deref() == Some(&*p.name))
                        .collect();
                    // (A chord is its highest note; at, until, pitch.)
                    let mut all: Vec<(f64, f64, f32)> = Vec::new();
                    let mut sorted: Vec<(f64, f64, f32)> = own
                        .iter()
                        .filter_map(|e| match e.what {
                            What::Note { pitch, .. } => Some((
                                e.at.to_f64() * 4.0 * beat,
                                e.len.to_f64() * 4.0 * beat,
                                pitch,
                            )),
                            _ => None,
                        })
                        .collect();
                    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                    for (at, len, m) in sorted {
                        match all.last_mut() {
                            Some(l) if (l.0 - at).abs() < 0.01 => {
                                l.1 = l.1.max(len);
                                l.2 = l.2.max(m);
                            }
                            _ => all.push((at, len, m)),
                        }
                    }
                    notes += all.len();
                    for k in 1..all.len().saturating_sub(1) {
                        let (a, x, b) = (all[k - 1], all[k], all[k + 1]);
                        let short = |n: (f64, f64, f32)| n.1 < 0.2;
                        let close = x.0 - (a.0 + a.1) < 0.1 && b.0 - (x.0 + x.1) < 0.1;
                        if !(x.1 >= 0.2 && x.1 < 0.8 && short(a) && short(b) && close) {
                            continue;
                        }
                        let at = x.0 / (4.0 * beat);
                        let hand = own.iter().any(|e| matches!(&e.what, What::Turn { word, to: Some(t), .. } if &**word == "palm" && t.0.min(t.1) > 0.25) && e.at.to_f64() <= at + 1e-6 && e.at.to_f64() + e.len.to_f64() > at);
                        if hand {
                            continue;
                        }
                        let h = match x.2 {
                            m if m < 48.0 => 0,
                            m if m < 59.0 => 1,
                            m if m < 74.5 => 2,
                            _ => 3,
                        };
                        lone[h] += 1;
                        if h > 1 {
                            high = true;
                            first.entry(h).or_insert_with(|| {
                                format!(
                                    "song {n} {} ({}) bar {:.2} note {:.0} {:.2} s",
                                    p.name,
                                    g.name,
                                    at + 1.0,
                                    x.2,
                                    x.1
                                )
                            });
                        }
                    }
                }
                palmed += usize::from(any);
                with += usize::from(high);
            }
            if palmed > 0 {
                println!(
                    "@L {genre} {style}: {palmed} of {songs} songs palmed, {notes} strokes; long among short: {lone:?}; songs with one from B3 up: {with} | {first:?}"
                );
            }
        }
    }
    Ok(())
}
