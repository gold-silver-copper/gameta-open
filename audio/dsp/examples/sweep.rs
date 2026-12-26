//! Scratch: many settings of the horn and the trombone, each one's harmonics
//! at three forces, as text.
use dsp::{Brass, BrassPatch, Breath};

const R: f32 = 44_100.0;

/// How much of `f` is in `x`, under a Hann window.
fn tone(x: &[f32], f: f32) -> f32 {
    let w = std::f64::consts::TAU * f64::from(f / R);
    let (mut re, mut im, mut all) = (0.0f64, 0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        let (s, c) = (w * i as f64).sin_cos();
        re += h * f64::from(*v) * c;
        im += h * f64::from(*v) * s;
        all += h;
    }
    (2.0 * re.hypot(im) / all.max(1e-9)) as f32
}

fn db(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32)
        .max(1e-20)
        .log10()
}

/// Whether it speaks, holds its peak and its range as the laws ask, with a
/// little room.
fn lawful(patch: &BrassPatch, made: &Brass) -> bool {
    let play = |breath, n: f32, vel: f32, held: f32, secs: f32| {
        let mut b = made.clone();
        b.play(breath, dsp::hz(n), vel, (held * R) as u64);
        (0..(secs * R) as usize)
            .map(|_| b.run())
            .collect::<Vec<f32>>()
    };
    let part = |x: &[f32], a: f32, b: f32| {
        db(x.get((a * R) as usize..((b * R) as usize).min(x.len()))
            .unwrap_or(&[]))
    };
    let most = |x: &[f32], to: usize| {
        (0..to)
            .map(|k| part(x, k as f32 * 0.01, k as f32 * 0.01 + 0.01))
            .fold(-200.0, f32::max)
    };
    let (low, top) = patch.range();
    // Quick notes and short notes speak.
    for n in [low + 1.0, low + 6.0, low + 13.0, low + 25.0, top - 3.0] {
        let held = part(&play(Breath::Long, n, 0.55, 1.0, 0.8), 0.5, 0.8);
        if most(&play(Breath::Long, n, 0.55, 0.14, 0.14), 14) < held - 4.5 {
            return false;
        }
    }
    for n in [low, low + 2.0, low + 5.0] {
        let held = part(&play(Breath::Long, n, 0.7, 1.0, 0.8), 0.5, 0.8);
        if most(&play(Breath::Staccato, n, 0.7, 1.0, 0.4), 40) < held - 4.5 {
            return false;
        }
    }
    // Louder is louder, by no more than 15 dB, and never past full.
    for n in [low + 6.0, (low + top) / 2.0, (low + 3.0 * top) / 4.0] {
        let at = [0.05, 0.35, 0.7, 1.0].map(|v| {
            let x = play(Breath::Long, n.round(), v, 1.0, 0.8);
            let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            (part(&x, 0.5, 0.8), peak)
        });
        let up = at.windows(2).all(|p| match p {
            [a, b] => b.0 > a.0 + 0.5,
            _ => true,
        });
        if !up || at[3].0 - at[0].0 > 15.3 || at.iter().any(|a| a.1 > 0.95) {
            return false;
        }
    }
    true
}

fn main() {
    let whole = BrassPatch::HORN;
    let slide = BrassPatch::TROMBONE;
    let mut jobs: Vec<(&str, String, BrassPatch)> = Vec::new();
    let _ = slide;
    for (who, p) in [
        ("trumpet", BrassPatch::TRUMPET),
        ("tuba", BrassPatch::TUBA),
        ("horn", whole),
    ] {
        jobs.push((who, "as-is".into(), p));
        let mut seed = 12345u64;
        let mut pick = |lo: f32, hi: f32| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            lo + (hi - lo) * ((seed >> 40) as f32 / (1u64 << 24) as f32)
        };
        for _ in 0..2500 {
            let gentle = pick(2.0, 12.0);
            let free = pick(4.0, 40.0);
            let leak = pick(0.7, 2.6);
            let cylinder = pick(0.05, 1.3f32).min(1.0);
            let hard = pick(6000.0, 16000.0);
            let soft = pick(700.0, 3500.0);
            let late = pick(0.5, 5.0);
            let struck = pick(0.4, 4.0);
            let hand = p.hand;
            let q = BrassPatch {
                lips: (p.lips.0, (gentle, free), leak),
                cylinder,
                breath: (soft, hard),
                hand,
                late,
                struck,
                ..p
            };
            let name = format!(
                "g{gentle:.2} f{free:.1} l{leak:.2} c{cylinder:.2} h{hard:.0} s{soft:.0} hand{hand:.2} late{late:.2} t{struck:.2}"
            );
            jobs.push((who, name, q));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let one = |job: &(&str, String, BrassPatch)| {
        let (who, name, patch) = job;
        let made = Brass::new(R, *patch, 7);
        if name != "as-is" && !lawful(patch, &made) {
            return;
        }
        let mut out = String::new();
        let notes = match *who {
            "trumpet" => [54.0f32, 60.0, 66.0, 72.0, 78.0, 83.0],
            "tuba" => [29.0, 34.0, 39.0, 45.0, 51.0, 57.0],
            _ => [38.0, 45.0, 53.0, 60.0, 65.0, 71.0],
        };
        for n in notes {
            for vel in [0.15f32, 0.5, 1.0] {
                let mut b = made.clone();
                b.play(Breath::Long, dsp::hz(n), vel, (1.2 * R) as u64);
                let x: Vec<f32> = (0..(1.1 * R) as usize).map(|_| b.run()).collect();
                let held = x.get((0.6 * R) as usize..).unwrap_or(&[]);
                let rms = |x: &[f32]| {
                    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
                };
                let whole = rms(held);
                let spoken = (x.chunks((0.01 * R) as usize)).position(|c| rms(c) > 0.5 * whole);
                let hs: Vec<String> = (1..=20)
                    .map(|k| {
                        format!(
                            "{:.0}",
                            20.0 * tone(held, dsp::hz(n) * k as f32).max(1e-9).log10()
                        )
                    })
                    .collect();
                out += &format!(
                    "{who}|{name}|{n}|{vel}|{}|{}\n",
                    spoken.unwrap_or(99) * 10,
                    hs.join(" ")
                );
            }
        }
        print!("{out}");
    };
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(j) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    one(j);
                }
            });
        }
    });
}
