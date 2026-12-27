//! Scratch: dubstep bar by bar, and what is asked of it.
//! `dub FIRST COUNT PRINTED STYLE..`
use compose::vau::{self, Sound, music::What};
use std::collections::{BTreeMap, BTreeSet};
fn name(p: f32) -> String {
    vau::ground::name(p.round() as i32)
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, count, full): (u64, u64, u64) = (
        a[0].parse().unwrap(),
        a[1].parse().unwrap(),
        a[2].parse().unwrap(),
    );
    for style in &a[3..] {
        let genre = if style == "neurofunk" {
            "breakcore"
        } else {
            "dubstep"
        };
        let mut forms = BTreeSet::new();
        let mut secs_all = Vec::new();
        let mut took: Vec<f64> = Vec::new();
        for n in first..first + count {
            let page = match vau::page_as(genre, style, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {style} {n} {e}");
                    continue;
                }
            };
            // (As the station writes it: the page once, and played.)
            let began = std::time::Instant::now();
            let p = match vau::styled(genre, style, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {style} {n} {e}");
                    if n < first + full {
                        println!("{page}");
                    }
                    continue;
                }
            };
            took.push(began.elapsed().as_secs_f64() * 1e3);
            let s = vau::song("page", &page, vau::shelf).unwrap();
            let bpm = f64::from(s.bpm);
            let mut wrong = Vec::new();
            for w in vau::score("page", &page, vau::shelf).unwrap().1 {
                wrong.push(w);
            }
            let (mut secs, mut wub, mut growl) = (Vec::new(), Vec::new(), Vec::new());
            let mut spans: Vec<(f64, f64)> = Vec::new();
            for e in &s.music.events {
                let (at, len) = (e.at.to_f64(), e.len.to_f64());
                match &e.what {
                    What::Section { role, heat } => secs.push((at, len, role.to_string(), *heat)),
                    What::Note { .. } => {
                        spans.push((at, at + len));
                        match e.part.as_deref() {
                            Some("wub") => wub.push((at, at + len)),
                            Some("growl") => growl.push((at, at + len)),
                            _ => {}
                        }
                    }
                    What::Hit { .. } | What::Read(_) => spans.push((at, at + len.max(0.05))),
                    _ => {}
                }
            }
            let end = secs.last().map_or(0.0, |s| s.0 + s.1);
            let clash = growl
                .iter()
                .filter(|g| wub.iter().any(|w| w.0 < g.1 - 1e-6 && g.0 < w.1 - 1e-6))
                .count();
            if clash > 0 {
                wrong.push(format!("{clash} growls on the wub"));
            }
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut to = 0.0f64;
            for (x, y) in &spans {
                if (x - to) * 240.0 / bpm > 2.0 {
                    wrong.push(format!(
                        "silent {:.1} s from bar {:.1}",
                        (x - to) * 240.0 / bpm,
                        to + 1.0
                    ));
                }
                to = to.max(*y);
            }
            if (end - to) * 240.0 / bpm > 1.6 {
                wrong.push(format!(
                    "silent {:.1} s at the end",
                    (end - to) * 240.0 / bpm
                ));
            }
            let hot = secs.iter().map(|s| s.3).fold(0.0, f32::max);
            let (mut was, mut run, mut drops) = (String::new(), 0.0, Vec::new());
            for (from, len, role, _) in &secs {
                if role == "full" {
                    let here = |b: &&vau::Beat| (b.at - from).abs() < 0.03;
                    if !p
                        .beats
                        .iter()
                        .filter(here)
                        .any(|b| matches!(b.what, Sound::Kick))
                    {
                        wrong.push(format!("no kick at {}", from + 1.0));
                    }
                    if !p
                        .beats
                        .iter()
                        .filter(here)
                        .any(|b| matches!(b.what, Sound::Note(q) if q < 48.0))
                    {
                        wrong.push(format!("no low end at {}", from + 1.0));
                    }
                    if was != "full" {
                        let who: BTreeSet<&str> = p
                            .beats
                            .iter()
                            .filter(|b| b.at > from - 0.49 && b.at < from - 0.03)
                            .map(|b| b.who.as_str())
                            .collect();
                        if who.len() > 1
                            || who
                                .iter()
                                .any(|w| matches!(*w, "drums" | "sub" | "wub" | "growl"))
                        {
                            wrong.push(format!("no gap before {}: {who:?}", from + 1.0));
                        }
                    }
                    run += len;
                } else if run > 0.0 {
                    drops.push(run);
                    run = 0.0;
                }
                was = role.clone();
            }
            if run > 0.0 {
                drops.push(run);
            }
            if drops.iter().any(|d| ![8.0, 16.0, 24.0].contains(d)) {
                wrong.push(format!("drops {drops:?}"));
            }
            if secs
                .iter()
                .rev()
                .find(|s| s.2 == "full")
                .map_or(0.0, |s| s.3)
                < hot
            {
                wrong.push("finale not hottest".into());
            }
            let mut now: BTreeMap<&str, String> = BTreeMap::new();
            for v in &p.versions {
                let t: String = v.text.split_whitespace().collect::<Vec<_>>().join(" ");
                if now.insert(&v.phrase, t.clone()) == Some(t) {
                    wrong.push(format!("bar {} {} changes nothing", v.from + 1.0, v.said));
                }
            }
            let shape: Vec<String> = secs
                .iter()
                .map(|(at, len, role, _)| {
                    let who: BTreeSet<&str> = p
                        .beats
                        .iter()
                        .filter(|b| b.at >= at - 0.02 && b.at < at + len - 0.02)
                        .map(|b| b.who.as_str())
                        .collect();
                    format!("{role}{len}{who:?}")
                })
                .collect();
            forms.insert(shape.join(";"));
            let s0 = end * 240.0 / bpm;
            secs_all.push(s0);
            println!(
                "SUM {style} {n} {} {bpm} bpm {end} bars {s0:.0} s page {} lines, drops {drops:?} {wrong:?}",
                p.name,
                page.lines().count()
            );
            if n < first + full {
                println!("==== {style} {n}\n{page}");
                for v in &p.versions {
                    println!(
                        "  bar {:>3} {}\n        {}",
                        v.from + 1.0,
                        v.said,
                        v.text.split_whitespace().collect::<Vec<_>>().join(" ")
                    );
                }
                let mut rows: BTreeMap<&str, BTreeMap<i64, Vec<String>>> = BTreeMap::new();
                for b in &p.beats {
                    let bar = (b.at + 0.02).floor();
                    let s = ((b.at - bar) * 32.0).round() / 2.0;
                    let t = match b.what {
                        Sound::Kick => format!("K{s}"),
                        Sound::Snare => format!("S{s}"),
                        Sound::Drum => ".".into(),
                        Sound::Note(q) => format!("{}@{s}", name(q)),
                    };
                    rows.entry(&b.who)
                        .or_default()
                        .entry(bar as i64)
                        .or_default()
                        .push(t);
                }
                for (from, len, role, heat) in &secs {
                    println!("-- bars {}..{} {role} {heat}", from + 1.0, from + len);
                    for (who, bars) in &rows {
                        let l: Vec<String> = (*from as i64..(from + len) as i64)
                            .map(|b| bars.get(&b).map_or("-".into(), |v| v.join(" ")))
                            .collect();
                        if l.iter().any(|x| x != "-") {
                            println!("{who:>8}: {}", l.join(" | "));
                        }
                    }
                }
            }
            if n < first {
                let rate = compose::pattern::lower::RATE as f32;
                for who in &s.players {
                    let mut alone = s.clone();
                    alone
                        .music
                        .events
                        .retain(|e| e.part.is_none() || e.part.as_ref() == Some(&who.name));
                    alone.press = (0.0, 0.0);
                    let score = vau::play::score(&alone).unwrap().0;
                    let audio = compose::pattern::measure::render(&score, 1.0).unwrap();
                    let each: Vec<String> = score
                        .chart
                        .sections
                        .iter()
                        .map(|s| {
                            let b = (s.span.from().to_f64(), s.span.to().to_f64());
                            format!(
                                "{:>6.1}",
                                compose::pattern::measure::loudness(
                                    &audio,
                                    rate,
                                    score.chart.bpm.get(),
                                    b
                                )
                            )
                        })
                        .collect();
                    println!("MIX {style} {n} {:<6}{}", who.name, each.join(""));
                }
            }
        }
        took.sort_by(f64::total_cmp);
        secs_all.sort_by(f64::total_cmp);
        println!(
            "ALL {style}: {} songs, {} forms, {:.0}..{:.0} s; page once and piece median {:.0} ms, most {:.0}",
            took.len(),
            forms.len(),
            secs_all.first().unwrap_or(&0.0),
            secs_all.last().unwrap_or(&0.0),
            took.get(took.len() / 2).unwrap_or(&0.0),
            took.last().unwrap_or(&0.0)
        );
    }
}
