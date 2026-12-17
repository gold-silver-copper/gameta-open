//! What a late entry into aligned clouds costs on the audio thread: four
//! layered clouds of the widest aligned overlap, a 440 Hz tone stretched
//! four times, landed into 111 grains in at 48 and 96 kHz; the worst and
//! the median of the landing quantum over many landings, against the
//! quantum's own length. Reported, never held to anything.
//!
//! `cargo run --release -p tape --example landing`

use song::{Beat, EngineFrame, Q, SongBuilder, SongFrame, Tempo, TempoMap};
use std::sync::Arc;
use tape::{Bends, Cloud, Material, Reel, TapeBeat};

fn main() -> Result<(), String> {
    for rate in [48_000u32, 96_000] {
        let t = Tempo::hold(120_000).map_err(|e| format!("{e:?}"))?;
        let map = TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, t)])
            .map_err(|e| format!("{e:?}"))?;
        let frames = 3 * rate as usize;
        let tone: Vec<f32> = (0..frames)
            .flat_map(|i| {
                let v = (0.5 * (i as f64 * 440.0 / f64::from(rate) * std::f64::consts::TAU).sin())
                    as f32;
                [v, v]
            })
            .collect();
        let reel = Arc::new(Reel::stereo(rate, &tone).map_err(|e| e.to_string())?);
        let mut s = SongBuilder::new(map.clone());
        let mut m = Material::<()>::given(&mut s, reel, map, []).map_err(|e| e.to_string())?;
        let whole = m
            .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(6)))
            .map_err(|e| e.to_string())?;
        let wide = Cloud::new(0.12, 33.0, 0.0, 0.0, true).map_err(|e| e.to_string())?;
        let quarter = Bends::new(&[(0.0, 0.25)]).map_err(|e| e.to_string())?;
        for _ in 0..4 {
            let p = m
                .straight(std::slice::from_ref(&whole), tape::Reach::Span)
                .and_then(|p| p.grains(0, wide)?.bend(0, quarter)?.layer(0));
            let p = p.map_err(|e| e.to_string())?;
            m.write(&mut s, Beat::whole(1), Beat::whole(16), &p)
                .map_err(|e| e.to_string())?;
        }
        s.output_pair(m.deck().pair(), [0, 1]);
        let song = s.build().map_err(|e| format!("{e:?}"))?;
        let from = rate as u64 / 2 + rate as u64 * 10 / 3;
        let mut took = Vec::new();
        for k in 0..200u64 {
            let config = mixer::Config {
                rate,
                ..mixer::Config::default()
            };
            let (mut host, engine) = mixer::Host::new(&config).map_err(|e| format!("{e:?}"))?;
            host.seek_at(&song, EngineFrame(0), SongFrame(from + 7 * k))
                .map_err(|e| format!("{e:?}"))?;
            let mut r = mixer::Render::new(engine);
            let mut block = vec![0.0f32; 2 * Q];
            let t = std::time::Instant::now();
            r.pull(&mut block, 2);
            took.push(t.elapsed().as_secs_f64() * 1e6);
            std::hint::black_box(&block);
        }
        took.sort_by(f64::total_cmp);
        let quantum = Q as f64 / f64::from(rate) * 1e6;
        println!(
            "{rate} Hz: four aligned clouds landed into: median {:.0} us, worst {:.0} us, of a {quantum:.0} us quantum",
            took.get(took.len() / 2).copied().unwrap_or(0.0),
            took.last().copied().unwrap_or(0.0)
        );
        dense(rate, &tone)?;
    }
    Ok(())
}

/// The heaviest cloud a play may be: 48 grains, read eight times as fast,
/// unsprayed: every quantum of a second of it timed (its sinc taps are held
/// to a deck's budget a quantum, past which it reads by the cubic).
fn dense(rate: u32, tone: &[f32]) -> Result<(), String> {
    let t = Tempo::hold(120_000).map_err(|e| format!("{e:?}"))?;
    let map = TempoMap::anchored(rate, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, t)])
        .map_err(|e| format!("{e:?}"))?;
    let reel = Arc::new(Reel::stereo(rate, tone).map_err(|e| e.to_string())?);
    let mut s = SongBuilder::new(map.clone());
    let mut m = Material::<()>::given(&mut s, reel, map, []).map_err(|e| e.to_string())?;
    let whole = m
        .slice(TapeBeat::ZERO, TapeBeat::new(Beat::whole(6)))
        .map_err(|e| e.to_string())?;
    let cloud = Cloud::new(0.12, 400.0, 0.0, 36.0, false).map_err(|e| e.to_string())?;
    let p = m
        .straight(std::slice::from_ref(&whole), tape::Reach::Span)
        .and_then(|p| p.grains(0, cloud))
        .map_err(|e| e.to_string())?;
    m.write(&mut s, Beat::ZERO, Beat::whole(4), &p)
        .map_err(|e| e.to_string())?;
    s.output_pair(m.deck().pair(), [0, 1]);
    let song = s.build().map_err(|e| format!("{e:?}"))?;
    let config = mixer::Config {
        rate,
        ..mixer::Config::default()
    };
    let (mut host, engine) = mixer::Host::new(&config).map_err(|e| format!("{e:?}"))?;
    host.seek_at(&song, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("{e:?}"))?;
    let mut r = mixer::Render::new(engine);
    let mut block = vec![0.0f32; 2 * Q];
    let mut worst = 0.0f64;
    for _ in 0..(rate as usize / Q) {
        let t = std::time::Instant::now();
        r.pull(&mut block, 2);
        worst = worst.max(t.elapsed().as_secs_f64() * 1e6);
    }
    let quantum = Q as f64 / f64::from(rate) * 1e6;
    println!(
        "{rate} Hz: a 48-grain cloud read at 8x: worst {worst:.0} us of a {quantum:.0} us quantum"
    );
    Ok(())
}
