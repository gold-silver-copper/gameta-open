//! Scratch: `thall FIRST COUNT STYLE...` pages, versions, bar charts, marks.
use compose::vau::{self, Sound, music::What};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use synth::instruments::node::Drum;

const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// `slams FIRST COUNT STYLE..`: how far each guitar and bass stroke of a full
/// scene is from the kick nearest to it, in the song as it is, and with loose
/// feet to see that it is caught. A tick is a 960th of a beat.
fn slams(first: u64, count: u64, style: &str) {
    let loose = |b: &str| vau::shelf(b).map(|t| t.replace("(loose 0)", "(loose 0.35)"));
    let (mut sum, mut late) = ([0usize; 2], [0usize; 2]);
    for n in first..first + count {
        let p = vau::styled("thall", style, n).unwrap();
        let mut said = String::new();
        for (k, song) in [
            vau::song("page", &p.page, vau::shelf).unwrap(),
            vau::song("page", &p.page, loose).unwrap(),
        ]
        .into_iter()
        .enumerate()
        {
            let is = |e: &&vau::music::Event, w: &str| e.part.as_deref() == Some(w);
            let ev = &song.music.events;
            for sec in ev.iter() {
                let What::Section { role, .. } = &sec.what else {
                    continue;
                };
                if role.as_ref() != "full" {
                    continue;
                }
                let (from, to) = (sec.at.to_f64(), sec.at.to_f64() + sec.len.to_f64());
                let within = |e: &&vau::music::Event| {
                    e.at.to_f64() >= from - 1e-9 && e.at.to_f64() < to - 1e-9
                };
                let of = |drum: Drum| -> Vec<f64> {
                    (ev.iter().filter(within))
                        .filter(|e| matches!(e.what, What::Hit { drum: d, .. } if d == drum))
                        .map(|e| e.at.to_f64())
                        .collect()
                };
                let kicks = of(Drum::Kick);
                let mut row = Vec::new();
                for who in ["guitars", "bass", "sub"] {
                    let (mut strokes, mut worst, mut none, mut off) = (0, 0i64, 0, 0);
                    for e in ev.iter().filter(within).filter(|e| is(e, who)) {
                        if !matches!(e.what, What::Note { .. }) {
                            continue;
                        }
                        let at = e.at.to_f64();
                        let near = kicks
                            .iter()
                            .map(|k| k - at)
                            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
                        let d = (near.unwrap_or(9.0) * 3840.0).round() as i64;
                        strokes += 1;
                        if d.abs() >= 120 {
                            none += 1;
                        } else if d != 0 {
                            off += 1;
                            worst = worst.max(d.abs());
                        }
                    }
                    sum[k] += strokes;
                    late[k] += off;
                    row.push(format!("{who} {strokes} off {off} by {worst} alone {none}"));
                }
                if k == 0 {
                    let mut hands = 0i64;
                    for d in [Drum::China, Drum::Crash, Drum::Snare] {
                        for at in of(d) {
                            let six = (at * 16.0).round() / 16.0;
                            hands = hands.max(((at - six) * 3840.0).round() as i64);
                        }
                    }
                    said += &format!(
                        "  bar {} {}; hands late by {hands}\n",
                        from + 1.0,
                        row.join("; ")
                    );
                }
            }
        }
        println!("SLAMS {style} {n} bpm {}\n{said}", p.score.chart.bpm.get());
    }
    println!(
        "SUM {style}: as it is {} of {} strokes off the feet; with loose feet {} of {}",
        late[0], sum[0], late[1], sum[1]
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "slams" {
        for style in &args[3..] {
            slams(args[1].parse().unwrap(), args[2].parse().unwrap(), style);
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
