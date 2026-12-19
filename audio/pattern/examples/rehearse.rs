//! The editor's rehearsal of one generated breakcore song, on a bench: the
//! song is written, its break decks are rendered alone, the moves the
//! editor published are read off the score's lane, and each is judged by
//! ear ([`pattern::breakcore::rehearse`]): heard as claimed or not,
//! clicking at its edges, hiding the kick, repeating the move before it;
//! and what a rehearsal would take back, section by section.
//!
//! ```text
//! cargo run --release -p pattern --example rehearse -- SEED [--late] [--clicks] [--diagnose]
//! ```
//!
//! `--late` and `--clicks` plant a fault in what was rendered and judge it
//! again beside the clean reading: the sound a 32nd of a bar late against
//! the moves (what is heard must collapse), and a jump planted at the
//! edges of every third move (what clicks must rise by as many).
//!
//! `--diagnose` reads instead why the track's edits sound as the teacher
//! found them: every part rendered alone, the level each leaves inside a
//! cut, each part's ticks against the plays of its tape and against the
//! take itself, and how fast a play comes in on a deck played as a record
//! and on one fitted in grains.

use pattern::breakcore::{self, BcSettings};
use pattern::draw::{Group, Takes};
use pattern::lane::Gesture;
use pattern::lower::{self, RATE, Seen, Tapes};
use pattern::measure;
use pattern::score::{Edit, Fit, Mark, Part, Score, Tape};
use pattern::teach::{self, Tick};
use std::collections::BTreeMap;
use std::process::ExitCode;

/// A part rendered alone (mono), through a master that does nothing.
struct Stem {
    name: &'static str,
    mono: Vec<f32>,
}

/// `score` with only the parts `keep` passes, rendered through a master
/// that does nothing: the mono sum.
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
    let audio = measure::render(&s, 2.0).map_err(|e| e.to_string())?;
    Ok(teach::mono(&audio))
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
                name: *name,
                mono: alone(score, &|n| n == *name)?,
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

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: rehearse SEED [--late] [--clicks] [--diagnose]";
    let mut seed = None;
    let mut diagnosing = false;
    for a in args {
        match a.as_str() {
            "--diagnose" => diagnosing = true,
            "--late" | "--clicks" => {}
            other => seed = Some(other.parse::<u64>().map_err(|_| usage.to_string())?),
        }
    }
    let seed = seed.ok_or(usage)?;
    let score = breakcore::breakcore(&Takes::of(seed), &BcSettings::default())
        .map_err(|e| e.to_string())?;
    println!(
        "rehearse: breakcore seed {seed}: {} bpm, {:.1} bars",
        score.chart.bpm.get(),
        score.chart.end.to_f64()
    );
    for (k, v) in score.drawn() {
        println!("  drew {k}: {v}");
    }
    if diagnosing {
        return diagnose(&score);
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
