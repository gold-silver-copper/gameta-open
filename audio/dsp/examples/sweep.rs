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

fn main() {
    let whole = BrassPatch::HORN;
    let slide = BrassPatch::TROMBONE;
    let mut jobs: Vec<(&str, String, BrassPatch)> = Vec::new();
    for (who, p) in [("horn", whole), ("trombone", slide)] {
        jobs.push((who, "as-is".into(), p));
        let mut seed = 12345u64;
        let mut pick = |lo: f32, hi: f32| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            lo + (hi - lo) * ((seed >> 40) as f32 / (1u64 << 24) as f32)
        };
        for _ in 0..900 {
            let gentle = pick(2.0, 7.0);
            let free = pick(6.0, 26.0);
            let leak = pick(0.7, 2.6);
            let cylinder = pick(0.3, 1.2f32).min(1.0);
            let hard = pick(6000.0, 16000.0);
            let soft = pick(700.0, 2400.0);
            let late = pick(0.8, 3.5);
            let hand = if p.hand_in { pick(0.2, 0.7) } else { 0.0 };
            let q = BrassPatch {
                lips: (p.lips.0, (gentle, free), leak),
                cylinder,
                breath: (soft, hard),
                hand,
                late,
                ..p
            };
            let name = format!(
                "g{gentle:.2} f{free:.1} l{leak:.2} c{cylinder:.2} h{hard:.0} s{soft:.0} hand{hand:.2} late{late:.2}"
            );
            jobs.push((who, name, q));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let one = |job: &(&str, String, BrassPatch)| {
        let (who, name, patch) = job;
        let mut out = String::new();
        for n in [41.0f32, 47.0, 53.0, 59.0, 65.0, 71.0] {
            for vel in [0.15f32, 0.5, 1.0] {
                let mut b = Brass::new(R, *patch, 7);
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
