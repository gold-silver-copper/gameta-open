//! cargo run --release -p compose --example alike -- 61000 61999
//! Up to 20 songs per style in this inclusive range, and all adjacent
//! pairs among its first 200 songs. Table entries: modal counts among n
//! songs. The raw top voice includes arpeggios, the named player is a
//! control, and the singing player excludes broken chords. A zero means
//! no usable sample; missing patterns never count as matches.

use compose::vau;
use ear::{NAMES, Print, answer, distance, hear};
use std::collections::BTreeMap;

mod ear;

struct Song {
    genre: &'static str,
    style: String,
    number: u64,
    print: Print,
}

fn survey(genre: &'static str, from: u64, to: u64) -> Result<Vec<Song>, String> {
    let mut songs = Vec::new();
    let mut counts = BTreeMap::new();
    let mut nearest = Vec::new();
    let mut previous: Option<Song> = None;
    for number in from..=to {
        let style =
            vau::style(genre, number).ok_or_else(|| format!("{genre} {number}: no style"))?;
        let count = counts.entry(style.clone()).or_insert(0);
        if number - from >= 200 && *count >= 20 {
            continue;
        }
        let print = hear(&vau::piece(genre, number)?.beats);
        if number - from < 200
            && let Some(last) = &previous
            && let Some(d) = distance(&last.print, &print)
        {
            nearest.push((d, last.number, last.style.clone(), style.clone()));
        }
        if *count < 20 {
            *count += 1;
            let arch = answer(&print.line, 3);
            println!(
                "line {genre} {number} {style} {} {:?} {arch:?}",
                print.player,
                print.line.iter().take(16).collect::<Vec<_>>()
            );
        }
        let song = Song {
            genre,
            style,
            number,
            print,
        };
        if let Some(last) = previous.replace(song) {
            songs.push(last);
        }
    }
    if let Some(last) = previous {
        songs.push(last);
    }
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!(
        "nearest {genre} of {} measured: {:?}",
        nearest.len(),
        nearest.iter().take(3).collect::<Vec<_>>()
    );
    for (style, count) in counts {
        let sample: Vec<_> = songs.iter().filter(|s| s.style == style).take(20).collect();
        let mut shares = Vec::new();
        for (i, name) in NAMES.iter().enumerate() {
            let mut occurrences = BTreeMap::new();
            for s in &sample {
                if let Some(key) = s.print.patterns.get(i).filter(|k| !k.is_empty()) {
                    occurrences
                        .entry(key)
                        .or_insert_with(Vec::new)
                        .push(s.number);
                }
            }
            if let Some((key, ids)) = occurrences.iter().max_by_key(|(_, ids)| ids.len()) {
                println!("mode {style} {name} {ids:?} {key:?}");
                shares.push(ids.len());
            } else {
                shares.push(0);
            }
        }
        let arch: Vec<_> = sample
            .iter()
            .filter(|s| answer(&s.print.line, 0).as_deref() == Some(&[1, 1, 1, -1, -1, -1, -1]))
            .map(|s| s.number)
            .collect();
        let peak: Vec<_> = sample
            .iter()
            .filter(|s| answer(&s.print.line, 3).map(ear::turns).as_deref() == Some(&[1, -1]))
            .map(|s| s.number)
            .collect();
        println!("table {genre} {style} n={count} {shares:?} exact {arch:?} peak {peak:?}");
    }
    let mut seen = BTreeMap::new();
    songs.retain(|s| {
        let n = seen.entry(s.style.clone()).or_insert(0);
        *n += 1;
        *n <= 20
    });
    Ok(songs)
}

#[derive(Default)]
struct Pairs {
    available: [usize; NAMES.len()],
    same: [usize; NAMES.len()],
}

impl Pairs {
    fn compare(&mut self, a: &Print, b: &Print) {
        for ((x, y), (total, same)) in a
            .patterns
            .iter()
            .zip(&b.patterns)
            .zip(self.available.iter_mut().zip(&mut self.same))
        {
            if !x.is_empty() && !y.is_empty() {
                *total += 1;
                *same += usize::from(x == y);
            }
        }
    }
    fn report(&self, label: &str) {
        println!("pairs {label}: {:?} of {:?}", self.same, self.available);
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "usage: alike [FROM TO] (inclusive)";
    let (from, to) = match args.as_slice() {
        [] => (61000, 61999),
        [a, b] => (a.parse().map_err(|_| usage)?, b.parse().map_err(|_| usage)?),
        _ => return Err(usage.into()),
    };
    if from > to {
        return Err(usage.into());
    }
    println!("modal counts {from}..={to}: {NAMES:?}; 0 = no pattern");
    let mut songs = Vec::new();
    for genre in vau::GENRES {
        songs.extend(survey(genre, from, to)?);
    }
    let mut within = Pairs::default();
    let mut cousins = Pairs::default();
    let mut strangers = Pairs::default();
    for (i, a) in songs.iter().enumerate() {
        for b in songs.iter().take(i) {
            let group = if a.genre != b.genre {
                &mut strangers
            } else if a.style != b.style {
                &mut cousins
            } else {
                &mut within
            };
            group.compare(&a.print, &b.print);
        }
    }
    within.report("within style");
    cousins.report("between styles in genre");
    strangers.report("between genres");
    Ok(())
}
