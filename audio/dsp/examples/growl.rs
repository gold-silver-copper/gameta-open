//! The growl bass on a bench (reported, never asserted): held on one note
//! at five places of its mouth, what is on each harmonic and what is
//! between them; then moved, how far its sound swings. It writes what it
//! played to WAVs in the directory given: a slow sweep of the mouth, and
//! a line of wubs with and without the three-band compressor.
//!
//! Run: `cargo run --release -p dsp --example growl -- OUT_DIR`

use dsp::growl::{Growl, Patch, RASP, YOI};
use dsp::{Biquad, Ott, Part as _};
use std::f32::consts::TAU;
use std::io::Write as _;
use std::path::Path;

const RATE: f32 = 48_000.0;
/// A wave of the note in samples: 48.98 Hz, a G.
const WAVE: usize = 980;
const NOTE: f32 = RATE / WAVE as f32;
/// Waves read at once: the note's harmonic `h` is then bin `h * WAVES`.
const WAVES: usize = 16;

/// The patch on the bench: the second argument's (`rasp`), else the first.
fn patch() -> Patch {
    match std::env::args().nth(2).as_deref() {
        Some("rasp") => RASP,
        _ => YOI,
    }
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

/// The power in each bin of `x` (a whole number of waves) up to `bins`.
fn spectrum(x: &[f32], bins: usize) -> Vec<f64> {
    let n = x.len() as f64;
    (0..bins)
        .map(|k| {
            let w = std::f64::consts::TAU * k as f64 / n;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let a = w * i as f64;
                re += f64::from(*v) * a.cos();
                im -= f64::from(*v) * a.sin();
            }
            2.0 * (re * re + im * im) / (n * n)
        })
        .collect()
}

/// The sub and the growl, held with the mouth at `mouth`, once settled.
fn held(mouth: f32) -> (Vec<f32>, Vec<f32>) {
    let mut g = Growl::new(RATE, patch());
    g.mouth(mouth);
    g.settle();
    g.note(NOTE, 1.0);
    let n = WAVE * WAVES;
    let mut both = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..(RATE as usize + n) {
        let (sub, growl) = g.run_parts();
        if i >= RATE as usize {
            both.0.push(sub);
            both.1.push(growl);
        }
    }
    both
}

fn hz_of(h: usize) -> f32 {
    h as f32 * NOTE
}

fn report(mouth: f32) -> (f32, f32) {
    let (sub, growl) = held(mouth);
    let bins = (10_000.0 / NOTE) as usize * WAVES;
    let (s, g) = (spectrum(&sub, 6 * WAVES), spectrum(&growl, bins));
    let on = |p: &[f64], h: usize| p.get(h * WAVES).copied().unwrap_or(0.0);
    let pdb = |p: f64| 10.0 * p.max(1e-18).log10() as f32;
    let harmonics: Vec<(usize, f32)> = (1..bins / WAVES).map(|h| (h, pdb(on(&g, h)))).collect();
    let mid: Vec<(usize, f32)> = harmonics
        .iter()
        .copied()
        .filter(|(h, _)| hz_of(*h) >= 150.0)
        .collect();
    let top = mid.iter().fold(f32::MIN, |m, h| m.max(h.1));
    let dense = mid
        .iter()
        .filter(|(h, l)| hz_of(*h) <= 6_000.0 && *l >= top - 30.0)
        .count();
    let mut sorted: Vec<f32> = mid
        .iter()
        .filter(|(h, _)| (200.0..5_000.0).contains(&hz_of(*h)))
        .map(|h| h.1)
        .collect();
    sorted.sort_by(f32::total_cmp);
    let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    // The outline: each harmonic with its two neighbours.
    let line: Vec<(f32, f32)> = mid
        .windows(3)
        .filter_map(|w| match w {
            [a, b, c] => Some((hz_of(b.0), (a.1 + b.1 + c.1) / 3.0)),
            _ => None,
        })
        .collect();
    let mut peaks: Vec<(f32, f32)> = line
        .windows(5)
        .filter_map(|w| match w {
            [a, b, c, d, e] if c.1 > b.1 && c.1 > d.1 && c.1 > a.1 && c.1 > e.1 => Some(*c),
            _ => None,
        })
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    peaks.truncate(3);
    peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let dip = match peaks.as_slice() {
        [a, b, ..] => line
            .iter()
            .filter(|l| l.0 > a.0 && l.0 < b.0)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|d| (d.0, 0.5 * (a.1 + b.1) - d.1)),
        _ => None,
    };
    let on_power: f64 = mid.iter().map(|(h, _)| on(&g, *h)).sum();
    let from = (150.0 / NOTE * WAVES as f32) as usize;
    let all: f64 = g.iter().skip(from).sum();
    let junk = pdb((all - on_power).max(1e-18) / on_power.max(1e-18));
    let centroid = mid
        .iter()
        .map(|(h, _)| f64::from(hz_of(*h)) * on(&g, *h))
        .sum::<f64>()
        / on_power.max(1e-18);
    let leak = pdb(on(&g, 1) / on(&s, 1).max(1e-18));
    let sub_h = (2..=4)
        .map(|h| pdb(on(&s, h) / on(&s, 1).max(1e-18)))
        .fold(f32::MIN, f32::max);
    println!("mouth {mouth:.2}");
    println!(
        "  sub {:.1} dBFS RMS, its harmonics 2-4 at most {sub_h:.0} dB; growl {:.1} dBFS RMS, crest {:.1} dB, under the sub at the note by {:.0} dB",
        db(rms(&sub)),
        db(rms(&growl)),
        db(peak(&growl)) - db(rms(&growl)),
        -leak
    );
    let said: Vec<String> = peaks
        .iter()
        .map(|p| format!("{:.0} Hz ({:+.0} dB over the median)", p.0, p.1 - median))
        .collect();
    println!("  peaks: {}", said.join(", "));
    if let Some((hz, depth)) = dip {
        println!("  dip between the first two: {hz:.0} Hz, {depth:.0} dB under them");
    }
    println!(
        "  {dense} harmonics within 30 dB of the strongest (150 Hz-6 kHz); centroid {centroid:.0} Hz; between the harmonics {junk:.0} dB"
    );
    (db(rms(&growl)), centroid as f32)
}

/// A line of wubs at 140 beats a minute: (beats, note as a ratio of the
/// G, mouth cycles a beat).
const LINE: &[(f32, f32, f32)] = &[
    (2.0, 1.0, 1.0),
    (1.0, 1.0, 2.0),
    (1.0, 1.189, 3.0),
    (2.0, 1.0, 0.5),
    (1.0, 0.891, 4.0),
    (1.0, 1.0, 2.0),
    (1.5, 1.0, 1.0),
    (0.5, 1.498, 2.0),
    (1.0, 1.189, 3.0),
    (1.0, 1.0, 1.0),
    (2.0, 0.891, 0.5),
    (2.0, 1.0, 4.0),
];

fn wubs() -> Vec<f32> {
    let beat = 60.0 / 140.0 * RATE;
    let mut g = Growl::new(RATE, patch());
    let mut out = Vec::new();
    for (beats, ratio, cycles) in LINE {
        g.note(NOTE * ratio, 1.0);
        let n = (beats * beat) as usize;
        for i in 0..n {
            let turn = (i as f32 / beat * cycles).fract();
            g.mouth(1.0 - (2.0 * turn - 1.0).abs());
            if i + 480 == n {
                g.off();
            }
            out.push(g.run());
        }
    }
    out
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
        eprintln!("usage: growl OUT_DIR [rasp]");
        return std::process::ExitCode::FAILURE;
    };
    let dir = Path::new(&dir);
    let read: Vec<(f32, f32)> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|m| report(*m))
        .collect();
    let levels = read.iter().map(|r| r.0);
    let spread = levels.clone().fold(f32::MIN, f32::max) - levels.fold(f32::MAX, f32::min);
    let octaves = match (read.first(), read.last()) {
        (Some(a), Some(b)) => (b.1 / a.1.max(1.0)).log2(),
        _ => 0.0,
    };
    println!(
        "across the mouth: the growl's level spreads {spread:.1} dB, its centroid rises {octaves:.2} octaves"
    );

    // The mouth on a 4 Hz triangle: how far the 1-4 kHz band swings.
    let mut g = Growl::new(RATE, patch());
    g.note(NOTE, 1.0);
    let mut hp = [Biquad::highpass(RATE, 1_000.0, 0.707); 2];
    let mut lp = [Biquad::lowpass(RATE, 4_000.0, 0.707); 2];
    let moved: Vec<f32> = (0..2 * RATE as usize)
        .map(|i| {
            let turn = (4.0 * i as f32 / RATE).fract();
            g.mouth(1.0 - (2.0 * turn - 1.0).abs());
            let x = g.run_parts().1;
            hp.iter_mut().chain(lp.iter_mut()).fold(x, |y, f| f.run(y))
        })
        .collect();
    let later = moved.get(RATE as usize..).unwrap_or(&moved);
    let levels: Vec<f32> = later.chunks(WAVE).map(|w| db(rms(w))).collect();
    let swing = levels.iter().copied().fold(f32::MIN, f32::max)
        - levels.iter().copied().fold(f32::MAX, f32::min);
    println!("the mouth on a 4 Hz triangle: the 1-4 kHz band swings {swing:.1} dB");

    // A slow sweep of the mouth, shut to open and back.
    let mut g = Growl::new(RATE, patch());
    g.note(NOTE, 1.0);
    let n = 4 * RATE as usize;
    let sweep: Vec<f32> = (0..n)
        .map(|i| {
            let turn = i as f32 / n as f32;
            g.mouth(0.5 - 0.5 * (TAU * turn).cos());
            g.run()
        })
        .collect();
    let line = wubs();
    let mut o = Ott::new(RATE);
    let mut p = Ott::TABLE.defaults();
    if let Some(out) = p.last_mut() {
        *out = 9.0;
    }
    o.set(&p);
    let pressed: Vec<f32> = line.iter().map(|x| o.run([*x, *x])[0]).collect();
    println!(
        "the line of wubs: {:.1} dBFS RMS, peak {:.1}; through the three-band compressor {:.1} dBFS RMS, peak {:.1}",
        db(rms(&line)),
        db(peak(&line)),
        db(rms(&pressed)),
        db(peak(&pressed))
    );
    for (name, v) in [
        ("growl-sweep.wav", &sweep),
        ("growl-wubs.wav", &line),
        ("growl-wubs-ott.wav", &pressed),
    ] {
        if let Err(e) = write(&dir.join(name), v) {
            eprintln!("{name}: {e}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
