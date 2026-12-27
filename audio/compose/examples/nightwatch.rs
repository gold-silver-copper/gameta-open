use ::synth::{
    mixer::{Config, Host, Render},
    song::{EngineFrame, Q, SongFrame},
};
use compose::{
    pattern::{lower, measure, score::Score},
    vau,
};
use std::time::Instant;
fn one(g: &str, n: u64, run: bool) -> Result<(), String> {
    let page = vau::page(g, n)?;
    let song = vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())?;
    let (score, _) = vau::play::score(&song).map_err(|e| e.0)?;
    let id = format!("{}:{n}", g.replace(' ', "-"));
    let skip = std::env::var("SKIP_CHAIR").unwrap_or_else(|_| "all".into());
    if skip == "all" {
        let page = page.split_whitespace().collect::<Vec<_>>().join(" ");
        if g == "thall" && (n == 84 || n == 3) {
            println!("SHEET {id} {page}");
        }
        for player in &song.players {
            let name: &str = player.name.as_ref();
            if g != "thall" && name != "held" {
                continue;
            }
            let n = score
                .parts()
                .iter()
                .filter(|(p, _)| p.split([' ', '_']).next() == Some(name))
                .count();
            let row = page
                .split_once(&format!("(phrase sound-of-{name} "))
                .map(|(_, x)| x)
                .or_else(|| {
                    page.split_once("(players")
                        .and_then(|(_, s)| s.split_once(&format!("({name} ")))
                        .map(|(_, x)| x)
                })
                .unwrap_or("?")
                .trim_start_matches('(')
                .split_whitespace()
                .next()
                .unwrap_or("?")
                .trim_end_matches(')');
            let desc = format!("{:?}", player.instrument);
            let short = desc
                .split(['{', '['])
                .next()
                .unwrap_or("?")
                .replace(' ', "_");
            println!("HIRE {id} {name} {n} {row} {short}");
        }
    }
    if run {
        println!("TRIAL {id} {skip}");
        bench(&id, &score)?;
    }
    Ok(())
}
fn main() {
    let arg = std::env::args().nth(1).unwrap();
    if arg == "others" {
        for g in ["living", "black metal", "dungeon synth"] {
            for k in 0..100 {
                if let Err(e) = one(g, k, false) {
                    println!("FAIL {g} {k} {e}");
                }
            }
        }
    } else {
        one("thall", arg.parse().unwrap(), true).unwrap();
    }
}
fn bench(id: &str, score: &Score) -> Result<(), String> {
    let t = Instant::now();
    let s = lower::lower(score).map_err(|e| e.0)?;
    let rate = lower::RATE;
    let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate as f32);
    let r = rate as usize;
    let cfg = Config {
        rate,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let lower_ms = t.elapsed().as_secs_f64() * 1000.;
    let mut times = Vec::with_capacity(48 * r / Q);
    let mut block = [0f32; 2 * Q];
    let mut worst_debt = 0i64;
    let budget = (Q * 1_000_000_000 / r) as i64;
    for k in [1, 2, 3] {
        let (mut h, e) = Host::new(&cfg).map_err(|e| format!("{e:?}"))?;
        let from = (end * k / 4).saturating_sub(2 * r);
        h.seek_at(&s, EngineFrame(0), SongFrame(from as u64))
            .map_err(|e| format!("{e:?}"))?;
        let mut render = Render::new(e);
        for _ in 0..r / Q {
            render.pull(&mut block, 2);
        }
        let mut debt = 0i64;
        for _ in 0..3 * r / Q {
            let t = Instant::now();
            render.pull(&mut block, 2);
            let nanos = t.elapsed().as_nanos() as i64;
            times.push(nanos);
            debt = (debt + nanos - budget).max(0);
            worst_debt = worst_debt.max(debt);
        }
        let stats = h.read().ok_or("no reading")?;
        if stats.faults != 0 || stats.refused != 0 {
            return Err(format!("faults={} refused={}", stats.faults, stats.refused));
        }
    }
    let avg = |a: &[i64]| a.iter().sum::<i64>() as f64 / a.len() as f64 / 1000.;
    times.sort_unstable();
    let tail = &times[times.len() * 99 / 100..];
    println!(
        "BENCH {id} {} {lower_ms:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {Q} {rate}",
        times.len(),
        avg(&times),
        tail[0] as f64 / 1000.,
        avg(tail),
        times[times.len() - 1] as f64 / 1000.,
        worst_debt as f64 / 1e6
    );
    Ok(())
}
