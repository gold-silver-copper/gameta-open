//! The physical cello on the bench, and its family: a bow held steady on a
//! string, and what is measured of it. Not music: the numbers a bowed
//! string is known by, read off the model, for each size it is made in.
//!
//! ```text
//! cello-lab [OUT.wav] [--size violin,viola,cello,bass|all] [SECTIONS] [--with KEY=A,B,..]
//! ```
//!
//! `--count` counts the player's well-bowed notes, `--fresh` each by a player
//! who plays it alone, `--bare` under a bow without a player, `--sung` on a
//! string that already sings; with `--each` every value
//! of `--with` is tried alone, the rest as it is.
//!
//! `--ear` prints what a player learns of a size by ear ([`dsp::cello::Ear`]),
//! the mean of the instruments of `--seed`.
//!
//! With no section named it prints the first four (in tune, the weights a
//! string takes, the bridge, a note left alone) and writes a scale to
//! `OUT.wav`. The sections, any number of them, each run for each size:
//! `--start` (a hundred varied starts: how many settle to one slip a
//! period), `--clean` (steady notes by weight), `--laws` (what the tests
//! ask), `--tuning` (how far from its note each semitone of each string
//! sounds), `--scale` (a player's scale after one rehearsal), `--weights`,
//! `--attacks`, `--spectrum`, and `--notes` (what a recording of the
//! instrument has: the player's separate notes up each string, three
//! semitones apart, very soft, plain and very loud, into `OUT.wav`, and the
//! string's own pull on the bridge and the hair's slipping beside it). `--rows` prints every start of `--start`;
//! `--seed N,M,..` is other instruments of the same size, each in turn.
//!
//! `--with` tries a player's figure at other values (`plain`, `place`,
//! `weight`, `bite`, `rise`: [`dsp::cello::Playing`]): every section is run
//! for every combination of the values given, so that one run shows how a
//! size wants to be played. It also tries strings that lose more or less
//! of their top than the size's own, to show what that figure decides:
//! `ring` and `top` (times every string's ring at 2 kHz, and its top),
//! `ring3` and `top3` (the top string's alone); and a bow whose hair is
//! narrower or stiffer, on strings that twist less: `ribbon`, `stretch`
//! (times the hair's width and its stiffness), `twist` (times how hard
//! the strings are to twist), `flat` (how much of the hair's width lies on the string), `grit` (its
//! rosin's); `spread` (how much
//! brighter each string is than the one under it); and the body's `hill`,
//! `bridge`, `solid`, `bounce`, `plates` and
//! `ready` (times how readily the bridge moves it: [`dsp::cello::Wood`]). `--notes`
//! writes a file for every size and combination, its hand rocking by `--vibrato`
//! (0 where nothing is said). `--only N` keeps `--tuning`, `--settle` and
//! `--weights` to string N.

use std::process::ExitCode;

use dsp::cello::{Ask, Bow, Cellist, Cello, Hand, STRINGS, Size, Stop, one_slip, player};

const RATE: f32 = 88_200.0;

/// A steady stroke on `string` stopped at `hz` (its open pitch: open):
/// `seconds` of it, what the bridge is pulled by on that string, the
/// microphones, and the slips a period it settles to.
struct Take {
    pull: Vec<f32>,
    heard: Vec<[f32; 2]>,
    slips: Vec<bool>,
}

/// A hand with one finger down on `string` for it to sound `hz` (none at
/// its open pitch).
fn stopped(cello: &Cello, string: usize, hz: f32) -> Hand {
    let mut hand = Hand::OFF;
    if hz > cello.size().hz(string) * 1.001
        && let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut())
    {
        *stop = Stop {
            at: cello.stop(string, hz),
            firm: 1.0,
        };
    }
    hand
}

fn stroke(cello: &mut Cello, string: usize, hz: f32, bow: Bow, seconds: f32) -> Take {
    let hand = stopped(cello, string, hz);
    let n = (seconds * RATE) as usize;
    let mut take = Take {
        pull: Vec::with_capacity(n),
        heard: Vec::with_capacity(n),
        slips: Vec::with_capacity(n),
    };
    for i in 0..n {
        // (The bow comes up to its speed and weight in 30 ms.)
        let up = (i as f32 / (0.03 * RATE)).min(1.0);
        let now = Bow {
            speed: bow.speed * up,
            ..bow
        };
        let heard = cello.run(&now, &hand);
        let (_, slip, pull) = cello.felt(string);
        take.pull.push(pull);
        take.heard.push(heard);
        take.slips.push(slip != 0.0);
    }
    take
}

/// The pitch of `x` near `hz` (Hz), by the lag at which it is most like
/// itself.
fn pitch(x: &[f32], hz: f32) -> f32 {
    let like = |lag: usize| -> f32 {
        let n = x.len().saturating_sub(lag);
        x.iter().zip(x.iter().skip(lag)).take(n).map(|(a, b)| a * b).sum()
    };
    let (lo, hi) = ((RATE / (hz * 1.12)) as usize, (RATE / (hz / 1.12)) as usize);
    let best = (lo..=hi).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap_or(lo);
    // (Between samples: the top of the parabola through three lags.)
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    let off = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12);
    RATE / (best as f32 + off)
}

/// How many times a period the string lets go of the hair, over `x`: a
/// slip that the hair catches for less than a twentieth of a period and
/// loses again is one slip, not two.
fn slips_a_period(slips: &[bool], hz: f32) -> f32 {
    let mend = (0.05 * RATE / hz) as usize;
    let (mut starts, mut stuck_for, mut slipping) = (0, mend + 1, false);
    for s in slips {
        if *s {
            if !slipping && stuck_for > mend {
                starts += 1;
            }
            (slipping, stuck_for) = (true, 0);
        } else {
            stuck_for += 1;
            slipping = false;
        }
    }
    starts as f32 / (slips.len() as f32 / RATE * hz)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn tail<T>(x: &[T], seconds: f32) -> &[T] {
    let n = (seconds * RATE) as usize;
    x.get(x.len().saturating_sub(n)..).unwrap_or(x)
}

fn left(heard: &[[f32; 2]]) -> Vec<f32> {
    heard.iter().map(|h| h[0]).collect()
}

fn cents(got: f32, of: f32) -> f32 {
    1200.0 * (got / of).log2()
}

/// What is asked on the command line beside the sections.
struct Lab {
    strings: Vec<usize>,
    rows: bool,
    trace: bool,
    episodes: bool,
    long: f32,
    only: Option<usize>,
    vibrato: f32,
}

/// A size on the bench: its figures, and how its player's stand to the
/// cellist's the bench was first written for (each 1 for the cello): how
/// fast the bow, how far from the bridge, how heavy, how hard the bite,
/// how slow to gather speed.
struct Bench {
    size: Size,
    seed: u32,
    fast: f32,
    far: f32,
    bites: f32,
    slow: f32,
}

impl Bench {
    fn new(size: Size, seed: u32) -> Bench {
        let p = size.player;
        Bench {
            size,
            seed,
            fast: p.plain / 2.4,
            far: p.place / 0.105,
            bites: p.bite / 1.4,
            slow: (p.rise / 0.7) as f32,
        }
    }

    fn cello(&self) -> Cello {
        Cello::of(&self.size, RATE, self.seed)
    }

    fn hz(&self, string: usize, up: f32) -> f32 {
        self.size.hz(string) * 2f32.powf(up / 12.0)
    }

    fn z(&self, string: usize) -> f32 {
        self.size.z(string)
    }

    /// How heavy its player's bow is against a cellist's.
    fn heavy(&self) -> f32 {
        self.size.player.weight / 0.85
    }

    /// How heavy `string` is against the cello's string in its place.
    fn rel(&self, string: usize) -> f32 {
        self.size.z(string) / Size::CELLO.z(string)
    }

    fn bow(&self, string: f32, force: f32, speed: f32, beta: f32) -> Bow {
        Bow {
            speed,
            force,
            place: beta * self.size.length,
            angle: self.size.on(string),
            ..Bow::UP
        }
    }
}

fn in_tune(b: &Bench) {
    println!("1. In tune, and one slip a period (bow 0.25 m/s, 1 N on the cello and as much heavier as the string is, a tenth of the string from the bridge)");
    println!("   string  note Hz   sounds Hz   cents   slips/period   pull rms N");
    for string in 0..STRINGS {
        for up in [0.0f32, 4.0, 7.0, 12.0, 19.0] {
            let hz = b.hz(string, up);
            let mut cello = b.cello();
            let take = stroke(&mut cello, string, hz, b.bow(string as f32, b.rel(string), 0.25 * b.fast, 0.1), 1.2);
            let got = pitch(tail(&take.pull, 0.4), hz);
            println!(
                "   {string}       {hz:8.2}  {got:9.2}  {:6.1}   {:6.2}         {:7.3}",
                cents(got, hz),
                slips_a_period(tail(&take.slips, 0.4), got),
                rms(tail(&take.pull, 0.4)),
            );
        }
    }
}

fn takes(b: &Bench) {
    println!("2. The weights a string takes (third string open, 0.2 m/s): slips a period, and cents, by weight and place");
    print!("   place \\ N ");
    let weights = [0.02f32, 0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.2, 6.4, 12.8].map(|w| w * b.rel(2) * b.fast);
    for w in weights {
        print!("{w:11.2}");
    }
    println!();
    for beta in [0.04f32, 0.07, 0.11, 0.18] {
        print!("   {beta:8.2}  ");
        for w in weights {
            let hz = b.hz(2, 0.0);
            let mut cello = b.cello();
            let take = stroke(&mut cello, 2, hz, b.bow(2.0, w, 0.2 * b.fast, beta), 1.0);
            let got = pitch(tail(&take.pull, 0.3), hz);
            let slips = slips_a_period(tail(&take.slips, 0.3), hz);
            print!(" {slips:4.1}/{:+5.0}", cents(got, hz));
        }
        println!();
    }
}

fn weights(b: &Bench, lab: &Lab) {
    println!("5. The weights each string takes with one slip a period (N, least to most; over weight = k z v / place: k least to most), and ms to settle at the middle one");
    let tried: Vec<f32> = (0..22).map(|i| 0.06 * 1.3f32.powi(i)).collect();
    for string in (0..STRINGS).filter(|s| lab.only.is_none_or(|o| o == *s)) {
        for up in [0.0f32, 7.0] {
            let hz = b.hz(string, up);
            for beta in [0.07f32, 0.105, 0.15] {
                for v in [0.12f32, 0.25, 0.5] {
                    let good: Vec<f32> = tried
                        .iter()
                        .map(|w| w * b.rel(string))
                        .filter(|w| {
                            let mut cello = b.cello();
                            let take = stroke(&mut cello, string, hz, b.bow(string as f32, *w, v, beta), lab.long);
                            let got = pitch(tail(&take.pull, 0.2), hz);
                            let slips = slips_a_period(tail(&take.slips, 0.2), got);
                            (slips - 1.0).abs() < 0.08 && cents(got, hz).abs() < 30.0
                        })
                        .collect();
                    let k = |w: f32| w * beta / (b.z(string) * v);
                    let (lo, hi) = (good.first().copied().unwrap_or(0.0), good.last().copied().unwrap_or(0.0));
                    println!("   string {string} +{up:2.0}  place {beta:.3}  speed {v:.2}:  {lo:5.2} to {hi:5.2} N ({} of them)   k {:.2} to {:.2}", good.len(), k(lo), k(hi));
                }
            }
        }
    }
}

fn attacks(b: &Bench, lab: &Lab) {
    println!("6. From rest: ms until the string keeps one slip a period, by weight (k: weight = k z v / place) and by how long the bow takes to reach its speed (ms). place 0.105; speed 0.25");
    let ks = [0.3f32, 0.45, 0.65, 0.9, 1.3, 1.9, 2.7];
    let rises = [10.0f32, 25.0, 50.0, 90.0, 150.0, 250.0];
    for string in lab.strings.iter().copied() {
        for up in [0.0f32, 7.0] {
            let v = 0.25 * b.fast;
            let hz = b.hz(string, up);
            let z = b.z(string);
            println!("   string {string} +{up:.0} ({hz:.0} Hz, a period {:.1} ms), speed {v}:   rise ms {rises:?}", 1000.0 / hz);
            for k in ks {
                print!("     k {k:4.2} ({:5.2} N):", k * z * v / 0.105);
                for rise in rises {
                    let mut cello = b.cello();
                    let hand = stopped(&cello, string, hz);
                    let n = (1.0 * RATE) as usize;
                    let mut slips = Vec::with_capacity(n);
                    for i in 0..n {
                        let s = (i as f32 / (rise * 0.001 * RATE)).min(1.0);
                        let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
                        let now = Bow { speed: v * eased, ..b.bow(string as f32, k * z * v / 0.105, v, 0.105) };
                        cello.run(&now, &hand);
                        slips.push(cello.felt(string).1 != 0.0);
                    }
                    // The first stretch of four periods from which nine in ten are well bowed.
                    let w = (4.0 * RATE / hz) as usize;
                    let exact: Vec<bool> = slips.chunks(w).filter(|c| c.len() == w).map(|c| one_slip(c, RATE / hz)).collect();
                    let from = (0..exact.len()).find(|i| {
                        let rest = exact.get(*i..).unwrap_or(&[]);
                        rest.len() >= 4 && rest.iter().filter(|e| **e).count() * 10 >= rest.len() * 9 && rest.first() == Some(&true)
                    });
                    if lab.trace {
                        let counts: Vec<String> = exact.iter().map(|e| if *e { "o".to_string() } else { ".".to_string() }).collect();
                        println!("\n       k {k} rise {rise}: {}", counts.join(""));
                    }
                    if lab.episodes {
                        // Each letting-go in a late stretch: when (periods), how long (share of a period).
                        let period = RATE / hz;
                        let from = (0.6 * RATE) as usize;
                        let mut line = String::new();
                        let mut start = None;
                        for (i, s) in slips.iter().enumerate().skip(from).take((8.0 * period) as usize) {
                            match (start, *s) {
                                (None, true) => start = Some(i),
                                (Some(at), false) => {
                                    line += &format!(" {:.2}+{:.3}", (at - from) as f32 / period, (i - at) as f32 / period);
                                    start = None;
                                }
                                _ => {}
                            }
                        }
                        println!("\n       k {k} rise {rise}:{line}");
                    }
                    match from {
                        Some(i) => print!(" {:5.0}", (i * w) as f32 / RATE * 1000.0),
                        None => print!("     -"),
                    }
                }
                println!();
            }
        }
    }
}

fn spectrum(b: &Bench) {
    println!("7. A steady open third string (0.25 m/s, weight by the rule): how strong each harmonic is in the string's pull on the bridge and in what a microphone hears (dB under the first)");
    let hz = b.hz(2, 0.0);
    let mut cello = b.cello();
    let (beta, v) = (0.105 * b.far, 0.25 * b.fast);
    let take = stroke(&mut cello, 2, hz, b.bow(2.0, b.size.player.weight * b.z(2) * v / beta, v, beta), 2.0);
    let pull = tail(&take.pull, 1.0);
    let heard = left(tail(&take.heard, 1.0));
    let got = pitch(pull, hz);
    let level = |x: &[f32], f: f32| -> f32 {
        let w = std::f32::consts::TAU * f / RATE;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos();
            re += v * hann * (w * i as f32).cos();
            im += v * hann * (w * i as f32).sin();
        }
        10.0 * ((re * re + im * im) / (x.len() as f32).powi(2)).max(1e-30).log10()
    };
    let (p1, h1) = (level(pull, got), level(&heard, got));
    for n in [1usize, 2, 3, 4, 6, 8, 11, 14, 17, 20, 24, 28, 34, 40, 48, 56, 64] {
        let f = got * n as f32;
        if f > 0.45 * RATE {
            break;
        }
        println!("   {n:3} ({f:6.0} Hz): pull {:6.1}   heard {:6.1}   a sawtooth's {:6.1}", level(pull, f) - p1, level(&heard, f) - h1, -20.0 * (n as f32).log10());
    }
}

/// A major scale up an octave from the third string's open note, a note
/// 0.3 s.
fn scale_of(size: &Size) -> Vec<Ask> {
    [0.0f32, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0]
        .iter()
        .enumerate()
        .map(|(i, p)| Ask::new(0.3 * i as f64 + 0.1, 0.3, size.midi(2) + *p))
        .collect()
}

fn scale(b: &Bench) {
    println!("11. A scale from the third string's open note, played once through to listen and then again");
    let scale = scale_of(&b.size);
    let (mut cellist, _) = Cellist::rehearsed_of(&b.size, RATE, b.seed, &scale, 1);
    let lies = cellist.lies().to_vec();
    let frames = (cellist.ends() * f64::from(RATE)) as usize;
    let mut felt = vec![Vec::new(); STRINGS];
    for _ in 0..frames {
        cellist.run();
        for (s, f) in felt.iter_mut().enumerate() {
            let (_, slip, pull) = cellist.cello().felt(s);
            f.push((pull, slip != 0.0));
        }
    }
    let (mut clean, mut worst) = (0, 0.0f32);
    for (a, l) in scale.iter().zip(&lies) {
        let (from, to) = ((a.at + 0.5 * a.len) as f32, (a.at + a.len - 0.01) as f32);
        let part = felt.get(usize::from(l.string)).and_then(|f| f.get((from * RATE) as usize..(to * RATE) as usize)).unwrap_or(&[]);
        let pull: Vec<f32> = part.iter().map(|f| f.0).collect();
        let slid: Vec<bool> = part.iter().map(|f| f.1).collect();
        let want = dsp::hz(a.pitch);
        let got = pitch(&pull, want);
        let one = one_slip(&slid, RATE / got);
        clean += usize::from(one);
        worst = worst.max(cents(got, want).abs());
        println!("   {} on string {} finger {} hand {}: {:+.1} cents, one slip {one}", a.pitch, l.string, l.finger, l.hand, cents(got, want));
    }
    println!("   {clean} of {} cleanly bowed; the worst {worst:.1} cents off", scale.len());
}

fn start(b: &Bench, lab: &Lab) {
    println!("10. A start as the player makes it (weight growing with the speed, a bite, then the weight it goes on with: k), lettings-go a period each 60 ms");
    let mut tally = (0u32, 0u32, 0u32);
    let mut by = Vec::new();
    for (string, beta, v) in [(1usize, 0.12f32, 0.172f32), (1, 0.105, 0.25), (2, 0.12, 0.19), (3, 0.12, 0.22), (0, 0.105, 0.2)] {
        let hz = b.hz(string, 0.0);
        let z = b.z(string);
        let (beta, v) = (beta * b.far, v * b.fast);
        // (The bow gathers its speed, and lets its bite off, over a time
        // that goes with the string's weight: 40 ms and 70 ms on a cello.)
        let slow = b.slow * b.rel(string);
        let mut good = 0u32;
        for k in [0.5f32, 0.64, 0.8, 1.0, 1.25] {
            let k = k * b.heavy();
            for (name, bite, grow) in [("weight with the speed, a bite", 1.6f32, true), ("weight with the speed", 1.0, true), ("weight laid on first", 1.0, false), ("laid on first, a bite", 1.6, false)] {
                let bite = 1.0 + (bite - 1.0) * b.bites;
                let mut cello = b.cello();
                let mut slips = Vec::new();
                for i in 0..(0.72 * RATE) as usize {
                    let t = i as f32 / RATE;
                    let s = (t / (0.04 * slow)).min(1.0);
                    let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
                    let relax = ((t - 0.04 * slow) / (0.07 * slow)).clamp(0.0, 1.0);
                    let w = k * z * v / beta * (bite + (1.0 - bite) * relax) * if grow { eased } else { 1.0 };
                    let now = Bow { speed: v * eased, ..b.bow(string as f32, w, v, beta) };
                    cello.run(&now, &Hand::OFF);
                    slips.push(cello.felt(string).1 != 0.0);
                }
                let per: Vec<f32> = slips.chunks((0.06 * RATE) as usize).map(|c| slips_a_period(c, hz)).collect();
                let soon = per.iter().skip(3).take(8).all(|r| (*r - 1.0).abs() < 0.35);
                tally.0 += 1;
                tally.1 += u32::from(soon);
                tally.2 += u32::from(per.iter().skip(6).take(5).all(|r| (*r - 1.0).abs() < 0.35));
                good += u32::from(soon);
                if lab.rows {
                    println!("   string {string} place {beta} speed {v} k {k:4.2} {name:30}: {per:.1?}");
                }
            }
        }
        by.push(format!("string {string} at {beta:.3}: {good} of 20"));
    }
    println!("   of {} starts: {} well bowed from 180 ms on, {} from 360 ms on", tally.0, tally.1, tally.2);
    println!("   ({})", by.join("; "));
}

fn clean(b: &Bench, lab: &Lab) {
    println!("9. Lettings-go a period in a steady note (1.0: well bowed; 0.0: the string never lets go; *: ten or more), by weight (k: weight = k z v / place, the place a share of the sounding length); place 0.105 of the open string");
    let ks = [0.35f32, 0.5, 0.7, 0.9, 1.1, 1.3, 1.6, 1.9, 2.3, 2.8, 3.4];
    println!("   k                      {ks:?}");
    let mut well = 0;
    let mut by = [0usize; 11];
    let beta = 0.105 * b.far;
    for string in lab.strings.iter().copied() {
        for up in [0.0f32, 4.0, 7.0] {
            for v in [0.5f32, 0.25, 0.12] {
                let v = v * b.fast;
                let hz = b.hz(string, up);
                print!("   string {string} +{up:.0} speed {v:.2}:");
                for (k, n) in ks.into_iter().zip(&mut by) {
                    let w = k * b.z(string) * v * 2f32.powf(-up / 12.0) / beta;
                    let mut cello = b.cello();
                    let take = stroke(&mut cello, string, hz, b.bow(string as f32, w, v, beta), 1.2);
                    let slips = tail(&take.slips, 0.5);
                    let got = pitch(tail(&take.pull, 0.5), hz);
                    let ratio = slips_a_period(slips, got);
                    let good = (ratio - 1.0).abs() < 0.04;
                    well += usize::from(good);
                    *n += usize::from(good);
                    if ratio > 9.9 {
                        print!("    *");
                    } else {
                        print!(" {ratio:4.1}");
                    }
                }
                println!();
            }
        }
    }
    println!("   well bowed in {well} of them; by weight {by:?}");
}

fn laws(b: &Bench) {
    println!("8. What the tests will ask");
    let size = &b.size;
    let (v, beta) = (0.25 * b.fast, 0.105 * b.far);
    let wanted = |string: usize, up: f32| 1.1 * b.heavy() * b.z(string) * v * 2f32.powf(-up / 12.0) / beta;
    println!("   a plain bow's weight on each open string (N): {:.2?}; the bow's own weight {:.2} N", [0, 1, 2, 3].map(|s| size.player.weight * size.player.plain * (size.z(s) * size.player.even).sqrt()), 9.81 * size.bow);
    for string in 0..STRINGS {
        for up in [0.0f32, 4.0, 7.0] {
            let hz = b.hz(string, up);
            let w = wanted(string, up);
            let mut cello = b.cello();
            let take = stroke(&mut cello, string, hz, b.bow(string as f32, w, v, beta), 1.2);
            let got = pitch(tail(&take.pull, 0.3), hz);
            println!("   string {string} +{up}: {w:.2} N, one slip {}, {:+.1} cents", one_slip(tail(&take.slips, 0.3), RATE / got), cents(got, hz));
        }
    }
    for w in [0.0075f32, 0.015, 0.03, 0.06, 9.0, 14.0] {
        let w = w * b.rel(2) * b.fast;
        let hz = b.hz(2, 0.0);
        let mut cello = b.cello();
        let take = stroke(&mut cello, 2, hz, b.bow(2.0, w, 0.2 * b.fast, 0.11 * b.far), 1.0);
        let got = pitch(tail(&take.pull, 0.3), hz);
        println!("   third string open {w:.3} N: one slip {}, {:+.1} cents", one_slip(tail(&take.slips, 0.3), RATE / hz), cents(got, hz));
    }
    let under = 2f32.powf(-1.0 / 12.0);
    for (name, string, hz) in [
        ("the second string's octave on the third", 2usize, 2.0 * size.hz(1)),
        ("a semitone under it", 2, 2.0 * size.hz(1) * under),
        ("the third string's octave on the fourth", 3, 2.0 * size.hz(2)),
        ("a semitone under it", 3, 2.0 * size.hz(2) * under),
    ] {
        let mut cello = b.cello();
        let take = stroke(&mut cello, string, hz, b.bow(string as f32, 1.1 * b.heavy() * b.z(string) * v * size.hz(string) / hz / beta, v, beta), 1.0);
        let level = rms(&left(tail(&take.heard, 0.3)));
        let pulled = rms(tail(&take.pull, 0.3));
        let mut rest = Vec::new();
        let mut open = Vec::new();
        let mut hand = stopped(&cello, string, hz);
        for i in 0..(1.5 * RATE) as usize {
            // (The bow lifts; the finger damps its string for 50 ms, then lifts.)
            if i == (0.05 * RATE) as usize {
                hand = Hand::OFF;
            }
            if let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut()).filter(|_| i < (0.05 * RATE) as usize) {
                stop.firm = 0.3;
            }
            rest.push(cello.run(&Bow::UP, &hand)[0]);
            open.push(cello.felt(string - 1).2);
        }
        let part = |from: f32, to: f32| 20.0 * (rms(rest.get((from * RATE) as usize..(to * RATE) as usize).unwrap_or(&[])) / level).log10();
        let steps: Vec<f32> = (0..14).map(|k| part(0.1 * k as f32 + 0.1, 0.1 * k as f32 + 0.2)).collect();
        println!("   {name} ({hz:.1} Hz): left after the bow, each tenth of a second (dB): {steps:.1?}; 0.2 to 0.65 s against the note {:.4}; the open string under it pulls the bridge {:.5} of what the note did", rms(rest.get((0.2 * RATE) as usize..(0.65 * RATE) as usize).unwrap_or(&[])) / level, rms(open.get((0.2 * RATE) as usize..(0.65 * RATE) as usize).unwrap_or(&[])) / pulled);
    }
    // Left alone: the second string bowed open, then three seconds of nothing.
    let mut cello = b.cello();
    stroke(&mut cello, 1, b.hz(1, 0.0), b.bow(1.0, wanted(1, 0.0), v, beta), 0.8);
    let rest: Vec<f32> = (0..(3.0 * RATE) as usize).map(|_| cello.run(&Bow::UP, &Hand::OFF)[0]).collect();
    let levels: Vec<f32> = rest.chunks((0.2 * RATE) as usize).map(rms).collect();
    let grew = levels.iter().skip(1).zip(levels.iter().skip(2)).map(|(a, c)| c / a.max(1e-30)).fold(0.0f32, f32::max);
    let (second, last) = (levels.get(1).copied().unwrap_or(0.0), levels.last().copied().unwrap_or(0.0));
    println!("   left alone for 3 s: the most a fifth of a second grew on the one before {grew:.3}; the last against the second {:.4}; still sounds {}", last / second.max(1e-30), cello.sounds());
    // Two strings under one bow.
    let mut cello = b.cello();
    let both = b.bow(1.5, 4.0 * (b.z(1) + b.z(2)) / (Size::CELLO.z(1) + Size::CELLO.z(2)) * b.fast, v, beta);
    let mut pulls = [0.0f32; 2];
    for i in 0..(0.8 * RATE) as usize {
        cello.run(&both, &Hand::OFF);
        if i > (0.5 * RATE) as usize {
            pulls[0] += cello.felt(1).2.abs();
            pulls[1] += cello.felt(2).2.abs();
        }
    }
    println!("   the middle two strings under one bow of {:.2} N: the third pulls {:.2} of what the second does", both.force, pulls[1] / pulls[0].max(1e-30));
    // Where a hand puts the open strings and a run up the top string.
    let run: &[f32] = if size.player.fingers.iter().any(|f| f.1 >= 3 && f.2 == 0.0) { &[2.0, 4.0, 5.0] } else { &[2.0, 3.0, 4.0] };
    let pitches = (0..STRINGS).map(|s| size.midi(s)).chain(run.iter().map(|up| size.midi(3) + up));
    let asks: Vec<Ask> = pitches.enumerate().map(|(i, p)| Ask::new(0.3 * i as f64 + 0.1, 0.3, p)).collect();
    let lies: Vec<String> = player::fingering_of(size, &asks).iter().map(|l| format!("{}/{}/{}", l.string, l.finger, l.hand)).collect();
    println!("   the open strings and a run up the top one lie (string/finger/hand): {}", lies.join(" "));
}

fn settle(b: &Bench, lab: &Lab) {
    println!("13. The laws' stroke on each string, open and a third up, at weights about the law's (k: weight = k z v / place; the law's is the middle one), drawn as the law draws it (law: the speed up in 30 ms, the weight on from the first) and as a player does (player: the speed gathered over the string's own time, a bite let off): lettings-go a period each 150 ms, whether the last 0.3 s is one slip a period, and cents");
    let (v, beta) = (0.25 * b.fast, 0.105 * b.far);
    let p = b.size.player;
    for string in (0..STRINGS).filter(|s| lab.only.is_none_or(|o| o == *s)) {
        for up in [0.0f32, 4.0] {
            let hz = b.hz(string, up);
            let sounding = 2f32.powf(-up / 12.0);
            for k in [0.8f32, 0.95, 1.1, 1.25, 1.4] {
                let w = k * b.heavy() * b.z(string) * v * sounding / beta;
                for player in [false, true] {
                    let mut cello = b.cello();
                    let hand = stopped(&cello, string, hz);
                    let rise = if player { (p.rise as f32 * b.z(string) * beta / sounding).max(0.03) } else { 0.03 };
                    let (mut slips, mut pull) = (Vec::new(), Vec::new());
                    for i in 0..(1.5 * RATE) as usize {
                        let s = (i as f32 / RATE / rise).min(1.0);
                        let (speed, force) = if player {
                            (v * s * s * s * (10.0 + s * (6.0 * s - 15.0)), w * (p.bite + (1.0 - p.bite) * s))
                        } else {
                            (v * s, w)
                        };
                        cello.run(&Bow { speed, force, ..b.bow(string as f32, w, v, beta) }, &hand);
                        let (_, slip, at_bridge) = cello.felt(string);
                        slips.push(slip != 0.0);
                        pull.push(at_bridge);
                    }
                    let got = pitch(tail(&pull, 0.3), hz);
                    let per: Vec<f32> = slips.chunks((0.15 * RATE) as usize).map(|c| slips_a_period(c, got)).collect();
                    println!("   string {string} +{up} k {k:4.2} ({w:5.2} N) {}: {per:.1?} one slip {}, {:+.1} cents", if player { "player" } else { "law   " }, one_slip(tail(&slips, 0.3), RATE / got), cents(got, hz));
                }
            }
        }
    }
}

fn tuning(b: &Bench, lab: &Lab) {
    println!("12. How far from its note each semitone of each string sounds under a plain bow (cents; !: not one slip a period), the open string first");
    let (v, beta) = (0.25 * b.fast, 0.105 * b.far);
    for string in (0..STRINGS).filter(|s| lab.only.is_none_or(|o| o == *s)) {
        print!("   string {string}:");
        for up in 0..=12u8 {
            let up = f32::from(up);
            let hz = b.hz(string, up);
            let w = 1.1 * b.heavy() * b.z(string) * v * 2f32.powf(-up / 12.0) / beta;
            let mut cello = b.cello();
            let take = stroke(&mut cello, string, hz, b.bow(string as f32, w, v, beta), 1.0);
            let got = pitch(tail(&take.pull, 0.3), hz);
            let one = one_slip(tail(&take.slips, 0.3), RATE / got);
            print!(" {:+6.1}{}", cents(got, hz), if one { ' ' } else { '!' });
        }
        println!();
    }
}

fn bridge(b: &Bench) {
    println!("3. The bridge under the second string: how readily it moves (mm/s a newton)");
    let cello = b.cello();
    let a0 = b.size.body.signature.first().map_or(98.0, |m| m.0 as f32);
    for times in [0.82f32, 1.0, 1.22, 1.53, 1.76, 1.89, 1.96, 2.04, 2.29, 2.68, 4.08, 8.16, 16.3, 32.7] {
        let hz = a0 * times;
        print!("   {hz:.0}: {:.1}", 1000.0 * cello.ready(hz, 1));
    }
    println!();
}

/// (Whether what was to be written was.)
fn alone(b: &Bench, out: Option<&str>) -> bool {
    println!("4. A note left alone: the second string's octave bowed on the third for a second, the bow lifted; what the microphones hear after (dB under the bowed note)");
    let mut cello = b.cello();
    let hz = 2.0 * b.size.hz(1);
    let take = stroke(&mut cello, 2, hz, b.bow(2.0, b.rel(2), 0.25 * b.fast, 0.1), 1.0);
    let level = rms(&left(tail(&take.heard, 0.3)));
    let mut hand = stopped(&cello, 2, hz);
    let mut rest = Vec::new();
    for i in 0..(2.0 * RATE) as usize {
        // (The finger lifts a quarter of a second after the bow.)
        if i == (0.25 * RATE) as usize {
            hand = Hand::OFF;
        }
        rest.push(cello.run(&Bow::UP, &hand));
    }
    for (from, to) in [(0.05f32, 0.25f32), (0.3, 0.5), (0.9, 1.1), (1.7, 1.9)] {
        let part = left(rest.get((from * RATE) as usize..(to * RATE) as usize).unwrap_or(&[]));
        print!("   {from:.2}-{to:.2} s: {:6.1}", 20.0 * (rms(&part) / level).log10());
    }
    println!();

    if let Some(out) = out {
        // A scale on each string, for the ear and the spectrum.
        let mut cello = b.cello();
        let mut song = Vec::new();
        for string in 0..STRINGS {
            for (i, up) in [0.0f32, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0].into_iter().enumerate() {
                let hz = b.hz(string, up);
                let way = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
                let take = stroke(&mut cello, string, hz, b.bow(string as f32, b.rel(string), 0.25 * b.fast * way, 0.1), 0.5);
                song.extend(take.heard);
            }
        }
        let peak = song.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
        let wav: Vec<f32> = song.iter().flat_map(|h| [0.5 * h[0] / peak, 0.5 * h[1] / peak]).collect();
        // (Every other sample: the lab's rate is twice a file's.)
        let half: Vec<f32> = wav.as_chunks::<4>().0.iter().flat_map(|[l, r, ..]| [*l, *r]).collect();
        if let Err(e) = synth::play::wav::write(std::path::Path::new(out), &half) {
            eprintln!("{out}: {e}");
            return false;
        }
        println!("{out}: a scale on each string, peak {peak:.4} before it was set to a half");
    }
    true
}

/// What a player learns of the size by ear: every semitone of every string
/// under a plain bow, played through three times on each of the instruments
/// of `seeds`, and the mean of what is learned, as [`dsp::cello::Ear`]'s rows.
fn ear(size: &Size, seeds: &[u32]) {
    let mut asks = Vec::new();
    for string in 0..STRINGS {
        for up in 0..=usize::from(size.player.up.unsigned_abs()) {
            asks.push(Ask {
                string: Some(string as u8),
                ..Ask::new(0.2 + 0.55 * asks.len() as f64, 0.5, size.midi(string) + up as f32)
            });
        }
    }
    let ears: Vec<_> = (seeds.iter())
        .map(|seed| Cellist::rehearsed_of(size, RATE, *seed, &asks, 3).1)
        .collect();
    println!("    ear: &Ear {{ off: [");
    for string in 0..STRINGS {
        let row: Vec<String> = (0..dsp::cello::Ear::PLACES)
            .map(|k| {
                let heard: Vec<f32> = ears.iter().filter_map(|e| e.off.get(string)?.get(k).copied()).collect();
                format!("{:.0}.0", heard.iter().sum::<f32>() / heard.len().max(1) as f32)
            })
            .collect();
        println!("        [{}],", row.join(", "));
    }
    println!("    ] }},");
    for (seed, e) in seeds.iter().zip(&ears) {
        println!("   seed {seed}: {:?}", e.off.iter().map(|s| s.iter().step_by(4).map(|c| c.round() as i32).collect::<Vec<_>>()).collect::<Vec<_>>());
    }
}

/// How loud `--notes` plays (dB from a plain mezzo-forte), how long each
/// note is and how long after it the next one comes (seconds).
const LOUD: [f32; 3] = [-12.0, 0.0, 5.0];
const LONG: (f64, f64) = (1.0, 1.6);

/// The player's separate notes up each string, as recordings of an
/// instrument have them. (Whether they were written.)
fn notes(b: &Bench, vibrato: f32, out: &str) -> bool {
    let ups = (0..=usize::from(b.size.player.up.unsigned_abs())).step_by(3);
    let mut asks = Vec::new();
    for loud in LOUD {
        for string in 0..STRINGS {
            for up in ups.clone() {
                let at = 0.2 + LONG.1 * asks.len() as f64;
                asks.push(Ask {
                    loud,
                    vibrato,
                    string: Some(string as u8),
                    ..Ask::new(at, LONG.0, b.size.midi(string) + up as f32)
                });
            }
        }
    }
    let mut player = Cellist::of(&b.size, RATE, b.seed, &asks);
    let frames = ((player.ends() + 1.0) * f64::from(RATE)) as usize;
    let mut down = [dsp::Resampler::<2>::new(), dsp::Resampler::<2>::new()];
    let (mut heard, mut felt) = (Vec::new(), Vec::new());
    for i in 0..frames / 2 {
        let t = 2.0 * i as f64 / f64::from(RATE);
        let n = asks.partition_point(|a| a.at - 0.1 <= t).saturating_sub(1);
        let string = asks.get(n).and_then(|a| a.string).map_or(0, usize::from);
        let mut now = (0.0, 0.0);
        for _ in 0..2 {
            let h = player.run();
            for (d, h) in down.iter_mut().zip(h) {
                d.push(h);
            }
            let (_, slip, pull) = player.cello().felt(string);
            now = (pull, if slip == 0.0 { 0.0 } else { 0.5 });
        }
        heard.extend(down.iter().map(dsp::Resampler::down));
        felt.extend([now.0, now.1]);
    }
    let most = |x: &[f32]| x.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
    let (loudest, pulled) = (most(&heard), most(felt.as_chunks::<2>().0.iter().map(|f| f[0]).collect::<Vec<_>>().as_slice()));
    heard.iter_mut().for_each(|v| *v *= 0.9 / loudest);
    felt.iter_mut().step_by(2).for_each(|v| *v *= 0.9 / pulled);
    println!("{} notes, {} s from one to the next, the first at 0.2; peak {loudest} and {pulled} N before they were set to 0.9", asks.len(), LONG.1);
    for (name, wav) in [(out.to_string(), heard), (out.replace(".wav", "-pull.wav"), felt)] {
        if let Err(e) = synth::play::wav::write(std::path::Path::new(&name), &wav) {
            eprintln!("{name}: {e}");
            return false;
        }
    }
    true
}

/// How many of the player's separate notes are well bowed, every third
/// semitone of every string, by loudness: the string lets go of the hair once
/// a period (within a tenth) from 0.45 s into the note on.
fn count(b: &Bench, fresh: bool) {
    let ups: Vec<f32> = (0..=usize::from(b.size.player.up.unsigned_abs())).step_by(3).map(|up| up as f32).collect();
    let played = |string: usize| -> Vec<Vec<bool>> {
        let asks: Vec<Ask> = (LOUD.iter())
            .flat_map(|loud| ups.iter().map(move |up| (*loud, *up)))
            .enumerate()
            .map(|(i, (loud, up))| Ask {
                loud,
                string: Some(string as u8),
                ..Ask::new(0.2 + 1.2 * i as f64, 0.8, b.size.midi(string) + up)
            })
            .collect();
        let mut slips = vec![Vec::new(); asks.len()];
        if fresh {
            for (a, s) in asks.iter().zip(&mut slips) {
                let mut player = Cellist::of(&b.size, RATE, b.seed, &[Ask { at: 0.2, ..*a }]);
                for i in 0..(0.96 * RATE) as usize {
                    player.run();
                    if i > (0.65 * RATE) as usize {
                        s.push(player.cello().felt(string).1 != 0.0);
                    }
                }
            }
        }
        let mut player = Cellist::of(&b.size, RATE, b.seed, if fresh { &[] } else { &asks });
        for i in 0..(player.ends() * f64::from(RATE)) as usize {
            player.run();
            let t = i as f64 / f64::from(RATE) - 0.2;
            if (0.45..0.76).contains(&(t % 1.2))
                && let Some(s) = slips.get_mut((t / 1.2) as usize)
            {
                s.push(player.cello().felt(string).1 != 0.0);
            }
        }
        let clean: Vec<bool> = (asks.iter().zip(&slips))
            .map(|(a, s)| (slips_a_period(s, 440.0 * 2f32.powf((a.pitch - 69.0) / 12.0)) - 1.0).abs() < 0.1)
            .collect();
        clean.chunks(ups.len()).map(<[bool]>::to_vec).collect()
    };
    let strings: Vec<Vec<Vec<bool>>> = std::thread::scope(|s| {
        let all: Vec<_> = (0..STRINGS).map(|string| {
            let played = &played;
            s.spawn(move || played(string))
        }).collect();
        all.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let good = |of: &dyn Fn(usize, usize) -> bool| -> usize {
        (strings.iter().enumerate())
            .flat_map(|(s, l)| l.iter().enumerate().map(move |(d, n)| (s, d, n)))
            .filter(|(s, d, _)| of(*s, *d))
            .map(|(_, _, n)| n.iter().filter(|c| **c).count())
            .sum()
    };
    let whole = STRINGS * LOUD.len() * ups.len();
    println!(
        "   {} {} of {whole} | pp {} mf {} ff {} | strings {:?}",
        if fresh { "FRESH" } else { "COUNT" },
        good(&|_, _| true),
        good(&|_, d| d == 0),
        good(&|_, d| d == 1),
        good(&|_, d| d == 2),
        (0..STRINGS).map(|k| good(&|s, _| s == k)).collect::<Vec<_>>()
    );
}

/// The same notes under a bare bow, no player's hands in it: brought to its
/// speed as a player's is, or (`sung`) found drawing a string that already
/// sings. How many are well bowed, by when it is asked (0.1 to 0.3 s, 0.45 to
/// 0.75, 1.2 to 1.5); then what the notes that are not are, and how many
/// times a period each lets go.
fn bare(b: &Bench, sung: bool) {
    let p = &b.size.player;
    let one = |string: usize, up: f32, loud: f32| -> [f32; 3] {
        let (z, hz) = (b.z(string), b.hz(string, up));
        let sounding = 2f32.powf(-up / 12.0);
        let loud = 10f32.powf(loud / 20.0);
        let near = (p.place * loud.powf(-20.0 / 45.0)).clamp(0.05, 0.17);
        let v = p.plain * loud * (p.even / z).sqrt() * sounding.sqrt() * near;
        let press = p.weight * z * v / near;
        let mut cello = b.cello();
        let hand = stopped(&cello, string, hz);
        let bow = Bow {
            speed: v,
            force: press,
            place: near * sounding * b.size.length,
            angle: b.size.on(string as f32),
            flat: p.tilted(loud, sounding),
            ..Bow::UP
        };
        if sung {
            cello.sing(string, hz, &bow);
        }
        let mut slips = Vec::new();
        for i in 0..(1.5 * RATE) as usize {
            let s = if sung { 1.0 } else { (i as f32 / RATE / 0.11).min(1.0) };
            let up = s * s * s * (10.0 + s * (6.0 * s - 15.0));
            cello.run(&Bow { speed: v * up, force: press * if s < 1.0 { p.catches.min(1.0) } else { 1.0 }, ..bow }, &hand);
            slips.push(cello.felt(string).1 != 0.0);
        }
        [(0.1, 0.3), (0.45, 0.75), (1.2, 1.5)].map(|(from, to): (f32, f32)| {
            let part = slips.get((from * RATE) as usize..(to * RATE) as usize).unwrap_or(&[]);
            slips_a_period(part, hz)
        })
    };
    let one = &one;
    let all: Vec<(f32, f32, [f32; 3])> = std::thread::scope(|s| {
        let strings: Vec<_> = (0..STRINGS)
            .map(|string| {
                s.spawn(move || {
                    let ups = (0..=usize::from(b.size.player.up.unsigned_abs())).step_by(3).map(|up| up as f32);
                    ups.flat_map(|up| LOUD.map(|loud| (b.size.midi(string) + up, loud, one(string, up, loud))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        strings.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    });
    let well = |x: f32| (x - 1.0).abs() < 0.1;
    let by = [0usize, 1, 2].map(|k| all.iter().filter(|n| n.2.get(k).is_some_and(|x| well(*x))).count());
    println!("   {} {by:?} of {}", if sung { "SUNG" } else { "BARE" }, all.len());
    for (pitch, loud, x) in all.iter().filter(|n| !n.2.iter().all(|x| well(*x))) {
        print!(" {pitch}/{loud}:{:.1},{:.1},{:.1}", x[0], x[1], x[2]);
    }
    println!();
}

/// The figures as they are, then each value of each key of `tries` alone.
fn singly(tries: &[(String, Vec<f32>)]) -> Vec<Vec<(String, f32)>> {
    let mut all = vec![Vec::new()];
    for (key, values) in tries {
        all.extend(values.iter().map(|v| vec![(key.clone(), *v)]));
    }
    all
}

/// Every way of taking one value for each key of `tries`.
fn combinations(tries: &[(String, Vec<f32>)]) -> Vec<Vec<(String, f32)>> {
    let mut all = vec![Vec::new()];
    for (key, values) in tries {
        all = (all.iter())
            .flat_map(|sofar| {
                values.iter().map(move |v| {
                    let mut next = sofar.clone();
                    next.push((key.clone(), *v));
                    next
                })
            })
            .collect();
    }
    all
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
    let out = args.iter().find(|a| a.ends_with(".wav")).cloned();
    let sizes: Vec<Size> = match after("--size").map(String::as_str) {
        None => vec![Size::CELLO],
        Some("all") => Size::ALL.to_vec(),
        Some(names) => {
            let found: Option<Vec<Size>> = names.split(',').map(Size::named).collect();
            let Some(found) = found else {
                eprintln!("--size {names}: violin, viola, cello, bass, or all");
                return ExitCode::FAILURE;
            };
            found
        }
    };
    let mut tries: Vec<(String, Vec<f32>)> = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if a == "--with"
            && let Some((key, values)) = args.get(i + 1).and_then(|w| w.split_once('='))
        {
            tries.push((key.to_string(), values.split(',').filter_map(|v| v.parse().ok()).collect()));
        }
    }
    let lab = Lab {
        strings: std::env::var("STRINGS").ok().map_or(vec![0, 1, 2, 3], |s| s.split(',').filter_map(|x| x.parse().ok()).collect()),
        rows: has("--rows") || std::env::var("ROWS").is_ok(),
        trace: std::env::var("TRACE").is_ok(),
        episodes: std::env::var("EPISODES").is_ok(),
        long: after("--long").and_then(|a| a.parse().ok()).unwrap_or(0.6),
        only: after("--only").and_then(|a| a.parse().ok()),
        vibrato: after("--vibrato").and_then(|a| a.parse().ok()).unwrap_or(0.0),
    };
    let sections = ["--weights", "--attacks", "--spectrum", "--scale", "--start", "--clean", "--tuning", "--settle", "--notes", "--count", "--fresh", "--bare", "--sung", "--laws"];
    let seeds: Vec<u32> = after("--seed").map_or(vec![1], |a| a.split(',').filter_map(|s| s.parse().ok()).collect());
    let asked: Vec<&str> = sections.into_iter().filter(|s| has(s)).collect();
    for size in sizes {
        for (n, with) in (if has("--each") { singly(&tries) } else { combinations(&tries) }).into_iter().enumerate() {
            let mut size = size;
            for (key, value) in &with {
                let p = &mut size.player;
                match key.as_str() {
                    "plain" => p.plain = *value,
                    "place" => p.place = *value,
                    "weight" => p.weight = *value,
                    "bite" => p.bite = *value,
                    "rise" => p.rise = f64::from(*value),
                    "ring" => size.strings.iter_mut().for_each(|s| s.ring.1 *= *value),
                    "top" => size.strings.iter_mut().for_each(|s| s.top *= *value),
                    "ring3" => size.strings.iter_mut().skip(3).for_each(|s| s.ring.1 *= *value),
                    "top3" => size.strings.iter_mut().skip(3).for_each(|s| s.top *= *value),
                    "twist" => size.strings.iter_mut().for_each(|s| s.twist *= *value),
                    "ribbon" => size.ribbon *= *value,
                    "stretch" => size.hair_ea *= *value,
                    "flat" => p.flat = *value,
                    "catches" => p.catches = *value,
                    "lets" => p.lets = *value,
                    "feel" => p.feels.0 = *value,
                    "back" => p.feels.2 = *value,
                    "nearer" => p.feels.1 = *value,
                    "wander" => p.wander = *value,
                    "stiff" => size.strings.iter_mut().for_each(|s| s.stiff *= *value),
                    "leans" => p.leans = *value,
                    "out" => p.out = *value,
                    "grit" => size.grit = *value,
                    // (The lowest string's top divided by this, the
                    // highest's times it, those between between.)
                    "spread" => (size.strings.iter_mut().zip([-1.0f32, -1.0 / 3.0, 1.0 / 3.0, 1.0]))
                        .for_each(|(s, k)| s.top *= value.powf(k)),
                    "hill" => size.body.hill = f64::from(*value),
                    "bridge" => size.body.bridge = f64::from(*value),
                    "solid" => size.body.solid = f64::from(*value),
                    "bounce" => size.body.bounce = f64::from(*value),
                    "ready" => {
                        size.body.ready *= f64::from(*value);
                        size.body.signature.iter_mut().for_each(|m| m.2 *= f64::from(*value));
                    }
                    "plates" => size.body.plates = f64::from(*value),
                    _ => {
                        eprintln!("--with {key}: plain, place, weight, bite, rise, ring, top, ring3, top3, spread, twist, ribbon, stretch, flat, leans, out, catches, lets, feel, nearer, back, wander, stiff, grit, hill, bridge, solid, bounce, plates or ready");
                        return ExitCode::FAILURE;
                    }
                }
            }
            let p = size.player;
            println!("== {n} {with:?} {} (plain {}, place {}, weight {}, bite {}, rise {})", size.name, p.plain, p.place, p.weight, p.bite, p.rise);
            if with.iter().any(|w| w.0.starts_with("ring") || w.0.starts_with("top")) {
                println!("   strings' ring at 2 kHz (s) and top (Hz): {:?}", size.strings.map(|s| (s.ring.1, s.top)));
            }
            if with.iter().any(|w| ["twist", "ribbon", "stretch"].contains(&w.0.as_str())) {
                println!("   the hair {} m wide, {} N stiff; the strings' twist {:?}", size.ribbon, size.hair_ea, size.strings.map(|s| s.twist));
            }
            if has("--ear") {
                ear(&size, &seeds);
                continue;
            }
            for seed in seeds.iter().copied() {
                if seeds.len() > 1 {
                    println!("-- seed {seed}");
                }
                let b = Bench::new(size, seed);
                if asked.is_empty() {
                    in_tune(&b);
                    takes(&b);
                    bridge(&b);
                    if !alone(&b, out.as_deref()) {
                        return ExitCode::FAILURE;
                    }
                }
                for section in &asked {
                    match *section {
                        "--weights" => weights(&b, &lab),
                        "--attacks" => attacks(&b, &lab),
                        "--spectrum" => spectrum(&b),
                        "--scale" => scale(&b),
                        "--start" => start(&b, &lab),
                        "--clean" => clean(&b, &lab),
                        "--tuning" => tuning(&b, &lab),
                        "--settle" => settle(&b, &lab),
                        "--count" => count(&b, false),
                        "--fresh" => count(&b, true),
                        "--bare" => bare(&b, false),
                        "--sung" => bare(&b, true),
                        "--notes" => {
                            let name = out.as_deref().unwrap_or("notes.wav");
                            let of = if n == 0 { size.name.to_string() } else { format!("{}-{n}", size.name) };
                            let name = name.replace(".wav", &format!("-{of}.wav"));
                            if !notes(&b, lab.vibrato, &name) {
                                return ExitCode::FAILURE;
                            }
                        }
                        _ => laws(&b),
                    }
                }
            }
        }
    }
    ExitCode::SUCCESS
}
