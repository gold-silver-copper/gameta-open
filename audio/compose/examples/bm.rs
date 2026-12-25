//! Throwaway: what black metal songs play, bar by bar. `bm FROM TO full|brief`
use compose::vau::{self, Sound};
use std::collections::{BTreeMap, BTreeSet};

fn name(p: i32) -> String {
    vau::ground::name(p)
}

/// The notes of a bar as runs: pitch(es), and for how many sixteenths.
fn runs(notes: &[(i64, i32)], slots: i64) -> String {
    let mut by: BTreeMap<i64, BTreeSet<i32>> = BTreeMap::new();
    for (s, p) in notes {
        by.entry(*s).or_default().insert(*p);
    }
    let mut out: Vec<(String, i64, i64)> = Vec::new();
    for (s, ps) in &by {
        let t = match (ps.first(), ps.last()) {
            (Some(a), Some(b)) if a == b => name(*a),
            (Some(a), Some(b)) => format!("{}/{}", name(*a), name(*b)),
            _ => String::new(),
        };
        match out.last_mut() {
            Some(l) if l.0 == t => l.2 += 1,
            _ => out.push((t, *s, 1)),
        }
    }
    let _ = slots;
    let all: Vec<String> = (out.iter())
        .map(|(t, s, n)| format!("{t}@{s}x{n}"))
        .collect();
    all.join(" ")
}

/// How much more (dB) there is on the left, from bar to bar.
fn lean(x: &[f32], bpm: f64, from: f64, to: f64) -> f64 {
    let rate = compose::pattern::lower::RATE as f32;
    let at = |b: f64| 2 * compose::pattern::measure::frame(b, bpm, rate);
    let part = x.get(at(from)..at(to).min(x.len())).unwrap_or(&[]);
    let side = |k: usize| -> f64 {
        let own = part.iter().skip(k).step_by(2);
        own.map(|v| f64::from(*v).powi(2)).sum::<f64>().max(1e-12)
    };
    10.0 * (side(0) / side(1)).log10()
}

/// Each amp hard left against one that is hard right, playing the same.
fn amps() {
    for (what, line) in [
        ("wall", "(low (low (tune (1+5+8 4))))"),
        ("riff", "(low (low (tune (1+5+8 3) (2+6+9 1))))"),
        ("tune", "(low (tune (5 2) (6 1) (5 1) (3 4)))"),
        ("high", "(tune (5 2) (6 1) (5 1) (3 4))"),
    ] {
        for key in ["e", "a", "c#"] {
            for amp in ["scooped", "sludge", "guitar", "thall", "baritone", "djent"] {
                let text = format!(
                    "(phrase p (pulse \"XxxxXxxxXxxxXxxx\" {line}))
(song t (bpm 170) (key {key} minor) (players (wall {amp} (level 0) (pan -1) (room -40)) (mate {} (level 0) (pan 1) (room -40)))
(section 8 full 0.9 (wall (loop p)) (mate (loop p))))",
                    if amp == "guitar" { "scooped" } else { "guitar" }
                );
                let made = vau::score("t", &text, vau::shelf);
                let got = made
                    .and_then(|s| compose::pattern::measure::render(&s.0, 1.0).map_err(|e| e.0));
                match got {
                    Ok(x) => println!("AMP {what} {key} {amp}: {:+.1}", lean(&x, 170.0, 0.0, 8.0)),
                    Err(e) => println!("AMP {what} {key} {amp}: {e}"),
                }
            }
        }
    }
}

/// Songs rendered: each section's loudness, and how far it leans left.
fn sides(numbers: &[String]) {
    let rate = compose::pattern::lower::RATE as f32;
    for n in numbers.iter().filter_map(|n| n.parse::<u64>().ok()) {
        let Ok(p) = vau::piece("black metal", n) else {
            println!("REFUSED {n}");
            continue;
        };
        let Ok(x) = compose::pattern::measure::render(&p.score, 2.0) else {
            continue;
        };
        let bpm = p.score.chart.bpm.get();
        let style = vau::style("black metal", n).unwrap_or_default();
        println!(
            "SIDES {n} {style} {:.1} LUFS",
            dsp::measure::loudness(&x, rate)
        );
        for s in &p.score.chart.sections {
            let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
            let mut who: BTreeSet<&str> = BTreeSet::new();
            who.extend(
                p.beats
                    .iter()
                    .filter(|z| z.at >= a && z.at < b)
                    .map(|z| z.who.as_str()),
            );
            let loud = compose::pattern::measure::loudness(&x, rate, bpm, (a, b));
            let who: Vec<&str> = who.into_iter().collect();
            println!(
                "  {:<9} {a:>5} {loud:>6.1} L-R {:+.1}  {}",
                s.name,
                lean(&x, bpm, a, b),
                who.join(" ")
            );
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "amps") {
        return amps();
    }
    if a.first().is_some_and(|x| x == "sides") {
        return sides(&a);
    }
    let n = |k: usize, d: u64| a.get(k).and_then(|x| x.parse().ok()).unwrap_or(d);
    let full = a.get(2).is_some_and(|x| x == "full");
    for number in n(0, 1)..=n(1, 1) {
        let p = match vau::piece("black metal", number) {
            Ok(p) => p,
            Err(e) => {
                println!("REFUSED {number}: {e}");
                continue;
            }
        };
        let meter = match () {
            () if p.page.contains("(meter 3/4)") => 0.75,
            () if p.page.contains("(meter 7/8)") => 0.875,
            () => 1.0,
        };
        let style = vau::style("black metal", number).unwrap_or_default();
        let secs = p.score.chart.end.to_f64() * 240.0 / p.score.chart.bpm.get();
        println!(
            "\n#### {number} {style} {} meter {meter} {secs:.0}s",
            p.name
        );
        if full {
            println!("{}", p.page);
        }
        // bar -> who -> notes
        let mut bars: BTreeMap<i64, BTreeMap<&str, Vec<(i64, i32)>>> = BTreeMap::new();
        let mut drums: BTreeMap<i64, [BTreeSet<i64>; 3]> = BTreeMap::new();
        let slots = (meter * 16.0) as i64;
        for b in &p.beats {
            let s = (b.at * 16.0 + 0.5).floor() as i64;
            let (bar, slot) = (s.div_euclid(slots), s.rem_euclid(slots));
            let k = match b.what {
                Sound::Note(q) => {
                    let who = bars
                        .entry(bar)
                        .or_default()
                        .entry(b.who.as_str())
                        .or_default();
                    who.push((slot, q.round() as i32));
                    continue;
                }
                Sound::Kick => 0,
                Sound::Snare => 1,
                Sound::Drum => 2,
            };
            if let Some(x) = drums.entry(bar).or_default().get_mut(k) {
                x.insert(slot);
            }
        }
        let line = |bar: i64, k: usize| -> String {
            let on = drums.get(&bar).and_then(|d| d.get(k));
            (0..slots)
                .map(|s| {
                    if on.is_some_and(|o| o.contains(&s)) {
                        'x'
                    } else {
                        '-'
                    }
                })
                .collect()
        };
        let (mut low, mut high) = (999, 0);
        let mut bass: BTreeMap<i32, u32> = BTreeMap::new();
        let mut shapes = Vec::new();
        for s in &p.score.chart.sections {
            let from = (s.span.from().to_f64() / meter).round() as i64;
            let to = (s.span.to().to_f64() / meter).round() as i64;
            let mut who: BTreeSet<&str> = BTreeSet::new();
            let (mut beats, mut same) = (BTreeSet::new(), 0);
            let mut both = 0;
            let mut before = String::new();
            for bar in from..to {
                let empty = BTreeMap::new();
                let b = bars.get(&bar).unwrap_or(&empty);
                who.extend(b.keys());
                let d = format!("{} {}", line(bar, 0), line(bar, 1));
                same += i32::from(d == before && d.contains('x'));
                before.clone_from(&d);
                beats.insert(d);
                let lo = |w: &str| b.get(w).map(|v| runs(v, slots));
                both += i32::from(
                    lo("guitars").is_some() && lo("wall").is_some() && lo("guitars") != lo("wall"),
                );
                for (_, q) in b.get("bass").into_iter().flatten() {
                    low = low.min(*q);
                    high = high.max(*q);
                    *bass.entry(*q).or_default() += 1;
                }
                if bar == from {
                    // (Where the guitar's top goes in the first eight bars.)
                    let top: Vec<i32> = (from..to.min(from + 8))
                        .filter_map(|x| bars.get(&x)?.get("guitars")?.iter().map(|n| n.1).max())
                        .collect();
                    shapes.push(format!("{top:?}"));
                }
            }
            println!(
                "== {from}..{to} {} | {} | {} drum bars, {same} the same as the last | guitars apart {both}",
                s.name,
                who.iter().copied().collect::<Vec<_>>().join(" "),
                beats.len(),
            );
            if full {
                for bar in from..to {
                    println!(
                        "  {bar} K {} S {} C {}",
                        line(bar, 0),
                        line(bar, 1),
                        line(bar, 2)
                    );
                    if let Some(b) = bars.get(&bar) {
                        for (w, v) in b {
                            println!("       {w:<8} {}", runs(v, slots));
                        }
                    }
                }
            }
        }
        println!("bass {low}..{high} {bass:?}");
        if !full {
            println!("tops {}", shapes.join(" "));
        }
    }
}
