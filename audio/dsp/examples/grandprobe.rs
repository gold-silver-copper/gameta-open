//! Scratch (never merged): single notes of an instrument, dry, as wavs.
use dsp::{Keystroke, Piano};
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
    let mut all = std::time::Duration::ZERO;
    for p in [24, 36, 48, 60, 72, 84, 96] {
        for v in [30, 60, 100] {
            let mut g = Piano::new(rate, 0x9A0D);
            g.play(
                Keystroke::Note,
                dsp::hz(p as f32),
                v as f32 / 100.0,
                6 * u64::from(RATE),
                Some(1),
            );
            let at = std::time::Instant::now();
            let x: Vec<f32> = (0..7 * RATE)
                .map(|_| {
                    let (l, r) = g.run();
                    0.5 * (l + r)
                })
                .collect();
            all += at.elapsed();
            let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let st: Vec<f32> = x.iter().take(96_000).flat_map(|s| [*s, *s]).collect();
            let loud = dsp::measure::loudness(&st, rate);
            println!(
                "{p} {v}: peak {:.1} dB, {loud:.1} LUFS",
                20.0 * peak.max(1e-9).log10()
            );
            let x: Vec<f32> = x.iter().map(|s| s / peak.max(1e-9) * 0.7).collect();
            wav(&format!("grand_{p:03}_{v:03}.wav"), &x);
        }
    }
    println!(
        "one key {:.2} % of real time",
        100.0 * all.as_secs_f64() / 147.0
    );
}
