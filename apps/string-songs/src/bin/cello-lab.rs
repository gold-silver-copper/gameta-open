//! The physical cello on the bench, and its family: a bow held steady on a
//! string, and what is measured of it. Not music: the numbers a bowed
//! string is known by, read off the model, for each size it is made in.
//!
//! ```text
//! cello-lab [OUT.wav] [--size violin,viola,cello,bass|all] [SECTIONS] [--with KEY=A,B,..]
//! ```
//!
//! With no section named it prints the first four (in tune, the weights a
//! string takes, the bridge, a note left alone) and writes a scale to
//! `OUT.wav`. The sections, any number of them, each run for each size:
//! `--start` (a hundred varied starts: how many settle to one slip a
//! period), `--clean` (steady notes by weight), `--laws` (what the tests
//! ask), `--tuning` (how far from its note each semitone of each string
//! sounds), `--scale` (a player's scale after one rehearsal), `--weights`,
//! `--attacks`, `--spectrum`, `--pizz` (every string plucked, open and
//! stopped), `--trem` (the bow shaken, and a row of quick written
//! strokes), `--stac` (short strokes that stop on the string), `--place`
//! (the bow near the bridge and over the fingerboard). `--rows` prints every start of `--start`;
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
//! the strings are to twist). `--only N` keeps `--tuning`, `--settle` and
//! `--weights` to string N.

use std::process::ExitCode;

use dsp::cello::{Ask, Bow, Cellist, Cello, Hand, PONTICELLO, Pizzicato, STRINGS, Size, Staccato, Stop, Stroke, TASTO, Tremolo, one_slip, placed, player};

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
    /// How long a plucking finger draws (periods of the lowest string;
    /// none: the player's own).
    draws: Option<f32>,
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

/// How much of `x` is at `hz` (a power), under a window that falls to
/// nothing at both ends.
fn power(x: &[f32], hz: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / RATE;
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, v) in x.iter().enumerate() {
        let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len().max(1) as f32).cos();
        re += v * hann * (w * i as f32).cos();
        im += v * hann * (w * i as f32).sin();
    }
    (re * re + im * im) / (x.len().max(1) as f32).powi(2)
}

/// Where the weight of `x` lies among the partials of `hz` (Hz), up to
/// 10 kHz.
fn centroid(x: &[f32], hz: f32) -> f32 {
    let (mut all, mut weighed) = (1e-30f32, 0.0f32);
    for n in 1..=((10_000.0 / hz) as usize).clamp(1, 60) {
        let p = power(x, hz * n as f32);
        all += p;
        weighed += p * hz * n as f32;
    }
    weighed / all
}

/// How loud `x` is through time: its rms over `over` samples, every 0.5 ms.
fn envelope(x: &[f32], over: usize) -> Vec<f32> {
    let hop = (0.0005 * RATE) as usize;
    (0..x.len().saturating_sub(over) / hop).map(|k| rms(x.get(k * hop..k * hop + over).unwrap_or(&[]))).collect()
}

/// A pizzicato on the bench: what a microphone hears, the string's pull
/// on the bridge and the finger's force on the string, a sample each; and
/// the sample from which the string is free.
struct Pizz {
    heard: Vec<f32>,
    pull: Vec<f32>,
    finger: Vec<f32>,
    free: usize,
}

impl Pizz {
    /// What is heard from the string's being free on, `from` to `to`
    /// seconds after.
    fn after(&self, from: f32, to: f32) -> &[f32] {
        let at = |s: f32| (self.free + (s * RATE) as usize).min(self.heard.len());
        self.heard.get(at(from)..at(to)).unwrap_or(&[])
    }

    fn peak(&self) -> f32 {
        self.after(0.0, 0.5).iter().fold(1e-30f32, |m, v| m.max(v.abs()))
    }
}

/// `string` stopped at `hz` and plucked, `loud` dB from a plain pizzicato,
/// the string drawn aside over `draws` seconds; `seconds` of it once it
/// is free.
fn pluck(b: &Bench, string: usize, hz: f32, (loud, draws): (f32, f32), seconds: f32) -> Pizz {
    let mut cello = b.cello();
    let mut hand = stopped(&cello, string, hz);
    let gesture = Pizzicato::of(&b.size, string, (b.size.hz(string) / hz).min(1.0), loud, draws);
    let free = (gesture.takes() * RATE) as usize + 1;
    let n = free + (seconds * RATE) as usize;
    let mut take = Pizz { heard: Vec::with_capacity(n), pull: Vec::with_capacity(n), finger: Vec::with_capacity(n), free };
    for i in 0..n {
        hand.pluck = gesture.finger(i as f32 / RATE);
        take.heard.push(cello.run(&Bow::UP, &hand)[0]);
        let (finger, _, pull) = cello.felt(string);
        take.pull.push(pull);
        take.finger.push(finger);
    }
    take
}

fn pizz(b: &Bench, lab: &Lab) {
    let draws = lab.draws.map_or(Pizzicato::time(&b.size), |periods| periods / b.size.hz(0));
    let pluck = |b: &Bench, string: usize, hz: f32, loud: f32, seconds: f32| pluck(b, string, hz, (loud, draws), seconds);
    println!("14. Pizzicato: each string plucked a fifth of its length from the bridge, drawn aside over {:.1} ms, open and stopped a fourth up (ms for what is heard to fall 20 dB from its peak, and 40; cents; ms from free to nine tenths of the peak; the most that is heard while the finger draws, dB under the peak; where the weight of its partials lies after it has fallen 10 dB against at first; the finger's most force, N, and its force once the string is free; the most a fifth of a second grows on the one before; its peak against a plain bowed note's, dB)", 1000.0 * draws);
    println!("   string      fall20 ms  fall40  cents  rise ms  draw dB  centroid Hz        ratio  finger N  after N  grows  on bowed dB  peak dB");
    let (mut faster, mut tuned, mut duller) = (0, 0, 0);
    for string in 0..STRINGS {
        let mut open_fall = 0.0;
        // (A plain bowed note on the open string, for its level.)
        let (v, beta) = (0.25 * b.fast, 0.105 * b.far);
        let mut cello = b.cello();
        let bowed = stroke(&mut cello, string, b.hz(string, 0.0), b.bow(string as f32, 1.1 * b.heavy() * b.z(string) * v / beta, v, beta), 1.0);
        let bowed = left(tail(&bowed.heard, 0.3)).iter().fold(1e-30f32, |m, v| m.max(v.abs()));
        for up in [0.0f32, 5.0] {
            let hz = b.hz(string, up);
            let take = pluck(b, string, hz, 0.0, if up == 0.0 { 4.0 } else { 2.5 });
            let period = (RATE / hz) as usize;
            let env = envelope(take.heard.get(take.free..).unwrap_or(&[]), 2 * period);
            let top = env.iter().copied().fold(1e-30f32, f32::max);
            let last_over = |share: f32| env.iter().rposition(|e| *e > share * top).map_or(0.0, |k| 0.5 * k as f32);
            let (fall20, fall10) = (last_over(0.1), last_over(0.316));
            let one = envelope(take.heard.get(take.free..).unwrap_or(&[]), period);
            let top_one = one.iter().copied().fold(1e-30f32, f32::max);
            let rise = one.iter().position(|e| *e > 0.9 * top_one).map_or(f32::NAN, |k| 0.5 * k as f32);
            // (While it draws: until the hold begins to let go, which is
            // when the finger's force is at its most.)
            let held = take.finger.iter().enumerate().max_by(|a, c| a.1.abs().total_cmp(&c.1.abs())).map_or(0, |m| m.0);
            let draw = take.heard.iter().take(held).fold(1e-30f32, |m, v| m.max(v.abs()));
            let got = pitch(take.pull.get(take.free + (0.03 * RATE) as usize..take.free + (0.23 * RATE) as usize).unwrap_or(&[]), hz);
            let span = 0.05f32.max(4.0 / hz);
            let (first, later) = (centroid(take.after(0.0, span), hz), centroid(take.after(0.001 * fall10, 0.001 * fall10 + span), hz));
            let most = take.finger.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let after = take.finger.iter().skip(take.free).fold(0.0f32, |m, v| m.max(v.abs()));
            let levels: Vec<f32> = take.heard.get(take.free..).unwrap_or(&[]).chunks((0.2 * RATE) as usize).map(rms).collect();
            let grows = levels.iter().skip(1).zip(levels.iter().skip(2)).filter(|(a, _)| **a > 1e-9).map(|(a, c)| c / a).fold(0.0f32, f32::max);
            if up == 0.0 {
                open_fall = fall20;
            } else {
                faster += usize::from(fall20 <= 0.7 * open_fall);
            }
            tuned += usize::from(cents(got, hz).abs() <= 10.0);
            duller += usize::from(later <= 0.85 * first);
            println!(
                "   {string} +{up:.0} ({hz:6.1})  {fall20:7.0}  {:6.0}  {:+5.1}  {rise:7.1}  {:7.1}  {first:6.0} -> {later:6.0}  {:5.2}  {most:8.2}  {after:7.1e}  {grows:5.3}  {:+6.1}       {:+6.1}",
                last_over(0.01),
                cents(got, hz),
                20.0 * (draw / take.peak()).log10(),
                later / first,
                20.0 * (take.peak() / bowed).log10(),
                20.0 * take.peak().log10(),
            );
        }
    }
    println!("   stopped falls in 0.7 of its open string's time or less on {faster} of {STRINGS} strings; within 10 cents {tuned} of {}; duller later (0.85 or less) {duller} of {}", 2 * STRINGS, 2 * STRINGS);
    // The finger's place: the partial with a node under it is missing.
    print!("   plucked a fifth of the way along, the open string's fifth partial against its fourth and sixth (the pull on the bridge, dB):");
    for string in 0..STRINGS {
        let hz = b.hz(string, 0.0);
        let take = pluck(b, string, hz, 0.0, 0.3);
        let pull = take.pull.get(take.free..take.free + (0.1f32.max(8.0 / hz) * RATE) as usize).unwrap_or(&[]);
        let got = pitch(pull, hz);
        let part = |n: f32| power(pull, got * n);
        print!(" {:+.1}", 10.0 * (part(5.0) / (0.5 * (part(4.0) + part(6.0)))).log10());
    }
    println!();
    // Soft against hard.
    for (string, up) in [(2usize, 0.0f32), (2, 5.0), (0, 0.0), (3, 5.0)] {
        let hz = b.hz(string, up);
        let (soft, hard) = (pluck(b, string, hz, -9.0, 0.5), pluck(b, string, hz, 6.0, 0.5));
        let span = 0.05f32.max(4.0 / hz);
        let (dull, bright) = (centroid(soft.after(0.0, span), hz), centroid(hard.after(0.0, span), hz));
        println!("   string {string} +{up:.0}, 6 dB over plain against 9 dB under: {:+.1} dB louder at its peak; its partials' weight at {bright:.0} Hz against {dull:.0} ({:.2})", 20.0 * (hard.peak() / soft.peak()).log10(), bright / dull);
    }
}

/// A tremolo on the bench: the bow shaken on `string` stopped `up`
/// semitones for `strokes` strokes, at a plain stroke's speed, weight and
/// place. What a microphone hears, the string's pull on the bridge,
/// whether it slid under the hair and where on the hair it was (m), a
/// sample each; and the tremolo.
struct Shaken {
    heard: Vec<f32>,
    pull: Vec<f32>,
    slips: Vec<bool>,
    along: Vec<f32>,
    shake: Tremolo,
}

/// A plain stroke's bow on `string` stopped `up` semitones.
fn plain(b: &Bench, string: usize, up: f32) -> Bow {
    let (v, beta) = (0.25 * b.fast, 0.105 * b.far);
    let w = 1.1 * b.heavy() * b.z(string) * v * 2f32.powf(-up / 12.0) / beta;
    b.bow(string as f32, w, v, beta)
}

fn shaken(b: &Bench, string: usize, up: f32, strokes: usize) -> Shaken {
    let hz = b.hz(string, up);
    let shake = Tremolo::of(hz);
    let bow = plain(b, string, up);
    let mut cello = b.cello();
    let hand = stopped(&cello, string, hz);
    let n = (strokes as f32 * shake.stroke * RATE) as usize;
    let mut take = Shaken { heard: Vec::with_capacity(n), pull: Vec::with_capacity(n), slips: Vec::with_capacity(n), along: Vec::with_capacity(n), shake };
    let mut along = Tremolo::along(&b.size);
    for i in 0..n {
        let t = i as f32 / RATE;
        // (The bow comes up to its speed in 30 ms, its weight on from
        // the first.)
        let speed = bow.speed * (t / 0.03).min(1.0) * shake.way(t);
        along += speed / RATE;
        take.heard.push(cello.run(&Bow { speed, along, ..bow }, &hand)[0]);
        let (_, slip, pull) = cello.felt(string);
        take.pull.push(pull);
        take.slips.push(slip != 0.0);
        take.along.push(along);
    }
    take
}

fn trem(b: &Bench) {
    const STROKES: usize = 25;
    println!("15. Tremolo: the bow shaken near its tip at a plain stroke's speed and weight, the lowest and the highest string, open and a fourth up, {STROKES} strokes each (strokes a second, and periods of the note a stroke; the most hair a stroke uses, cm, and where on the hair it stays, as shares of it; how many strokes are well bowed over their second half: lettings-go a period within 0.35 of one; what is heard about a turn, its quietest 10 ms against the loudest 10 ms of the stroke after, dB, the median; cents; its level against a plain long note's, dB)");
    println!("   string       a second  periods  hair cm  on the hair   well bowed  dip dB  cents  on plain dB");
    let mut all = 0;
    for string in [0, STRINGS - 1] {
        for up in [0.0f32, 5.0] {
            let hz = b.hz(string, up);
            let take = shaken(b, string, up, STROKES);
            let per = take.shake.stroke * RATE;
            let at = |strokes: f32| (strokes * per) as usize;
            let range = |x: &[f32]| x.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
            let used = (0..STROKES).filter_map(|k| take.along.get(at(k as f32)..at(k as f32 + 1.0))).map(|c| range(c).1 - range(c).0).fold(0.0f32, f32::max);
            let (lo, hi) = range(&take.along);
            let got = pitch(take.pull.get(at(2.0)..).unwrap_or(&[]), hz);
            let well = (0..STROKES)
                .filter(|k| take.slips.get(at(*k as f32 + 0.5)..at(*k as f32 + 1.0)).is_some_and(|s| (slips_a_period(s, got) - 1.0).abs() < 0.35))
                .count();
            all += well;
            let (over, hop) = ((0.01 * RATE) as usize, 0.0005 * RATE);
            let env = envelope(&take.heard, over);
            // (The 10 ms that start in a span of the tremolo, in strokes.)
            let within = |from: f32, to: f32| env.get((at(from) as f32 / hop) as usize..(at(to) as f32 / hop) as usize).unwrap_or(&[]);
            let mut dips: Vec<f32> = (2..STROKES)
                .map(|j| {
                    let quiet = within(j as f32 - 0.5, j as f32 + 0.5).iter().copied().fold(f32::MAX, f32::min);
                    let loud = within(j as f32, j as f32 + 1.0).iter().copied().fold(1e-30f32, f32::max);
                    20.0 * (quiet / loud).log10()
                })
                .collect();
            dips.sort_by(f32::total_cmp);
            let dip = dips.get(dips.len() / 2).copied().unwrap_or(f32::NAN);
            let mut cello = b.cello();
            let long = stroke(&mut cello, string, hz, plain(b, string, up), 1.0);
            let level = rms(take.heard.get(at(2.0)..).unwrap_or(&[])) / rms(tail(&left(&long.heard), 0.5)).max(1e-30);
            println!(
                "   {string} +{up:.0} ({hz:6.1})  {:7.1}  {:7.1}  {:7.1}  {:.2} to {:.2}  {well:4} of {STROKES}  {dip:6.1}  {:+5.1}  {:+6.1}",
                1.0 / take.shake.stroke,
                take.shake.stroke * hz,
                100.0 * used,
                lo / b.size.player.hair,
                hi / b.size.player.hair,
                cents(got, hz),
                20.0 * level.log10(),
            );
        }
    }
    println!("   of {} strokes, {all} well bowed over their second half", 4 * STROKES);
    // Written strokes: a player's sixteenths at 170 beats a minute, up
    // and down the third string, each bowed the other way.
    let step = 60.0 / 170.0 / 4.0;
    let asks: Vec<Ask> = [0.0f32, 2.0, 4.0, 5.0, 7.0, 5.0, 4.0, 2.0]
        .iter()
        .cycle()
        .take(32)
        .enumerate()
        .map(|(i, up)| Ask { string: Some(2), ..Ask::new(0.3 + step * i as f64, step, b.size.midi(2) + up) })
        .collect();
    let mut cellist = Cellist::of(&b.size, RATE, b.seed, &asks);
    let n = (cellist.ends() * f64::from(RATE)) as usize;
    let (mut slips, mut speeds) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        cellist.run();
        slips.push(cellist.cello().felt(2).1 != 0.0);
        speeds.push(cellist.bow().speed);
    }
    let at = |a: &Ask, share: f64| ((a.at + share * a.len) * f64::from(RATE)) as usize;
    let well = asks.iter().filter(|a| slips.get(at(a, 0.5)..at(a, 1.0)).is_some_and(|s| (slips_a_period(s, dsp::hz(a.pitch)) - 1.0).abs() < 0.35)).count();
    let ways: Vec<f32> = asks.iter().map(|a| speeds.get(at(a, 0.6)).copied().unwrap_or(0.0)).collect();
    let turned = ways.iter().zip(ways.iter().skip(1)).filter(|(a, c)| *a * *c < 0.0).count();
    println!("   written strokes (a player's sixteenths at 170 a minute, {:.0} ms each, up and down the third string): {well} of {} well bowed over their second half; the bow turned between {turned} of {}", 1000.0 * step, asks.len(), asks.len() - 1);
    // The arm's own, as a player plays it: a note of a second and a half.
    for string in [0, STRINGS - 1] {
        let ask = Ask { how: Stroke::Shaken, string: Some(string as u8), ..Ask::new(0.3, 1.5, b.size.midi(string)) };
        let mut cellist = Cellist::of(&b.size, RATE, b.seed, &[ask]);
        let (mut turns, mut was, mut least) = (0, 0.0f32, f32::MAX);
        for i in 0..(1.8 * RATE) as usize {
            cellist.run();
            let (bow, t) = (cellist.bow(), i as f32 / RATE);
            if bow.speed * was < 0.0 {
                turns += 1;
            }
            if bow.speed != 0.0 {
                was = bow.speed;
            }
            if (0.3..1.75).contains(&t) {
                least = least.min(bow.force);
            }
        }
        println!("   a player's shaken note of 1.5 s on string {string}: the bow turns {turns} times ({:.1} strokes a second); its weight is never under {least:.2} N from the note's start to 50 ms before its end", (turns + 1) as f32 / 1.5);
    }
}

/// As a hand moves from rest to rest: no jerk at either end.
fn eased(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * s * (10.0 + s * (6.0 * s - 15.0))
}

/// A short stroke on the bench: what a microphone hears, the string's
/// pull on the bridge and whether it slid under the hair, a sample each;
/// the stroke; and the sample from which the bow is still (or off).
struct Brief {
    heard: Vec<f32>,
    pull: Vec<f32>,
    slips: Vec<bool>,
    stroke: Staccato,
    still: usize,
}

/// A short stroke on `string` stopped `up` semitones, `seconds` of it:
/// a plain stroke's bow, `fast` times as fast (and as heavy, for the
/// same tone), `heavy` times as heavy again, the way of `fast`'s sign.
/// It gathers its speed over 40 ms, goes its time and stops on the
/// string with its weight on; or, `lifted`, comes off the string over
/// the time it would have stopped in, still moving.
fn brief(b: &Bench, string: usize, up: f32, (fast, heavy): (f32, f32), lifted: bool, seconds: f32) -> Brief {
    let hz = b.hz(string, up);
    let stroke = Staccato::of(hz, f32::MAX);
    let bow = plain(b, string, up);
    let (v, w) = (bow.speed * fast, bow.force * fast.abs() * heavy);
    let mut cello = b.cello();
    let hand = stopped(&cello, string, hz);
    let n = (seconds * RATE) as usize;
    let mut take = Brief { heard: Vec::with_capacity(n), pull: Vec::with_capacity(n), slips: Vec::with_capacity(n), stroke, still: (stroke.moves() * RATE) as usize };
    for i in 0..n {
        let t = i as f32 / RATE;
        let (gathered, left) = (eased(t / 0.04), 1.0 - eased((t - stroke.goes) / stroke.halts));
        let (speed, force) = if lifted { (v * gathered, w * left) } else { (v * gathered * left, w) };
        take.heard.push(cello.run(&Bow { speed, force, ..bow }, &hand)[0]);
        let (_, slip, pull) = cello.felt(string);
        take.pull.push(pull);
        take.slips.push(slip != 0.0);
    }
    take
}

/// How long after sample `from` what is heard in `x` is last within
/// `db` dB of its peak (ms; 0: it was under already).
fn gone(x: &[f32], from: usize, db: f32) -> f32 {
    let env = envelope(x, (0.01 * RATE) as usize);
    let top = env.iter().copied().fold(1e-30f32, f32::max);
    let last = env.iter().rposition(|e| *e > top * 10f32.powf(-db / 20.0)).map_or(0.0, |k| 0.5 * k as f32);
    (last - 1000.0 * from as f32 / RATE).max(0.0)
}

/// For how long what is heard in `x` is within 20 dB of its peak (ms).
fn sounds(x: &[f32]) -> f32 {
    let env = envelope(x, (0.01 * RATE) as usize);
    let top = env.iter().copied().fold(1e-30f32, f32::max);
    0.5 * env.iter().filter(|e| **e > 0.1 * top).count() as f32
}

fn stac(b: &Bench) {
    println!("16. Staccato: a short stroke that stops on the string, its weight on, each open string (how long the bow moves, ms; once it is still, how long until what is heard has fallen 30 dB under the note's peak, ms; the same with the bow lifted at that moment instead, still moving; the one against the other; the stroke's peak against a plain long note's, dB)");
    println!("   string       moves ms  stopped ms  lifted ms  ratio  on plain dB");
    for string in 0..STRINGS {
        let hz = b.hz(string, 0.0);
        let (stopped, lifted) = (brief(b, string, 0.0, (1.0, 1.0), false, 3.0), brief(b, string, 0.0, (1.0, 1.0), true, 3.0));
        let (held, rang) = (gone(&stopped.heard, stopped.still, 30.0), gone(&lifted.heard, lifted.still, 30.0));
        let mut cello = b.cello();
        let long = stroke(&mut cello, string, hz, plain(b, string, 0.0), 1.0);
        let peak = |x: &[f32]| x.iter().fold(1e-30f32, |m, v| m.max(v.abs()));
        println!(
            "   {string} +0 ({hz:6.1})  {:8.0}  {held:10.0}  {rang:9.0}  {:5.1}  {:+6.1}",
            1000.0 * stopped.stroke.moves(),
            rang / held.max(0.5),
            20.0 * (peak(&stopped.heard) / peak(&left(&long.heard))).log10(),
        );
    }
    // Do they speak: every string, open and a fourth up, fast and slow,
    // light, plain and heavy, both ways.
    let (mut all, mut well, mut tuned) = (0, 0, 0);
    let mut by = [0usize; STRINGS];
    for (string, n) in by.iter_mut().enumerate() {
        for up in [0.0f32, 5.0] {
            for fast in [1.4f32, 0.6, -1.4, -0.6] {
                for heavy in [0.75f32, 1.0, 1.3] {
                    let hz = b.hz(string, up);
                    let take = brief(b, string, up, (fast, heavy), false, 0.5);
                    let goes = (take.stroke.goes * RATE) as usize;
                    let spoke = take.slips.get(goes / 2..goes).is_some_and(|s| (slips_a_period(s, hz) - 1.0).abs() < 0.35);
                    all += 1;
                    if spoke {
                        well += 1;
                        *n += 1;
                        let got = pitch(take.pull.get((0.04 * RATE) as usize..goes).unwrap_or(&[]), hz);
                        tuned += usize::from(cents(got, hz).abs() <= 20.0);
                    }
                }
            }
        }
    }
    println!("   of {all} short strokes (every string, open and a fourth up, 1.4 and 0.6 of a plain stroke's speed, 0.75, 1 and 1.3 of its weight, both ways): {well} well bowed over the second half of the bow's going (by string {by:?} of 24 each); of those, {tuned} within 20 cents");
    // As a player plays it: the same note written shorter and longer.
    let pitch_asked = b.size.midi(2) + 2.0;
    let play = |how: Stroke, len: f64| {
        let ask = Ask { how, string: Some(2), ..Ask::new(0.3, len, pitch_asked) };
        let mut cellist = Cellist::of(&b.size, RATE, b.seed, &[ask]);
        let n = ((0.3 + len + 1.5) * f64::from(RATE)) as usize;
        let (mut heard, mut bows) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for _ in 0..n {
            heard.push(cellist.run()[0]);
            bows.push((cellist.bow().speed, cellist.bow().force));
        }
        (heard, bows)
    };
    print!("   a player's short stroke on the third string a tone up:");
    for len in [0.25f64, 0.5, 1.0] {
        let (heard, bows) = play(Stroke::Short, len);
        let from = (0.3 * RATE) as usize;
        // (Still: the first sample after the note's start at which the
        // bow, having moved, does not: not a micron a second.)
        let moved = bows.iter().skip(from).position(|b| b.0.abs() > 1e-3).unwrap_or(0);
        let still = bows.iter().skip(from + moved).position(|b| b.0.abs() < 1e-6).map_or(0, |k| moved + k);
        let after = (0.05 * RATE) as usize;
        let weight = bows.get(from + still..from + still + after).unwrap_or(&[]).iter().fold(f32::MAX, |m, b| m.min(b.1));
        print!(" written {len} s it sounds {:.0} ms (the bow still {:.0} ms in, its weight then and for 50 ms after never under {weight:.2} N);", sounds(&heard), 1000.0 * still as f32 / RATE);
    }
    let (heard, _) = play(Stroke::Drawn, 0.5);
    println!(" the note drawn, written 0.5 s, sounds {:.0} ms", sounds(&heard));
}

fn place(b: &Bench) {
    const SHARES: [f32; 5] = [PONTICELLO, 0.65, 1.0, 1.35, TASTO];
    println!("17. The bow's place: every open string under a steady stroke at {PONTICELLO} (sul ponticello), 0.65, 1, 1.35 and {TASTO} (sul tasto) of the player's place, the bow as much slower or faster, its weight the same (the share of the string the bow is asked to be at, and is: no nearer the bridge than 3 samples and half its ribbon; where the weight of the note's partials lies in what is heard, Hz; cents from the same string's note at 1; level against it, dB; lettings-go a period)");
    println!("   string        place  asked    had  centroid Hz  cents  level dB  lettings-go");
    let (mut bright, mut dull, mut ordered, mut tuned, mut level, mut well) = (0, 0, 0, 0, 0, 0);
    for string in 0..STRINGS {
        let hz = b.hz(string, 0.0);
        let bow = plain(b, string, 0.0);
        let near = bow.place / b.size.length;
        let open = b.cello().stop(string, hz);
        let rows = SHARES.map(|share| {
            let at = placed(near, share);
            let mut cello = b.cello();
            let take = stroke(&mut cello, string, hz, Bow { speed: bow.speed * at / near, place: at * b.size.length, ..bow }, 1.2);
            let heard = left(&take.heard);
            let got = pitch(tail(&take.pull, 0.5), hz);
            (centroid(tail(&heard, 0.5), got), got, rms(tail(&heard, 0.5)), slips_a_period(tail(&take.slips, 0.5), got))
        });
        let [pont, _, plain_row, _, tasto] = rows;
        for (share, row) in SHARES.iter().zip(&rows) {
            let at = placed(near, *share);
            let had = (at * open).max(3.0 + 0.5 * b.size.ribbon / b.size.length * open) / open;
            println!(
                "   {string} +0 ({hz:6.1})  {share:4.2}  {at:5.3}  {had:5.3}  {:11.0}  {:+5.1}  {:+8.1}  {:11.2}",
                row.0,
                cents(row.1, plain_row.1),
                20.0 * (row.2 / plain_row.2).log10(),
                row.3,
            );
        }
        bright += usize::from(pont.0 >= 1.25 * plain_row.0);
        dull += usize::from(tasto.0 <= 0.85 * plain_row.0);
        ordered += usize::from(rows.iter().zip(rows.iter().skip(1)).all(|(a, c)| a.0 > c.0));
        tuned += [pont, tasto].iter().filter(|r| cents(r.1, plain_row.1).abs() <= 20.0).count();
        level += [pont, tasto].iter().filter(|r| (20.0 * (r.2 / plain_row.2).log10()).abs() <= 6.0).count();
        well += usize::from((tasto.3 - 1.0).abs() <= 0.1);
    }
    println!("   of {STRINGS} strings: sul ponticello 1.25 times as bright as plain or more on {bright}; sul tasto 0.85 as bright or less on {dull}; brighter at each step nearer the bridge on {ordered}; within 20 cents of plain {tuned} of {}; within 6 dB of plain {level} of {}; sul tasto well bowed (within 0.1 of one letting-go a period) on {well}", 2 * STRINGS, 2 * STRINGS);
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
        if let Err(e) = play::wav::write(std::path::Path::new(out), &half) {
            eprintln!("{out}: {e}");
            return false;
        }
        println!("{out}: a scale on each string, peak {peak:.4} before it was set to a half");
    }
    true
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
        draws: after("--draws").and_then(|a| a.parse().ok()),
    };
    let sections = ["--weights", "--attacks", "--spectrum", "--scale", "--start", "--clean", "--tuning", "--settle", "--pizz", "--trem", "--stac", "--place", "--laws"];
    let seeds: Vec<u32> = after("--seed").map_or(vec![1], |a| a.split(',').filter_map(|s| s.parse().ok()).collect());
    let asked: Vec<&str> = sections.into_iter().filter(|s| has(s)).collect();
    for size in sizes {
        for with in combinations(&tries) {
            let mut size = size;
            for (key, value) in &with {
                let p = &mut size.player;
                match key.as_str() {
                    "plain" => p.plain = *value,
                    "place" => p.place = *value,
                    "weight" => p.weight = *value,
                    "bite" => p.bite = *value,
                    "rise" => p.rise = f64::from(*value),
                    "own" => size.strings.iter_mut().for_each(|s| s.ring.0 *= *value),
                    "ring" => size.strings.iter_mut().for_each(|s| s.ring.1 *= *value),
                    "top" => size.strings.iter_mut().for_each(|s| s.top *= *value),
                    "ring3" => size.strings.iter_mut().skip(3).for_each(|s| s.ring.1 *= *value),
                    "top3" => size.strings.iter_mut().skip(3).for_each(|s| s.top *= *value),
                    "twist" => size.strings.iter_mut().for_each(|s| s.twist *= *value),
                    "ribbon" => size.ribbon *= *value,
                    "stretch" => size.hair_ea *= *value,
                    _ => {
                        eprintln!("--with {key}: plain, place, weight, bite, rise, own, ring, top, ring3, top3, twist, ribbon or stretch");
                        return ExitCode::FAILURE;
                    }
                }
            }
            let p = size.player;
            println!("== {} (plain {}, place {}, weight {}, bite {}, rise {})", size.name, p.plain, p.place, p.weight, p.bite, p.rise);
            if with.iter().any(|w| w.0 == "own" || w.0.starts_with("ring") || w.0.starts_with("top")) {
                println!("   strings' ring at their own pitch and at 2 kHz (s) and top (Hz): {:?}", size.strings.map(|s| (s.ring.0, s.ring.1, s.top)));
            }
            if with.iter().any(|w| ["twist", "ribbon", "stretch"].contains(&w.0.as_str())) {
                println!("   the hair {} m wide, {} N stiff; the strings' twist {:?}", size.ribbon, size.hair_ea, size.strings.map(|s| s.twist));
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
                        "--pizz" => pizz(&b, &lab),
                        "--trem" => trem(&b),
                        "--stac" => stac(&b),
                        "--place" => place(&b),
                        _ => laws(&b),
                    }
                }
            }
        }
    }
    ExitCode::SUCCESS
}
