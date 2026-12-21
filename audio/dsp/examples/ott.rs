//! The three-band compressor on a bench (reported, never asserted): that
//! its bands sum flat, what it does to a sine at each level, how fast it
//! moves, and what it does to a dull plucked bass, which it also writes
//! before and after to WAVs in the directory given.
//!
//! Run: `cargo run --release -p dsp --example ott -- OUT_DIR`

use dsp::measure::band_power;
use dsp::{Biquad, Ott, Part as _};
use std::f32::consts::TAU;
use std::io::Write as _;
use std::path::Path;

const RATE: f32 = 48_000.0;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn ott(depth: f32) -> Ott {
    let mut o = Ott::new(RATE);
    let mut p = Ott::TABLE.defaults();
    if let Some(d) = p.first_mut() {
        *d = depth;
    }
    o.set(&p);
    o
}

/// The settled level out (dB) of a sine at `hz` and `level` dB in.
fn settled(depth: f32, hz: f32, level: f32) -> f32 {
    let mut o = ott(depth);
    let a = 10f32.powf(level / 20.0);
    let n = (1.5 * RATE) as usize;
    let y: Vec<f32> = (0..n)
        .map(|i| {
            let x = a * (TAU * hz * i as f32 / RATE).sin();
            o.run([x, x])[0]
        })
        .collect();
    // (A sine's peak from its RMS: near the top the samples miss the crest.)
    db(rms(y.get(n - 9_600..).unwrap_or(&y)) * std::f32::consts::SQRT_2)
}

/// Milliseconds after a 500 Hz sine steps from `from` to `to` dB that the
/// middle band's gain is last further than 2 dB from where it settles.
fn moves(from: f32, to: f32) -> f32 {
    let mut o = ott(1.0);
    let n = (1.5 * RATE) as usize;
    let mut gains = Vec::with_capacity(n);
    for i in 0..2 * n {
        let level = if i < n { from } else { to };
        let x = 10f32.powf(level / 20.0) * (TAU * 500.0 * i as f32 / RATE).sin();
        o.run([x, x]);
        if i >= n {
            gains.push(o.gains()[1]);
        }
    }
    let end = gains.last().copied().unwrap_or(0.0);
    let last = gains
        .iter()
        .rposition(|g| (g - end).abs() > 2.0)
        .unwrap_or(0);
    last as f32 * 1_000.0 / RATE
}

/// A dull bass: a 55 Hz saw under a 600 Hz low-pass, plucked four times a
/// second, two seconds of it.
fn dull() -> Vec<f32> {
    let mut lp = [Biquad::lowpass(RATE, 600.0, 0.707); 2];
    let every = (0.25 * RATE) as usize;
    (0..(2.0 * RATE) as usize)
        .map(|i| {
            let saw = 2.0 * (55.0 * i as f32 / RATE).fract() - 1.0;
            let env = (-((i % every) as f32) / (0.08 * RATE)).exp();
            0.5 * lp.iter_mut().fold(saw * env, |y, f| f.run(y))
        })
        .collect()
}

fn top_share(x: &[f32]) -> f32 {
    let p = band_power(
        x,
        RATE,
        4096,
        1024,
        &[(2_500.0, 10_000.0), (20.0, 20_000.0)],
    );
    match p.as_slice() {
        [top, all] => 10.0 * (top / all.max(1e-12)).max(1e-12).log10(),
        _ => 0.0,
    }
}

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
        f.write_all(&((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes())?;
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    let Some(dir) = std::env::args().nth(1) else {
        eprintln!("usage: ott OUT_DIR");
        return std::process::ExitCode::FAILURE;
    };
    let dir = Path::new(&dir);
    let flat: Vec<String> = [30.0, 60.0, 88.0, 120.0, 500.0, 2_500.0, 5_000.0, 12_000.0]
        .iter()
        .map(|hz| format!("{hz:.0} Hz {:+.2}", settled(0.0, *hz, -12.0) + 12.0))
        .collect();
    println!("depth 0, out against in (dB): {}", flat.join(", "));
    for hz in [45.0, 500.0, 8_000.0] {
        let levels = [-90.0, -60.0, -48.0, -36.0, -24.0, -18.0, -12.0, 0.0];
        let outs: Vec<(f32, f32)> = levels.iter().map(|l| (*l, settled(1.0, hz, *l))).collect();
        let row: Vec<String> = outs
            .iter()
            .map(|(i, o)| format!("{i:.0} -> {o:.1}"))
            .collect();
        let over = |l: f32| outs.iter().find(|o| o.0 == l).map_or(0.0, |o| o.1);
        println!("depth 1, {hz:.0} Hz, in -> out (dB): {}", row.join(", "));
        println!(
            "  -48..0 in comes out over {:.1} dB; -48 is lifted {:+.1}, -90 {:+.1}, 0 pressed {:+.1}",
            over(0.0) - over(-48.0),
            over(-48.0) - settled(0.0, hz, -48.0),
            over(-90.0) - settled(0.0, hz, -90.0),
            over(0.0) - settled(0.0, hz, 0.0)
        );
    }
    println!(
        "middle band: -40 -> -6 dB settles (within 2 dB) in {:.0} ms, -6 -> -40 dB in {:.0} ms",
        moves(-40.0, -6.0),
        moves(-6.0, -40.0)
    );
    // (What it adds to a steady tone: everything but the tone, against it.)
    for hz in [45.0f32, 110.0, 500.0] {
        let mut o = ott(1.0);
        let n = (2.0 * RATE) as usize;
        let y: Vec<f32> = (0..n)
            .map(|i| o.run([0.25 * (TAU * hz * i as f32 / RATE).sin(); 2])[0])
            .collect();
        let tail = y.get(n / 2..).unwrap_or(&y);
        let p = band_power(
            tail,
            RATE,
            16_384,
            4_096,
            &[(hz * 0.8, hz * 1.25), (20.0, 20_000.0)],
        );
        if let [tone, all] = p.as_slice() {
            let rest = (all - tone).max(1e-12) / tone.max(1e-12);
            println!(
                "a steady {hz:.0} Hz tone at -12 dB: what is added is {:.0} dB under it",
                -10.0 * rest.log10()
            );
        }
    }
    let x = dull();
    let mut o = ott(1.0);
    let mut apart = 0.0f32;
    let y: Vec<f32> = x
        .iter()
        .map(|v| {
            let [l, r] = o.run([*v, 0.5 * v]);
            apart = apart.max((r - 0.5 * l).abs());
            l
        })
        .collect();
    let crest = |v: &[f32]| db(peak(v)) - db(rms(v));
    // (The loudest 20 ms against the whole: how far its level swings.)
    let swing = |v: &[f32]| db(v.chunks(960).map(rms).fold(0.0f32, f32::max)) - db(rms(v));
    println!(
        "dull bass: 2.5-10 kHz share {:.1} -> {:.1} dB of the whole; crest {:.1} -> {:.1} dB; \
         loudest 20 ms over the whole {:.1} -> {:.1} dB; peak {:.1} -> {:.1} dBFS",
        top_share(&x),
        top_share(&y),
        crest(&x),
        crest(&y),
        swing(&x),
        swing(&y),
        db(peak(&x)),
        db(peak(&y))
    );
    println!("  the sides' gains differ by at most {apart:.2e} (a side at half the other's level)");
    for (name, v) in [("ott-before.wav", &x), ("ott-after.wav", &y)] {
        if let Err(e) = write(&dir.join(name), v) {
            eprintln!("{name}: {e}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
