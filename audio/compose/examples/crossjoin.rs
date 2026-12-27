use compose::{
    pattern::{lower::RATE, measure, score::Part},
    vau::{self, music::What},
};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        for n in 0..100 {
            for (genre, style) in [
                ("baroque", "concerto"),
                ("breakcore", "dark"),
                ("black metal", "depressive"),
                ("witch house", "static"),
                ("witch house", "drag"),
            ] {
                let id = format!("{style}:{n}");
                eprintln!("SONG {id}");
                if let Err(e) = run(genre, n, &id, false) {
                    eprintln!("ERROR {id} {e}");
                }
            }
        }
        return;
    }
    for n in [12, 18] {
        let id = format!("dark:{n}");
        if args.contains(&id) {
            eprintln!("SONG {id}");
            if let Err(e) = run("breakcore", n, &id, true) {
                eprintln!("ERROR {id} {e}");
            }
        }
    }
    for genre in vau::GENRES {
        for n in 0..100 {
            let id = format!("{}:{n}", genre.replace(' ', "-"));
            if !args.is_empty() && !args.contains(&id) {
                continue;
            }
            eprintln!("SONG {id}");
            if let Err(e) = run(genre, n, &id, !args.is_empty()) {
                eprintln!("ERROR {id} {e}");
            }
        }
    }
}
fn run(genre: &str, n: u64, id: &str, audio: bool) -> Result<(), String> {
    let page = if audio && !id.starts_with("dark:") {
        vau::page(genre, n)?
    } else {
        vau::page_as(genre, id.split(':').next().unwrap(), n)?
    };
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    for s in said {
        eprintln!("SAID {id} {s}");
    }
    let end = score.chart.end.to_f64();
    let style = page
        .split_once("(style ")
        .and_then(|(_, s)| s.split_once(')'))
        .map(|(s, _)| s)
        .unwrap_or("?");
    for p in &song.players {
        let name = p.name.as_ref();
        let count = song
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some(name) && matches!(e.what, What::Note { .. }))
            .count();
        if count == 0 {
            continue;
        }
        let mut played = 0;
        let mut last = 0.0f64;
        for (who, part) in score.parts() {
            if *who != name && !who.starts_with(&format!("{name} ")) {
                continue;
            }
            let mut add = |a: f64, l: f64| {
                played += 1;
                last = last.max(a + l);
            };
            match part {
                Part::Voiced { voice, .. } => {
                    for (a, l, _) in voice.placed() {
                        add(a.to_f64(), l.to_f64());
                    }
                }
                Part::Pads(w) => {
                    for q in &w.notes {
                        add(q.at.to_f64(), q.len.to_f64());
                    }
                }
                Part::Guitars(w) => {
                    for q in &w.notes {
                        add(q.at.to_f64(), q.len.to_f64());
                    }
                }
                Part::Wobble(w) => {
                    for q in &w.notes {
                        add(q.at.to_f64(), q.len.to_f64());
                    }
                }
                _ => {}
            }
        }
        let tag = format!("({name} ");
        let instr = page
            .split_once("(players")
            .and_then(|(_, p)| p.split_once(tag.as_str()))
            .and_then(|(_, s)| s.split_whitespace().next())
            .unwrap_or("?");
        if played == 0
            || last > end + 0.001
            || matches!(
                style,
                "dark" | "depressive" | "drag" | "static" | "concerto"
            )
        {
            eprintln!("PART {id} {style} {name} {instr} {count} {played} {last:.4} {end:.4}");
        }
    }
    if style == "concerto" {
        use compose::pattern::score::Voiced;
        use synth::instruments::node::{Grand, Harpsichord, Pipes};
        let mut keys = Vec::new();
        for (who, part) in score.parts() {
            if !who.starts_with("keys") {
                continue;
            }
            let Part::Voiced { voice, .. } = part else {
                continue;
            };
            macro_rules! get {
                ($k:ty) => {
                    if let Some(row) = voice.any().downcast_ref::<Voiced<$k>>() {
                        keys.extend(
                            row.notes
                                .iter()
                                .map(|e| (e.at.to_f64(), e.len.to_f64(), e.v.hit.pitch)),
                        );
                    }
                };
            }
            get!(Grand);
            get!(Pipes);
            get!(Harpsichord);
        }
        let mut covered = 0;
        for e in &song.music.events {
            if !matches!(&e.what,What::Section{role,..}if role.to_string()=="quiet") {
                continue;
            }
            let end = e.at.to_f64() + e.len.to_f64() - 0.001;
            let Some((from, solo)) = song
                .music
                .events
                .iter()
                .filter_map(|q| match q.what {
                    What::Note { pitch, .. }
                        if q.part.as_deref() == Some("solo") && q.at.to_f64() < end =>
                    {
                        Some((q.at.to_f64() + 0.001, pitch))
                    }
                    _ => None,
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
            else {
                continue;
            };
            if end - from < 0.497 {
                continue;
            }
            for &(a, l, k) in &keys {
                if a >= end || a + l <= from {
                    continue;
                }
                covered += 1;
                let gap = (k - solo).round().rem_euclid(12.0);
                if k >= solo || gap == 1. || gap == 11. {
                    eprintln!("RUB {id} {from} {end} {solo} {k} {a} {l}");
                }
            }
        }
        eprintln!("KEYS {id} {} {covered}", keys.len());
    }
    if style == "dark" && !audio {
        use std::collections::{BTreeMap, BTreeSet};
        let p = vau::styled(genre, style, n)?;
        let from = song
            .music
            .events
            .iter()
            .filter(|e| matches!(e.what, What::Section { .. }))
            .map(|e| e.at.to_f64())
            .fold(0f64, f64::max);
        let mut bars = BTreeMap::<i64, Vec<String>>::new();
        let mut names = BTreeSet::new();
        for b in &p.beats {
            if b.at >= from - 1e-6 && b.at < end - 1e-6 {
                names.insert(b.who.as_str());
                let into = (b.at - from) / song.meter.to_f64() + 1e-6;
                bars.entry(into.floor() as i64).or_default().push(format!(
                    "{} {:?}",
                    (into.fract() * 64.).round(),
                    b.what
                ));
            }
        }
        if names.len() == 1 {
            eprintln!(
                "LONE {id} {names:?} {} {}",
                bars.len(),
                bars.values().collect::<BTreeSet<_>>().len()
            );
        }
    }
    if !audio {
        return Ok(());
    }
    let bpm = score.chart.bpm.get();
    let frame = |t: f64| 2 * measure::frame(t, bpm, RATE as f32);
    let full = measure::render(&score, 4.).map_err(|e| e.0)?;
    let db = |x: &[f32]| {
        10. * (x.iter().map(|a| f64::from(*a).powi(2)).sum::<f64>() / x.len() as f64)
            .max(1e-15)
            .log10()
    };
    for (i, x) in full[frame(end) - RATE as usize * 2..]
        .chunks(RATE as usize)
        .enumerate()
    {
        eprintln!("TAIL {id} {i} {:.2}", db(x));
    }
    for (name, _) in score.parts() {
        let target = match id {
            "dark:12" => "bows",
            "dark:18" => "lead",
            "black-metal:3" => "bow",
            _ => "held",
        };
        if *name != target {
            continue;
        }
        let mut delta =
            measure::render(&score.silenced(name).map_err(|e| e.0)?, 4.).map_err(|e| e.0)?;
        for (x, y) in delta.iter_mut().zip(&full) {
            *x -= *y;
        }
        for sec in &score.chart.sections {
            let (a, b) = (sec.span.from().to_f64(), sec.span.to().to_f64());
            let ix = frame(a)..frame(b);
            let f = db(&full[ix.clone()]);
            let m = db(&delta[ix]);
            eprintln!("MIX {id} {name} {a} {b} {f:.2} {m:.2} {:.2}", m - f);
        }
    }
    Ok(())
}
