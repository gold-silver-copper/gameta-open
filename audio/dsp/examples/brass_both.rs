//! Scratch: the brass before and after, side by side.
use std::{hint::black_box, io::Write as _, time::Instant};
const R: f32 = 44_100.0;
fn hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}
#[derive(Clone, Copy, Default)]
struct How {
    hand: f32,
    mute: f32,
    cup: f32,
    harmon: f32,
}
macro_rules! side {
    ($name:ident, $brass:path, $patch:path, $turns:path, $breath:path) => {
        mod $name {
            use super::*;
            type B = $brass;
            type P = $patch;
            type T = $turns;
            type W = $breath;
            pub fn patch(k: usize) -> P {
                [P::TRUMPET, P::TROMBONE, P::HORN, P::TUBA][k]
            }
            pub fn turns(h: How) -> T {
                T {
                    hand: h.hand,
                    mute: h.mute,
                    cup: h.cup,
                    harmon: h.harmon,
                    ..T::default()
                }
            }
            pub fn made(k: usize, h: How) -> B {
                let mut b = B::new(R, patch(k), 7);
                b.turn(turns(h));
                for _ in 0..4410 {
                    b.run();
                }
                b
            }
            pub fn note(k: usize, h: How, n: f32, vel: f32, secs: f32) -> Vec<f32> {
                let mut b = made(k, h);
                b.play(W::Long, hz(n), vel, (secs * R) as u64);
                (0..(secs * R) as usize).map(|_| b.run()).collect()
            }
            /// A tune: soft, hard, high.
            pub fn tune(k: usize, h: How) -> Vec<f32> {
                let (low, top) = patch(k).range();
                let base = (0.5 * (low + top)).round() - 5.0;
                let mut b = made(k, h);
                let mut out = Vec::new();
                for (up, vel) in [(0.0, 0.3), (0.0, 0.9), (7.0, 0.6)] {
                    for (step, beats, slur) in [
                        (0.0, 1.0, false),
                        (3.0, 0.5, true),
                        (7.0, 0.5, true),
                        (5.0, 1.0, false),
                        (2.0, 0.5, false),
                        (0.0, 1.5, true),
                    ] {
                        let hold = beats * 0.75 * R;
                        b.play(
                            if slur { W::Slur } else { W::Long },
                            hz(base + up + step),
                            vel,
                            (hold * 0.95) as u64,
                        );
                        out.extend((0..hold as usize).map(|_| b.run()));
                    }
                }
                out
            }
            /// Seconds: a held note, one with a plunger moving, and starting.
            pub fn cost(k: usize, h: How, moves: bool, starts: bool) -> f64 {
                let mut b = made(k, h);
                let (low, top) = patch(k).range();
                let n = (0.5 * (low + top)).round();
                b.play(W::Long, hz(n), 0.7, 1 << 40);
                for _ in 0..8820 {
                    b.run();
                }
                let t = Instant::now();
                for i in 0..22_050u32 {
                    if moves && i % 64 == 0 {
                        let hand = 0.4 + 0.4 * (i as f32 * 6.0 / R * std::f32::consts::TAU).sin();
                        b.turn(turns(How { hand, ..h }));
                    }
                    if starts && i % 441 == 0 {
                        b.play(W::Slur, hz(n + (i / 441 % 2) as f32), 0.7, 1 << 40);
                    }
                    black_box(b.run());
                }
                2.0 * t.elapsed().as_secs_f64()
            }
        }
    };
}
side!(
    old,
    dsp::old::brass::Brass,
    dsp::old::brass::Patch,
    dsp::old::brass::Turns,
    dsp::old::tube::Breath
);
side!(
    new,
    dsp::Brass,
    dsp::BrassPatch,
    dsp::BrassTurns,
    dsp::Breath
);
fn tone(x: &[f32], f: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let w = std::f64::consts::TAU * f64::from(f) * i as f64 / f64::from(R);
        let hann = 1.0 - (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
        re += f64::from(*v) * w.cos() * hann;
        im += f64::from(*v) * w.sin() * hann;
    }
    (2.0 * re.hypot(im) / x.len() as f64) as f32
}
fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
/// Level, the middle of its power (Hz), its first harmonics (dB of all), and
/// when it is within 6 dB (ms).
fn read(x: &[f32], f: f32) -> String {
    let s = &x[x.len() / 2..];
    let all = rms(s);
    let h: Vec<f32> = (1..=40)
        .filter(|k| f * *k as f32 <= 12_000.0)
        .map(|k| tone(s, f * k as f32))
        .collect();
    let sum: f32 = h.iter().map(|a| a * a).sum();
    let mid: f32 = h
        .iter()
        .enumerate()
        .map(|(k, a)| f * (k + 1) as f32 * a * a)
        .sum::<f32>()
        / sum;
    let soon = x
        .chunks(441)
        .position(|c| rms(c) > 0.5 * all)
        .unwrap_or(999)
        * 10;
    let each: Vec<String> = h
        .iter()
        .take(8)
        .map(|a| format!("{:.0}", db(a / sum.sqrt())))
        .collect();
    format!(
        "{:6.1} dB mid {mid:5.0} at {soon:3} ms [{}]",
        db(all),
        each.join(" ")
    )
}
fn wav(name: &str, x: &[f32]) {
    let bytes = 2 * x.len() as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    for v in [1u16, 1] {
        out.extend(v.to_le_bytes());
    }
    out.extend((R as u32).to_le_bytes());
    out.extend((2 * R as u32).to_le_bytes());
    for v in [2u16, 16] {
        out.extend(v.to_le_bytes());
    }
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for v in x {
        out.extend((((v * 1.5).clamp(-1.0, 1.0) * 32_000.0).round() as i16).to_le_bytes());
    }
    std::fs::File::create(format!("{name}.wav"))
        .and_then(|mut f| f.write_all(&out))
        .expect("written");
}
fn main() {
    let names = ["trumpet", "trombone", "horn", "tuba"];
    let own = How::default();
    for hand in [0.5, 0.75, 1.0] {
        for n in [35.0f32, 36.0, 38.0, 40.0, 41.0, 43.0, 45.0, 48.0] {
            for side in ["old", "new"] {
                let how = How { hand, ..own };
                let x = if side == "old" {
                    old::note(2, how, n, 0.6, 1.2)
                } else {
                    new::note(2, how, n, 0.6, 1.2)
                };
                let mut said = String::new();
                for k in 0..6 {
                    let s = &x[k * 8820..(k + 1) * 8820];
                    let of = |c: i32| {
                        (1..=5)
                            .map(|h| tone(s, hz(n) * h as f32 * 2f32.powf(c as f32 / 1200.0)))
                            .sum::<f32>()
                    };
                    let best = (-60..=60)
                        .step_by(2)
                        .max_by(|a, b| of(*a).total_cmp(&of(*b)))
                        .unwrap_or(0);
                    said += &format!(" {best:+4}");
                }
                println!("PROBE horn {n} hand {hand} {side} cents each fifth of a second{said}");
            }
        }
    }
    for side in ["old", "new"] {
        let x = if side == "old" {
            old::note(1, own, 40.0, 0.15, 1.0)
        } else {
            new::note(1, own, 40.0, 0.15, 1.0)
        };
        let env: Vec<String> = x
            .chunks(1323)
            .take(16)
            .map(|c| format!("{:.0}", db(rms(c))))
            .collect();
        println!("PROBE trombone 40 soft {side} {}", env.join(" "));
    }
    let uses = [
        (0, "straight", How { mute: 1.0, ..own }),
        (0, "cup", How { cup: 1.0, ..own }),
        (0, "harmon", How { harmon: 1.0, ..own }),
        (0, "plunger", How { hand: 0.4, ..own }),
        (1, "straight", How { mute: 1.0, ..own }),
        (1, "harmon", How { harmon: 1.0, ..own }),
        (1, "plunger", How { hand: 0.5, ..own }),
        (2, "open", own),
        (2, "straight", How { mute: 1.0, ..own }),
        (2, "stopped", How { hand: 0.55, ..own }),
        (3, "straight", How { mute: 1.0, ..own }),
        (3, "harmon", How { harmon: 1.0, ..own }),
        (0, "open", own),
        (1, "open", own),
        (3, "open", own),
    ];
    for (k, name) in names.into_iter().enumerate() {
        let (low, top) = old::patch(k).range();
        for part in [0.08, 0.3, 0.5, 0.75, 0.95] {
            let n = (low + part * (top - low)).round();
            for vel in [0.15, 0.4, 0.7, 1.0] {
                println!(
                    "NOTE {name:<8} {n} {vel:<4} old {}",
                    read(&old::note(k, own, n, vel, 1.0), hz(n))
                );
                println!(
                    "NOTE {name:<8} {n} {vel:<4} new {}",
                    read(&new::note(k, own, n, vel, 1.0), hz(n))
                );
            }
        }
    }
    for (k, what, how) in uses {
        let name = names[k];
        let (low, top) = old::patch(k).range();
        for part in [0.3, 0.5, 0.75] {
            let n = (low + part * (top - low)).round();
            println!(
                "USED {name:<8} {what:<8} {n} old {}",
                read(&old::note(k, how, n, 0.6, 1.0), hz(n))
            );
            println!(
                "USED {name:<8} {what:<8} {n} new {}",
                read(&new::note(k, how, n, 0.6, 1.0), hz(n))
            );
        }
        wav(&format!("{name}-{what}-old"), &old::tune(k, how));
        wav(&format!("{name}-{what}-new"), &new::tune(k, how));
    }
    let straight = How { mute: 1.0, ..own };
    for (k, name) in names.into_iter().enumerate() {
        for (what, how, moves, starts) in [
            ("open", own, false, false),
            ("muted", straight, false, false),
            ("plunger moving", own, true, false),
            ("100 notes a second", own, false, true),
        ] {
            let mut both: Vec<(f64, f64)> = (0..31)
                .map(|_| {
                    (
                        old::cost(k, how, moves, starts),
                        new::cost(k, how, moves, starts),
                    )
                })
                .collect();
            both.sort_by(|a, b| a.0.total_cmp(&b.0));
            let a = both[15].0;
            both.sort_by(|a, b| a.1.total_cmp(&b.1));
            let b = both[15].1;
            println!(
                "COST {name:<8} {what:<18} old {:.3} % of a core, new {:.3} ({:+.0} %)",
                100.0 * a,
                100.0 * b,
                100.0 * (b / a - 1.0)
            );
        }
    }
}
