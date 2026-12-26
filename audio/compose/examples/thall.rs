//! Scratch: `thall FIRST COUNT STYLE...` pages, versions, bar charts, marks.
use compose::vau::{self, Sound, music::What};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// `lens FIRST COUNT STYLE..`: a line a song: how long, its form, its end.
fn lens(first: u64, count: u64, style: &str) {
    for n in first..first + count {
        let p = match vau::styled("thall", style, n) {
            Ok(p) => p,
            Err(e) => {
                println!("LEN {style} {n} REFUSED {e}");
                continue;
            }
        };
        let song = vau::song("page", &p.page, vau::shelf).unwrap();
        let form: Vec<String> = (song.music.events.iter())
            .filter_map(|e| match &e.what {
                What::Section { role, .. } => Some(format!(
                    "{}{}",
                    &role[..2],
                    (e.len.to_f64() / song.meter.to_f64()).round()
                )),
                _ => None,
            })
            .collect();
        let bpm = p.score.chart.bpm.get();
        let close = &p.page[p.page.rfind("(section").unwrap()..];
        let close = close.split_whitespace().collect::<Vec<_>>().join(" ");
        println!(
            "LEN {style} {n} bpm {bpm} meter {} secs {:.1} form {} END {close}",
            song.meter.to_f64(),
            p.score.chart.end.to_f64() * 240.0 / bpm,
            form.join(".")
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "lens" {
        for style in &args[3..] {
            lens(args[1].parse().unwrap(), args[2].parse().unwrap(), style);
        }
        return;
    }
    if args[0] == "pages" {
        for a in &args[1..] {
            let (style, n) = a.split_once(':').unwrap();
            let p = vau::styled("thall", style, n.parse().unwrap()).unwrap();
            println!(
                "==== {style} {n} {:.0} s\n{}",
                p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get(),
                p.page
            );
            for v in &p.versions {
                println!("bar {} L{} {}\n{}", v.from + 1.0, v.by.0, v.said, v.text);
            }
        }
        return;
    }
    let (first, count): (u64, u64) = (args[0].parse().unwrap(), args[1].parse().unwrap());
    for style in &args[2..] {
        for n in first..first + count {
            let t = std::time::Instant::now();
            let p = match vau::styled("thall", style, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("==== {style} {n} REFUSED {e}");
                    println!("{}", vau::page_as("thall", style, n).unwrap_or_default());
                    continue;
                }
            };
            let took = t.elapsed().as_millis();
            let song = vau::song("page", &p.page, vau::shelf).unwrap();
            let bpm = p.score.chart.bpm.get();
            let bars = p.score.chart.end.to_f64();
            let mut out = format!("name {}\n{}", p.name, p.page);
            for v in &p.versions {
                writeln!(out, "bar {} {}\n{}", v.from + 1.0, v.said, v.text).unwrap();
            }
            let chords: Vec<(f64, i32)> = (song.music.events.iter())
                .filter_map(|e| match e.what {
                    What::Stands(c) => Some((e.at.to_f64(), c.root)),
                    _ => None,
                })
                .collect();
            let under = |at: f64| {
                let c = chords
                    .iter()
                    .filter(|c| c.0 <= at + 0.02)
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                c.map_or(0, |c| c.1.rem_euclid(12))
            };
            let mut at: Vec<f64> = p.beats.iter().map(|b| b.at).collect();
            at.push(bars);
            let gap = at
                .windows(2)
                .map(|w| (w[1] - w[0]) * 240.0 / bpm)
                .fold(0.0, f64::max);
            let (mut odd, mut density) = (0, Vec::new());
            let (mut on, mut all) = (0, 0);
            for e in &song.music.events {
                let What::Section { role, heat } = &e.what else {
                    continue;
                };
                let (from, len) = (e.at.to_f64(), e.len.to_f64());
                let long = len.ceil() as usize;
                let roots: Vec<&str> = (0..long)
                    .map(|b| NAMES[under(from + b as f64) as usize])
                    .collect();
                writeln!(
                    out,
                    "-- {role} {heat} {long} bars from {} on {}",
                    from + 1.0,
                    roots.join(" ")
                )
                .unwrap();
                let mut who: BTreeMap<&str, Vec<Vec<String>>> = BTreeMap::new();
                let mut strokes: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
                for b in &p.beats {
                    let six = ((b.at - from) * 16.0 - 0.02).round() as i64;
                    if six < 0 || six as f64 >= 16.0 * len {
                        continue;
                    }
                    let (bar, pos) = ((six / 16) as usize, six % 16);
                    let said = match b.what {
                        Sound::Kick => format!("K{pos}"),
                        Sound::Snare => format!("S{pos}"),
                        Sound::Drum => ".".into(),
                        Sound::Note(m) => {
                            let m = m.round() as i64;
                            format!("{}{}@{pos}", NAMES[m.rem_euclid(12) as usize], m / 12 - 1)
                        }
                    };
                    if b.who == "bass"
                        && let Sound::Note(m) = b.what
                    {
                        all += 1;
                        on += usize::from(under(b.at) == (m.round() as i32).rem_euclid(12));
                    }
                    let key = if b.what == Sound::Kick {
                        "kick"
                    } else {
                        &b.who
                    };
                    strokes.entry(key).or_default().insert(six);
                    let row = who.entry(&b.who).or_insert_with(|| vec![Vec::new(); long]);
                    if row[bar].last() != Some(&said) || said != "." {
                        row[bar].push(said);
                    }
                }
                let of = |w: &str| strokes.get(w).cloned().unwrap_or_default();
                let hand: BTreeSet<i64> = of("guitars").union(&of("twin")).copied().collect();
                if !of("kick").is_empty() && !of("guitars").is_empty() && role.as_ref() != "rise" {
                    odd += of("kick").symmetric_difference(&hand).count();
                    odd += of("bass").difference(&hand).count();
                }
                density.push(format!("{:.1}", hand.len() as f64 / long as f64));
                for (w, row) in who {
                    let row: Vec<String> = row.iter().map(|b| b.join(" ")).collect();
                    writeln!(out, "{w}: {}", row.join(" | ")).unwrap();
                }
            }
            println!(
                "==== {style} {n} bpm {bpm} {:.0} s written {took} ms; page {} lines; gap {gap:.2} s; feet off {odd}; low end on the chord {on} of {all}; strokes {}",
                bars * 240.0 / bpm,
                p.page.lines().count(),
                density.join(" ")
            );
            println!("{out}");
        }
    }
}
