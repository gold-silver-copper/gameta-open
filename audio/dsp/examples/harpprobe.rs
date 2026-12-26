//! Scratch (never merged): single notes of an instrument, dry, as wavs.
use dsp::{Harpsichord, HarpsichordPluck, HarpsichordStops};
use std::io::Write;

const RATE: u32 = 48_000;

fn wav(name: &str, x: &[f32]) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(name).unwrap());
    let n = (x.len() * 3) as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + n).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap();
    f.write_all(&RATE.to_le_bytes()).unwrap();
    f.write_all(&(RATE * 3).to_le_bytes()).unwrap();
    f.write_all(&3u16.to_le_bytes()).unwrap();
    f.write_all(&24u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&n.to_le_bytes()).unwrap();
    for s in x {
        let v = (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
        f.write_all(v.to_le_bytes().get(..3).unwrap()).unwrap();
    }
}

fn main() {
    let rate = RATE as f32;
    let one = HarpsichordPluck::PLAIN;
    let stops = |eight, second, four, buff| HarpsichordPluck {
        stops: HarpsichordStops {
            eight,
            second,
            four,
            buff,
        },
        ..one
    };
    let mut all = std::time::Duration::ZERO;
    let mut secs = 0.0;
    for (name, how) in [
        ("eight", one),
        ("second", stops(0.0, 1.0, 0.0, 0.0)),
        ("four", stops(0.0, 0.0, 1.0, 0.0)),
        ("tutti", stops(1.0, 1.0, 1.0, 0.0)),
        ("buff", stops(1.0, 0.0, 0.0, 1.0)),
        ("leather", HarpsichordPluck { quill: 0.25, ..one }),
    ] {
        for p in [36, 48, 60, 72, 78, 84] {
            if name != "eight" && p != 48 && p != 72 {
                continue;
            }
            let mut g = Harpsichord::new(rate, 0x1547);
            g.play(p as f32, 0.8, false, Some(1), how);
            let at = std::time::Instant::now();
            let x: Vec<f32> = (0..5 * RATE)
                .map(|i| {
                    if i == 4 * RATE {
                        g.let_go(1);
                    }
                    g.run()
                })
                .collect();
            all += at.elapsed();
            secs += 5.0;
            let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let st: Vec<f32> = x.iter().take(96_000).flat_map(|s| [*s, *s]).collect();
            println!(
                "{name} {p}: peak {:.1} dB, {:.1} LUFS",
                20.0 * peak.max(1e-9).log10(),
                dsp::measure::loudness(&st, rate)
            );
            let x: Vec<f32> = x.iter().map(|s| s / peak.max(1e-9) * 0.7).collect();
            wav(&format!("{name}_{p:03}.wav"), &x);
        }
    }
    println!(
        "one key {:.2} % of real time",
        100.0 * all.as_secs_f64() / secs
    );
}
