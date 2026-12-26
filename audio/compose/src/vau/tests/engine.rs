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
    let tapes = Tapes::default();
    let mut takes = tapes
        .prepare(score)
        .map_err(|e| format!("its takes: {e}"))?;
    let done = takes.record_while(|| true);
    if !done.map_err(|e| format!("its takes: {e}"))? {
        return Err("its takes were not recorded".into());
    }
    let lowered = takes.lower(score, None);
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
            Part::Kit(_) => continue,
        };
        // (Its swells, its pump and its tether are one ride by now.)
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

/// What an engine plays of the first `seconds` of a score whose takes are
/// recorded while it plays, `pace` seconds a recorded frame: begun as soon as
/// they are said to be in time, or at once. And whether a take was read before
/// it was there.
fn while_recorded(score: &Score, seconds: f64, pace: f64, at_once: bool) -> (Vec<f32>, bool) {
    use crate::pattern::lower::Recordings;
    let mut takes = Tapes::default().prepare(score).unwrap();
    // Seconds of recording it takes to have the next one.
    let next = |takes: &Recordings| {
        let first = takes.missing().first().map(|m| m.0 as f64 * pace);
        first.unwrap_or(f64::INFINITY)
    };
    let record = |takes: &mut Recordings| {
        let left = takes.missing().len();
        while takes.missing().len() == left {
            takes.advance().unwrap();
        }
    };
    while !at_once && !takes.starts_at(pace) {
        record(&mut takes);
    }
    let (song, _) = takes.lower(score, None).unwrap();
    let config = Config {
        rate: RATE,
        channels: 2,
        plans: 16,
        garbage: 4096,
        live: 0,
        ..Config::default()
    };
    let (mut host, engine) = Host::new(&config).unwrap();
    host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut render = Render::new(engine);
    let (mut out, mut there) = (Vec::new(), next(&takes));
    let mut block = vec![0.0; 2 * 1024];
    let blocks = (seconds * f64::from(RATE) / 1024.0) as usize;
    for k in 0..blocks {
        while (k * 1024) as f64 / f64::from(RATE) >= there {
            record(&mut takes);
            there += next(&takes);
        }
        render.pull(&mut block, 2);
        out.extend_from_slice(&block);
    }
    (out, takes.missed())
}

/// A song that begins before all its takes are recorded sounds as it does
/// recorded whole, on a slow recorder too: that one only begins later. Begun
/// at once on the same slow one it reads a take that is not there (which shows
/// that this would hear it).
#[test]
fn a_song_may_begin_before_its_tapes_are_done_and_never_lacks_one() {
    let secs = |frames: u64| frames as f64 / f64::from(RATE);
    let slow = 1.0 / 3.0 / f64::from(RATE);
    // (One with a take due at its opening and another later, short ones,
    // whatever its number is.)
    let found = (58_000..58_400).find_map(|n| {
        let score = super::super::piece("breakcore", n).ok()?.score;
        let takes = Tapes::default().prepare(&score).ok()?;
        let missing = takes.missing();
        let (first, last) = (secs(missing.first()?.1), secs(missing.last()?.1));
        let all = secs(missing.iter().map(|t| t.0).sum());
        let fits = first < 2.0 && (15.0..45.0).contains(&last) && all < 60.0;
        (fits && takes.wait(slow) < all / 3.0 - 1.0).then_some((n, score, takes, last))
    });
    let (number, score, takes, last) = found.expect("a song with one take early, one late");
    let waits = [60.0, 10.0, 3.0].map(|x| takes.wait(1.0 / x / f64::from(RATE)));
    println!(
        "breakcore {number}: {:?}, begins after {waits:.1?} s",
        takes.missing()
    );
    assert!(waits.is_sorted(), "a slower recorder begins later");
    assert!(waits[2] > 0.0, "the slow one has to be waited for");

    let (whole, _) = while_recorded(&score, last + 2.0, 0.0, false);
    let (early, missed) = while_recorded(&score, last + 2.0, slow, false);
    assert!(!missed, "a take was read before it was there");
    assert!(early == whole, "begun early it sounds otherwise");
    let (_, missed) = while_recorded(&score, 4.0, slow, true);
    assert!(
        missed,
        "begun at once on a slow recorder, nothing was missed"
    );
}

#[test]
fn early_cost() {
    for genre in ["breakcore", "living", "witch house", "trap"] {
        for n in 95_000..95_024u64 {
            let s = super::super::piece(genre, n).unwrap().score;
            let kind = super::super::style(genre, n).unwrap_or_default();
            let takes = Tapes::default().prepare(&s).unwrap();
            let r = f64::from(RATE);
            let t: Vec<(f64, f64)> = takes.missing().iter().map(|x| (x.0 as f64 / r, x.1 as f64 / r)).collect();
            if t.is_empty() { println!("EARLY {genre} {n} {kind}: no tape"); continue; }
            let total: f64 = t.iter().map(|x| x.0).sum();
            println!("EARLY {genre} {n} {kind}: tape {total:.0} s {} | {}", t.iter().map(|x| format!("{:.0}@{:.0}", x.0, x.1)).collect::<Vec<_>>().join(" "), [8.0, 15.0, 30.0].map(|x| format!("x{x}: {:.1}->{:.1}", total / x, takes.wait(1.0 / x / r))).join(", "));
        }
    }
    panic!("(printed)");
}
