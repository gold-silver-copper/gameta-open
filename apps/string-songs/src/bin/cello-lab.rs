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

/// How many times a period the string lets go of the hair, over `x`.
fn slips_a_period(slips: &[bool], hz: f32) -> f32 {
    let starts = slips.windows(2).filter(|w| matches!(w, [false, true])).count();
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
    let out = std::env::args().nth(1);
    let bow = |string: f32, force: f32, speed: f32, beta: f32| Bow {
        speed,
        force,
        place: beta * LENGTH,
        angle: Bow::on(string),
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
        let half: Vec<f32> = wav.chunks(4).flat_map(|c| [c[0], c[1]]).collect();
        if let Err(e) = play::wav::write(std::path::Path::new(&out), &half) {
            eprintln!("{out}: {e}");
            return ExitCode::FAILURE;
        }
        println!("{out}: a scale on each string, peak {peak:.4} before it was set to a half");
    }
    ExitCode::SUCCESS
}
