//! The editor's rehearsal of one generated breakcore song, on a bench: the
//! song is written, its break decks are rendered alone, the moves the
//! editor published are read off the score's lane, and each is judged by
//! ear ([`pattern::breakcore::rehearse`]): heard as claimed or not,
//! clicking at its edges, hiding the kick, repeating the move before it;
//! and what a rehearsal would take back, section by section.
//!
//! ```text
//! cargo run --release -p pattern --example rehearse -- SEED [STYLE] [--late] [--clicks] [--diagnose]
//! ```
//!
//! `--late` and `--clicks` plant a fault in what was rendered and judge it
//! again beside the clean reading: the sound a 32nd of a bar late against
//! the moves (what is heard must collapse), and a jump planted at an
//! edge of every third move (what clicks must rise).
//!
//! `--diagnose` reads instead why the track's edits sound as the teacher
//! found them: every part rendered alone, the level each leaves inside a
//! cut, each part's ticks against the plays of its tape and against the
//! take itself, and how fast a play comes in on a deck played as a record
//! and on one fitted in grains.

use pattern::breakcore::rehearse::{self, Decision, Ears, Move, Taste, Verdict};
use pattern::breakcore::{self, BcSettings};
use pattern::draw::{Group, Takes};
use pattern::lane::Gesture;
use pattern::lower::{self, RATE, Seen, Tapes};
use pattern::measure;
use pattern::score::{Edit, Fit, Mark, Part, Score, Tape};
use pattern::settings::{Kind, Settings, Value};
use pattern::teach::{self, Tick};
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Instant;

/// A part rendered alone (mono), through a master that does nothing.
struct Stem {
    name: &'static str,
    mono: Vec<f32>,
}

/// `score` with only the parts `keep` passes, rendered through a master
/// that does nothing: interleaved stereo.
fn alone<G: Group>(score: &Score<G>, keep: &dyn Fn(&str) -> bool) -> Result<Vec<f32>, String> {
    let mut s = score.clone();
    for (name, _, _) in score.parts() {
        if !keep(name) {
            s = s.silenced(name).map_err(|e| e.to_string())?;
        }
    }
    s.chart.desk.master = dsp::MasterSettings {
        shelf_db: 0.0,
        ratio: 1.0,
        makeup_db: 0.0,
        drive: 0.0,
        ceiling_db: -0.1,
        ..s.chart.desk.master
    };
    measure::render(&s, 2.0).map_err(|e| e.to_string())
}

/// Whether a part plays anything at all.
fn plays(part: &Part) -> bool {
    match part {
        Part::Tape { tape, .. } => !tape.phrases.is_empty() && !tape.take.players.is_empty(),
        _ => true,
    }
}

/// One play of a tape as it is written: where it starts and ends (frames
/// of the song), what is done to it, the slice of the take's grid it reads
/// from and what was struck there, and where it is struck again.
struct Start {
    frame: usize,
    end: usize,
    what: String,
    label: Option<Mark>,
    /// The slice of the take's grid it reads from, and how many it holds.
    slice: Option<usize>,
    steps: u32,
    /// The frames of its strokes after the first.
    again: Vec<usize>,
}

/// What is done to a play, in words: `plain` for one as the chop has it.
fn edited(edits: &[Edit], steps: u32) -> String {
    let mut names: Vec<&str> = (edits.iter())
        .filter_map(|e| match e {
            Edit::Reverse => Some("reverse"),
            Edit::Pitch(_) => Some("pitch"),
            Edit::Strike { .. } => Some("strike"),
            Edit::Brake(_) => Some("brake"),
            Edit::Gate { .. } => Some("gate"),
            Edit::Rest => Some("rest"),
            Edit::Smear => Some("smear"),
            Edit::Velocity(_) => None,
        })
        .collect();
    names.dedup();
    if steps > 1 {
        names.push("held");
    }
    if names.is_empty() {
        "plain".to_string()
    } else {
        names.join("+")
    }
}

/// Every play of `tape` that sounds, in the order they start.
fn starts(tape: &Tape, seen: Option<&Seen>, bpm: f64, rate: f32) -> Vec<Start> {
    let at = |bar: f64| measure::frame(bar, bpm, rate);
    let mut out = Vec::new();
    for c in &tape.phrases {
        let (from, step) = (c.at.to_f64(), c.step.to_f64());
        let mut k = 0u32;
        while (k as usize) < c.ground.len() {
            let here: Vec<&pattern::score::Play> =
                c.plays.iter().filter(|p| p.step == k).collect();
            let steps = here.iter().map(|p| p.steps).max().unwrap_or(1).max(1);
            let edits: Vec<Edit> = here.iter().flat_map(|p| p.edits.iter().copied()).collect();
            let silent = edits.iter().any(|e| match e {
                Edit::Rest => true,
                Edit::Velocity(v) => *v <= 0.0,
                _ => false,
            });
            if !silent {
                let a = at(from + step * f64::from(k));
                let b = at(from + step * f64::from(k + steps));
                let slice = c.ground.get(k as usize).copied();
                let label = slice
                    .and_then(|i| seen.and_then(|s| s.slices.get(i)))
                    .and_then(|s| s.2);
                let again = (edits.iter())
                    .find_map(|e| match e {
                        Edit::Strike { n, ratio, .. } => Some((*n, *ratio)),
                        _ => None,
                    })
                    .map(|(n, ratio)| teach::stroke_starts(n, ratio, b.saturating_sub(a)))
                    .unwrap_or_default();
                out.push(Start {
                    frame: a,
                    end: b,
                    what: edited(&edits, steps),
                    label,
                    slice,
                    steps,
                    again: again.iter().skip(1).map(|s| a + s).collect(),
                });
            }
            k += steps;
        }
    }
    out.sort_by_key(|s| s.frame);
    out
}

fn drum(label: Option<Mark>) -> String {
    label.map_or("nothing".to_string(), |m| format!("{m:?}"))
}

/// Which stretch of milliseconds after a play's start `ms` is in.
fn bucket(ms: f64) -> &'static str {
    if ms < 0.3 {
        "a under 0.3 ms"
    } else if ms < 0.6 {
        "b 0.3 to 0.6 ms"
    } else if ms < 1.2 {
        "c 0.6 to 1.2 ms"
    } else if ms < 3.0 {
        "d 1.2 to 3 ms"
    } else {
        "e later"
    }
}

fn count<K: Ord>(map: &mut BTreeMap<K, usize>, key: K) {
    *map.entry(key).or_default() += 1;
}

fn middle(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        teach::quantile(v, 0.5)
    }
}

/// How many milliseconds after sample `at` of `x` its loudness (a
/// millisecond at a time, a quarter apart) first comes within 6 dB of the
/// most it reaches in the 30 ms after `at`; none where nothing sounds
/// there (the most under -50 dB).
fn comes_in(x: &[f32], rate: f32, at: usize) -> Option<f64> {
    let ms = |t: f32| ((t * rate / 1000.0) as usize).max(1);
    let (wide, hop) = (ms(1.0), ms(0.25));
    let levels: Vec<f64> = (0..120)
        .map(|k| teach::level(x, at + k * hop, at + k * hop + wide))
        .collect();
    let most = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if most < -50.0 {
        return None;
    }
    let first = levels.iter().position(|l| *l >= most - 6.0)?;
    Some(first as f64 * 0.25)
}

/// The rises and the times to come in of `x` at the frames `at`.
fn attacks(x: &[f32], rate: f32, at: &[usize]) -> (Vec<f64>, Vec<f64>) {
    let rises: Vec<f64> = at.iter().map(|f| teach::rise(x, rate, *f)).collect();
    let ins: Vec<f64> = at.iter().filter_map(|f| comes_in(x, rate, *f)).collect();
    (rises, ins)
}

fn say_attacks(what: &str, x: &[f32], rate: f32, at: &[usize]) {
    let (rises, ins) = attacks(x, rate, at);
    let landed = rises.iter().filter(|r| **r >= teach::STROKE_RISE).count();
    println!(
        "    {what}: {} of them; the level rises {:.1} dB at the frame (median), {} of {} \
         by 6 dB or more; it comes within 6 dB of its most after {:.2} ms (median; a \
         quarter of them after {:.2}, three quarters after {:.2})",
        at.len(),
        middle(&rises),
        landed,
        rises.len(),
        middle(&ins),
        teach::quantile(&ins, 0.25),
        teach::quantile(&ins, 0.75),
    );
}

/// Why the edits sound as the teacher found them, read from every part of
/// `score` alone.
fn diagnose<G: Group>(score: &Score<G>) -> Result<(), String> {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let bar = 240.0 / bpm * f64::from(rate);
    let at = |b: f64| measure::frame(b, bpm, rate);
    let mix = teach::mono(&measure::render(score, 2.0).map_err(|e| e.to_string())?);
    let (_, seen) = lower::lower_seen(score, &[], false, None, &mut Tapes::default())
        .map_err(|e| e.to_string())?;
    let mut stems = Vec::new();
    for (name, _, part) in score.parts() {
        if plays(part) {
            stems.push(Stem {
                name,
                mono: teach::mono(&alone(score, &|n| n == *name)?),
            });
        }
    }
    let mut sum = vec![0.0f32; mix.len()];
    for s in &stems {
        for (x, y) in sum.iter_mut().zip(&s.mono) {
            *x += y;
        }
    }
    let section = |f: usize| {
        (score.chart.sections.iter())
            .find(|s| (at(s.span.from().to_f64())..at(s.span.to().to_f64())).contains(&f))
            .map_or("past the end", |s| s.name)
    };

    // 1 What each part leaves inside a cut.
    println!(
        "A CUTS (the level past a cut's first 64th of a bar, dB: the mix as mastered, the \
         parts' sum through a master that does nothing, and each part alone)"
    );
    let mut left: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for c in score.moves().iter().filter(|c| c.what == Gesture::Cut) {
        let (from, to) = (c.span.from().to_f64(), c.span.to().to_f64());
        let (a, b) = (at(from), at(to));
        let past = at(from + 1.0 / 64.0).min(b);
        let mut parts: Vec<(&str, f64)> = (stems.iter())
            .map(|s| (s.name, teach::level(&s.mono, past, b)))
            .collect();
        for (name, l) in &parts {
            left.entry(*name).or_default().push(*l);
        }
        parts.sort_by(|x, y| y.1.total_cmp(&x.1));
        let loudest: Vec<String> = (parts.iter().take(3))
            .map(|(n, l)| format!("{n} {l:.0}"))
            .collect();
        // (The mix a 64th at a time from the cut's start, and the 64th
        // before it.)
        let sixty = |k: i64| {
            let f = |j: i64| at(from + j as f64 / 64.0);
            teach::level(&mix, f(k), f(k + 1).min(b.max(f(0))))
        };
        let shape: Vec<String> = (-1..6).map(|k| format!("{:.0}", sixty(k))).collect();
        println!(
            "  cut at bar {from:.3} for {:.3} ({}): mix {:.1}, parts' sum {:.1}; loudest \
             parts: {}; the mix a 64th at a time from the one before it: {}",
            to - from,
            section(a),
            teach::level(&mix, past, b),
            teach::level(&sum, past, b),
            loudest.join(", "),
            shape.join(" ")
        );
    }
    // (The same cuts with the master's low cut out of the way: what of
    // the level inside a cut is that filter ringing on.)
    let mut open = score.clone();
    open.chart.desk.master.low_cut = 10.0;
    let lows = teach::mono(&alone(score, &|n| n == "kick" || n == "sub")?);
    let free = teach::mono(&alone(&open, &|n| n == "kick" || n == "sub")?);
    let inside = |x: &[f32]| -> Vec<f64> {
        (score.moves().iter())
            .filter(|c| c.what == Gesture::Cut)
            .map(|c| {
                let (from, to) = (c.span.from().to_f64(), c.span.to().to_f64());
                teach::level(x, at(from + 1.0 / 64.0).min(at(to)), at(to))
            })
            .collect()
    };
    let (with, without) = (inside(&lows), inside(&free));
    println!(
        "  the kick and the sub alone inside the cuts: {:.1} dB (median), {:.1} dB \
         (loudest); with the master's low cut at 10 Hz in place of {} Hz: {:.1} dB \
         (median), {:.1} dB (loudest)",
        middle(&with),
        with.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        score.chart.desk.master.low_cut,
        middle(&without),
        without.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    for (name, levels) in &left {
        let most = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        println!(
            "  {name}: inside the cuts {:.1} dB (median), {most:.1} dB (loudest)",
            middle(levels)
        );
    }

    // 2 Each part's ticks.
    println!(
        "B TICKS (each part alone: a jump that stands 12 dB over what bends within 40 ms \
         of it)"
    );
    for s in &stems {
        let ticks = teach::ticks(&s.mono, rate);
        let mut by_section: BTreeMap<&str, usize> = BTreeMap::new();
        for t in &ticks {
            count(&mut by_section, section(t.at));
        }
        println!("  {}: {} ticks; by section {by_section:?}", s.name, ticks.len());
        // Where in the bar its ticks fall, the commonest places.
        let mut where_in: BTreeMap<i64, usize> = BTreeMap::new();
        for t in &ticks {
            count(&mut where_in, (1600.0 * (t.at as f64 / bar).fract()).round() as i64);
        }
        let mut common: Vec<(i64, usize)> = where_in.into_iter().collect();
        common.sort_by_key(|a| std::cmp::Reverse(a.1));
        let common: Vec<String> = (common.iter().take(6))
            .map(|(p, n)| format!("{:.2}: {n}", *p as f64 / 100.0))
            .collect();
        println!(
            "    commonest places in the bar (sixteenths): {}",
            common.join(", ")
        );
        let found = (score.parts().iter().enumerate()).find(|(_, p)| p.0 == s.name);
        let tape = found.and_then(|(i, p)| match &p.2 {
            Part::Tape { tape, .. } => Some((i, tape)),
            _ => None,
        });
        let mut worst: Vec<&Tick> = ticks.iter().collect();
        worst.sort_by(|a, b| b.size.total_cmp(&a.size));
        let Some((index, tape)) = tape else {
            for t in worst.iter().take(10) {
                let b = t.at as f64 / bar;
                println!(
                    "    bar {} + {:.3} sixteenths ({}): a jump of {:.3}, {:.0} dB over",
                    b.floor(),
                    16.0 * b.fract(),
                    section(t.at),
                    t.size,
                    t.over
                );
            }
            continue;
        };
        let took = seen.iter().find(|x| x.part == index);
        let all = starts(tape, took, bpm, rate);
        let mut after: BTreeMap<&str, usize> = BTreeMap::new();
        let mut of: BTreeMap<String, usize> = BTreeMap::new();
        let mut before: BTreeMap<String, usize> = BTreeMap::new();
        let mut ticked = vec![false; all.len()];
        let play_of = |f: usize| -> Option<usize> {
            let k = all.partition_point(|p| p.frame <= f + 4);
            (0..k).rev().find(|i| all.get(*i).is_some_and(|p| f < p.end + 4))
        };
        let since = |f: usize, p: &Start| -> f64 {
            let stroke = (p.again.iter().rev())
                .find(|s| **s <= f + 4)
                .copied()
                .unwrap_or(p.frame);
            1000.0 * (f as f64 - stroke as f64) / f64::from(rate)
        };
        for t in &ticks {
            let Some(i) = play_of(t.at) else {
                count(&mut of, "no play".to_string());
                continue;
            };
            let Some(p) = all.get(i) else {
                continue;
            };
            let ms = since(t.at, p);
            count(&mut after, bucket(ms));
            count(&mut of, format!("{} {}", p.what, drum(p.label)));
            if ms < 3.0 {
                if let Some(x) = ticked.get_mut(i) {
                    *x = true;
                }
                let was = (i.checked_sub(1))
                    .and_then(|j| all.get(j))
                    .filter(|q| q.end == p.frame)
                    .map_or("silence".to_string(), |q| q.what.clone());
                count(&mut before, was);
            }
        }
        println!(
            "    fit {:?}, the take at {} bpm; {} plays sound",
            tape.fit,
            tape.take.bpm.get(),
            all.len()
        );
        println!("    by how long after a stroke of its play: {after:?}");
        println!("    by what its play is: {of:?}");
        println!("    under 3 ms after a stroke, by what the play before it is: {before:?}");
        // (The control: of the plays of one kind and one drum, how many
        // tick.)
        let mut kinds: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (p, t) in all.iter().zip(&ticked) {
            let e = kinds.entry(format!("{} {}", p.what, drum(p.label))).or_default();
            e.1 += 1;
            if *t {
                e.0 += 1;
            }
        }
        let shares: Vec<String> = (kinds.iter())
            .filter(|(_, (on, _))| *on > 0)
            .map(|(k, (on, n))| format!("{k}: {on} of {n}"))
            .collect();
        println!(
            "    of the plays of a kind, how many tick under 3 ms after a stroke: {}",
            shares.join("; ")
        );
        // Whether a play follows on the reel where the one before it
        // ends (the uncut tape), and what the one before reads on into
        // where it does not: how many of each tick.
        let straight = |p: &Start| p.what == "plain" || p.what == "held";
        let mut joins: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (i, (p, t)) in all.iter().zip(&ticked).enumerate().skip(1) {
            let Some(q) = all.get(i - 1).filter(|q| q.end == p.frame) else {
                continue;
            };
            let next = q.slice.map(|s| s + q.steps as usize);
            let on = took
                .and_then(|x| next.and_then(|n| x.slices.get(n)))
                .and_then(|s| s.2);
            let key = if !straight(q) {
                format!("after a {} play: a {}", q.what, drum(p.label))
            } else if straight(p) && next == p.slice {
                format!("following on the reel: a {}", drum(p.label))
            } else {
                format!(
                    "after a play that reads on into a {}: a {}",
                    drum(on),
                    drum(p.label)
                )
            };
            let e = joins.entry(key).or_default();
            e.1 += 1;
            if *t {
                e.0 += 1;
            }
        }
        for (k, (on, n)) in &joins {
            println!("    join {k}: {on} of {n} tick");
        }
        for t in worst.iter().take(12) {
            let b = t.at as f64 / bar;
            let play = play_of(t.at).and_then(|i| all.get(i));
            println!(
                "    bar {} + {:.3} sixteenths ({}): a jump of {:.3}, {:.0} dB over; {}",
                b.floor(),
                16.0 * b.fract(),
                section(t.at),
                t.size,
                t.over,
                play.map_or("in no play".to_string(), |p| format!(
                    "{:.2} ms after a stroke of a {} play of {}",
                    since(t.at, p),
                    p.what,
                    drum(p.label)
                ))
            );
        }
        // The take itself: the reel as it was captured, before any cut.
        if let Some(took) = took {
            let [l, r] = took.reel.channels();
            let reel: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a + b)).collect();
            let reel_rate = took.reel.rate() as f32;
            let raw = teach::ticks(&reel, reel_rate);
            let mut after: BTreeMap<&str, usize> = BTreeMap::new();
            let mut of: BTreeMap<String, usize> = BTreeMap::new();
            let mut ms_of = Vec::new();
            for t in &raw {
                let slice = (took.slices.iter())
                    .find(|s| (s.0..s.1).contains(&(t.at as u64)));
                let Some((from, _, label)) = slice else {
                    continue;
                };
                let ms = 1000.0 * (t.at as f64 - *from as f64) / f64::from(reel_rate);
                count(&mut after, bucket(ms));
                count(&mut of, drum(*label));
                if ms < 3.0 {
                    ms_of.push(ms);
                }
            }
            let slices: BTreeMap<String, usize> =
                took.slices.iter().fold(BTreeMap::new(), |mut m, s| {
                    count(&mut m, drum(s.2));
                    m
                });
            println!(
                "    the take itself, uncut ({} slices: {slices:?}): {} ticks; by how long \
                 after their slice's start: {after:?}; by the slice's drum: {of:?}; those \
                 under 3 ms sit {:.2} ms after it (median; {:.2} to {:.2})",
                took.slices.len(),
                raw.len(),
                middle(&ms_of),
                teach::quantile(&ms_of, 0.0),
                teach::quantile(&ms_of, 1.0),
            );
        }
    }

    // 3 How fast a play comes in, on a record and in grains.
    println!(
        "C HOW A PLAY COMES IN (each break deck alone; a stroke lands where the level \
         rises 6 dB at its frame)"
    );
    for s in stems.iter().filter(|s| s.name.ends_with("break")) {
        let found = (score.parts().iter().enumerate()).find(|(_, p)| p.0 == s.name);
        let Some((index, tape)) = found.and_then(|(i, p)| match &p.2 {
            Part::Tape { tape, .. } => Some((i, tape)),
            _ => None,
        }) else {
            continue;
        };
        let took = seen.iter().find(|x| x.part == index);
        let all = starts(tape, took, bpm, rate);
        let grains = matches!(tape.fit, Fit::Hybrid { .. });
        println!(
            "  {}: {} (fit {:?}, the take at {} bpm in a song at {bpm})",
            s.name,
            if grains {
                "fitted in grains"
            } else {
                "played as a record"
            },
            tape.fit,
            tape.take.bpm.get()
        );
        let of = |which: &dyn Fn(&Start) -> bool| -> Vec<usize> {
            all.iter().filter(|p| which(p)).map(|p| p.frame).collect()
        };
        let strong = |p: &Start| matches!(p.label, Some(Mark::Kick | Mark::Snare));
        say_attacks(
            "plain plays of a kick or a snare",
            &s.mono,
            rate,
            &of(&|p| p.what == "plain" && strong(p)),
        );
        say_attacks(
            "plain plays of anything else",
            &s.mono,
            rate,
            &of(&|p| p.what == "plain" && !strong(p)),
        );
        say_attacks(
            "plays struck again, their first stroke",
            &s.mono,
            rate,
            &of(&|p| !p.again.is_empty()),
        );
        let again: Vec<usize> = (all.iter())
            .flat_map(|p| {
                let mut last = p.frame;
                let least = (0.008 * rate) as usize;
                let mut kept = Vec::new();
                for f in &p.again {
                    if f.saturating_sub(last) >= least {
                        kept.push(*f);
                    }
                    last = *f;
                }
                kept
            })
            .collect();
        say_attacks(
            "strokes struck again (8 ms or more after the one before)",
            &s.mono,
            rate,
            &again,
        );
    }
    Ok(())
}

/// A style's setting, by its name without spaces.
fn settings(style: Option<&str>) -> Result<BcSettings, String> {
    let mut set = BcSettings::default();
    let Some(style) = style else {
        return Ok(set);
    };
    for (field, spec) in BcSettings::FIELDS {
        if (spec.path.ends_with(".style") || spec.path.ends_with(".world"))
            && let Kind::Choice { names } = spec.kind
            && let Some(i) = names.iter().position(|s| s.replace(' ', "") == style)
        {
            set.set(*field, Value::Choice(i))
                .map_err(|e| e.to_string())?;
            return Ok(set);
        }
    }
    Err(format!("unknown style {style}"))
}

/// What was heard of one move: the deck it was read on, the move, the
/// verdict.
struct Read {
    deck: &'static str,
    mv: Move,
    verdict: Verdict,
}

/// The counts of a reading, in the order they are printed.
#[derive(Clone, Copy, Default, PartialEq)]
struct Tally {
    written: usize,
    told: usize,
    heard: usize,
    clicking: usize,
    hiding: usize,
    repeating: usize,
    asked: usize,
    back: usize,
    softened: usize,
    /// Strokes after the first: written, read, landed.
    strokes: (usize, usize, usize),
}

impl Tally {
    fn add(&mut self, r: &Read, d: &Decision, taste: &Taste) {
        self.written += 1;
        self.told += usize::from(r.verdict.heard.is_some());
        self.heard += usize::from(r.verdict.heard == Some(true));
        self.clicking += usize::from(r.verdict.click.is_some());
        self.hiding += usize::from(r.verdict.hides);
        self.repeating += usize::from(r.verdict.repeats >= taste.repeats);
        self.asked += usize::from(r.verdict.decision.taken_back());
        self.back += usize::from(d.taken_back());
        self.softened += usize::from(matches!(d, Decision::Soften(_)));
        if let Some(s) = r.verdict.strokes {
            self.strokes.0 += s.written;
            self.strokes.1 += s.read;
            self.strokes.2 += s.landed;
        }
    }

    fn say(&self) -> String {
        format!(
            "{} written; {} of {} that can be told are heard ({} of {} strokes that can be \
             read land, of {} written); {} click, {} hide the low end, {} repeat; {} asked \
             back, {} taken back, {} softened",
            self.written,
            self.heard,
            self.told,
            self.strokes.2,
            self.strokes.1,
            self.strokes.0,
            self.clicking,
            self.hiding,
            self.repeating,
            self.asked,
            self.back,
            self.softened
        )
    }
}

/// The decks of a song as a rehearsal hears them: each break deck alone
/// (its part's name, its sound, how long its strokes take to come in), and
/// the low end they play over (the kick, its barrages and the sub), and
/// the whole mix (every part, through a master that does nothing).
#[derive(Clone)]
struct Band {
    decks: Vec<(&'static str, Vec<f32>, f32)>,
    low: Vec<f32>,
    mix: Vec<f32>,
}

/// Every move of `score` judged in `band`, and what a rehearsal settles;
/// printed under `title` where `full`, and its tally.
fn rehearsal<G: Group>(score: &Score<G>, band: &Band, title: &str, full: bool) -> Tally {
    let taste = Taste::PLAIN;
    let names: Vec<&str> = band.decks.iter().map(|d| d.0).collect();
    let written = rehearse::written(score, &names);
    let mut reads: Vec<Read> = Vec::new();
    for (k, (name, sound, attack_ms)) in band.decks.iter().enumerate() {
        // (A move the score gives to no one deck is read on the first.)
        let moves: Vec<Move> = (written.iter())
            .filter(|w| w.deck.unwrap_or(0) == k)
            .map(|w| w.mv.clone())
            .collect();
        let ears = Ears {
            deck: sound,
            rest: Some(band.low.as_slice()),
            mix: Some(band.mix.as_slice()),
            bpm: score.chart.bpm.get(),
            rate: RATE as f32,
            attack_ms: *attack_ms,
        };
        let verdicts = rehearse::judge(&ears, &moves, &taste);
        reads.extend(moves.into_iter().zip(verdicts).map(|(mv, verdict)| Read {
            deck: name,
            mv,
            verdict,
        }));
    }
    reads.sort_by(|a, b| a.mv.from.total_cmp(&b.mv.from));
    let moves: Vec<Move> = reads.iter().map(|r| r.mv.clone()).collect();
    let verdicts: Vec<Verdict> = reads.iter().map(|r| r.verdict).collect();
    let settled = rehearse::settle(&moves, &verdicts, &taste);
    let mut all = Tally::default();
    let mut kinds: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut decks: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut sections: BTreeMap<usize, Tally> = BTreeMap::new();
    for (r, d) in reads.iter().zip(&settled) {
        all.add(r, d, &taste);
        kinds.entry(r.mv.kind.name()).or_default().add(r, d, &taste);
        decks.entry(r.deck).or_default().add(r, d, &taste);
        sections.entry(r.mv.section).or_default().add(r, d, &taste);
    }
    println!("{title}: {}", all.say());
    if !full {
        return all;
    }
    println!("BY KIND");
    for (k, t) in &kinds {
        println!("  {k}: {}", t.say());
    }
    println!("BY DECK");
    for (k, t) in &decks {
        let grains = band.decks.iter().any(|d| d.0 == *k && d.2 > rehearse::RECORD_MS);
        println!(
            "  {k} ({}): {}",
            if grains { "in grains" } else { "a record" },
            t.say()
        );
    }
    println!(
        "BY SECTION (a rehearsal keeps {:.0} % of a section's moves at least)",
        100.0 * taste.share
    );
    for (s, t) in &sections {
        let sec = score.chart.sections.get(*s);
        println!(
            "  {} {:.0}..{:.0}: {}",
            sec.map_or("?", |x| x.name),
            sec.map_or(0.0, |x| x.span.from().to_f64()),
            sec.map_or(0.0, |x| x.span.to().to_f64()),
            t.say()
        );
    }
    println!("WHAT IT WOULD DO");
    for (r, d) in reads.iter().zip(&settled) {
        let v = &r.verdict;
        if matches!(d, Decision::Keep) && !v.decision.taken_back() {
            continue;
        }
        println!(
            "  bar {:.3} for {:.3}, {} on {} ({:?}): heard {:?} (read {:.2}), click {:?}, \
             over the low end {:.1} dB, {} before it the same: {}",
            r.mv.from,
            r.mv.to - r.mv.from,
            r.mv.kind.name(),
            r.deck,
            r.mv.place,
            v.heard,
            v.reading.unwrap_or(f64::NAN),
            v.click.map(|c| (c.edge, (c.size * 1000.0).round() / 1000.0)),
            v.over.unwrap_or(f64::NAN),
            v.repeats,
            match d {
                Decision::Keep => format!("kept, though asked back ({:?})", v.decision),
                Decision::Soften(s) => format!(
                    "softened: fade in {} ms, out {} ms, {:.1} dB lower, ended at {:?}",
                    s.fade_in_ms, s.fade_out_ms, s.under_db, s.until
                ),
                Decision::TakeBack(why) => format!("taken back ({why:?})"),
            }
        );
    }
    println!("= moves written: {}", all.written);
    println!("= heard as claimed: {} of {}", all.heard, all.told);
    println!(
        "= strokes landing: {} of {} read, of {} written",
        all.strokes.2, all.strokes.1, all.strokes.0
    );
    println!("= clicking at an edge: {}", all.clicking);
    println!("= hiding the low end: {}", all.hiding);
    println!("= repeating: {}", all.repeating);
    println!("= taken back: {} (asked back: {})", all.back, all.asked);
    println!("= softened: {}", all.softened);
    all
}

/// The song's decks and low end rendered alone.
fn band<G: Group>(score: &Score<G>) -> Result<Band, String> {
    let mut decks = Vec::new();
    for (name, _, part) in score.parts() {
        if let Part::Tape { tape, .. } = part
            && name.ends_with("break")
            && plays(part)
        {
            let attack = match tape.fit {
                Fit::Record => rehearse::RECORD_MS,
                Fit::Hybrid { .. } => GRAIN_MS,
            };
            decks.push((*name, alone(score, &|n| n == *name)?, attack));
        }
    }
    let low = alone(score, &|n| n == "kick" || n == "barrage" || n == "sub")?;
    let mix = alone(score, &|_| true)?;
    Ok(Band { decks, low, mix })
}

/// The length (ms) of the grains `pattern::lower` fits a deck in.
const GRAIN_MS: f32 = 35.0;

/// `band` with its sound a 32nd of a bar late against the moves.
fn late<G: Group>(score: &Score<G>, band: &Band) -> Band {
    let n = 2 * measure::frame(1.0 / 32.0, score.chart.bpm.get(), RATE as f32);
    let shift = |v: &[f32]| -> Vec<f32> {
        let mut out = vec![0.0f32; n.min(v.len())];
        out.extend(v.iter().take(v.len().saturating_sub(n)));
        out
    };
    Band {
        decks: (band.decks.iter())
            .map(|(name, sound, attack)| (*name, shift(sound), *attack))
            .collect(),
        low: shift(&band.low),
        mix: shift(&band.mix),
    }
}

/// `band` with a jump planted at an edge of every third move of each deck
/// (its end, and its start for every sixth), a millisecond and a half
/// inside the move: one sample half the deck's loudest off its line, on
/// both sides. The band, and how many were planted.
fn clicked<G: Group>(score: &Score<G>, band: &Band) -> (Band, usize) {
    let (bpm, rate) = (score.chart.bpm.get(), RATE as f32);
    let names: Vec<&str> = band.decks.iter().map(|d| d.0).collect();
    let written = rehearse::written(score, &names);
    let inside = (0.0015 * rate) as usize;
    let mut out = band.clone();
    let mut planted = 0;
    for (k, (_, sound, _)) in out.decks.iter_mut().enumerate() {
        let peak = sound.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        let of = written.iter().filter(|w| w.deck.unwrap_or(0) == k);
        for (i, w) in of.enumerate() {
            if !i.is_multiple_of(3) {
                continue;
            }
            let at = if i.is_multiple_of(6) {
                measure::frame(w.mv.from, bpm, rate) + inside
            } else {
                measure::frame(w.mv.to, bpm, rate).saturating_sub(inside)
            };
            if let Some([l, r]) = sound.as_chunks_mut::<2>().0.get_mut(at) {
                *l += 0.5 * peak;
                *r += 0.5 * peak;
                planted += 1;
            }
        }
    }
    (out, planted)
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: rehearse SEED [STYLE] [--late] [--clicks] [--diagnose]";
    let (mut seed, mut style) = (None, None);
    let (mut diagnosing, mut lately, mut clicking) = (false, false, false);
    for a in args {
        match a.as_str() {
            "--diagnose" => diagnosing = true,
            "--late" => lately = true,
            "--clicks" => clicking = true,
            other => match other.parse::<u64>() {
                Ok(n) => seed = Some(n),
                Err(_) => style = Some(other),
            },
        }
    }
    let seed = seed.ok_or(usage)?;
    let score = breakcore::breakcore(&Takes::of(seed), &settings(style)?)
        .map_err(|e| e.to_string())?;
    println!(
        "rehearse: breakcore {} seed {seed}: {} bpm, {:.1} bars",
        style.unwrap_or("as drawn"),
        score.chart.bpm.get(),
        score.chart.end.to_f64()
    );
    for (k, v) in score.drawn() {
        println!("  drew {k}: {v}");
    }
    if diagnosing {
        return diagnose(&score);
    }
    let began = Instant::now();
    let heard = band(&score)?;
    let seconds = heard.low.len() as f64 / 2.0 / f64::from(RATE);
    println!(
        "  rendered {} decks, the low end and the mix in {:.1} s ({seconds:.1} s of sound)",
        heard.decks.len(),
        began.elapsed().as_secs_f64()
    );
    let began = Instant::now();
    let clean = rehearsal(&score, &heard, "THE REHEARSAL", true);
    println!("  judged in {:.1} s", began.elapsed().as_secs_f64());
    if lately {
        let t = rehearsal(&score, &late(&score, &heard), "PLANTED late", false);
        println!(
            "  the sound a 32nd of a bar late: heard {} of {} -> {} of {}",
            clean.heard, clean.told, t.heard, t.told
        );
    }
    if clicking {
        let (planted, n) = clicked(&score, &heard);
        let t = rehearsal(&score, &planted, "PLANTED clicks", false);
        println!(
            "  {n} jumps planted at moves' edges: clicking {} -> {}",
            clean.clicking, t.clicking
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rehearse: {e}");
            ExitCode::FAILURE
        }
    }
}
