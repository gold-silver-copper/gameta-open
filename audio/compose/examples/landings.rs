use ::synth::{
    mixer::{Config, Host, Render},
    song::{EngineFrame, Q, SongFrame},
};
use compose::{
    pattern::{
        lower,
        score::{Part, Score},
    },
    vau,
};
use std::{
    hash::{DefaultHasher, Hasher},
    time::Instant,
};
fn bows(score: &Score) -> usize {
    use compose::pattern::tower::cello::PerformedCello;
    score
        .parts()
        .iter()
        .map(|(_, part)| match part {
            Part::Voiced { voice, .. } => usize::from(voice.any().is::<PerformedCello>()),
            Part::Tape { tape, .. } => tape
                .take
                .players
                .iter()
                .filter(|v| v.any().is::<PerformedCello>())
                .count(),
            _ => 0,
        })
        .sum()
}
fn handoff(
    genre: &str,
    k: u64,
    id: &str,
    host: &mut Host,
    render: &mut Render,
    at: &mut u64,
) -> Result<(), String> {
    let page = vau::page(genre, k)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let t = Instant::now();
    let s = lower::lower(&score).map_err(|e| e.0)?;
    let lower = t.elapsed().as_secs_f64() * 1000.;
    let t = Instant::now();
    host.seek_at(&s, EngineFrame(*at), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let mut h = DefaultHasher::new();
    let mut buf = [0f32; Q * 2];
    let blocks = lower::RATE as usize / Q / 4;
    for _ in 0..blocks {
        render.pull(&mut buf, 2);
        for v in &buf {
            h.write_u32(v.to_bits());
        }
    }
    *at += (blocks * Q) as u64;
    println!(
        "LAND {id} {} {lower:.4} {ms:.4} {:016x}",
        bows(&score),
        h.finish()
    );
    Ok(())
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("signatures") {
        signatures();
        return;
    }
    let (mut host, e) = Host::new(&Config {
        rate: lower::RATE,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    })
    .unwrap();
    let mut render = Render::new(e);
    let mut at = 0;
    for id in std::env::args().skip(1) {
        let (g, k) = id.split_once(':').unwrap();
        handoff(
            &g.replace('-', " "),
            k.parse().unwrap(),
            &id,
            &mut host,
            &mut render,
            &mut at,
        )
        .unwrap();
    }
}
fn signatures() {
    for genre in vau::GENRES {
        for n in 0..100 {
            let id = format!("{}:{n}", genre.replace(' ', "-"));
            let page = vau::page(genre, n).unwrap();
            let (s, _) = vau::score("page", &page, vau::shelf).unwrap();
            let mut h = DefaultHasher::new();
            h.write(format!("{s:?}").as_bytes());
            let mut ph = DefaultHasher::new();
            ph.write(page.as_bytes());
            println!("SIGN {id} {:016x} {:016x}", h.finish(), ph.finish());
        }
    }
}
