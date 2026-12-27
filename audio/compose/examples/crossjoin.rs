use compose::{
    pattern::{lower::RATE, measure, score::Part},
    vau::{self, music::What},
};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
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
    let page = vau::page(genre, n)?;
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
        if !matches!(*name, "bow" | "held" | "solo" | "toll" | "lead") {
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
