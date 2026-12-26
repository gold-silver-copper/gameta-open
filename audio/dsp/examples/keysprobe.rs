//! Scratch (never merged): single notes of an instrument, dry, as wavs.
use dsp::{Biquad, Idiophone, KsString, Part as _, Stroke, Struck};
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
    let secs = 5 * RATE as usize;
    let hold = 4 * u64::from(RATE);
    for (name, body) in [("epiano", Idiophone::TINE), ("worn", Idiophone::WORN_KEYS)] {
        for p in [29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95] {
            for v in [20, 40, 60, 80, 100] {
                let mut s = Struck::new(rate, body, 1);
                s.play(
                    Stroke::Note,
                    dsp::hz(p as f32),
                    v as f32 / 100.0,
                    hold,
                    None,
                );
                let x: Vec<f32> = (0..secs).map(|_| s.run()).collect();
                wav(&format!("{name}_{p:03}_{v:03}.wav"), &x);
            }
        }
    }
    for p in [41, 53, 65, 77, 89] {
        for v in [20, 60, 100] {
            let mut k = KsString::new(rate, 50.0, 220.0, 1.5, 0.75, 1);
            let mut b = Biquad::highpass(rate, 120.0, 0.7);
            k.tune(dsp::hz(p as f32), 3.0);
            k.pick(0.5 + 0.4 * v as f32 / 100.0, 0.25, 0.5);
            let x: Vec<f32> = (0..secs)
                .map(|i| {
                    if i as u64 == hold {
                        k.tune(dsp::hz(p as f32), 0.08);
                    }
                    0.3 * b.run(k.run(0.0))
                })
                .collect();
            wav(&format!("clean_{p:03}_{v:03}.wav"), &x);
        }
    }
}
