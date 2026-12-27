//! Scratch, never merged: what a string costs, one sort beside another.
//!
//! `KsString` as it is, the ring of BASE-strings.md with its filters at the far
//! end ([`FarRing`]), and the cello's string with its two lines or in one ring
//! (`Str<true>`, its filters at the bridge). Everything in one process: in each
//! round every contender runs once, in an order that turns and is walked
//! backwards every other time, and only ratios within a round are compared.
//! In every table the first is what the others are held against, "itself again"
//! is the same code a second time (what a difference of nothing looks like), and
//! "one more ear" is a planted small cost, to see that such a one is seen.
#![allow(clippy::indexing_slicing)]

use dsp::KsString;
use dsp::cello::string::{Hair, Str};
use dsp::cello::{Body, STOPS, STRINGS, Size, Stop};
use dsp::string::trial::FarRing;
use std::hint::black_box;
use std::time::Instant;

const ROUNDS: usize = 120;

/// The stopping rule, fixed before the first run: a table's far ring, its bridge
/// only heard or under a pickup, is dearer where the middle of its ratios to
/// `KsString` lies over nine tenths of "itself again"'s. Dearer in the same
/// table in all three passes: the design is wrong. (The bridge that gives back,
/// and a pick lying on the string, are told and stop nothing.)
const RULED: [&str; 2] = ["far ring, bridge only heard", "far ring under a pickup"];

/// Seconds that `n` steps take, from a copy of `made`.
fn timed<S: Clone>(made: &S, n: usize, mut step: impl FnMut(&mut S) -> f32) -> f64 {
    let mut s = black_box(made.clone());
    let from = Instant::now();
    let mut sum = 0.0f32;
    for _ in 0..n {
        sum += step(&mut s);
    }
    let took = from.elapsed().as_secs_f64();
    black_box((sum, &s));
    took
}

type Runs<'a> = Vec<(&'static str, Box<dyn FnMut() -> f64 + 'a>)>;

/// The `p`-th part (0..1) of `x` in order.
fn at(x: &[f64], p: f64) -> f64 {
    let mut x = x.to_vec();
    x.sort_by(f64::total_cmp);
    x[((x.len() - 1) as f64 * p).round() as usize]
}

/// `n` steps a run, `rate` steps to a second of what is heard.
fn table(title: &str, n: usize, rate: f64, mut runs: Runs) -> bool {
    let k = runs.len();
    let mut took = vec![Vec::with_capacity(ROUNDS); k];
    for round in 0..ROUNDS + 2 {
        let mut now = vec![0.0; k];
        for j in 0..k {
            let i = (round / 2 + if round % 2 == 0 { j } else { k - 1 - j }) % k;
            now[i] = (runs[i].1)();
        }
        // (The first two only warm the machine.)
        if round >= 2 {
            for (all, t) in took.iter_mut().zip(now) {
                all.push(t);
            }
        }
    }
    println!("\n@T {title}");
    println!(
        "   {:34} {:>8} {:>15} {:>10} {:>8} {:>15} {:>15}",
        "", "ns/step", "(10..90 %)", "us/s heard", "ratio", "(10..90 %)", "there / back"
    );
    let (mut strays, mut dearer) = (1.0, false);
    for (i, (name, _)) in runs.iter().enumerate() {
        let ns: Vec<f64> = took[i].iter().map(|t| t * 1e9 / n as f64).collect();
        let ratio: Vec<f64> = took[i].iter().zip(&took[0]).map(|(a, b)| a / b).collect();
        let half =
            |odd: usize| -> Vec<f64> { ratio.iter().copied().skip(odd).step_by(2).collect() };
        println!(
            "@C {:34} {:8.2} {:7.2}..{:<6.2} {:10.0} {:8.3} {:7.3}..{:<6.3} {:7.3} {:.3}",
            name,
            at(&ns, 0.5),
            at(&ns, 0.1),
            at(&ns, 0.9),
            at(&ns, 0.5) * rate / 1e3,
            at(&ratio, 0.5),
            at(&ratio, 0.1),
            at(&ratio, 0.9),
            at(&half(0), 0.5),
            at(&half(1), 0.5),
        );
        if *name == "itself again" {
            strays = at(&ratio, 0.9);
        }
        if RULED.contains(name) {
            dearer = at(&ratio, 0.5) > strays;
            println!(
                "@S {title}: {name} {:.3} of KsString, which strays to {strays:.3}: {}",
                at(&ratio, 0.5),
                if dearer { "DEARER" } else { "no dearer" }
            );
        }
    }
    dearer
}

const RATE: f32 = 44_100.0;

/// How a plucked string is set for a table.
#[derive(Clone, Copy)]
struct Set {
    hz: f32,
    stiff: f32,
    palm: Option<f32>,
    wear: f32,
    coils: bool,
}

fn plucked(set: Set) -> KsString {
    let ring = if set.palm.is_some() { 0.75 } else { 8.0 };
    let mut s = KsString::new(RATE, 14.0, set.hz, ring, 0.55, 7);
    s.wear(set.wear);
    s.stiffen(set.stiff);
    s.palm(set.palm);
    s.tune(set.hz, ring);
    if set.coils {
        s.listen([0.05, 0.08], set.hz);
    }
    s.plectrum(0.5, 0.1, 0.6, 1.0, false);
    s
}

/// The parts of `x` at `hz` (an amplitude).
fn tone(x: &[f32], hz: f32) -> f64 {
    let w = std::f64::consts::TAU * f64::from(hz / RATE);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let hann = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        re += hann * f64::from(*v) * (w * i as f64).cos();
        im += hann * f64::from(*v) * (w * i as f64).sin();
    }
    re.hypot(im)
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// That the trial ring does all the work and sounds as it should.
fn far_ring_is_the_string() {
    println!("@P the far ring beside KsString: the same samples, sooner by as many as are said");
    let open = Set {
        hz: 110.0,
        stiff: 0.0,
        palm: None,
        wear: 0.0,
        coils: true,
    };
    for (name, set) in [
        ("plain", open),
        (
            "stiff",
            Set {
                stiff: 1e-4,
                ..open
            },
        ),
        (
            "stiff, palm",
            Set {
                stiff: 1e-4,
                palm: Some(1100.0),
                ..open
            },
        ),
        (
            "stiff, palm, wear, 46 Hz",
            Set {
                hz: 46.25,
                stiff: 1.27e-4,
                palm: Some(400.0),
                wear: 4.0,
                coils: true,
            },
        ),
        (
            "stiff, wear, 440 Hz",
            Set {
                hz: 440.0,
                stiff: 1.5e-4,
                palm: None,
                wear: 4.0,
                coils: true,
            },
        ),
    ] {
        let mut a = plucked(set);
        let mut b = FarRing::of(&a);
        let sooner = b.sooner();
        let n = RATE as usize;
        let x: Vec<f32> = (0..n)
            .map(|_| {
                a.run(0.0);
                a.heard()
            })
            .collect();
        let y: Vec<f32> = (0..n)
            .map(|_| {
                b.step();
                b.heard()
            })
            .collect();
        // (The first period is the pick's own, written into the ring at once.)
        let skip = 2 * (RATE / set.hz) as usize;
        let same = x[skip..].iter().zip(&y[skip - sooner..]);
        let off = same.clone().map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        println!(
            "@P   {name:26} sooner {sooner:4}, loudest {:.4}, furthest apart {off:e}",
            x[skip..].iter().fold(0.0f32, |m, v| m.max(v.abs()))
        );
        // Planted: a string with one of its filters left out must not pass for it.
        let mut wrong = FarRing::of(&plucked(Set {
            stiff: 0.0,
            wear: 1.0,
            palm: None,
            ..set
        }));
        let z: Vec<f32> = (0..n)
            .map(|_| {
                wrong.step();
                wrong.heard()
            })
            .collect();
        let off = x[skip..]
            .iter()
            .zip(&z[skip - sooner..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        println!("@P     (planted, other filters: {off:e})");
    }
    // Flesh in the middle: the partials that move there go, the others stay.
    let mut b = FarRing::of(&plucked(open));
    let place = b.place(0.5);
    let mut take = |touched: bool| -> Vec<f32> {
        (0..RATE as usize / 4)
            .map(|_| {
                b.step();
                if touched {
                    b.touch(place, 0.3);
                }
                b.heard()
            })
            .collect()
    };
    let (before, _, after) = (take(false), take(true), take(false));
    let db = |k: f32| 20.0 * (tone(&after, 110.0 * k) / tone(&before, 110.0 * k)).log10();
    println!(
        "@P a finger on its middle for a quarter second: partials 1..6 by {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} dB",
        db(1.0),
        db(2.0),
        db(3.0),
        db(4.0),
        db(5.0),
        db(6.0)
    );
    // And between two samples, whatever the grip, never a gain.
    for (part, grip) in [(0.1, 0.6), (0.1003, 0.6), (0.2517, 1.0), (0.0371, 0.9)] {
        let mut b = FarRing::of(&plucked(open));
        let place = b.place(part);
        let y: Vec<f32> = (0..RATE as usize / 2)
            .map(|_| {
                b.step();
                b.touch(place, grip);
                b.at_bridge()
            })
            .collect();
        println!(
            "@P   touched at {part} by {grip}: from {:.5} to {:.5}",
            rms(&y[..2000]),
            rms(&y[y.len() - 2000..])
        );
    }
    // What the bridge takes, there and here.
    let (mut a, takes) = (
        plucked(Set {
            stiff: 1e-4,
            ..open
        }),
        0.004,
    );
    let mut b = FarRing::of(&a);
    let x: Vec<f32> = (0..RATE as usize)
        .map(|_| {
            let came = a.arrive();
            a.leave(-takes * came);
            came
        })
        .collect();
    let y: Vec<f32> = (0..RATE as usize)
        .map(|_| {
            b.step();
            let came = b.at_bridge();
            b.give(-takes * came);
            came
        })
        .collect();
    for (from, to) in [(2000, 6000), (18_000, 22_000), (40_000, 44_000)] {
        println!(
            "@P a bridge that takes {takes}: level at {from}: KsString {:.5}, far ring {:.5}",
            rms(&x[from..to]),
            rms(&y[from..to])
        );
    }
}

/// A string of the cello's with a finger on it or a bow or both.
fn bowed<const ONE: bool>(size: &Size, rate: f32, k: usize) -> (Str<ONE>, [Stop; STOPS], Hair) {
    let made = size.strings[k];
    let s = Str::<ONE>::new(rate, made, 17 + k as u32);
    let at = s.length(made.hz * 2f32.powf(3.0 / 12.0));
    let (open, a) = (s.open(), 0.3);
    let stops = [Stop { at, firm: 1.0 }, Stop::OFF];
    let hair = Hair {
        speed: 0.2,
        force: 1.0,
        at: 0.07 / size.length * open,
        wide: size.ribbon * 0.6 / size.length * open,
        grit: size.grit,
        spring: size.hair_ea * (1.0 / a + 1.0 / (size.hair - a)),
    };
    (s, stops, hair)
}

const NONE: [Stop; STOPS] = [Stop::OFF; STOPS];

/// That one ring is the two lines, at lengths between samples too. (In single
/// precision the two round differently, so a bowed one parts from the other in
/// time: the first samples are held against each other, then level and sliding.)
fn one_ring_is_two_lines() {
    println!("@P the cello's string in one ring beside its two lines, 88.2 kHz");
    let size = Size::CELLO;
    let rate = 88_200.0;
    for (k, cents) in [(0, 0.0), (0, 2.0), (0, 5.0), (3, 0.0), (3, 2.0), (3, 5.0)] {
        for (name, finger, bow) in [
            ("plucked, open", false, false),
            ("plucked, a finger", true, false),
            ("bowed, a finger", true, true),
        ] {
            let (mut a, stops, hair) = bowed::<false>(&size, rate, k);
            let (mut b, ..) = bowed::<true>(&size, rate, k);
            let hz = size.strings[k].hz * 2f32.powf(cents / 1200.0);
            a.tune(hz);
            b.tune(hz);
            let stops = if finger { stops } else { NONE };
            let (mut x, mut y, mut slid) = (Vec::new(), Vec::new(), [0u32; 2]);
            for i in 0..rate as usize {
                if i < 40 && !bow {
                    a.pull_aside(0.13 * a.open(), 1.0);
                    b.pull_aside(0.13 * b.open(), 1.0);
                }
                let hair = bow.then_some(hair);
                x.push(a.arrive(&stops, hair));
                y.push(b.arrive(&stops, hair));
                a.depart(0.0);
                b.depart(0.0);
                slid[0] += u32::from(a.slip != 0.0);
                slid[1] += u32::from(b.slip != 0.0);
            }
            let apart = |n: usize| {
                let both = x.iter().zip(&y).take(n);
                both.map(|(a, b)| f64::from((a - b).abs()))
                    .fold(0.0, f64::max)
            };
            let loudest = x.iter().take(2000).fold(0.0f32, |m, v| m.max(v.abs()));
            let end = x.len() - 20_000;
            println!(
                "@P   string {k}, {:.3} samples long, {name:18} first 2000 samples: loudest {loudest:.4}, furthest apart {:.1e}; all of them {:.1e}; level at the end {:.6} and {:.6}; slides {:.1} % and {:.1} % of the time",
                a.open(),
                apart(2000),
                apart(x.len()),
                rms(&x[end..]),
                rms(&y[end..]),
                f64::from(slid[0]) / x.len() as f64 * 100.0,
                f64::from(slid[1]) / x.len() as f64 * 100.0,
            );
        }
    }
}

/// Four strings on one body, as `Cello::run` drives them.
#[derive(Clone)]
struct Four<const ONE: bool> {
    strings: Vec<Str<ONE>>,
    body: Body,
    stops: [[Stop; STOPS]; STRINGS],
    hair: [Option<Hair>; STRINGS],
}

impl<const ONE: bool> Four<ONE> {
    /// All four plucked and sounding, and string `under` bowed with a finger
    /// down on it (none: nobody plays).
    fn new(size: &Size, rate: f32, under: Option<usize>) -> Four<ONE> {
        let mut four: Four<ONE> = Four {
            strings: Vec::new(),
            body: Body::of(&size.body, rate, size.strings.map(|s| s.z), 1),
            stops: [NONE; STRINGS],
            hair: [None; STRINGS],
        };
        for k in 0..STRINGS {
            let (s, stops, hair) = bowed::<ONE>(size, rate, k);
            four.strings.push(s);
            if under == Some(k) {
                (four.stops[k], four.hair[k]) = (stops, Some(hair));
            }
        }
        for i in 0..(0.5 * rate) as usize {
            if i < 200 {
                for s in &mut four.strings {
                    s.pull_aside(0.13 * s.open(), 1.0);
                }
            }
            four.step();
        }
        four
    }

    /// How loud it is over `n` steps, and how much of the time a bowed string
    /// of it slides under the hair.
    fn said(&self, n: usize) -> String {
        let (mut four, mut slid) = (self.clone(), 0u32);
        let x: Vec<f32> = (0..n)
            .map(|_| {
                let heard = four.step();
                slid += u32::from(four.strings.iter().any(|s| s.slip != 0.0));
                heard
            })
            .collect();
        let share = f64::from(slid) / n as f64 * 100.0;
        format!("sounds at {:.6}, slides {share:.1} % of the time", rms(&x))
    }

    fn step(&mut self) -> f32 {
        let mut arriving = [0.0f32; STRINGS];
        for ((s, out), (stops, hair)) in self
            .strings
            .iter_mut()
            .zip(&mut arriving)
            .zip(self.stops.iter().zip(&self.hair))
        {
            *out = s.arrive(stops, *hair);
        }
        let (bridge, heard) = self.body.run(arriving);
        for (s, v) in self.strings.iter_mut().zip(&bridge) {
            s.depart(*v);
        }
        heard[0]
    }
}

/// (Second build only.) A small cost of known size: the same string for some
/// steps more, told as if it were as many.
fn known_costs(pass: usize) {
    let n = RATE as usize / 2;
    let a = plucked(Set {
        hz: 110.0,
        stiff: 1e-4,
        palm: None,
        wear: 0.0,
        coils: false,
    });
    table(
        &format!("pass {pass}: known costs, against a wall, stiff, 110 Hz"),
        n,
        f64::from(RATE),
        vec![
            ("KsString", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
            ("itself again", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
            (
                "3 % more steps",
                Box::new(|| timed(&a, n + n * 3 / 100, |s| s.run(0.0))),
            ),
            (
                "6 % more steps",
                Box::new(|| timed(&a, n + n * 6 / 100, |s| s.run(0.0))),
            ),
        ],
    );
}

fn bowed_tables(pass: usize) {
    // Every sort of string on one note at one rate, each with four stiffness
    // filters, and nobody touching it.
    let n = RATE as usize / 2;
    let a = plucked(Set {
        hz: 110.0,
        stiff: 5e-5,
        palm: None,
        wear: 0.0,
        coils: false,
    });
    let far = FarRing::of(&a);
    let made = dsp::cello::Strung {
        hz: 110.0,
        ..Size::CELLO.strings[1]
    };
    let (mut two, mut one) = (
        Str::<false>::new(RATE, made, 1),
        Str::<true>::new(RATE, made, 1),
    );
    for _ in 0..4000 {
        two.pull_aside(20.0, 0.1);
        one.pull_aside(20.0, 0.1);
        two.arrive(&NONE, None);
        one.arrive(&NONE, None);
        two.depart(0.0);
        one.depart(0.0);
    }
    table(
        &format!("pass {pass}: every sort, 110 Hz at 44.1 kHz, ringing"),
        n,
        f64::from(RATE),
        vec![
            (
                "KsString",
                Box::new(|| {
                    timed(&a, n, |s| {
                        let came = s.arrive();
                        s.leave(black_box(0.0));
                        came
                    })
                }),
            ),
            (
                "itself again",
                Box::new(|| {
                    timed(&a, n, |s| {
                        let came = s.arrive();
                        s.leave(black_box(0.0));
                        came
                    })
                }),
            ),
            (
                "far ring",
                Box::new(|| {
                    timed(&far, n, |s| {
                        s.step();
                        let came = s.at_bridge();
                        s.give(black_box(0.0));
                        came
                    })
                }),
            ),
            (
                "cello's, two lines",
                Box::new(|| {
                    timed(&two, n, |s| {
                        let came = s.arrive(black_box(&NONE), None);
                        s.depart(black_box(0.0));
                        came
                    })
                }),
            ),
            (
                "cello's, one ring",
                Box::new(|| {
                    timed(&one, n, |s| {
                        let came = s.arrive(black_box(&NONE), None);
                        s.depart(black_box(0.0));
                        came
                    })
                }),
            ),
        ],
    );
    // As played: twice the rate for the cello, once for the one called low.
    for size in [Size::CELLO, Size::LOW] {
        let rate = RATE * size.over as f32;
        let n = rate as usize / 4;
        for (name, under) in [
            ("all four ring", None),
            ("the lowest bowed", Some(0)),
            ("the highest bowed", Some(3)),
        ] {
            let two = Four::<false>::new(&size, rate, under);
            let one = Four::<true>::new(&size, rate, under);
            let body = Body::of(&size.body, rate, size.strings.map(|s| s.z), 1);
            if pass == 1 {
                println!(
                    "@P {} {name}: two lines {}; one ring {}",
                    size.name,
                    two.said(n),
                    one.said(n)
                );
            }
            let hz = size.strings[2].hz / rate;
            table(
                &format!("pass {pass}: {}, four strings on a body, {name}", size.name),
                n,
                f64::from(rate),
                vec![
                    ("two lines", Box::new(|| timed(&two, n, |s| s.step()))),
                    ("itself again", Box::new(|| timed(&two, n, |s| s.step()))),
                    ("one ring", Box::new(|| timed(&one, n, |s| s.step()))),
                    (
                        "the body alone",
                        Box::new(|| {
                            timed(&(body.clone(), 0.0f32), n, |(b, at)| {
                                *at = (*at + hz).fract();
                                let x =
                                    black_box([0.01 * *at, 0.001 * *at, 0.3 - 0.3 * *at, 0.002]);
                                b.run(x).1[0]
                            })
                        }),
                    ),
                ],
            );
        }
    }
}

/// Whether each ruled table's far ring was dearer.
fn plucked_tables(pass: usize) -> Vec<bool> {
    let mut dearer = Vec::new();
    let n = RATE as usize / 2;
    let rate = f64::from(RATE);
    let open = Set {
        hz: 110.0,
        stiff: 1e-4,
        palm: None,
        wear: 0.0,
        coils: false,
    };
    for (name, set) in [
        ("plain, 110 Hz", Set { stiff: 0.0, ..open }),
        ("stiff, 110 Hz", open),
        ("stiff, 440 Hz", Set { hz: 440.0, ..open }),
        (
            "stiff, palm, 46 Hz",
            Set {
                hz: 46.25,
                palm: Some(1100.0),
                ..open
            },
        ),
    ] {
        let a = plucked(set);
        let b = FarRing::of(&a);
        table(
            &format!("pass {pass}: on a bridge, {name}"),
            n,
            rate,
            vec![
                (
                    "KsString",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            let came = s.arrive();
                            s.leave(black_box(-0.004) * came);
                            came
                        })
                    }),
                ),
                (
                    "itself again",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            let came = s.arrive();
                            s.leave(black_box(-0.004) * came);
                            came
                        })
                    }),
                ),
                (
                    "far ring, bridge gives back",
                    Box::new(|| {
                        timed(&b, n, |s| {
                            s.step();
                            let came = s.at_bridge();
                            s.give(black_box(-0.004) * came);
                            came
                        })
                    }),
                ),
            ],
        );
        // (Neither is given anything back: the same terms for both.)
        dearer.push(table(
            &format!("pass {pass}: against a wall, {name}"),
            n,
            rate,
            vec![
                ("KsString", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
                ("itself again", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
                (
                    "one more ear",
                    Box::new(|| timed(&a, n, |s| s.run(0.0) + s.pickup(black_box(0.1), 110.0))),
                ),
                (
                    "far ring, bridge only heard",
                    Box::new(|| {
                        timed(&b, n, |s| {
                            s.step();
                            s.at_bridge()
                        })
                    }),
                ),
            ],
        ));
    }
    let coils = Set {
        coils: true,
        ..open
    };
    for (name, set) in [
        (
            "lead: stiff, wear, 440 Hz",
            Set {
                hz: 440.0,
                wear: 4.0,
                ..coils
            },
        ),
        (
            "riff: stiff, palm, 46 Hz",
            Set {
                hz: 46.25,
                palm: Some(1100.0),
                ..coils
            },
        ),
        ("riff: stiff, open, 110 Hz", coils),
    ] {
        let a = plucked(set);
        let b = FarRing::of(&a);
        let place = b.place(0.1);
        dearer.push(table(
            &format!("pass {pass}: under a pickup, {name}"),
            n,
            rate,
            vec![
                (
                    "KsString",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            s.run(0.0);
                            s.heard()
                        })
                    }),
                ),
                (
                    "itself again",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            s.run(0.0);
                            s.heard()
                        })
                    }),
                ),
                (
                    "one more ear",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            s.run(0.0);
                            s.heard() + s.pickup(black_box(0.1), 110.0)
                        })
                    }),
                ),
                (
                    "far ring under a pickup",
                    Box::new(|| {
                        timed(&b, n, |s| {
                            s.step();
                            s.heard()
                        })
                    }),
                ),
                (
                    "KsString, a pick lies on it",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            s.run(0.0);
                            s.brush(0.1, black_box(0.05));
                            s.heard()
                        })
                    }),
                ),
                (
                    "far ring, a pick lies on it",
                    Box::new(|| {
                        timed(&b, n, |s| {
                            s.step();
                            s.touch(black_box(place), black_box(0.05));
                            s.heard()
                        })
                    }),
                ),
            ],
        ));
    }
    dearer
}

/// Why a pickup may cost five times as much on one machine: sound that has died
/// away, or a whole number read as a float. Every one of them the same code but
/// for what is said.
fn why(pass: usize) {
    let n = RATE as usize / 2;
    let set = Set {
        hz: 110.0,
        stiff: 1e-4,
        palm: None,
        wear: 0.0,
        coils: true,
    };
    let loud = plucked(set);
    let after = |seconds: usize| {
        let mut s = loud.clone();
        let (mut most, mut small) = (0.0f32, 0u32);
        for i in 0..seconds * RATE as usize {
            s.run(0.0);
            let heard = s.heard();
            small += u32::from(heard.is_subnormal());
            if i + 4410 > seconds * RATE as usize {
                most = most.max(heard.abs());
            }
        }
        if pass == 1 {
            println!("@P after {seconds} s: still {most:e} loud, {small} subnormal samples so far");
        }
        s
    };
    // (It rings 8 s to -60 dB, and is nothing at -480.)
    let (old, older, last) = (after(8), after(40), after(62));
    let far = FarRing::of(&loud);
    table(
        &format!("pass {pass}: why, under a pickup, stiff, 110 Hz"),
        n,
        f64::from(RATE),
        vec![
            (
                "KsString",
                Box::new(|| {
                    timed(&loud, n, |s| {
                        s.run(0.0);
                        s.heard()
                    })
                }),
            ),
            (
                "itself again",
                Box::new(|| {
                    timed(&loud, n, |s| {
                        s.run(0.0);
                        s.heard()
                    })
                }),
            ),
            (
                "KsString, 60 dB down",
                Box::new(|| {
                    timed(&old, n, |s| {
                        s.run(0.0);
                        s.heard()
                    })
                }),
            ),
            (
                "KsString, 300 dB down",
                Box::new(|| {
                    timed(&older, n, |s| {
                        s.run(0.0);
                        s.heard()
                    })
                }),
            ),
            (
                "KsString, 465 dB down",
                Box::new(|| {
                    timed(&last, n, |s| {
                        s.run(0.0);
                        s.heard()
                    })
                }),
            ),
            (
                "KsString, no pickup",
                Box::new(|| timed(&loud, n, |s| s.run(0.0))),
            ),
            (
                "one real subnormal a step",
                Box::new(|| {
                    timed(&loud, n, |s| {
                        s.run(0.0) + black_box(1e-40f32) * black_box(0.7f32)
                    })
                }),
            ),
            (
                "far ring",
                Box::new(|| {
                    timed(&far, n, |s| {
                        s.step();
                        s.heard()
                    })
                }),
            ),
        ],
    );
}

/// Which processor this is, and the program itself, to be read afterwards.
fn who() {
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let name = cpu.lines().find(|l| l.starts_with("model name"));
    println!("@P processor {}", name.unwrap_or("unknown"));
    let kept = std::env::current_exe().and_then(|exe| std::fs::copy(exe, "string_cost.exe"));
    println!("@P program kept: {}", kept.is_ok());
}

/// Whether the far ring's one look more, at its bridge, is all that parts it from
/// KsString on a plain string.
fn one_look_more(pass: usize) {
    let n = RATE as usize / 2;
    for (name, stiff) in [("plain", 0.0), ("stiff", 1e-4)] {
        let a = plucked(Set {
            hz: 110.0,
            stiff,
            palm: None,
            wear: 0.0,
            coils: false,
        });
        let b = FarRing::of(&a);
        let half = black_box(200usize);
        table(
            &format!("pass {pass}: one look more, {name}"),
            n,
            f64::from(RATE),
            vec![
                ("KsString", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
                ("itself again", Box::new(|| timed(&a, n, |s| s.run(0.0)))),
                (
                    "KsString, one look more",
                    Box::new(|| {
                        timed(&a, n, |s| {
                            s.run(0.0);
                            s.look(half)
                        })
                    }),
                ),
                (
                    "far ring, as it was",
                    Box::new(|| {
                        timed(&b, n, |s| {
                            s.step();
                            s.at_bridge()
                        })
                    }),
                ),
            ],
        );
    }
}

fn main() {
    who();
    far_ring_is_the_string();
    one_ring_is_two_lines();
    for pass in 1..=3 {
        why(pass);
        known_costs(pass);
        plucked_tables(pass);
        one_look_more(pass);
    }
    bowed_tables(1);
}
