//! The drummer's body on a bench: breaks as they are written, played by a
//! body at tempos from 120 to 260, and what the body did to them. For each
//! passage and tempo: how many written strokes were played, how many the
//! drummer added, which were left out and why, the fastest repetition the
//! passage asks of a limb beside the fastest a limb allows and the fastest
//! each limb played, and the spread of loudness and lateness by limb.
//! Then the planted faults: the body turned off on the impossible passages
//! (everything passes, and the performance is full of what no body can
//! do), and a limb made twice as slow (more is left out). Then two
//! drummers on one passage, and one drummer twice.
//!
//! ```text
//! cargo run --release -p pattern --example body -- [SEED]
//! ```

use pattern::breakcore::body::{self, Clock, Drum, Drummer, Limb, Performance, Stroke, Why};
use std::time::Instant;

/// A bar as a record has it: each piece, how loud, on which sixteenths.
type Bar = &'static [(Drum, f64, &'static [i64])];

const EIGHTHS: &[i64] = &[0, 2, 4, 6, 8, 10, 12, 14];
const ALL: &[i64] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const ODD: &[i64] = &[1, 3, 5, 7, 9, 11, 13, 15];
const BEATS: &[i64] = &[0, 4, 8, 12];
const MACHINE_HATS: &[i64] = &[0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15];
const MACHINE_OPENS: &[i64] = &[2, 6, 10, 14];

/// The amen's four bars, as `breakcore.rs` writes them (kicks and snares
/// at 1, ghosts at 0.3, the ride at 0.4, the crash at 1).
const AMEN: &[Bar] = &[
    &[
        (Drum::Kick, 1.0, &[0, 2, 10, 11]),
        (Drum::Snare, 1.0, &[4, 12]),
        (Drum::Ghost, 0.3, &[7, 9, 15]),
        (Drum::Ride, 0.4, EIGHTHS),
    ],
    &[
        (Drum::Kick, 1.0, &[0, 2, 10, 11]),
        (Drum::Snare, 1.0, &[4, 12]),
        (Drum::Ghost, 0.3, &[7, 9, 15]),
        (Drum::Ride, 0.4, EIGHTHS),
    ],
    &[
        (Drum::Kick, 1.0, &[0, 2, 10]),
        (Drum::Snare, 1.0, &[4, 14]),
        (Drum::Ghost, 0.3, &[7, 9]),
        (Drum::Ride, 0.4, EIGHTHS),
    ],
    &[
        (Drum::Kick, 1.0, &[2, 10]),
        (Drum::Snare, 1.0, &[4, 14]),
        (Drum::Ghost, 0.3, &[1, 7, 9]),
        (Drum::Ride, 0.4, &[0, 2, 4, 6, 8, 12, 14]),
        (Drum::Crash, 1.0, &[10]),
    ],
];

/// The machine's two bars, as `breakcore.rs` writes them (soft snares and
/// claps and open hats at 0.72, hats at 0.5).
const MACHINE: &[Bar] = &[
    &[
        (Drum::Kick, 1.0, &[0, 3, 6, 10, 12]),
        (Drum::Snare, 1.0, &[4, 12]),
        (Drum::Clap, 0.72, &[4, 12, 15]),
        (Drum::Hat, 0.5, MACHINE_HATS),
        (Drum::OpenHat, 0.72, MACHINE_OPENS),
    ],
    &[
        (Drum::Kick, 1.0, &[0, 3, 6, 8, 11]),
        (Drum::Snare, 1.0, &[4, 12, 14, 15]),
        (Drum::Snare, 0.72, &[7, 9]),
        (Drum::Clap, 0.72, &[4, 12]),
        (Drum::Hat, 0.5, MACHINE_HATS),
        (Drum::OpenHat, 0.72, MACHINE_OPENS),
    ],
];

/// A blast beat: the kick on every sixteenth, the ride on the eighths, the
/// snare between them.
const BLAST: &[Bar] = &[&[
    (Drum::Kick, 0.9, ALL),
    (Drum::Ride, 0.7, EIGHTHS),
    (Drum::Snare, 0.85, ODD),
]];

/// A fast roll: sixteenths on the snare, accented on the beats, down the
/// toms at the end of the second bar.
const ROLL: &[Bar] = &[
    &[
        (Drum::Snare, 0.7, ODD),
        (Drum::Snare, 0.7, &[2, 6, 10, 14]),
        (Drum::Snare, 1.0, BEATS),
    ],
    &[
        (Drum::Snare, 0.7, &[1, 2, 3, 5, 6, 7]),
        (Drum::Snare, 1.0, &[0, 4]),
        (Drum::HighTom, 0.8, &[8, 9]),
        (Drum::MidTom, 0.8, &[10, 11]),
        (Drum::FloorTom, 0.85, &[12, 13, 14, 15]),
    ],
];

/// Something impossible: five pieces for two hands at once on every beat.
const FIVE: &[Bar] = &[&[
    (Drum::Snare, 0.9, BEATS),
    (Drum::Hat, 0.6, BEATS),
    (Drum::Ride, 0.6, BEATS),
    (Drum::Crash, 0.8, BEATS),
    (Drum::HighTom, 0.7, BEATS),
    (Drum::Kick, 1.0, BEATS),
]];

/// The strokes of `bars`.
fn written(bars: &[Bar]) -> Vec<Stroke> {
    let mut out = Vec::new();
    for (b, bar) in (0i64..).zip(bars) {
        for (piece, loud, steps) in bar.iter() {
            out.extend(steps.iter().map(|s| Stroke {
                step: 16 * b + s,
                piece: *piece,
                loud: *loud,
                late: 0,
            }));
        }
    }
    out
}

/// Something impossible for one hand: a bar of thirty-seconds on the ride
/// while the other hand has the snare on every sixteenth.
fn one_hand() -> Vec<Stroke> {
    let mut out = Vec::new();
    for step in 0..16 {
        for late in [0, 4] {
            out.push(Stroke {
                step,
                piece: Drum::Ride,
                loud: 0.6,
                late,
            });
        }
        out.push(Stroke {
            step,
            piece: Drum::Snare,
            loud: 0.8,
            late: 0,
        });
    }
    out
}

/// The gravity blast as `grooves.rs` writes it (one of its drummers: an
/// accent every beat, a china on the beats, a breath on the last
/// sixteenth): the snare on every sixteenth and again a thirty-second
/// behind, the kick under it.
fn gravity() -> Vec<Stroke> {
    let mut out = Vec::new();
    for step in 0..32i64 {
        let k = step % 16;
        let beat = k % 4 == 0;
        let mut put = |piece: Drum, loud: f64, late: i64| {
            out.push(Stroke {
                step,
                piece,
                loud,
                late,
            });
        };
        put(Drum::Snare, if beat { 1.0 } else { 0.72 }, 0);
        put(Drum::Snare, 0.45, 4);
        if k != 15 {
            put(Drum::Kick, if beat { 1.0 } else { 0.72 }, 0);
        }
        if beat {
            put(Drum::China, if k == 0 { 1.0 } else { 0.72 }, 0);
        }
    }
    out
}

/// The doom crawl as `grooves.rs` writes it (one of its drummers): a ride
/// on the quarters, the kick on one and twice more, one snare in two
/// bars, laid back and flammed, the floor tom walking into the turn.
fn doom() -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut put = |step: i64, piece: Drum, loud: f64, late: i64| {
        out.push(Stroke {
            step,
            piece,
            loud,
            late,
        });
    };
    for step in (0..32).step_by(4) {
        put(step, Drum::Ride, if step % 8 == 0 { 0.72 } else { 0.45 }, 0);
    }
    put(0, Drum::Kick, 1.0, 0);
    put(10, Drum::Kick, 0.72, 0);
    put(24, Drum::Kick, 0.72, 0);
    put(16, Drum::Snare, 1.0, 2);
    put(16, Drum::Snare, 0.45, 1);
    for (step, loud) in [(28, 0.45), (29, 0.45), (30, 0.72), (31, 0.72)] {
        put(step, Drum::FloorTom, loud, 0);
    }
    out
}

fn ms(x: Option<f64>) -> String {
    x.map_or("-".into(), |x| format!("{:.0}", 1000.0 * x))
}

fn why(w: Why) -> &'static str {
    match w {
        Why::Reach => "out of reach",
        Why::Crowded => "no limb left",
        Why::Fast => "too fast",
    }
}

/// One passage at one tempo by one drummer: the line of counts, and (if
/// `full`) what was left out and each limb's spread.
fn report(name: &str, drummer: &Drummer, strokes: &[Stroke], bpm: f64, full: bool) -> Performance {
    let clock = Clock::straight(bpm);
    let began = Instant::now();
    let p = drummer.perform(strokes, clock);
    let took = began.elapsed().as_secs_f64();
    let kept = p.played.iter().filter(|x| x.from.is_some()).count();
    let added = p.played.len() - kept;
    let rebounds = p.played.iter().filter(|x| x.rebound).count();
    let [hand, foot] = drummer.asked(strokes, clock);
    let fastest: Vec<String> = Limb::ALL.iter().map(|l| ms(p.fastest(*l))).collect();
    println!(
        "{name} {bpm:.0}: written {} played {kept} dropped {} added {added} rebounds {rebounds} \
         faults {} | asked hand {} foot {} ms | allowed hand {} foot {} ms | played {} ms | \
         tired {:.2} {:.2} | planned in {:.1} ms",
        strokes.len(),
        p.dropped.len(),
        p.faults(drummer),
        ms(hand),
        ms(foot),
        ms(Some(drummer.fastest(drummer.limb(false, true), 0.0))),
        ms(Some(drummer.fastest(drummer.limb(true, true), 0.0))),
        fastest.join("/"),
        p.tired.first().copied().unwrap_or(0.0),
        p.tired.get(1).copied().unwrap_or(0.0),
        1000.0 * took,
    );
    if !full {
        return p;
    }
    if !p.dropped.is_empty() {
        let shown: Vec<String> = (p.dropped.iter().take(16))
            .map(|d| {
                let late = if d.stroke.late == 0 { "" } else { "+" };
                format!(
                    "{}{late} {:?} {:.2} ({})",
                    d.stroke.step,
                    d.stroke.piece,
                    d.stroke.loud,
                    why(d.why)
                )
            })
            .collect();
        let more = p.dropped.len().saturating_sub(shown.len());
        let more = if more > 0 {
            format!(", and {more} more")
        } else {
            String::new()
        };
        println!("    left out: {}{more}", shown.join(", "));
    }
    for limb in Limb::ALL {
        if let Some(s) = p.spread(limb) {
            let [l0, l1, l2] = s.loud;
            let [o0, o1, o2] = s.off.map(|x| 1000.0 * x);
            println!(
                "    {}: {} strokes, loud {l0:.2}/{l1:.2}/{l2:.2}, \
                 late {o0:+.1}/{o1:+.1}/{o2:+.1} ms",
                limb.name(),
                s.strokes
            );
        }
    }
    p
}

fn main() {
    let seed = (std::env::args().nth(1))
        .and_then(|a| a.parse::<u64>().ok())
        .unwrap_or(1);
    let drummer = Drummer::new(seed);
    let two_pedals = Drummer {
        double: true,
        ..drummer.clone()
    };
    println!(
        "drummer {seed}: leads {:?}, weak hand {:.2} as loud and {:.1} ms behind, soft strokes \
         to {:.2} under, backbeat {:.1} ms back, feet {:+.1} ms, \
         unsteady {:.1} ms, stamina {:.2}, ghosts {:.2}, drags {:.2}",
        drummer.lead,
        drummer.weak,
        1000.0 * drummer.drag,
        drummer.shade,
        1000.0 * drummer.back,
        1000.0 * drummer.push,
        1000.0 * drummer.steady,
        drummer.stamina,
        drummer.ghosts,
        drummer.drags,
    );
    println!("(loud and late: least/mean/most of the written strokes each limb played)");
    let tempos = [120.0, 140.0, 160.0, 180.0, 200.0, 220.0, 240.0, 260.0];
    let passages: [(&str, Vec<Stroke>, &Drummer); 7] = [
        ("amen", written(AMEN), &drummer),
        ("machine", written(MACHINE), &drummer),
        ("blast", written(BLAST), &drummer),
        ("blast-two-pedals", written(BLAST), &two_pedals),
        ("roll", written(ROLL), &drummer),
        ("five-at-once", written(FIVE), &drummer),
        ("one-hand-32nds", one_hand(), &drummer),
    ];
    for (name, strokes, who) in &passages {
        println!();
        for bpm in tempos {
            report(name, who, strokes, bpm, true);
        }
    }

    println!();
    println!("WRITTEN GROOVES AT THEIR OWN TEMPOS");
    let roller = Drummer {
        gravity: true,
        ..two_pedals.clone()
    };
    for bpm in [170.0, 190.0, 210.0] {
        report("gravity", &drummer, &gravity(), bpm, true);
        report("gravity-two-pedals", &two_pedals, &gravity(), bpm, true);
        report("gravity-two-pedals-and-the-roll", &roller, &gravity(), bpm, true);
    }
    for bpm in [60.0, 80.0] {
        report("doom", &drummer, &doom(), bpm, true);
    }

    println!();
    println!("PLANTED FAULT 1: the body turned off (strokes pass through)");
    let none = Drummer {
        body: false,
        ..drummer.clone()
    };
    for (name, strokes, _) in passages.iter().skip(5) {
        for bpm in [120.0, 240.0] {
            let with = report(&format!("with-body {name}"), &drummer, strokes, bpm, false);
            let without = report(&format!("no-body {name}"), &none, strokes, bpm, false);
            println!(
                "= {name} {bpm:.0}: unplayable {} with the body, {} without; what no body can do \
                 in what was played: {} with, {} without",
                with.dropped.len(),
                without.dropped.len(),
                with.faults(&drummer),
                without.faults(&drummer),
            );
        }
    }

    println!();
    println!("PLANTED FAULT 2: the weak hand, then the leading foot, twice as slow");
    for (name, strokes, who) in passages.iter().take(5) {
        for bpm in [140.0, 180.0, 220.0] {
            let good = who.perform(strokes, Clock::straight(bpm));
            let mut counts = Vec::new();
            for limb in [who.limb(false, false), who.limb(true, true)] {
                let mut slower = Drummer::clone(who);
                if let Some(s) = slower.slow.get_mut(limb.index()) {
                    *s = 2.0;
                }
                let bad = slower.perform(strokes, Clock::straight(bpm));
                counts.push(format!(
                    "{} slow {} (faults {})",
                    limb.name(),
                    bad.dropped.len(),
                    bad.faults(&slower)
                ));
            }
            println!(
                "= {name} {bpm:.0}: left out {} as he is; {}",
                good.dropped.len(),
                counts.join("; ")
            );
        }
    }

    println!();
    println!("TWO DRUMMERS, AND ONE TWICE (the amen at 140, the machine at 150)");
    let pair = [
        ("amen", written(AMEN), 140.0),
        ("machine", written(MACHINE), 150.0),
    ];
    for (name, strokes, bpm) in pair {
        let clock = Clock::straight(bpm);
        let one = Drummer::new(seed).perform(&strokes, clock);
        let again = Drummer::new(seed).perform(&strokes, clock);
        let other = Drummer::new(seed + 1).perform(&strokes, clock);
        let mut both = 0usize;
        let (mut loud, mut late, mut limbs) = (0.0, 0.0, 0usize);
        for a in one.played.iter().filter(|x| x.from.is_some()) {
            if let Some(b) = other.played.iter().find(|x| x.from == a.from) {
                both += 1;
                loud += (a.loud - b.loud).abs();
                late += (a.off - b.off).abs();
                limbs += usize::from(a.limb != b.limb);
            }
        }
        let n = both.max(1) as f64;
        let added = |p: &Performance| p.played.iter().filter(|x| x.from.is_none()).count();
        println!(
            "= {name} {bpm:.0}: the same twice: {}; drummers {seed} and {}: {both} strokes played \
             by both, {limbs} by another limb, loudness apart {:.3} in the mean, \
             lateness {:.1} ms; \
             added {} and {}; left out {} and {}",
            one == again,
            seed + 1,
            loud / n,
            1000.0 * late / n,
            added(&one),
            added(&other),
            one.dropped.len(),
            other.dropped.len(),
        );
    }

    println!();
    println!("A LONG FAST PASSAGE (sixteenths on the snare at 200, 24 bars, by 6 bars)");
    let long: Vec<Stroke> = (0..16 * 24)
        .map(|step| Stroke {
            step,
            piece: Drum::Snare,
            loud: 0.7,
            late: 0,
        })
        .collect();
    let p = report("long-roll", &drummer, &long, 200.0, false);
    for q in 0..4i64 {
        let within = move |x: &&body::Played| (96 * q..96 * (q + 1)).contains(&x.step);
        let part = || p.played.iter().filter(within);
        let n = part().count();
        println!(
            "= bars {}..{}: {n} of 96 played, {} rebounds, loud {:.3} in the mean, late {:+.1} ms",
            6 * q,
            6 * q + 6,
            part().filter(|x| x.rebound).count(),
            part().map(|x| x.loud).sum::<f64>() / n.max(1) as f64,
            1000.0 * part().map(|x| x.off).sum::<f64>() / n.max(1) as f64,
        );
    }
}
