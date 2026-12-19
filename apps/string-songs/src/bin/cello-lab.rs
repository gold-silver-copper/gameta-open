//! The physical cello on the bench: a bow held steady on a string, and
//! what is measured of it. Not music: the numbers a bowed string is known
//! by, read off the model.
//!
//! ```text
//! cello-lab [OUT.wav]
//! ```

use std::process::ExitCode;

use dsp::cello::{Bow, Cello, Hand, LENGTH, Stop};

const RATE: f32 = 88_200.0;

/// A steady stroke on `string` stopped at `hz` (its open pitch: open):
/// `seconds` of it, what the bridge is pulled by on that string, the
/// microphones, and the slips a period it settles to.
struct Take {
    pull: Vec<f32>,
    heard: Vec<[f32; 2]>,
    slips: Vec<bool>,
}

fn stroke(cello: &mut Cello, string: usize, hz: f32, bow: Bow, seconds: f32) -> Take {
    let mut hand = Hand::OFF;
    if hz > Cello::open(string) * 1.001
        && let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut())
    {
        *stop = Stop {
            at: cello.stop(string, hz),
            firm: 1.0,
        };
    }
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

fn main() -> ExitCode {
    let strings_tried: Vec<usize> = std::env::var("STRINGS").ok().map_or(vec![0, 1, 2, 3], |s| s.split(',').filter_map(|x| x.parse().ok()).collect());
    let out = std::env::args().nth(1);
    let bow = |string: f32, force: f32, speed: f32, beta: f32| Bow {
        speed,
        force,
        place: beta * LENGTH,
        angle: Bow::on(string),
        ..Bow::UP
    };

    println!("1. In tune, and one slip a period (bow 0.25 m/s, 1 N, a tenth of the string from the bridge)");
    println!("   string  note Hz   sounds Hz   cents   slips/period   pull rms N");
    for string in 0..4usize {
        for up in [0.0f32, 4.0, 7.0, 12.0, 19.0] {
            let hz = Cello::open(string) * 2f32.powf(up / 12.0);
            let mut cello = Cello::new(RATE, 1);
            let take = stroke(&mut cello, string, hz, bow(string as f32, 1.0, 0.25, 0.1), 1.2);
            let got = pitch(tail(&take.pull, 0.4), hz);
            println!(
                "   {string}       {hz:8.2}  {got:9.2}  {:6.1}   {:6.2}         {:7.3}",
                1200.0 * (got / hz).log2(),
                slips_a_period(tail(&take.slips, 0.4), got),
                rms(tail(&take.pull, 0.4)),
            );
        }
    }

    println!("2. The weights a string takes (D string open, 0.2 m/s): slips a period, and cents, by weight and place");
    print!("   place \\ N ");
    let weights = [0.02f32, 0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.2, 6.4, 12.8];
    for w in weights {
        print!("{w:11.2}");
    }
    println!();
    for beta in [0.04f32, 0.07, 0.11, 0.18] {
        print!("   {beta:8.2}  ");
        for w in weights {
            let hz = Cello::open(2);
            let mut cello = Cello::new(RATE, 1);
            let take = stroke(&mut cello, 2, hz, bow(2.0, w, 0.2, beta), 1.0);
            let got = pitch(tail(&take.pull, 0.3), hz);
            let slips = slips_a_period(tail(&take.slips, 0.3), hz);
            print!(" {slips:4.1}/{:+5.0}", 1200.0 * (got / hz).log2());
        }
        println!();
    }

    if std::env::args().any(|a| a == "--weights") {
        println!("5. The weights each string takes with one slip a period (N, least to most; over weight = k z v / place: k least to most), and ms to settle at the middle one");
        let tried: Vec<f32> = (0..22).map(|i| 0.06 * 1.3f32.powi(i)).collect();
        let long: f32 = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(0.6);
        let only: Option<usize> = std::env::args().nth(3).and_then(|a| a.parse().ok());
        for string in (0..4usize).filter(|s| only.is_none_or(|o| o == *s)) {
            for up in [0.0f32, 7.0] {
                let hz = Cello::open(string) * 2f32.powf(up / 12.0);
                for beta in [0.07f32, 0.105, 0.15] {
                    for v in [0.12f32, 0.25, 0.5] {
                        let good: Vec<f32> = tried
                            .iter()
                            .copied()
                            .filter(|w| {
                                let mut cello = Cello::new(RATE, 1);
                                let take = stroke(&mut cello, string, hz, bow(string as f32, *w, v, beta), long);
                                let got = pitch(tail(&take.pull, 0.2), hz);
                                let slips = slips_a_period(tail(&take.slips, 0.2), got);
                                (slips - 1.0).abs() < 0.08 && (1200.0 * (got / hz).log2()).abs() < 30.0
                            })
                            .collect();
                        let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
                        let k = |w: f32| w * beta / (z * v);
                        let (lo, hi) = (good.first().copied().unwrap_or(0.0), good.last().copied().unwrap_or(0.0));
                        println!("   string {string} +{up:2.0}  place {beta:.3}  speed {v:.2}:  {lo:5.2} to {hi:5.2} N ({} of them)   k {:.2} to {:.2}", good.len(), k(lo), k(hi));
                    }
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--attacks") {
        println!("6. From rest: ms until the string keeps one slip a period, by weight (k: weight = k z v / place) and by how long the bow takes to reach its speed (ms). place 0.105; speed 0.25 then 0.12");
        let ks = [0.3f32, 0.45, 0.65, 0.9, 1.3, 1.9, 2.7];
        let rises = [10.0f32, 25.0, 50.0, 90.0, 150.0, 250.0];
        for string in strings_tried.iter().copied() {
            for up in [0.0f32, 7.0] {
                for v in [0.25f32] {
                    let hz = Cello::open(string) * 2f32.powf(up / 12.0);
                    let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
                    println!("   string {string} +{up:.0} ({hz:.0} Hz, a period {:.1} ms), speed {v}:   rise ms {rises:?}", 1000.0 / hz);
                    for k in ks {
                        print!("     k {k:4.2} ({:5.2} N):", k * z * v / 0.105);
                        for rise in rises {
                            let mut cello = Cello::new(RATE, 1);
                            let mut hand = Hand::OFF;
                            if up > 0.0
                                && let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut())
                            {
                                *stop = Stop { at: cello.stop(string, hz), firm: 1.0 };
                            }
                            let n = (1.0 * RATE) as usize;
                            let mut slips = Vec::with_capacity(n);
                            for i in 0..n {
                                let s = (i as f32 / (rise * 0.001 * RATE)).min(1.0);
                                let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
                                let now = Bow { speed: v * eased, ..bow(string as f32, k * z * v / 0.105, v, 0.105) };
                                cello.run(&now, &hand);
                                slips.push(cello.felt(string).1 != 0.0);
                            }
                            // The first stretch of four periods from which nine in ten are well bowed.
                            let w = (4.0 * RATE / hz) as usize;
                            let exact: Vec<bool> = slips.chunks(w).filter(|c| c.len() == w).map(|c| dsp::cello::one_slip(c, RATE / hz)).collect();
                            let from = (0..exact.len()).find(|i| {
                                let rest = exact.get(*i..).unwrap_or(&[]);
                                rest.len() >= 4 && rest.iter().filter(|e| **e).count() * 10 >= rest.len() * 9 && rest.first() == Some(&true)
                            });
                            if std::env::var("TRACE").is_ok() {
                                let counts: Vec<String> = exact.iter().map(|e| if *e { "o".to_string() } else { ".".to_string() }).collect();
                                println!("\n       k {k} rise {rise}: {}", counts.join(""));
                            }
                            if std::env::var("EPISODES").is_ok() {
                                // Each letting-go in a late stretch: when (periods), how long (share of a period).
                                let period = RATE / hz;
                                let from = (0.6 * RATE) as usize;
                                let mut line = String::new();
                                let mut start = None;
                                for (i, s) in slips.iter().enumerate().skip(from).take((8.0 * period) as usize) {
                                    match (start, *s) {
                                        (None, true) => start = Some(i),
                                        (Some(b), false) => {
                                            line += &format!(" {:.2}+{:.3}", (b - from) as f32 / period, (i - b) as f32 / period);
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
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--spectrum") {
        println!("7. A steady open D (0.25 m/s, weight by the rule): how strong each harmonic is in the string's pull on the bridge and in what a microphone hears (dB under the first)");
        let hz = Cello::open(2);
        let mut cello = Cello::new(RATE, 1);
        let beta = 0.105;
        let take = stroke(&mut cello, 2, hz, bow(2.0, 0.85 * 0.67 * 0.25 / beta, 0.25, beta), 2.0);
        let pull = tail(&take.pull, 1.0);
        let heard: Vec<f32> = tail(&take.heard, 1.0).iter().map(|h| h[0]).collect();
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
            println!("   {n:3} ({f:6.0} Hz): pull {:6.1}   heard {:6.1}   a sawtooth's {:6.1}", level(pull, f) - p1, level(&heard, f) - h1, -20.0 * (n as f32).log10());
        }
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--scale") {
        use dsp::cello::{Ask, Cellist};
        let scale: Vec<Ask> = [50.0f32, 52.0, 54.0, 55.0, 57.0, 59.0, 61.0, 62.0].iter().enumerate().map(|(i, p)| Ask::new(0.3 * i as f64 + 0.1, 0.3, *p)).collect();
        let (mut cellist, _) = Cellist::rehearsed(RATE, 1, &scale, 1);
        let lies = cellist.lies().to_vec();
        let frames = (cellist.ends() * f64::from(RATE)) as usize;
        let mut felt = vec![Vec::new(); 4];
        for _ in 0..frames {
            cellist.run();
            for (s, f) in felt.iter_mut().enumerate() {
                let (_, slip, pull) = cellist.cello().felt(s);
                f.push((pull, slip != 0.0));
            }
        }
        for (a, l) in scale.iter().zip(&lies) {
            let (from, to) = ((a.at + 0.5 * a.len) as f32, (a.at + a.len - 0.01) as f32);
            let part = felt.get(usize::from(l.string)).and_then(|f| f.get((from * RATE) as usize..(to * RATE) as usize)).unwrap_or(&[]);
            let pull: Vec<f32> = part.iter().map(|f| f.0).collect();
            let slid: Vec<bool> = part.iter().map(|f| f.1).collect();
            let want = dsp::hz(a.pitch);
            let got = pitch(&pull, want);
            println!("   {} on string {} finger {}: {:+.1} cents, one slip {}", a.pitch, l.string, l.finger, 1200.0 * (got / want).log2(), dsp::cello::one_slip(&slid, RATE / got));
        }
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--start") {
        println!("10. A start as the player makes it (weight growing with the speed, a bite, then the weight it goes on with: k), lettings-go a period each 60 ms");
        let mut tally = (0u32, 0u32, 0u32);
        for (string, beta, v) in [(1usize, 0.12f32, 0.172f32), (1, 0.105, 0.25), (2, 0.12, 0.19), (3, 0.12, 0.22), (0, 0.105, 0.2)] {
            let hz = Cello::open(string);
            let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
            for k in [0.5f32, 0.64, 0.8, 1.0, 1.25] {
                for (name, bite, grow) in [("weight with the speed, a bite", 1.6f32, true), ("weight with the speed", 1.0, true), ("weight laid on first", 1.0, false), ("laid on first, a bite", 1.6, false)] {
                    let mut cello = Cello::new(RATE, 1);
                    let mut slips = Vec::new();
                    for i in 0..(0.72 * RATE) as usize {
                        let t = i as f32 / RATE;
                        let s = (t / 0.04).min(1.0);
                        let eased = s * s * s * (10.0 + s * (6.0 * s - 15.0));
                        let relax = ((t - 0.04) / 0.07).clamp(0.0, 1.0);
                        let w = k * z * v / beta * (bite + (1.0 - bite) * relax) * if grow { eased } else { 1.0 };
                        let now = Bow { speed: v * eased, ..bow(string as f32, w, v, beta) };
                        cello.run(&now, &Hand::OFF);
                        slips.push(cello.felt(string).1 != 0.0);
                    }
                    let per: Vec<f32> = slips.chunks((0.06 * RATE) as usize).map(|c| slips_a_period(c, hz)).collect();
                    tally.0 += 1;
                    tally.1 += u32::from(per.iter().skip(3).take(8).all(|r| (*r - 1.0).abs() < 0.35));
                    tally.2 += u32::from(per.iter().skip(6).take(5).all(|r| (*r - 1.0).abs() < 0.35));
                    if std::env::var("ROWS").is_ok() {
                        println!("   string {string} place {beta} speed {v} k {k:4.2} {name:30}: {per:.1?}");
                    }
                }
            }
        }
        println!("   of {} starts: {} well bowed from 180 ms on, {} from 360 ms on", tally.0, tally.1, tally.2);
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--clean") {
        println!("9. Lettings-go a period in a steady note (1.0: well bowed; 0.0: the string never lets go; *: ten or more), by weight (k: weight = k z v / place, the place a share of the sounding length); place 0.105 of the open string");
        let ks = [0.35f32, 0.5, 0.7, 0.9, 1.1, 1.3, 1.6, 1.9, 2.3, 2.8, 3.4];
        println!("   k                      {ks:?}");
        let mut well = 0;
        for string in strings_tried.iter().copied() {
            for up in [0.0f32, 4.0, 7.0] {
                for v in [0.5f32, 0.25, 0.12] {
                    let hz = Cello::open(string) * 2f32.powf(up / 12.0);
                    let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
                    print!("   string {string} +{up:.0} speed {v:.2}:");
                    for k in ks {
                        let w = k * z * v * 2f32.powf(-up / 12.0) / 0.105;
                        let mut cello = Cello::new(RATE, 1);
                        let take = stroke(&mut cello, string, hz, bow(string as f32, w, v, 0.105), 1.2);
                        let slips = tail(&take.slips, 0.5);
                        let got = pitch(tail(&take.pull, 0.5), hz);
                        let ratio = slips_a_period(slips, got);
                        well += usize::from((ratio - 1.0).abs() < 0.04);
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
        println!("   well bowed in {well} of them");
        return ExitCode::SUCCESS;
    }

    if std::env::args().any(|a| a == "--laws") {
        println!("8. What the tests will ask");
        for string in 0..4usize {
            for up in [0.0f32, 4.0, 7.0] {
                let hz = Cello::open(string) * 2f32.powf(up / 12.0);
                let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
                let w = 1.1 * z * 0.25 * 2f32.powf(-up / 12.0) / 0.105;
                let mut cello = Cello::new(RATE, 1);
                let take = stroke(&mut cello, string, hz, bow(string as f32, w, 0.25, 0.105), 1.2);
                let got = pitch(tail(&take.pull, 0.3), hz);
                println!("   string {string} +{up}: {w:.2} N, one slip {}, {:+.1} cents", dsp::cello::one_slip(tail(&take.slips, 0.3), RATE / got), 1200.0 * (got / hz).log2());
            }
        }
        for w in [0.03f32, 0.06, 9.0, 14.0] {
            let hz = Cello::open(2);
            let mut cello = Cello::new(RATE, 1);
            let take = stroke(&mut cello, 2, hz, bow(2.0, w, 0.2, 0.11), 1.0);
            let got = pitch(tail(&take.pull, 0.3), hz);
            println!("   D open {w} N: one slip {}, {:+.1} cents", dsp::cello::one_slip(tail(&take.slips, 0.3), RATE / hz), 1200.0 * (got / hz).log2());
        }
        for (name, string, hz) in [("G3 on the D string", 2usize, 196.0f32), ("F#3 on the D string", 2, 185.0), ("D4 on the A string", 3, 293.66), ("C#4 on the A string", 3, 277.18)] {
            let mut cello = Cello::new(RATE, 1);
            let z = [1.44f32, 1.0, 0.67, 0.56].get(string).copied().unwrap_or(1.0);
            let take = stroke(&mut cello, string, hz, bow(string as f32, 1.1 * z * 0.25 * Cello::open(string) / hz / 0.105, 0.25, 0.105), 1.0);
            let level = rms(&tail(&take.heard, 0.3).iter().map(|h| h[0]).collect::<Vec<_>>());
            let mut rest = Vec::new();
            let mut hand = Hand::OFF;
            if let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut()) {
                *stop = Stop { at: cello.stop(string, hz), firm: 1.0 };
            }
            for i in 0..(1.5 * RATE) as usize {
                // (The bow lifts; the finger damps its string for 50 ms, then lifts.)
                if i == (0.05 * RATE) as usize {
                    hand = Hand::OFF;
                }
                if let Some(stop) = hand.stops.get_mut(string).and_then(|s| s.first_mut()).filter(|_| i < (0.05 * RATE) as usize) {
                    stop.firm = 0.3;
                }
                rest.push(cello.run(&Bow::UP, &hand)[0]);
            }
            let part = |from: f32, to: f32| 20.0 * (rms(rest.get((from * RATE) as usize..(to * RATE) as usize).unwrap_or(&[])) / level).log10();
            let steps: Vec<f32> = (0..14).map(|k| part(0.1 * k as f32 + 0.1, 0.1 * k as f32 + 0.2)).collect();
            println!("   {name}: left after the bow, each tenth of a second (dB): {steps:.1?}");
        }
        return ExitCode::SUCCESS;
    }

    println!("3. The bridge under the G string: how readily it moves (mm/s a newton)");
    let cello = Cello::new(RATE, 1);
    for hz in [80.0f32, 98.0, 120.0, 150.0, 172.0, 185.0, 192.0, 200.0, 224.0, 263.0, 400.0, 800.0, 1600.0, 3200.0] {
        print!("   {hz:.0}: {:.1}", 1000.0 * cello.ready(hz, 1));
    }
    println!();

    println!("4. A note left alone: G3 bowed on the D string for a second, the bow lifted; what the microphones hear after (dB under the bowed note)");
    let mut cello = Cello::new(RATE, 1);
    let hz = 196.0;
    let take = stroke(&mut cello, 2, hz, bow(2.0, 1.0, 0.25, 0.1), 1.0);
    let level = rms(&tail(&take.heard, 0.3).iter().map(|h| h[0]).collect::<Vec<_>>());
    let mut hand = Hand::OFF;
    if let Some(stop) = hand.stops.get_mut(2).and_then(|s| s.first_mut()) {
        *stop = Stop {
            at: cello.stop(2, hz),
            firm: 1.0,
        };
    }
    let mut wav: Vec<f32> = take.heard.iter().flat_map(|h| [h[0], h[1]]).collect();
    let mut rest = Vec::new();
    for i in 0..(2.0 * RATE) as usize {
        // (The finger lifts a quarter of a second after the bow.)
        if i == (0.25 * RATE) as usize {
            hand = Hand::OFF;
        }
        rest.push(cello.run(&Bow::UP, &hand));
    }
    wav.extend(rest.iter().flat_map(|h| [h[0], h[1]]));
    for (from, to) in [(0.05f32, 0.25f32), (0.3, 0.5), (0.9, 1.1), (1.7, 1.9)] {
        let part: Vec<f32> = rest
            .get((from * RATE) as usize..(to * RATE) as usize)
            .unwrap_or(&[])
            .iter()
            .map(|h| h[0])
            .collect();
        print!("   {from:.2}-{to:.2} s: {:6.1}", 20.0 * (rms(&part) / level).log10());
    }
    println!();

    if let Some(out) = out {
        // A scale on each string, for the ear and the spectrum.
        let mut cello = Cello::new(RATE, 1);
        let mut song = Vec::new();
        for string in 0..4usize {
            for (i, up) in [0.0f32, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0].into_iter().enumerate() {
                let hz = Cello::open(string) * 2f32.powf(up / 12.0);
                let way = if i % 2 == 0 { 1.0 } else { -1.0 };
                let take = stroke(&mut cello, string, hz, bow(string as f32, 1.0, 0.25 * way, 0.1), 0.5);
                song.extend(take.heard);
            }
        }
        let peak = song.iter().flatten().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
        wav = song.iter().flat_map(|h| [0.5 * h[0] / peak, 0.5 * h[1] / peak]).collect();
        // (Every other sample: the lab's rate is twice a file's.)
        let half: Vec<f32> = wav.as_chunks::<4>().0.iter().flat_map(|[l, r, ..]| [*l, *r]).collect();
        if let Err(e) = play::wav::write(std::path::Path::new(&out), &half) {
            eprintln!("{out}: {e}");
            return ExitCode::FAILURE;
        }
        println!("{out}: a scale on each string, peak {peak:.4} before it was set to a half");
    }
    ExitCode::SUCCESS
}
