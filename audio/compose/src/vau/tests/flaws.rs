//! What a listener hears as a fault, whatever the song: something out of its
//! key, a tape that clicks or sounds the stroke after its cut, a drop under its
//! build, and a hall that comes back after the last blow. Every mark is what
//! the songs of 27 December do, with a little room.

use super::super::books::{WORLDS, shelf};
use super::super::music::{Event, What};
use super::super::play::{self, Song};
use super::super::{Piece, piece, song, style, styled};
use super::every_style::styles;
use crate::pattern::lower::RATE;
use crate::pattern::measure::{frame, loudness, render};
use crate::pattern::score::{Role, Score};
use crate::pattern::time::Q;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn made(genre: &str, style: &str, n: u64) -> (Piece, Song) {
    let p = styled(genre, style, n).unwrap_or_else(|e| panic!("{e}"));
    let s = song("page", &p.page, shelf).unwrap_or_else(|e| panic!("{style} {n}: {e}"));
    (p, s)
}

fn frames(ms: f64) -> usize {
    (ms * f64::from(RATE) / 1000.0) as usize
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn loudest(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |most, v| most.max(v.abs()))
}

// ---- The key ----

/// The notes of a song that are not in its key; but the fifth over a note that
/// is, struck with it by the same player (`fifths`), is that note's own.
fn out_of_key(s: &Song) -> Vec<String> {
    let class = |pitch: f32| 1 << (pitch.round() as i32).rem_euclid(12);
    let inside = |pitch: f32| s.mode.pitch_classes(s.key) & class(pitch) != 0;
    let notes = || {
        s.music.events.iter().filter_map(|e| match e.what {
            What::Note { pitch, .. } => Some((e.part.as_ref()?, e.at, pitch)),
            _ => None,
        })
    };
    let under = |(who, at, pitch): (&Rc<str>, Q, f32)| {
        inside(pitch - 7.0) && notes().any(|n| n == (who, at, pitch - 7.0))
    };
    notes()
        .filter(|n| !inside(n.2) && !under(*n))
        .map(|(who, at, pitch)| format!("{who} plays {pitch} at bar {:.2}", at.to_f64()))
        .collect()
}

#[test]
fn every_world_plays_in_its_key() {
    let mut wrong = Vec::new();
    for (world, _) in WORLDS {
        for n in 0..10 {
            let all = out_of_key(&made("breakcore", world, n).1);
            wrong.extend(all.first().map(|w| format!("{world} {n}: {w}")));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Planted: one note beside its key.
    let (_, mut s) = made("breakcore", "melodic", 0);
    let beside = (0..12).find(|c| s.mode.pitch_classes(s.key) & (1 << c) == 0);
    let mut notes = s.music.events.iter_mut().filter_map(|e| match &mut e.what {
        What::Note { pitch, .. } if e.part.is_some() => Some(pitch),
        _ => None,
    });
    *notes.next_back().unwrap() = 60.0 + beside.unwrap() as f32;
    assert_eq!(out_of_key(&s).len(), 1);
}

// ---- The tape ----

/// A bar of a deck, cut from a reel that swings so and has this on it.
fn deck(swing: &str, reel: &str, cut: &str) -> Vec<f32> {
    let text = format!(
        "(phrase r (reel 150 {swing} (grid {reel})))
(song t (bpm 170) (key d minor) (players (drums tight-kit (tape 150 0.2))) (section 1 full (drums {cut})))"
    );
    let s = song("t", &text, shelf).unwrap_or_else(|e| panic!("{cut}: {e}"));
    let mut score = play::score(&s).unwrap().0;
    let m = &mut score.chart.desk.master;
    (m.ratio, m.makeup_db, m.drive, m.ceiling_db) = (1.0, -12.0, 0.0, 0.0);
    render(&score, 0.0).unwrap()
}

/// A slice of tape is that slice: of one with nothing on it nothing is heard,
/// though a snare is struck on the next, straight or early, however it is cut.
/// (At its own pitch: a tape sped up goes over more of itself.)
#[test]
fn a_cut_does_not_sound_the_stroke_after_it() {
    let mut wrong = Vec::new();
    for swing in ["0", "0.3", "0.6"] {
        for (k, before) in [(2, 'b'), (4, 'd'), (5, 'e')] {
            let reel = format!("(snare \"{}X{}\")", "-".repeat(k), "-".repeat(15 - k));
            let heard = |cut: &str| db(loudest(&deck(swing, &reel, cut)));
            let of = |long: &str| format!("(take {long} (skip {}/16 r))", k - 1);
            let stroke = heard(&format!("(loop (take 1/16 (skip {k}/16 r)))"));
            for cut in [
                format!("(chop r \"{before}-a--{before}a-p{before}p-----\")"),
                format!("(loop {})", of("1/16")),
                format!("(loop (roll 4 1 0 {}))", of("1/16")),
                format!("(loop (again 1/16 {}))", of("1/8")),
            ] {
                let left = heard(&cut) - stroke;
                if left > -50.0 {
                    wrong.push(format!("{cut} swung {swing}: {left:.0} dB"));
                }
            }
            // Planted: cut a sixty-fourth too late.
            let late = heard(&format!("(loop {})", of("5/64"))) - stroke;
            assert!(late > -6.0, "{late:.0} dB");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The sharpest corner of a wave (dB) by a place, and in what went before it.
fn corners(x: &[f32], at: usize) -> [f32; 2] {
    let bend = |i: usize| (x[i + 1] - 2.0 * x[i] + x[i - 1]).abs();
    let most = |a: usize, b: usize| db((a..b).map(bend).fold(0.0, f32::max));
    [
        most(at - frames(10.0), at + frames(3.0)),
        most(at - frames(40.0), at - frames(12.0)),
    ]
}

/// What still rings where the tape is cut is let go of, not torn off.
#[test]
fn a_cut_does_not_click() {
    for swing in ["0", "0.2", "0.3"] {
        for cut in ["a---------------", "ap--ap--ap--ap--"] {
            let kick = "(kick \"X---------------\")";
            let audio = deck(swing, kick, &format!("(chop r \"{cut}\")"));
            let mut x: Vec<f32> = audio.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
            let at = frame(1.0 / 16.0, 170.0, RATE as f32);
            let [by_it, before] = corners(&x, at);
            assert!(by_it < before + 3.0, "{cut} {swing}: {by_it} {before}");
            // Planted: torn off just before.
            x[at - frames(8.0)..at + frames(20.0)].fill(0.0);
            let [by_it, before] = corners(&x, at);
            assert!(by_it > before + 6.0, "{cut} {swing}: {by_it} {before}");
        }
    }
}

// ---- The drop ----

/// The first drop that comes straight out of a rise: from when its rise is, when
/// it comes, and until when it lasts.
fn first_drop(s: &Score) -> Option<(f64, f64, f64)> {
    let mut all = s.chart.sections.windows(2);
    let w = all.find(|w| w[0].role == Role::Lift && w[1].role == Role::Hard)?;
    let (rise, drop) = (w[0].span, w[1].span);
    Some((
        rise.from().to_f64(),
        drop.from().to_f64(),
        drop.to().to_f64(),
    ))
}

/// How far (dB) its first four bars stand over the last four of its rise, and
/// over the loudest half bar of those.
fn stands_over(score: &Score) -> [f32; 2] {
    let (rise, at, end) = first_drop(score).unwrap();
    let mut score = score.clone();
    score.chart.end = score.chart.end.min(Q::bars(at.ceil() as i64 + 4));
    let audio = render(&score, 0.0).unwrap();
    let of = |from: f64, to: f64| {
        let bars = (from.max(rise), to.min(end));
        loudness(&audio, RATE as f32, score.chart.bpm.get(), bars)
    };
    let half = |k: i32| of(at - 0.5 * f64::from(k + 1), at - 0.5 * f64::from(k));
    let drop = of(at, at + 4.0);
    [
        drop - of(at - 4.0, at),
        drop - (0..8).map(half).fold(f32::MIN, f32::max),
    ]
}

/// (Measured: 2.2 dB over its rise at the least, in dark, and 0.5 over the loudest
/// half bar of it; 18 at the most, in trap.)
fn is_a_drop([over_all, over_most]: [f32; 2]) -> bool {
    over_all > 1.5 && over_most > 0.0
}

/// In so many styles of a genre, or more, somebody drops out of a rise; and
/// where one does, of six songs the one that does it soonest is louder then.
fn drops(genre: &str, least: usize) {
    let (mut asked, mut wrong) = (0, Vec::new());
    for style in styles(genre) {
        let songs = (0..6).filter_map(|n| {
            let score = styled(genre, style, n).unwrap().score;
            Some((first_drop(&score)?.1, n, score))
        });
        let Some((_, n, score)) = songs.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            continue;
        };
        asked += 1;
        let over = stands_over(&score);
        if !is_a_drop(over) {
            wrong.push(format!("{style} {n}: {over:.1?}"));
        }
    }
    assert!(wrong.is_empty(), "{genre}: {wrong:#?}");
    assert!(asked >= least, "{genre}: {asked} styles");
}

#[test]
fn a_breakcore_drop_is_heard_over_its_rise() {
    drops("breakcore", 7);
}

#[test]
fn a_dubstep_drop_is_heard_over_its_rise() {
    drops("dubstep", 5);
}

#[test]
fn a_trap_drop_is_heard_over_its_rise() {
    drops("trap", 5);
}

#[test]
fn a_slow_drop_is_heard_over_its_rise() {
    drops("thall", 1);
    drops("black metal", 1);
    drops("baroque", 2);
}

#[test]
fn a_rise_louder_than_its_drop_is_caught() {
    let (p, s) = made("breakcore", "lolicore", 3);
    let rises: Vec<bool> = (p.score.chart.sections.iter())
        .map(|x| x.role == Role::Lift)
        .collect();
    let loud = |leans: Vec<play::Lean>| -> Vec<play::Lean> {
        (leans.into_iter().zip(&rises))
            .map(|(l, rise)| {
                let up = if *rise { 12.0 } else { 0.0 };
                let level = (l.level.0 + up, l.level.1 + up);
                play::Lean { level, ..l }
            })
            .collect()
    };
    let score = play::scored(&s, &loud).unwrap().0;
    let over = stands_over(&score);
    assert!(!is_a_drop(over), "{over:?}");
}

// ---- The end ----

/// Whether a page says that its song ends on a blow: its last scene is hot.
fn says_a_blow(p: &Piece) -> bool {
    super::scenes(&p.page).last().is_some_and(|s| s.heat >= 0.6)
}

/// Where a song that ends hot has its last blow, struck by three at the least and
/// with half a bar after it; and where the last of what it struck is let go of.
fn last_blow(p: &Piece, s: &Song) -> Option<(f64, f64)> {
    let end = p.score.chart.end.to_f64();
    let blow = p.beats.last()?.at;
    let who: BTreeSet<&str> = (p.beats.iter().filter(|b| b.at > blow - 0.05))
        .map(|b| b.who.as_str())
        .collect();
    let held = |e: &&Event| e.part.is_some() && matches!(e.what, What::Note { .. } | What::Read(_));
    let off = (s.music.events.iter().filter(held))
        .map(|e| e.at.to_f64() + e.len.to_f64())
        .fold(blow, f64::max);
    (who.len() >= 3 && end - blow > 0.45).then_some((blow, off))
}

/// The song from its last eight bars' scene on, and from when that is; or all of
/// it, where a hand of theirs reaches over that line.
fn ending(s: &Song, end: Q) -> (Score, f64) {
    let from = (s.music.events.iter().rev())
        .filter(|e| matches!(e.what, What::Section { .. }))
        .map(|e| e.at)
        .find(|at| end.to_f64() - at.to_f64() > 7.9)
        .unwrap_or(Q::ZERO);
    let mut last = s.clone();
    last.music = s.music.slice(from, end).unwrap();
    match play::score(&last) {
        Ok((score, _)) => (score, from.to_f64()),
        Err(_) => (play::score(s).unwrap().0, 0.0),
    }
}

/// What is wrong with how tenths of a second go after a blow: they get louder
/// again (by seven at the most, a bell in a hall), or are still there after three
/// and a half seconds. `top` is the song's loudest.
fn comes_back(after: &[f32], top: f32) -> Option<String> {
    let mut least = f32::MAX;
    for (k, v) in after.iter().map(|v| v - top).enumerate() {
        if v > -60.0 && v - least > 10.0 {
            return Some(format!("{:.0} dB back after {k} tenths", v - least));
        }
        if k >= 35 && v > -40.0 {
            return Some(format!("{v:.0} dB still there after {k} tenths"));
        }
        least = least.min(v);
    }
    None
}

/// Asks every style of a genre whose pages say that a song ends on a blow; and each
/// song that says so has one.
fn ends_dead(genre: &str) {
    let (mut asked, mut wrong) = (0, Vec::new());
    for style in styles(genre) {
        let songs = (0..10).map(|n| (n, made(genre, style, n)));
        let (mut dead, mut unheard) = (None, Vec::new());
        for (n, (p, s)) in songs.filter(|(_, (p, _))| says_a_blow(p)) {
            match last_blow(&p, &s) {
                Some(at) => dead = dead.or(Some((n, at, p, s))),
                None => unheard.push(n),
            }
        }
        if !unheard.is_empty() {
            wrong.push(format!("{style} {unheard:?}: said, and no blow is heard"));
        }
        let Some((n, (blow, off), mut p, s)) = dead else {
            continue;
        };
        asked += 1;
        let (score, from) = ending(&s, p.score.chart.end);
        let audio = render(&score, 4.5).unwrap();
        let bpm = score.chart.bpm.get();
        let at = |bar: f64| frame(bar - from, bpm, RATE as f32) / frames(100.0);
        let mut tenths: Vec<f32> = (audio.chunks(2 * frames(100.0)))
            .map(|x| db((x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()))
            .collect();
        let top = tenths.iter().copied().fold(f32::MIN, f32::max);
        let (blow, off) = (at(blow), at(off) + 1);
        if let Some(why) = comes_back(&tenths[off..], top) {
            wrong.push(format!("{style} {n}: {why}"));
        }
        // Planted: the hall opened again a second later; and one never shut.
        let sound = tenths[blow] - 20.0;
        let shut = std::mem::replace(&mut tenths[off + 25], sound);
        assert!(comes_back(&tenths[off..], top).is_some(), "{style} {n}");
        tenths[off + 25] = shut;
        tenths[off..].fill(top - 30.0);
        assert!(comes_back(&tenths[off..], top).is_some(), "{style} {n}");
        // And one whose blow is struck by nobody but the first of them.
        let last = p.beats.last().unwrap().clone();
        p.beats
            .retain(|b| b.at <= last.at - 0.05 || b.who == last.who);
        assert!(
            says_a_blow(&p) && last_blow(&p, &s).is_none(),
            "{style} {n}"
        );
    }
    assert!(wrong.is_empty(), "{genre}: {wrong:#?}");
    assert!(asked > 0, "{genre}: no page says that it ends on a blow");
}

#[test]
fn nothing_comes_back_after_the_last_blow_of_breakcore() {
    ends_dead("breakcore");
}

#[test]
fn nothing_comes_back_after_the_last_blow() {
    ends_dead("dubstep");
    ends_dead("trap");
    ends_dead("black metal");
}

// ---- Holes ----

/// The longest run of 100 ms steps more than `UNDER` dB below a scene's median
/// (its tail included), if it lasts at least `hold` steps.
fn hole_in(tenths: &[f32], hold: usize) -> Option<(usize, usize, f32, f32)> {
    const UNDER: f32 = 15.0;
    if tenths.len() < hold {
        return None;
    }
    let mut sorted = tenths.to_vec();
    sorted.sort_by(f32::total_cmp);
    let med = sorted[sorted.len() / 2];
    let floor = med - UNDER;
    let (mut best, mut at, mut run, mut worst, mut start) = (0, 0, 0, 0.0f32, 0);
    for (i, &x) in tenths.iter().enumerate() {
        if x < floor {
            if run == 0 {
                start = i;
                worst = x;
            }
            run += 1;
            worst = worst.min(x);
            if run > best {
                best = run;
                at = start;
            }
        } else {
            run = 0;
        }
    }
    (best >= hold).then_some((at, best, worst, med))
}

/// No scene of the living styles in `part` of `parts` (before its close, tail
/// included) drops more than 15 dB below its own median for 600 ms (800 ms in
/// a solo opening).
fn living_scene_holes(part: usize, parts: usize) {
    // Planted: a 600 ms hole in the middle and at the very tail are caught; a 400 ms breath passes.
    let mut flat = vec![-12.0f32; 40];
    flat[15..21].fill(-30.0);
    assert!(hole_in(&flat, 6).is_some(), "middle hole missed");
    let mut tail = vec![-12.0f32; 40];
    tail[34..40].fill(-30.0);
    assert!(hole_in(&tail, 6).is_some(), "tail hole missed");
    let mut breath = vec![-12.0f32; 40];
    breath[15..19].fill(-30.0);
    assert!(hole_in(&breath, 6).is_none(), "short breath flagged");

    // Gather three songs of each of living's eight kinds (which live in one book, not STYLES).
    let mut kinds: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for n in 0..300 {
        let kind = style("living", n).unwrap();
        let entry = kinds.entry(kind).or_default();
        if entry.len() < 3 {
            entry.push(n);
        }
        if kinds.len() >= 8 && kinds.values().all(|v| v.len() >= 3) {
            break;
        }
    }
    assert!(
        kinds.len() >= 8 && kinds.values().all(|v| v.len() == 3),
        "living kinds: {kinds:?}"
    );
    let mine: Vec<(String, Vec<u64>)> = kinds
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % parts == part)
        .map(|(_, pair)| pair)
        .collect();
    assert!(!mine.is_empty());

    let step = 2 * frames(100.0);
    let all: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = mine
            .into_iter()
            .map(|(kind, seeds)| {
                scope.spawn(move || {
                    let mut wrong = Vec::new();
                    for n in seeds {
                        let p = piece("living", n).unwrap_or_else(|e| panic!("{kind} {n}: {e}"));
                        let audio = render(&p.score, 0.0).unwrap();
                        let bpm = p.score.chart.bpm.get();
                        for sec in &p.score.chart.sections {
                            let hold = match sec.role {
                                Role::Close | Role::Gap => continue,
                                Role::Open => 8,
                                Role::Quiet | Role::Lift | Role::Hard => 6,
                            };
                            let a = 2 * frame(sec.span.from().to_f64(), bpm, RATE as f32);
                            let b = (2 * frame(sec.span.to().to_f64(), bpm, RATE as f32))
                                .min(audio.len());
                            if b <= a {
                                continue;
                            }
                            let tenths: Vec<f32> = audio[a..b]
                                .chunks_exact(step)
                                .map(|x| {
                                    db((x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32)
                                        .sqrt())
                                })
                                .collect();
                            if let Some((at, len, worst, med)) = hole_in(&tenths, hold) {
                                wrong.push(format!(
                                    "{kind} {n} {} ({:.0}..{:.0}): {} ms at +{:.1} s ({worst:.1} vs med {med:.1} dB)",
                                    sec.name,
                                    sec.span.from().to_f64(),
                                    sec.span.to().to_f64(),
                                    len * 100,
                                    at as f32 * 0.1,
                                ));
                            }
                        }
                    }
                    wrong
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    assert!(all.is_empty(), "living scene holes:\n{}", all.join("\n"));
}

#[test]
fn no_living_scene_drops_into_a_hole_a() {
    living_scene_holes(0, 4);
}

#[test]
fn no_living_scene_drops_into_a_hole_b() {
    living_scene_holes(1, 4);
}

#[test]
fn no_living_scene_drops_into_a_hole_c() {
    living_scene_holes(2, 4);
}

#[test]
fn no_living_scene_drops_into_a_hole_d() {
    living_scene_holes(3, 4);
}
