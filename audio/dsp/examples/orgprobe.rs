//! Scratch (never merged): single notes of an instrument, dry, as wavs.
use dsp::{Organ, Press, Registration};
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
    for (name, reg, levels) in [
        (
            "pads",
            Registration::PADS,
            [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ),
        (
            "gedackt",
            Registration::PADS,
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ),
        (
            "full",
            Registration::ORGAN,
            [1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
        ),
        (
            "principal",
            Registration::ORGAN,
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ),
        (
            "flute",
            Registration::ORGAN,
            [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        ),
        (
            "sixteen",
            Registration::ORGAN,
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        ),
        (
            "trumpet",
            Registration::ORGAN,
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        ),
    ] {
        for p in [36, 48, 60, 72, 84] {
            let mut g = Organ::new(rate, reg);
            g.draw(&levels);
            g.play(Press::Note, dsp::hz(p as f32), 3 * u64::from(RATE));
            let at = std::time::Instant::now();
            let x: Vec<f32> = (0..4 * RATE).map(|_| g.run()).collect();
            let cost = 100.0 * at.elapsed().as_secs_f64() / 4.0;
            let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let st: Vec<f32> = x.iter().take(120_000).flat_map(|s| [*s, *s]).collect();
            println!(
                "{name} {p}: peak {:.1} dB, {:.1} LUFS, {cost:.2} %",
                20.0 * peak.max(1e-9).log10(),
                dsp::measure::loudness(&st, rate)
            );
            let x: Vec<f32> = x.iter().map(|s| s / peak.max(1e-9) * 0.7).collect();
            wav(&format!("{name}_{p:03}.wav"), &x);
        }
    }
}
