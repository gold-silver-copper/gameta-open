//! A song is not a song until the engine plays it. The other laws read pages
//! and scores; here a few of every style go the whole way they go in the app:
//! page, score, its takes recorded, lowered, and taken by an engine set up as
//! the app's is. What comes out is listened to where it begins and in its
//! hottest scene: a few seconds, not the song.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::{self, Song};
use super::super::{GENRES, page, score, style, told};
use crate::pattern::lower::{RATE, Tapes};
use crate::pattern::measure::frame;
use crate::pattern::score::Score;
use crate::pattern::time::Q;
use std::collections::BTreeMap;
use std::sync::Mutex;
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};

/// Songs of each style.
const EACH: usize = 6;

/// The loudest sample there may be: what is over it is cut off by the card.
const MOST: f32 = 1.0;

/// The first `bars` of a score as an engine such as the app's
/// (`radio::sound::engine_config`) plays them, everything that is on tape
/// recorded first. (Never from its middle: who bows or blows has a part that
/// is only right from its beginning, and the app does not do it either.)
fn played(score: &Score, bars: f64) -> Result<Vec<f32>, String> {
    let mut tapes = Tapes::default();
    let mut takes = tapes.prepare(score);
    let done = takes.record_while(|| true);
    if !done.map_err(|e| format!("its takes: {e}"))? {
        return Err("its takes were not recorded".into());
    }
    let lowered = takes.lower(score, None, &mut tapes);
    let (song, _) = lowered.map_err(|e| format!("it cannot be lowered: {e}"))?;
    let config = Config {
        rate: RATE,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&config).map_err(|e| format!("no engine: {e:?}"))?;
    host.seek_at(&song, EngineFrame(0), SongFrame(0))
        .map_err(|e| format!("the engine refuses it: {e:?}"))?;
    let frames = frame(bars, score.chart.bpm.get(), RATE as f32);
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
    let (song, _) = told("page", page, shelf, false).map_err(|f| f.to_string())?;
    let score = |s: &Song| play::score(s).map(|s| s.0).map_err(|e| e.0);
    let start = played(&score(&song)?, 4.0)?;
    unsound("its first four bars", &start, 0.003)?;
    // (Four bars of its hottest scene, a song of their own; the second is
    // heard, once all is under way.)
    let hottest = (song.music.events.iter())
        .filter_map(|e| match e.what {
            What::Section { heat, .. } => Some((heat, e.at, e.len)),
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let (_, from, len) = hottest.ok_or("no scene in it")?;
    let to = from.plus(len.min(Q::bars(4))).map_err(|e| e.0)?;
    let mut few = song.clone();
    few.music = few.music.slice(from, to).map_err(|e| e.0)?;
    few.tether_rides = None;
    // (As long as whatever is on its tapes, which is played there whole.)
    let long = (few.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Read(r) => Some(r.reel.music.len),
            _ => None,
        })
        .fold(few.music.len, |a, b| a.max(b));
    few.music.len = long;
    for e in &mut few.music.events {
        if matches!(e.what, What::Section { .. }) {
            e.len = long.0;
        }
    }
    let few = score(&few)?;
    let bar = 2 * frame(1.0, few.chart.bpm.get(), RATE as f32);
    let x = played(&few, 2.0)?;
    let second = x.get(bar..).unwrap_or(&[]);
    let what = format!("bar {} of its hottest scene", from.to_f64() + 2.0);
    unsound(&what, second, 0.03)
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
    assert!(why.contains("SIZE"), "{why}");
    // And a hottest scene in which nobody plays.
    let why = goes_all_the_way(&page("2.4 1", "(lead (rest 32))")).unwrap_err();
    assert!(why.contains("silent"), "{why}");
    assert!(unsound("x", &[0.1, f32::NAN], 0.0).is_err());
    assert!(unsound("x", &[0.1, 1.5], 0.0).is_err());
}
