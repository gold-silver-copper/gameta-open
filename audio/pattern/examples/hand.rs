//! The editor's hand, read off the score alone: for some seeds of a world
//! (or of every world), where the breakcore editor's moves fall, how many
//! a bar, how long they are and where in the bar they start; whether it
//! breathes (bars left alone, a bar torn apart) and answers itself (a move
//! at the place of one a bar before); what its builds hold against their
//! length, and what stands in the bar after an arrival. No sound is made.
//!
//! ```text
//! cargo run --release -p pattern --example hand -- WORLD|all FROM TO [--plant]
//! cargo run --release -p pattern --example hand -- dark 1 12
//! ```
//!
//! The lines that begin `=` are a world's summary, one a world, for main
//! and a branch to be set side by side. `--plant` reads the same songs
//! with every move forced onto its bar's first beat: the places a kind
//! starts on must then read as one.

use pattern::breakcore::rehearse::{self, Kind, Move};
use pattern::breakcore::{self, BcSettings};
use pattern::draw::Takes;
use pattern::score::Part;
use pattern::settings::{Kind as Field, Settings, Value};
use std::collections::BTreeMap;
use std::process::ExitCode;

/// The worlds a song may be of, by the names its setting has.
fn worlds() -> Vec<&'static str> {
    (BcSettings::FIELDS.iter())
        .filter(|(_, spec)| spec.path.ends_with(".world") || spec.path.ends_with(".style"))
        .find_map(|(_, spec)| match spec.kind {
            Field::Choice { names } => Some(names.to_vec()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The settings of world `name`.
fn settings(name: &str) -> Result<BcSettings, String> {
    let mut set = BcSettings::default();
    for (field, spec) in BcSettings::FIELDS {
        if (spec.path.ends_with(".world") || spec.path.ends_with(".style"))
            && let Field::Choice { names } = spec.kind
            && let Some(i) = names.iter().position(|s| s.replace(' ', "") == name.replace(' ', ""))
        {
            set.set(*field, Value::Choice(i))
                .map_err(|e| e.to_string())?;
            return Ok(set);
        }
    }
    Err(format!("{name}: no such world"))
}

/// A histogram, by a key that sorts.
type Hist<K> = BTreeMap<K, usize>;

fn count<K: Ord>(h: &mut Hist<K>, k: K) {
    *h.entry(k).or_default() += 1;
}

fn said<K: std::fmt::Display>(h: &Hist<K>) -> String {
    let parts: Vec<String> = h.iter().map(|(k, n)| format!("{k}: {n}")).collect();
    parts.join(", ")
}

fn share(n: usize, of: usize) -> f64 {
    if of == 0 {
        f64::NAN
    } else {
        100.0 * n as f64 / of as f64
    }
}

/// What is read of a world's songs.
#[derive(Default)]
struct Read {
    songs: usize,
    /// Hard sections' bars, by how many moves start in them.
    busy: Hist<usize>,
    /// Hard sections, by their moves a bar (tenths).
    sections: Hist<i64>,
    /// Stretches of a hard section's bars with no move, by their length.
    alone: Hist<usize>,
    /// A kind's lengths and starting sixteenths.
    lens: BTreeMap<&'static str, Hist<i64>>,
    starts: BTreeMap<&'static str, Hist<i64>>,
    /// Moves in hard sections: all, those with a move at their place in
    /// the bar before, and those where that move is of their kind.
    moves: usize,
    echoed: usize,
    same: usize,
    /// Builds, by (bars, moves).
    builds: Hist<(i64, usize)>,
    /// The first bar of a hard section, by its moves.
    arrival: Hist<usize>,
    /// Teases, and those with a reverse in their fourth bar.
    teases: (usize, usize),
    /// Stops, and those that end on the bar line.
    stops: (usize, usize),
    /// Gates, and those a quarter long on a beat.
    gates: (usize, usize),
    /// Cuts, and those that start on sixteenth 14 or 15.
    cuts: (usize, usize),
    /// Bars of hard sections after their second, on the deck that plays
    /// most of the section: how many sixteenths of each read the slice
    /// that one of the two bars before reads there (the more of the two),
    /// summed, and the bars.
    alike: (usize, usize),
}

fn hard(name: &str) -> bool {
    matches!(name, "drop" | "switch" | "assault" | "finale")
}

/// One song of `world` read into `r`; with `plant`, every move forced onto
/// its bar's first beat.
fn read(r: &mut Read, world: &str, seed: u64, plant: bool) -> Result<(), String> {
    let score = breakcore::breakcore(&Takes::of(seed), &settings(world)?)
        .map_err(|e| e.to_string())?;
    let decks = ["lead break", "other break", "third break"];
    let mut moves: Vec<Move> = (rehearse::written(&score, &decks).into_iter())
        .map(|w| w.mv)
        .collect();
    if plant {
        for m in &mut moves {
            let len = m.to - m.from;
            m.from = m.from.floor();
            m.to = m.from + len;
        }
    }
    r.songs += 1;
    let six = |x: f64| (16.0 * x).round() as i64;
    for (k, sec) in score.chart.sections.iter().enumerate() {
        let (a, b) = (sec.span.from().to_f64(), sec.span.to().to_f64());
        let (first, bars) = (a.floor() as i64, (b - a).round() as i64);
        let of: Vec<&Move> = moves.iter().filter(|m| m.section == k).collect();
        let in_bar = |bar: i64| -> Vec<&Move> {
            (of.iter().copied())
                .filter(|m| m.from.floor() as i64 == bar)
                .collect()
        };
        match sec.name {
            "build" => count(&mut r.builds, (bars, of.len())),
            "tease" => {
                r.teases.0 += 1;
                let fourth = (in_bar(first + 3).iter()).any(|m| m.kind == Kind::Reverse);
                r.teases.1 += usize::from(fourth);
            }
            _ => {}
        }
        if !hard(sec.name) || bars == 0 {
            continue;
        }
        // The slices each bar of the section reads, on the break deck with
        // most of its bars written (the last phrase written on a bar).
        let grounds = (score.parts().iter())
            .filter_map(|(name, _, part)| match part {
                Part::Tape { tape, .. } if name.ends_with("break") => Some(tape),
                _ => None,
            })
            .map(|tape| {
                let mut by_bar: BTreeMap<i64, &Vec<usize>> = BTreeMap::new();
                for c in &tape.phrases {
                    let at = c.at.to_f64();
                    if at.fract() == 0.0 && (a..b).contains(&at) && c.ground.len() == 16 {
                        by_bar.insert(at as i64, &c.ground);
                    }
                }
                by_bar
            })
            .max_by_key(BTreeMap::len)
            .unwrap_or_default();
        for bar in first + 2..first + bars {
            let Some(here) = grounds.get(&bar) else {
                continue;
            };
            let same = |other: i64| {
                grounds.get(&other).map_or(0, |g| {
                    here.iter().zip(g.iter()).filter(|(x, y)| x == y).count()
                })
            };
            r.alike.0 += same(bar - 1).max(same(bar - 2));
            r.alike.1 += 1;
        }
        count(&mut r.sections, (10.0 * of.len() as f64 / bars as f64).round() as i64);
        count(&mut r.arrival, in_bar(first).len());
        let mut run = 0usize;
        for bar in first..first + bars {
            let here = in_bar(bar);
            count(&mut r.busy, here.len());
            if here.is_empty() {
                run += 1;
            } else if run > 0 {
                count(&mut r.alone, run);
                run = 0;
            }
            let before = in_bar(bar - 1);
            for m in &here {
                let at = six(m.from.fract());
                r.moves += 1;
                let there: Vec<&&Move> = (before.iter())
                    .filter(|x| six(x.from.fract()) == at)
                    .collect();
                r.echoed += usize::from(!there.is_empty());
                r.same += usize::from(there.iter().any(|x| x.kind == m.kind));
            }
        }
        if run > 0 {
            count(&mut r.alone, run);
        }
    }
    for m in &moves {
        let (at, len) = (six(m.from.fract()), six(m.to - m.from));
        count(r.lens.entry(m.kind.name()).or_default(), len);
        count(r.starts.entry(m.kind.name()).or_default(), at);
        let pair = match m.kind {
            Kind::Stop => Some((&mut r.stops, at + len == 16)),
            Kind::Gate => Some((&mut r.gates, len == 4 && at % 4 == 0)),
            Kind::Cut => Some((&mut r.cuts, at >= 14)),
            _ => None,
        };
        if let Some((p, is)) = pair {
            p.0 += 1;
            p.1 += usize::from(is);
        }
    }
    Ok(())
}

/// The largest key of a histogram that has a count.
fn most(h: &Hist<usize>) -> usize {
    h.keys().next_back().copied().unwrap_or(0)
}

fn report(world: &str, r: &Read) {
    println!("{world}: {} songs", r.songs);
    println!("  hard bars by their moves: {}", said(&r.busy));
    println!(
        "  hard sections by their moves a bar (tenths): {}",
        said(&r.sections)
    );
    println!("  stretches of bars left alone, by length: {}", said(&r.alone));
    for (kind, h) in &r.lens {
        println!("  {kind} lengths (sixteenths): {}", said(h));
    }
    for (kind, h) in &r.starts {
        println!("  {kind} starts (sixteenth of the bar): {}", said(h));
    }
    let builds: Vec<String> = (r.builds.iter())
        .map(|((bars, moves), n)| format!("{bars} bars {moves} moves: {n}"))
        .collect();
    println!("  builds: {}", builds.join(", "));
    println!("  the bar after an arrival, by its moves: {}", said(&r.arrival));
    let bars: usize = r.busy.values().sum();
    let moves: usize = r.busy.iter().map(|(k, n)| k * n).sum();
    let empty = r.busy.get(&0).copied().unwrap_or(0);
    let torn: usize = r.busy.iter().filter(|(k, _)| **k >= 3).map(|(_, n)| n).sum();
    let places: usize = r.starts.values().map(Hist::len).sum();
    let lengths: usize = r.lens.values().map(Hist::len).sum();
    let arrivals: usize = r.arrival.values().sum();
    let clean = r.arrival.get(&0).copied().unwrap_or(0);
    let spread: std::collections::BTreeSet<usize> =
        r.builds.keys().map(|(_, moves)| *moves).collect();
    let (least, greatest) = (r.sections.keys().next(), r.sections.keys().next_back());
    println!(
        "= {world}: {:.2} moves a hard bar (sections {:.1} to {:.1}); bars left alone {:.0} %, \
         torn (3 or more) {:.0} %; longest stretch alone {} bars; busiest bar {}; places a kind \
         starts on {} (of all kinds), lengths {}; a move at the place of one a bar before \
         {:.0} % (of its kind {:.0} %); builds hold {:?} moves; the bar after an arrival clean \
         {:.0} %; teases with a reverse in bar four {} of {}; stops to the bar line {} of {}; \
         gates a quarter on a beat {} of {}; cuts from sixteenth 14 or 15 {} of {}; a bar's \
         sixteenths that read the slice one of the two bars before reads {:.1} of 16",
        moves as f64 / bars.max(1) as f64,
        least.map_or(f64::NAN, |x| *x as f64 / 10.0),
        greatest.map_or(f64::NAN, |x| *x as f64 / 10.0),
        share(empty, bars),
        share(torn, bars),
        most(&r.alone),
        most(&r.busy),
        places,
        lengths,
        share(r.echoed, r.moves),
        share(r.same, r.moves),
        spread,
        share(clean, arrivals),
        r.teases.1,
        r.teases.0,
        r.stops.1,
        r.stops.0,
        r.gates.1,
        r.gates.0,
        r.cuts.1,
        r.cuts.0,
        r.alike.0 as f64 / r.alike.1.max(1) as f64,
    );
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: hand WORLD|all FROM TO [--plant]";
    let plant = args.iter().any(|a| a == "--plant");
    let plain: Vec<&String> = args.iter().filter(|a| *a != "--plant").collect();
    let [world, from, to] = plain.as_slice() else {
        return Err(usage.into());
    };
    let seed = |s: &str| s.parse::<u64>().map_err(|_| format!("{s}: not a seed"));
    let (from, to) = (seed(from)?, seed(to)?);
    let all = worlds();
    let which: Vec<&str> = match world.as_str() {
        "all" => all,
        one => vec![one],
    };
    if plant {
        println!("PLANTED: every move forced onto its bar's first beat");
    }
    for world in which {
        let mut r = Read::default();
        for seed in from..=to {
            read(&mut r, world, seed, plant)?;
        }
        report(world, &r);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hand: {e}");
            ExitCode::FAILURE
        }
    }
}
