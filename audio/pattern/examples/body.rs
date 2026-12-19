//! The drummer's body on a bench.
//!
//! With no arguments: every break family as it is written, at the ends
//! of its own tempo range, with the flags it would be wired with (played
//! of written, what was left out and why, the fastest repetition asked,
//! allowed and played, loudness and lateness by limb); the same passages
//! and some impossible ones across tempos; the planted faults (the body
//! off, a limb twice as slow, a plan made by wrong rules, each read by the
//! audit); twelve drummers two by two (how many pairs a listener could
//! tell apart, and by what); and twelve drummers on a long fast passage.
//!
//! With `--passage`, a passage of your own at tempos of your own:
//!
//! ```text
//! cargo run --release -p pattern --example body -- [SEED] [--tempos 120,140,...]
//!     [--double] [--gravity] [--plain] [--repeat N]
//!     [--passage k@1:0,8 s@1:4,12 h@0.5:0-15 g@0.3:7,9+4 ...]
//! ```
//!
//! A passage is words of `PIECE@LOUD:STEPS`: the piece by the kit's own
//! words (`k s g cl h o rd cr ch t1 t2 t3 ...`), how loud (0 to 1; 0.7 if
//! left out), and its sixteenths, each a number, a range `0-15`, or a
//! number and `+N` eighths of a sixteenth late. `--repeat N` plays its
//! bars N times over.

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

/// Trap as `grooves.rs` writes it (one of its drummers): the hats in
/// eighths with a roll inside a sixteenth twice a bar, the kick on one
/// and after, snare and clap on three.
fn trap() -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut put = |step: i64, piece: Drum, loud: f64, late: i64| {
        out.push(Stroke {
            step,
            piece,
            loud,
            late,
        });
    };
    for step in (0..32).step_by(2) {
        put(step, Drum::Hat, if step % 4 == 0 { 0.72 } else { 0.45 }, 0);
    }
    for o in [0, 16] {
        put(o, Drum::Kick, 1.0, 0);
        for k in [6, 10, 11] {
            put(o + k, Drum::Kick, 0.72, 0);
        }
        put(o + 8, Drum::Snare, 1.0, 0);
        put(o + 8, Drum::Clap, 0.72, 0);
        put(o + 2, Drum::Hat, 0.45, 4);
        put(o + 12, Drum::Hat, 0.45, 3);
        put(o + 12, Drum::Hat, 0.45, 5);
    }
    out
}

/// Half time as `grooves.rs` writes it (one of its drummers): the kick on
/// one, the snare on three, hats on the off-beat eighths, an open hat
/// closing each bar, ghosts, kicks pushed into the second bar.
fn half_time() -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut put = |step: i64, piece: Drum, loud: f64| {
        out.push(Stroke {
            step,
            piece,
            loud,
            late: 0,
        });
    };
    for step in (0..32).filter(|s| s % 4 == 2 && *s != 14) {
        put(step, Drum::Hat, if step == 6 { 0.72 } else { 0.45 });
    }
    for o in [0, 16] {
        put(o, Drum::Kick, 1.0);
        put(o + 8, Drum::Snare, 1.0);
        put(o + 14, Drum::OpenHat, 0.45);
        put(o + 5, Drum::Ghost, 0.3);
        put(o + 13, Drum::Ghost, 0.3);
    }
    for step in [11, 19, 30] {
        put(step, Drum::Kick, 0.72);
    }
    out
}

/// Rhythmic noise as `grooves.rs` writes it (one of its drummers): a kick
/// on every beat and one more, chinas in a figure, a snare on two and a
/// burst late in the bar, rattling in the last.
fn noise() -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut put = |step: i64, piece: Drum, loud: f64, late: i64| {
        out.push(Stroke {
            step,
            piece,
            loud,
            late,
        });
    };
    for o in [0, 16] {
        for k in [0, 4, 8, 12] {
            put(o + k, Drum::Kick, 1.0, 0);
        }
        put(o + 10, Drum::Kick, 0.72, 0);
        for (n, k) in [3, 6, 11, 14].into_iter().enumerate() {
            put(o + k, Drum::China, if n == 0 { 1.0 } else { 0.72 }, 0);
        }
        put(o + 12, Drum::Snare, 1.0, 0);
        put(o + 4, Drum::Snare, 0.72, 0);
    }
    put(28, Drum::Snare, 0.72, 3);
    put(28, Drum::Snare, 0.72, 5);
    out
}

/// The thall stomp as `grooves.rs` writes it (one of its drummers): half
/// time, a china on every beat, under it a kick cell of seven sixteenths
/// chugging against the bar.
fn stomp() -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut put = |step: i64, piece: Drum, loud: f64| {
        out.push(Stroke {
            step,
            piece,
            loud,
            late: 0,
        });
    };
    for step in 0..32i64 {
        if step % 4 == 0 {
            put(step, Drum::China, if step % 8 == 0 { 1.0 } else { 0.72 });
        }
        if [0, 1, 3, 4].contains(&(step % 7)) {
            put(step, Drum::Kick, if step % 7 == 0 { 1.0 } else { 0.72 });
        }
    }
    put(8, Drum::Snare, 1.0);
    put(24, Drum::Snare, 1.0);
    put(23, Drum::Ghost, 0.3);
    out
}

/// A passage from its words (`PIECE@LOUD:STEPS`), or what is wrong with
/// one of them.
fn passage(words: &[String]) -> Result<Vec<Stroke>, String> {
    let mut out = Vec::new();
    for word in words {
        let bad = || format!("`{word}` is not PIECE@LOUD:STEPS");
        let (what, steps) = word.split_once(':').ok_or_else(bad)?;
        let (piece, loud) = what.split_once('@').unwrap_or((what, "0.7"));
        let piece = Drum::named(piece).ok_or_else(|| format!("no piece is called `{piece}`"))?;
        let loud: f64 = loud.parse().map_err(|_| bad())?;
        for item in steps.split(',') {
            let (item, late) = item.split_once('+').unwrap_or((item, "0"));
            let late: i64 = late.parse().map_err(|_| bad())?;
            let (from, to) = item.split_once('-').unwrap_or((item, item));
            let from: i64 = from.parse().map_err(|_| bad())?;
            let to: i64 = to.parse().map_err(|_| bad())?;
            out.extend((from..=to).map(|step| Stroke {
                step,
                piece,
                loud,
                late,
            }));
        }
    }
    Ok(out)
}

/// `strokes` played `times` over, bar after bar.
fn repeated(strokes: &[Stroke], times: i64) -> Vec<Stroke> {
    let last = strokes.iter().map(|s| s.step).max().unwrap_or(0);
    let bars = last.div_euclid(16) + 1;
    (0..times.max(1))
        .flat_map(|k| {
            strokes.iter().map(move |s| Stroke {
                step: s.step + 16 * bars * k,
                ..*s
            })
        })
        .collect()
}

/// A beat and a roll: four bars of rock, then two of sixteenths on the
/// snare with a kick on the halves.
fn beat_and_roll() -> Vec<Stroke> {
    let mut words: Vec<String> = Vec::new();
    for bar in 0..4 {
        let o = 16 * bar;
        for k in [0, 2, 4, 6, 8, 10, 12, 14] {
            words.push(format!("h@{}:{}", if k % 4 == 0 { 0.6 } else { 0.5 }, o + k));
        }
        words.push(format!("k@1:{},{}", o, o + 8));
        words.push(format!("s@1:{},{}", o + 4, o + 12));
    }
    for k in 64..96 {
        words.push(format!("s@{}:{k}", if k % 4 == 0 { 1.0 } else { 0.7 }));
    }
    words.push("k@1:64,72,80,88".into());
    passage(&words).unwrap_or_default()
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

/// What the audit found, by kind, or `0`.
fn faults(p: &Performance, drummer: &Drummer) -> String {
    let f = p.audit(drummer);
    if f.total() == 0 {
        return "0".into();
    }
    format!(
        "{} (reach {} pace {} bounce {} travel {} crossed {} hat-foot {} loud {})",
        f.total(),
        f.reach,
        f.pace,
        f.bounce,
        f.travel,
        f.crossed,
        f.hat_foot,
        f.loud
    )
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
        faults(&p, drummer),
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

/// A break family as it would be wired: its groove, the ends of its own
/// tempo range, and the flags.
struct Family {
    name: &'static str,
    strokes: Vec<Stroke>,
    tempos: [f64; 2],
    double: bool,
    gravity: bool,
    /// Its kit is a machine: the wiring would pass it through.
    machine: bool,
}

fn families() -> Vec<Family> {
    let family = |name, strokes, tempos, (double, gravity, machine)| Family {
        name,
        strokes,
        tempos,
        double,
        gravity,
        machine,
    };
    vec![
        family("amen", written(AMEN), [130.0, 140.0], (false, false, false)),
        family("machine", written(MACHINE), [140.0, 160.0], (false, false, true)),
        family("doom", doom(), [60.0, 80.0], (false, false, false)),
        family("trap", trap(), [130.0, 150.0], (false, false, true)),
        family("half-time", half_time(), [160.0, 176.0], (false, false, false)),
        family("noise", noise(), [125.0, 145.0], (false, false, true)),
        family("gravity", gravity(), [170.0, 210.0], (true, true, false)),
        family("stomp", stomp(), [130.0, 150.0], (true, false, false)),
    ]
}

/// The least, the middle and the most of `xs`.
fn three(xs: &mut [f64]) -> [f64; 3] {
    xs.sort_by(f64::total_cmp);
    let at = |k: usize| xs.get(k).copied().unwrap_or(0.0);
    [at(0), at(xs.len() / 2), at(xs.len().saturating_sub(1))]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let after = |name: &str| -> Vec<String> {
        (args.iter().skip_while(|a| *a != name).skip(1))
            .take_while(|a| !a.starts_with("--"))
            .cloned()
            .collect()
    };
    let seed = (args.first())
        .and_then(|a| a.parse::<u64>().ok())
        .unwrap_or(1);
    let tempos: Vec<f64> = (after("--tempos").first())
        .map(|t| t.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![120.0, 140.0, 160.0, 180.0, 200.0, 220.0, 240.0, 260.0]);
    let mut drummer = Drummer::new(seed);
    drummer.double = flag("--double");
    drummer.gravity = flag("--gravity");
    if flag("--plain") {
        drummer = drummer.plain();
    }
    println!(
        "drummer {seed}: leads {:?}, weak hand {:.2} as loud and {:.1} ms behind, soft strokes \
         to {:.2} under, backbeat {:.1} ms back, feet {:+.1} ms, unsteady {:.1} ms on a clock \
         that wanders {:.1} ms, leans {:+.1}/{:+.1}/{:+.1}/{:+.1} ms on the sixteenths, stamina \
         {:.2}, ghosts {:.2}, drags {:.2}, sticking (owns, turns, doubles) {:.2} {:.2} {:.2}",
        drummer.lead,
        drummer.weak,
        1000.0 * drummer.drag,
        drummer.shade,
        1000.0 * drummer.back,
        1000.0 * drummer.push,
        1000.0 * drummer.steady,
        1000.0 * drummer.sway,
        1000.0 * drummer.lean.first().copied().unwrap_or(0.0),
        1000.0 * drummer.lean.get(1).copied().unwrap_or(0.0),
        1000.0 * drummer.lean.get(2).copied().unwrap_or(0.0),
        1000.0 * drummer.lean.get(3).copied().unwrap_or(0.0),
        drummer.stamina,
        drummer.ghosts,
        drummer.drags,
        drummer.owns,
        drummer.turns,
        drummer.doubles,
    );
    println!("(loud and late: least/mean/most of the written strokes each limb played)");

    let words = after("--passage");
    if !words.is_empty() {
        let times = (after("--repeat").first())
            .and_then(|n| n.parse().ok())
            .unwrap_or(1);
        match passage(&words) {
            Ok(strokes) => {
                let strokes = repeated(&strokes, times);
                for bpm in &tempos {
                    report("passage", &drummer, &strokes, *bpm, true);
                }
            }
            Err(why) => println!("{why}"),
        }
        return;
    }

    println!();
    println!("EVERY FAMILY AT THE ENDS OF ITS OWN TEMPO RANGE, AS IT WOULD BE WIRED");
    for f in families() {
        let who = Drummer {
            double: f.double,
            gravity: f.gravity,
            ..drummer.clone()
        };
        let flags = match (f.machine, f.double, f.gravity) {
            (true, ..) => "a machine's kit: wired with `body: false`; here as a body would",
            (_, true, true) => "double: true, gravity: true",
            (_, true, false) => "double: true",
            _ => "no flags",
        };
        println!("- {} ({flags})", f.name);
        for bpm in f.tempos {
            report(f.name, &who, &f.strokes, bpm, true);
        }
    }

    let two_pedals = Drummer {
        double: true,
        ..drummer.clone()
    };
    let passages: [(&str, Vec<Stroke>, &Drummer); 7] = [
        ("amen", written(AMEN), &drummer),
        ("machine", written(MACHINE), &drummer),
        ("blast", written(BLAST), &drummer),
        ("blast-two-pedals", written(BLAST), &two_pedals),
        ("roll", written(ROLL), &drummer),
        ("five-at-once", written(FIVE), &drummer),
        ("one-hand-32nds", one_hand(), &drummer),
    ];
    println!();
    println!("ACROSS TEMPOS");
    for (name, strokes, who) in &passages {
        for bpm in &tempos {
            report(name, who, strokes, *bpm, false);
        }
    }

    println!();
    println!("PLANTED FAULT 1: the body turned off (strokes pass through)");
    let none = Drummer {
        body: false,
        ..drummer.clone()
    };
    for (name, strokes, _) in passages.iter().skip(5) {
        for bpm in [120.0, 240.0] {
            let clock = Clock::straight(bpm);
            let with = drummer.perform(strokes, clock);
            let without = none.perform(strokes, clock);
            println!(
                "= {name} {bpm:.0}: unplayable {} with the body, {} without; what no body can do \
                 in what was played: {} with, {} without",
                with.dropped.len(),
                without.dropped.len(),
                faults(&with, &drummer),
                faults(&without, &drummer),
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
                    faults(&bad, &slower)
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
    println!("PLANTED FAULT 3: a plan made by wrong rules, read by an honest body's audit");
    let honest = drummer.clone().plain();
    let wrong: [(&str, Drummer); 3] = [
        (
            "limbs a third too fast",
            Drummer {
                slow: [0.7; 4],
                ..honest.clone()
            },
        ),
        (
            "a second pedal that is not there",
            Drummer {
                double: true,
                ..honest.clone()
            },
        ),
        (
            "a gravity roll he has not got",
            Drummer {
                gravity: true,
                ..honest.clone()
            },
        ),
    ];
    for (what, cheat) in &wrong {
        for (name, strokes, bpm) in [
            ("roll", written(ROLL), 260.0),
            ("blast", written(BLAST), 220.0),
            ("gravity", gravity(), 190.0),
        ] {
            let p = cheat.perform(&strokes, Clock::straight(bpm));
            println!(
                "= {what}, {name} {bpm:.0}: his own audit {}, the honest one {}",
                faults(&p, cheat),
                faults(&p, &honest),
            );
        }
    }

    println!();
    println!("TWELVE DRUMMERS, TWO BY TWO");
    for (name, strokes, bpm) in [
        ("amen", written(AMEN), 138.0),
        ("beat-and-roll", beat_and_roll(), 130.0),
        ("gravity", gravity(), 190.0),
    ] {
        let clock = Clock::straight(bpm);
        let all: Vec<Performance> = (0..12)
            .map(|k| Drummer::new(seed + k).perform(&strokes, clock))
            .collect();
        let again = Drummer::new(seed).perform(&strokes, clock);
        let (mut pairs, mut heard, mut limbs, mut added, mut felt) = (0, 0, 0, 0, 0);
        let mut feels = Vec::new();
        for (i, a) in all.iter().enumerate() {
            for b in all.iter().skip(i + 1) {
                let d = a.differs(b);
                pairs += 1;
                heard += usize::from(d.heard());
                limbs += usize::from(d.limbs > 0);
                added += usize::from(d.added >= 2);
                felt += usize::from(d.feel >= body::HEARD);
                feels.push(1000.0 * d.feel);
            }
        }
        let [least, middle, most] = three(&mut feels);
        println!(
            "= {name} {bpm:.0}: of {pairs} pairs {heard} can be told apart: {limbs} by a limb or \
             a rebound, {added} by added strokes, {felt} by feel ({:.0} ms or more); feel apart \
             {least:.1}/{middle:.1}/{most:.1} ms (least/middle/most); drummer {seed} twice the \
             same: {}",
            1000.0 * body::HEARD,
            all.first() == Some(&again),
        );
    }

    println!();
    println!("TWELVE DRUMMERS ON A LONG FAST PASSAGE (sixteenths on the snare at 200, 24 bars)");
    let long: Vec<Stroke> = (0..16 * 24)
        .map(|step| Stroke {
            step,
            piece: Drum::Snare,
            loud: 0.7,
            late: 0,
        })
        .collect();
    let mut ratios = Vec::new();
    for k in 0..12 {
        let who = Drummer::new(seed + k).plain();
        let p = who.perform(&long, Clock::straight(200.0));
        let part = |from: i64, to: i64| {
            let mine = || p.played.iter().filter(move |x| (16 * from..16 * to).contains(&x.step));
            let n = mine().count().max(1) as f64;
            (
                mine().map(|x| x.loud).sum::<f64>() / n,
                1000.0 * mine().map(|x| x.off).sum::<f64>() / n,
                mine().filter(|x| x.rebound).count(),
                mine().count(),
            )
        };
        let (early, late) = (part(0, 4), part(20, 24));
        ratios.push(late.0 / early.0);
        println!(
            "= drummer {}: stamina {:.2}, doubles {:.2}: bars 0..4 loud {:.3} late {:+.1} ms \
             rebounds {} of {}; bars 20..24 loud {:.3} late {:+.1} ms rebounds {} of {}; \
             tired {:.2}; faults {}",
            seed + k,
            who.stamina,
            who.doubles,
            early.0,
            early.1,
            early.2,
            early.3,
            late.0,
            late.1,
            late.2,
            late.3,
            p.tired.first().copied().unwrap_or(0.0),
            faults(&p, &who),
        );
    }
    let [least, middle, most] = three(&mut ratios);
    println!("= the last four bars as loud as the first: {least:.2}/{middle:.2}/{most:.2}");
}
