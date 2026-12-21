//! The dubstep kick and snare on a bench: each rendered alone to a WAV in
//! the directory given, with what it measures (reported, never asserted):
//! its pitch as it falls, how fast it dies overall and band by band, where
//! its power is, and its crest.
//!
//! Run: `cargo run --release -p dsp --example dubdrum -- OUT_DIR`

use dsp::measure::band_power;
use dsp::{Biquad, DubKick, DubSnare, Part as _};
use std::io::Write as _;
use std::path::Path;

const RATE: f32 = 48_000.0;
/// Samples rendered of each hit: 0.7 s.
const LEN: usize = 33_600;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// `mono` as a 16-bit WAV at `path`.
fn write(path: &Path, mono: &[f32]) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    let bytes = (mono.len() * 2) as u32;
    let rate = RATE as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + bytes).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&bytes.to_le_bytes())?;
    for x in mono {
        let v = (x.clamp(-1.0, 1.0) * 32_767.0) as i16;
        f.write_all(&v.to_le_bytes())?;
    }
    Ok(())
}

fn ms(samples: usize) -> f32 {
    samples as f32 * 1_000.0 / RATE
}

/// The peak of `x` in windows of 2 ms, each window's time (ms) and level.
fn envelope(x: &[f32]) -> Vec<(f32, f32)> {
    let hop = (0.002 * RATE) as usize;
    x.chunks(hop)
        .enumerate()
        .map(|(i, w)| (ms(i * hop), w.iter().fold(0.0f32, |m, v| m.max(v.abs()))))
        .collect()
}

/// The time (ms) after its loudest window that `x` is last within `down`
/// dB of that window.
fn falls(x: &[f32], down: f32) -> f32 {
    let env = envelope(x);
    let top = env.iter().fold(0.0f32, |m, e| m.max(e.1));
    let at = env.iter().position(|e| e.1 >= top).unwrap_or(0);
    let last = env
        .iter()
        .rposition(|e| db(e.1) >= db(top) - down)
        .unwrap_or(at);
    env.get(last).map_or(0.0, |e| e.0)
}

/// `x` through a band of `lo..hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> Vec<f32> {
    let mut hp = [Biquad::highpass(RATE, lo, 0.707); 2];
    let mut lp = [Biquad::lowpass(RATE, hi, 0.707); 2];
    x.iter()
        .map(|v| {
            let mut y = *v;
            for f in hp.iter_mut().chain(lp.iter_mut()) {
                y = f.run(y);
            }
            y
        })
        .collect()
}

/// The pitch (Hz) of `x` near `at` ms: from the rising zero crossings on
/// either side of it, of `x` low-passed at `under` Hz.
fn pitch(x: &[f32], at: f32, under: f32) -> f32 {
    let mut lp = [Biquad::lowpass(RATE, under, 0.707); 2];
    let y: Vec<f32> = x
        .iter()
        .map(|v| lp.iter_mut().fold(*v, |y, f| f.run(y)))
        .collect();
    let crossings: Vec<f32> = y
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| match w {
            [a, b] if *a <= 0.0 && *b > 0.0 => Some(i as f32 + a / (a - b)),
            _ => None,
        })
        .collect();
    let want = at * RATE / 1_000.0;
    let pair = crossings
        .windows(2)
        .min_by(|p, q| {
            let mid = |w: &&[f32]| (w.iter().sum::<f32>() / 2.0 - want).abs();
            mid(p).total_cmp(&mid(q))
        })
        .and_then(|w| match w {
            [a, b] => Some(RATE / (b - a)),
            _ => None,
        });
    pair.unwrap_or(0.0)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn shares(x: &[f32], bands: &[(f32, f32)]) -> String {
    let p = band_power(x, RATE, 4096, 1024, bands);
    let total: f32 = band_power(x, RATE, 4096, 1024, &[(20.0, 20_000.0)])
        .iter()
        .sum();
    bands
        .iter()
        .zip(p)
        .map(|((lo, hi), v)| format!("{lo:.0}-{hi:.0} Hz {:.1}%", 100.0 * v / total.max(1e-12)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn first(x: &[f32], seconds: f32) -> &[f32] {
    x.get(..(seconds * RATE) as usize).unwrap_or(x)
}

fn report_kick(x: &[f32]) {
    println!("kick");
    let at = [2.0, 10.0, 40.0, 100.0, 150.0];
    let pitches: Vec<String> = at
        .iter()
        .map(|t| format!("{t:.0} ms {:.0} Hz", pitch(x, *t, 900.0)))
        .collect();
    println!("  pitch: {}", pitches.join(", "));
    println!(
        "  falls 20 dB by {:.0} ms, 40 dB by {:.0} ms",
        falls(x, 20.0),
        falls(x, 40.0)
    );
    let click = band(x, 2_000.0, 8_000.0);
    let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    println!(
        "  click (2-8 kHz): falls 20 dB by {:.0} ms, its peak {:.1} dB under the hit's",
        falls(&click, 20.0),
        db(peak(x)) - db(peak(&click))
    );
    println!(
        "  power: {}",
        shares(
            x,
            &[
                (20.0, 80.0),
                (80.0, 250.0),
                (250.0, 1_000.0),
                (1_000.0, 8_000.0)
            ]
        )
    );
    let head = first(x, 0.1);
    let h = band_power(
        head,
        RATE,
        4096,
        512,
        &[(40.0, 70.0), (95.0, 125.0), (150.0, 180.0), (205.0, 290.0)],
    );
    let f = h.first().copied().unwrap_or(1e-12).max(1e-12);
    let rel: Vec<String> = h
        .iter()
        .skip(1)
        .map(|v| format!("{:.0}", 10.0 * (v / f).max(1e-12).log10()))
        .collect();
    println!(
        "  harmonics 2, 3, 4-5 against the fundamental, first 100 ms: {} dB",
        rel.join(", ")
    );
    let body = first(x, 0.2);
    println!(
        "  peak {:.1} dBFS, crest of first 200 ms {:.1} dB, RMS of first 100 ms {:.1} dBFS",
        db(peak(x)),
        db(peak(body)) - db(rms(body)),
        db(rms(head))
    );
}

fn report_snare(x: &[f32]) {
    println!("snare");
    println!(
        "  body pitch: 6 ms {:.0} Hz, 30 ms {:.0} Hz, 60 ms {:.0} Hz",
        pitch(x, 6.0, 300.0),
        pitch(x, 30.0, 300.0),
        pitch(x, 60.0, 300.0)
    );
    let low = band(x, 120.0, 400.0);
    let high = band(x, 2_000.0, 10_000.0);
    println!(
        "  body (120-400 Hz) falls 20 dB by {:.0} ms",
        falls(&low, 20.0)
    );
    println!(
        "  noise (2-10 kHz) falls 20 dB by {:.0} ms, 40 dB by {:.0} ms",
        falls(&high, 20.0),
        falls(&high, 40.0)
    );
    let env = envelope(x);
    let top = env.iter().fold(0.0f32, |m, e| m.max(e.1));
    let later = env.iter().find(|e| e.0 >= 15.0).map_or(0.0, |e| e.1);
    println!(
        "  crack: its peak {:.1} dB over its level at 15 ms",
        db(top) - db(later)
    );
    println!(
        "  power: {}",
        shares(x, &[(120.0, 400.0), (400.0, 2_000.0), (2_000.0, 10_000.0)])
    );
    let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let head = first(x, 0.15);
    println!(
        "  peak {:.1} dBFS, crest of first 150 ms {:.1} dB, RMS of first 100 ms {:.1} dBFS",
        db(peak(x)),
        db(peak(head)) - db(rms(head)),
        db(rms(first(x, 0.1)))
    );
}

fn main() -> std::process::ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: dubdrum OUT_DIR");
        return std::process::ExitCode::FAILURE;
    };
    let dir = Path::new(&dir);
    let mut kick = DubKick::new(RATE, 7);
    kick.hit(1.0);
    let k: Vec<f32> = (0..LEN).map(|_| kick.run()).collect();
    let mut snare = DubSnare::new(RATE, 11);
    snare.hit(1.0);
    let s: Vec<f32> = (0..LEN).map(|_| snare.run()).collect();
    report_kick(&k);
    report_snare(&s);
    for (name, x) in [("dubkick.wav", &k), ("dubsnare.wav", &s)] {
        if let Err(e) = write(&dir.join(name), x) {
            eprintln!("{name}: {e}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
