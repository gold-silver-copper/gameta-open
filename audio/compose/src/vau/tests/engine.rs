//! A song is not a song until the engine plays it. The other laws read pages
//! and scores; here a few of every style go the whole way they go in the app:
//! page, score, its takes recorded, lowered, and taken by an engine set up as
//! the app's is. What comes out is listened to where it begins and in its
//! hottest scene: a few seconds, not the song.

use super::super::books::shelf;
use super::super::{GENRES, page, score, style};
use super::scenes;
use crate::pattern::lower::{RATE, Tapes};
use crate::pattern::measure::frame;
use std::collections::BTreeMap;
use std::sync::Mutex;
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, Song, SongFrame};

/// Songs of each style.
const EACH: usize = 6;

/// The loudest sample there may be: what is over it is cut off by the card.
const MOST: f32 = 1.0;

/// `frames` of a song from its frame `from`, in an engine such as the app's
/// (`radio::sound::engine_config`).
fn played(song: &Song, from: usize, frames: usize) -> Result<Vec<f32>, String> {
    let config = Config {
        rate: RATE,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&config).map_err(|e| format!("no engine: {e:?}"))?;
    host.seek_at(song, EngineFrame(0), SongFrame(from as u64))
        .map_err(|e| format!("the engine refuses it: {e:?}"))?;
    let late = song.latency() as usize;
    let mut out = vec![0.0; 2 * (frames + late)];
    Render::new(engine).pull(&mut out, 2);
    Ok(out.split_off(2 * late))
}

/// What is wrong with some of a song's sound, if anything is.
fn unsound(what: &str, x: &[f32], quietest: f32) -> Result<(), String> {
    if let Some(at) = x.iter().position(|v| !v.is_finite()) {
        return Err(format!("{what}: sample {at} is no number"));
    }
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak < quietest {
        return Err(format!("{what}: silent, at most {peak}"));
    }
    if peak > MOST {
        return Err(format!("{what}: {peak:.2} at its loudest, over {MOST}"));
    }
    Ok(())
}

/// Whether the engine takes a page's song and what it plays is sound.
fn goes_all_the_way(page: &str) -> Result<(), String> {
    let (score, _) = score("page", page, shelf)?;
    let mut tapes = Tapes::default();
    let mut takes = tapes.prepare(&score);
    let done = takes.record_while(|| true);
    if !done.map_err(|e| format!("its takes: {e}"))? {
        return Err("its takes were not recorded".into());
    }
    let lowered = takes.lower(&score, None, &mut tapes);
    let (song, _) = lowered.map_err(|e| format!("it cannot be lowered: {e}"))?;
    let at = |bar: f64| frame(bar, score.chart.bpm.get(), RATE as f32);
    unsound("its first four bars", &played(&song, 0, at(4.0))?, 0.003)?;
    // (The second bar of it, begun a bar before so that it is under way.)
    let all = scenes(page);
    let hottest = all.iter().max_by(|a, b| a.heat.total_cmp(&b.heat));
    let from = hottest.map_or(0.0, |s| s.from);
    let two = played(&song, at(from), at(2.0))?;
    let second = two.get(2 * at(1.0)..).unwrap_or(&[]);
    unsound(
        &format!("bar {} of its hottest scene", from + 2.0),
        second,
        0.03,
    )
}

#[test]
fn every_style_goes_all_the_way_to_the_engine() {
    let mut todo = Vec::new();
    for genre in GENRES.into_iter().filter(|g| *g == "dungeon synth") {
        // (A style is whatever its songs say they are.)
        let mut styles: BTreeMap<String, usize> = BTreeMap::new();
        for n in 95_000..95_200 {
            let said = style(genre, n).unwrap_or_else(|| panic!("{genre} {n} says no style"));
            let have = styles.entry(said.clone()).or_default();
            if *have < EACH {
                *have += 1;
                todo.push((genre, said, n));
            }
        }
    }
    let count = todo.len();
    let (todo, wrong) = (Mutex::new(todo), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let next = todo.lock().unwrap().pop();
                    let Some((genre, style, n)) = next else { break };
                    let went = page(genre, n).and_then(|p| goes_all_the_way(&p));
                    if let Err(why) = went {
                        let said = format!("{genre} {style} {n}: {why}");
                        wrong.lock().unwrap().push(said);
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "{} of {count} songs:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_song_the_engine_refuses_or_nobody_hears_is_caught() {
    let page = |hall: &str, line: &str| {
        format!(
            "(song t (bpm 120) (key d minor) (hall {hall})
(players (lead cello) (drums tight-kit))
(section 8 open 0.4 (lead (loop (tune (1 2) (3 2)))) (drums (loop (grid (kick \"X---\")))))
(section 8 full 0.9 {line}))"
        )
    };
    let band = "(lead (loop (tune (5 2) (3 2)))) (drums (loop (grid (kick \"X---\"))))";
    assert_eq!(goes_all_the_way(&page("2.4 2", band)), Ok(()));
    // (Its score is made without a word: only the engine says no.)
    let large = page("2.4 2.2", band);
    assert!(score("t", &large, shelf).is_ok());
    let why = goes_all_the_way(&large).unwrap_err();
    println!("{why}");
    // And a hottest scene in which nobody plays.
    let why = goes_all_the_way(&page("2.4 1", "(lead (rest 32))")).unwrap_err();
    assert!(why.contains("silent"), "{why}");
    assert!(unsound("x", &[0.1, f32::NAN], 0.0).is_err());
    assert!(unsound("x", &[0.1, 1.5], 0.0).is_err());
}
