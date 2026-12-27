use compose::{
    pattern::score::Part,
    vau::{self, music::What},
};
use std::hash::{DefaultHasher, Hasher};
fn main() {
    for genre in vau::GENRES {
        for n in 0..100 {
            let id = format!("{}:{n}", genre.replace(' ', "-"));
            if let Err(e) = one(genre, n, &id) {
                eprintln!("FAIL {id} {e}");
            }
        }
    }
}
fn one(genre: &str, n: u64, id: &str) -> Result<(), String> {
    let page = vau::page(genre, n)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, said) = vau::play::score(&song).map_err(|e| e.0)?;
    for msg in said {
        eprintln!("SAID {id} {msg}");
    }
    let style = page
        .split_once("(style ")
        .and_then(|(_, p)| p.split_once(')'))
        .map(|(s, _)| s)
        .unwrap_or("?");
    eprintln!(
        "SONG {id} {style} {} {}",
        score.chart.bpm.get(),
        score.chart.end.to_f64()
    );
    for p in &song.players {
        let name: &str = p.name.as_ref();
        let instr = page
            .split_once("(players")
            .and_then(|(_, p)| p.split_once(&format!("({name} ")))
            .and_then(|(_, s)| s.split_whitespace().next())
            .unwrap_or("?");
        let mut core = DefaultHasher::new();
        let mut marks = DefaultHasher::new();
        let mut placed = DefaultHasher::new();
        let (mut count, mut joined) = (0, 0);
        for e in song
            .music
            .events
            .iter()
            .filter(|e| e.part.as_deref() == Some(name))
        {
            match &e.what {
                What::Note {
                    pitch,
                    vel,
                    joined: j,
                    short,
                    accent,
                    bend,
                    air,
                    marks: m,
                } => {
                    count += 1;
                    if *j {
                        joined += 1;
                    }
                    core.write(
                        format!(
                            "{:?}",
                            (
                                e.at, e.len, pitch, vel, j, short, accent, bend, air, &e.pull
                            )
                        )
                        .as_bytes(),
                    );
                    if let Some(v) = m {
                        for x in v.iter() {
                            marks.write(
                                format!("{:?}", (count, &x.word, x.from, x.to, x.long, x.into))
                                    .as_bytes(),
                            );
                        }
                    }
                }
                What::Hit { .. } | What::Sweep { .. } | What::Sway { .. } => {
                    core.write(format!("{:?}", (e.at, e.len, &e.what, &e.pull)).as_bytes())
                }
                What::Turn { .. } => {
                    marks.write(format!("{:?}", (e.at, e.len, &e.what)).as_bytes())
                }
                _ => {}
            }
        }
        let mut edges = Vec::new();
        for (who, part) in score.parts() {
            if *who != name && !who.starts_with(&format!("{name} ")) {
                continue;
            }
            if let Part::Voiced { voice, .. } = part {
                for (a, l, v) in voice.placed() {
                    placed.write(format!("{a:?} {l:?} {v}").as_bytes());
                    edges.push((a.to_f64(), 1));
                    edges.push((a.to_f64() + l.to_f64(), -1));
                }
            }
        }
        edges.sort_by_key(|(a, k)| ((a * 1e8).round() as i64, *k));
        let mut peak = 0;
        let mut now = 0;
        let mut at = 0.;
        for (bar, k) in &edges {
            now += k;
            if now > peak {
                peak = now;
                at = *bar;
            }
        }
        eprintln!(
            "ROW {id} {name} {instr} {count} {joined} {} {peak} {at:.5} {:016x} {:016x} {:016x}",
            edges.len() / 2,
            core.finish(),
            marks.finish(),
            placed.finish()
        );
    }
    Ok(())
}
