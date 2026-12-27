//! A song is not a song until the engine plays it. The other laws read pages
//! and scores; here a few of every style go the whole way they go in the app:
//! page, score, its takes recorded, lowered, and taken by an engine set up as
//! the app's is. What comes out is listened to where it begins and in its
//! hottest scene: a few seconds, not the song.

use super::super::books::shelf;
use super::super::music::What;
use super::super::play::{self, Song};
use super::super::{GENRES, page, score, style, told};
use crate::pattern::form::Line;
use crate::pattern::lower::{RATE, Tapes, lower_unrecorded};
use crate::pattern::score::{Out, Part, Score};
use crate::pattern::time::Q;
use std::collections::BTreeMap;
use synth::mixer::{Config, Host, Render};
use synth::song::{EngineFrame, SongFrame};

/// Songs of each style.
const EACH: usize = 3;

/// The loudest sample there may be: what is over it is cut off by the card.
const MOST: f32 = 1.0;

/// The first `seconds` of a score as an engine such as the app's
/// (`radio::sound::engine_config`) plays them, everything that is on tape
/// recorded first. (Never from its middle: who bows or blows has a part that
/// is only right from its beginning, and the app does not do it either.)
fn played(score: &Score, seconds: f64) -> Result<Vec<f32>, String> {
    let mut tapes = Tapes::default();
    let mut takes = tapes.prepare(score);
    let done = takes.record_while(|| true);
    if !done.map_err(|e| format!("its takes: {e}"))? {
        return Err("its takes were not recorded".into());
    }
    let lowered = takes.lower(score, None, &mut tapes);
    let song = lowered.map_err(|e| format!("it cannot be lowered: {e}"))?;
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
    let frames = (seconds * f64::from(RATE)) as usize;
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

/// The levels a score rides (dB), each on a fader of its own: whose, its line,
/// and how far that fader goes.
fn levels(score: &Score) -> Vec<(String, &Line, [f32; 2])> {
    // (As `Utility::GAIN` has it, and all of these are that.)
    const FADER: [f32; 2] = [-96.0, 24.0];
    let mut all = vec![("the desk".to_owned(), &score.chart.desk.level, FADER)];
    for (name, part) in score.parts() {
        let out = match part {
            Part::Guitars(g) => &g.out,
            Part::Voiced { out, .. } | Part::Tape { out, .. } => out,
            Part::Wobble(w) => &w.out,
            Part::Pads(p) => &p.out,
        };
        // (Its swells, its level and its tether are one ride by now.)
        if let Out::Strip(strip) = out
            && let Some(line) = &strip.gain
        {
            all.push(((*name).to_owned(), line, FADER));
        }
        if let Out::Strip(strip) = out {
            all.push((format!("{name}'s fader"), &strip.fader, FADER));
        }
    }
    all
}

/// The first knot of these lines that is no number or off its fader, by who
/// rides there and the bar.
fn off_the_fader(all: &[(String, &Line, [f32; 2])]) -> Result<(), String> {
    for (who, line, [low, high]) in all {
        let bad = |v: f32| !v.is_finite() || v < *low || v > *high;
        if let Some((at, v)) = line.points().iter().find(|p| bad(p.1)) {
            let bar = at.to_f64().floor() + 1.0;
            return Err(format!("{who} rides to {v} dB in bar {bar}"));
        }
    }
    Ok(())
}

/// Some bars of a song as a song of their own.
fn cut(song: &Song, from: Q, bars: Q) -> Result<Score, String> {
    let to = from.plus(bars).map_err(|e| e.0)?;
    // (The scene they are in: it may have begun before.)
    let scene = song.music.events.iter().rfind(|e| {
        let over = e.at.plus(e.len).is_ok_and(|end| from < end);
        matches!(e.what, What::Section { .. }) && e.at <= from && over
    });
    let mut scene = scene.cloned().ok_or("no scene there")?;
    scene.at = Q::ZERO;
    let mut few = song.clone();
    few.music = few.music.slice(from, to).map_err(|e| e.0)?;
    (few.music.events).retain(|e| !matches!(e.what, What::Section { .. }));
    few.music.events.insert(0, scene);
    few.tether_rides = None;
    // (As long as whatever is on its tapes, which is played there whole.)
    let long = (few.music.events.iter())
        .filter_map(|e| match &e.what {
            What::Read(r) => Some(r.reel.music.len),
            _ => None,
        })
        .fold(few.music.len, |a, b| a.max(b));
    // (And a song is so many whole bars of four beats, as every page's is:
    // four bars of seven eighths are not, and what they lack is silent.)
    let whole = Q::bars(long.0.floor());
    let long = if whole < long.0 {
        whole.plus(Q::BAR).map_err(|e| e.0)?
    } else {
        whole
    };
    few.music.len.0 = long;
    for e in &mut few.music.events {
        if matches!(e.what, What::Section { .. }) {
            e.len = long;
        }
    }
    play::score(&few).map(|s| s.0).map_err(|e| e.0)
}

/// Whether the engine takes a page's song and what it plays is sound: where
/// it begins, and a bar of its hottest scene. `whole`: all of the song is
/// recorded first, as the app does; else no more than those bars.
fn goes_all_the_way(page: &str, whole: bool) -> Result<(), String> {
    let (song, _) = told("page", page, shelf, false).map_err(|f| f.to_string())?;
    let scenes: Vec<(f32, Q, Q)> = (song.music.events.iter())
        .filter_map(|e| match e.what {
            What::Section { heat, .. } => Some((heat, e.at, e.len)),
            _ => None,
        })
        .collect();
    let four = |long: Q| long.min(Q::bars(4));
    let first = scenes.iter().min_by_key(|s| s.1).ok_or("no scene in it")?;
    // (All of it is written down and built, to its last bar, whatever of it is
    // heard: a line that goes wrong in the middle is refused there.)
    let full = play::score(&song).map_err(|e| e.0)?.0;
    off_the_fader(&levels(&full))?;
    lower_unrecorded(&full).map_err(|e| format!("it cannot be lowered: {e}"))?;
    let start = if whole {
        full
    } else {
        cut(&song, Q::ZERO, four(first.2))?
    };
    // (A bar, in seconds; and what is rendered is most of what this costs.)
    let bar = 240.0 / start.chart.bpm.get();
    let opening = (four(first.2).to_f64() * bar).min(4.0);
    unsound("its first seconds", &played(&start, opening)?, 0.003)?;
    // (A bar of the hottest, its second if it has one: all are in by then.)
    let hottest = scenes.iter().max_by(|a, b| a.0.total_cmp(&b.0));
    let (_, from, long) = *hottest.ok_or("no scene in it")?;
    let (from, long) = if long > Q::bars(1) {
        let less = long.minus(Q::bars(1)).map_err(|e| e.0)?;
        (from.plus(Q::bars(1)).map_err(|e| e.0)?, less)
    } else {
        (from, long)
    };
    let few = cut(&song, from, four(long))?;
    let what = format!("bar {} of its hottest scene", from.to_f64() + 1.0);
    unsound(&what, &played(&few, bar)?, 0.03)
}

/// The first songs of every style there is, the first of each to go whole.
fn some_of_every_style() -> Vec<(&'static str, String, u64, bool)> {
    let mut all = Vec::new();
    for genre in GENRES {
        // (A style is whatever its songs say they are.)
        let mut styles: BTreeMap<String, usize> = BTreeMap::new();
        for n in 95_000..95_200 {
            let said = style(genre, n).unwrap_or_else(|| panic!("{genre} {n} says no style"));
            let have = styles.entry(said.clone()).or_default();
            if *have < EACH {
                *have += 1;
                all.push((genre, said, n, *have == 1));
            }
        }
    }
    all
}

/// How many tests they are dealt out to, one song at a time: together too
/// long for one.
const PARTS: usize = 8;

fn part(k: usize) {
    let all = some_of_every_style();
    let mine: Vec<_> = all.iter().skip(k).step_by(PARTS).collect();
    assert!(!mine.is_empty());
    let wrong: Vec<String> = (mine.iter())
        .filter_map(|(genre, style, n, whole)| {
            let went = page(genre, *n).and_then(|p| goes_all_the_way(&p, *whole));
            went.err().map(|why| format!("{genre} {style} {n}: {why}"))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} songs:\n{}",
        wrong.len(),
        mine.len(),
        wrong.join("\n")
    );
}

macro_rules! every_style_goes_all_the_way_to_the_engine {
    ($($name:ident $k:literal;)*) => {
        $(#[test] fn $name() { part($k); })*

        #[test]
        fn no_part_of_them_is_left_out() {
            let asked = [$($k),*];
            assert!(asked.into_iter().eq(0..PARTS), "{asked:?} of {PARTS}");
        }
    };
}

every_style_goes_all_the_way_to_the_engine! {
    every_style_1 0; every_style_2 1; every_style_3 2; every_style_4 3;
    every_style_5 4; every_style_6 5; every_style_7 6; every_style_8 7;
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
    // A hall the engine has not is refused on the page already.
    let large = score("t", &page("2.4 2.2", band), shelf).err();
    assert!(large.is_some_and(|f| f.to_string().contains("0.1 to 2 times")));
    // (And if it came past the page, its score is made without a word: only
    // the engine says no.)
    let (mut large, _) = told("t", &page("2.4 2", band), shelf, false).unwrap();
    large.hall.1 = 2.2;
    let large = play::score(&large).unwrap().0;
    let why = played(&large, 1.0).unwrap_err();
    assert!(why.contains("SIZE"), "{why}");
    for whole in [true, false] {
        assert_eq!(goes_all_the_way(&page("2.4 2", band), whole), Ok(()));
        // And a hottest scene in which nobody plays.
        let empty = page("2.4 1", "(lead (rest 32))");
        let why = goes_all_the_way(&empty, whole).unwrap_err();
        assert!(why.contains("silent"), "{why}");
    }
    assert!(unsound("x", &[0.1, f32::NAN], 0.0).is_err());
    assert!(unsound("x", &[0.1, 1.5], 0.0).is_err());
}

#[test]
fn a_song_in_seven_eighths_is_cut_where_it_can_be() {
    let page =
        "(song t (bpm 120) (meter 7/8) (key d minor) (players (lead cello) (drums tight-kit))
(section 8 open 0.4 (lead (loop (tune (1 7/2)))) (drums (loop (grid (kick \"X-------------\")))))
(section 8 full 0.9 (lead (loop (tune (5 7/2)))) (drums (loop (grid (kick \"X-------------\"))))))";
    let (song, _) = told("t", page, shelf, false).unwrap();
    assert_eq!(song.music.len.0, Q::bars(14));
    let few = cut(&song, Q::ZERO, Q::ratio::<7, 2>()).unwrap();
    assert_eq!(few.chart.end, Q::bars(4));
    for whole in [true, false] {
        assert_eq!(goes_all_the_way(page, whole), Ok(()));
    }
}

#[test]
fn a_line_that_goes_wrong_in_the_middle_of_a_song_is_caught() {
    let page = "(song t (bpm 120) (key d minor) (players (lead cello) (deck tape-deck))
(section 16 full 0.8 (lead (loop (tune (1 2) (3 2))))
 (deck (reel 120 0.2 (lead (loop (tune (5 4))))))))";
    let (sound, _) = score("t", page, shelf).unwrap();
    assert!(lower_unrecorded(&sound).is_ok());
    assert_eq!(off_the_fader(&levels(&sound)), Ok(()));
    // A knot in the ninth bar. The builder and the fader agree how far it goes.
    let ridden = |to: f32| {
        let mut line = Line::new();
        for (bar, v) in [(0, 0.0), (8, to), (9, 0.0)] {
            line.to(Q::bars(bar), v).unwrap();
        }
        let mut s = sound.clone();
        s.chart.desk.level = line;
        s
    };
    for (to, good) in [(24.0, true), (-96.0, true), (24.5, false), (-96.5, false)] {
        let s = ridden(to);
        assert_eq!(lower_unrecorded(&s).is_ok(), good, "{to}");
        assert_eq!(off_the_fader(&levels(&s)).is_ok(), good, "{to}");
    }
    let why = off_the_fader(&levels(&ridden(40.0))).unwrap_err();
    assert_eq!(why, "the desk rides to 40 dB in bar 9");
}

/// A song built before its reels are recorded, and recorded then in the order it
/// needs them, is to the bit the song built on finished ones: its first half minute,
/// of the taped songs of several kinds, a copy of a tape among them. And played
/// while they are recorded, held back where they are not there yet, it is still.
/// (The fault: played without waiting for anything.)
#[test]
fn a_song_built_ahead_of_its_tapes_is_the_same_song() {
    let config = Config {
        rate: RATE,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let blocks = 30 * RATE as usize / synth::song::Q;
    let songs = [
        ("breakcore", 1),
        ("breakcore", 5),
        ("breakcore", 4),
        ("trap", 1),
    ];
    let (mut taped, mut waited, mut hurt) = (0, 0, 0);
    for (genre, n) in songs {
        let score = crate::vau::piece(genre, n).unwrap().score;
        let mut finished = Tapes::default().prepare(&score);
        assert!(finished.record_while(|| true).unwrap());
        let song = finished.lower(&score, None, &mut Tapes::default()).unwrap();
        let play = |song: &synth::song::Song, before: &mut dyn FnMut(u64)| {
            let (mut host, mut engine) = Host::new(&config).unwrap();
            host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
            let mut out: Vec<u32> = Vec::new();
            for k in 0..blocks {
                before((k * synth::song::Q) as u64);
                let block = engine.step();
                let sides = [block.first(), block.get(1)];
                out.extend(
                    sides
                        .iter()
                        .flatten()
                        .flat_map(|x| x.iter().map(|x| x.to_bits())),
                );
            }
            out
        };
        let want = play(&song, &mut |_| {});

        for waits in [true, false] {
            let mut ahead = Tapes::default().prepare(&score);
            let (song, mut needs) = ahead.lower_ahead(&score, None).unwrap();
            if needs.each().is_empty() {
                continue;
            }
            let own: Vec<_> = needs.each().iter().map(|n| n.reel.clone()).collect();
            let got = play(&song, &mut |at| {
                // (As a page does it: a slice now and then, and what is missing
                // before it goes on.)
                if waits {
                    let _ = ahead.advance().unwrap();
                    while needs
                        .until()
                        .is_some_and(|u| u < at + synth::song::Q as u64)
                    {
                        waited += 1;
                        let _ = ahead.advance().unwrap();
                    }
                }
            });
            let missed: u64 = own.iter().map(|r| r.missed()).sum();
            if waits {
                taped += 1;
                assert_eq!(missed, 0, "{genre} {n}");
                assert!(got == want, "{genre} {n} is another song");
            } else {
                hurt += usize::from(missed > 0 && got != want);
            }
        }
    }
    println!("{taped} songs on tape, waited {waited} times, {hurt} hurt by not waiting");
    assert!(taped >= 3 && waited > 0 && hurt == taped);
}

/// Whether a song on tape can begin is a matter of the pace its takes are recorded at,
/// and whether it can go on of where it is: at no pace not before all is there, at a
/// great one with next to nothing; and one far into it with nothing done cannot.
#[test]
fn a_taped_song_begins_when_its_takes_will_keep_ahead_of_it() {
    let score = crate::vau::piece("breakcore", 1).unwrap().score;
    let mut takes = Tapes::default().prepare(&score);
    takes.lower_ahead(&score, None).unwrap();
    assert!(!takes.enough(0.0, 0.0) && !takes.enough(1e12, 1e6));
    let (mut slow, mut quick) = (0.0, None);
    while !takes.advance().unwrap() {
        if quick.is_none() && takes.enough(1e9, 0.0) {
            quick = Some(takes.work());
        }
        assert!(!takes.enough(0.0, 0.0) || takes.work() > slow);
        slow = takes.work();
    }
    assert!(takes.enough(0.0, 0.0) && takes.enough(0.0, 1e6));
    assert!(quick.is_some_and(|q| q < 0.5 * takes.work()), "{quick:?}");
}
