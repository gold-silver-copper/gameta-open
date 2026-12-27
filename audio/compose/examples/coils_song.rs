//! Scratch, never merged: what a pickup's places kept apart save of whole songs,
//! old and new by turns in one program, and that every sample is the same.
#![allow(clippy::indexing_slicing)]

use compose::pattern::measure;
use compose::vau;
use dsp::string::PAIRED;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

const ROUNDS: usize = 9;

fn middle(mut x: Vec<f64>) -> (f64, f64, f64) {
    x.sort_by(f64::total_cmp);
    (x[x.len() / 2], x[0], x[x.len() - 1])
}

fn main() -> Result<(), String> {
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    println!(
        "@P {}",
        cpu.lines()
            .find(|l| l.starts_with("model name"))
            .unwrap_or("unknown")
    );
    let kept = std::env::current_exe().and_then(|exe| std::fs::copy(exe, "coils_song.exe"));
    println!("@P program kept: {}", kept.is_ok());

    // One string under its pickup, the two ways.
    let mut made = dsp::KsString::new(44_100.0, 28.0, 110.0, 8.0, 0.6, 3);
    made.stiffen(1e-4);
    made.listen([0.05, 0.08], 110.0);
    made.plectrum(0.5, 0.1, 0.6, 1.0, false);
    let string = |paired: bool| {
        PAIRED.store(paired, Relaxed);
        let mut s = made.clone();
        let from = Instant::now();
        let mut sum = 0.0;
        for _ in 0..88_200 {
            s.run(0.0);
            sum += s.heard();
        }
        std::hint::black_box(sum);
        from.elapsed().as_secs_f64() * 1e9 / 88_200.0
    };
    let (mut old, mut new) = (Vec::new(), Vec::new());
    for k in 0..60 {
        for paired in [k % 2 == 0, k % 2 != 0] {
            if paired { &mut old } else { &mut new }.push(string(paired));
        }
    }
    let (o, n) = (middle(old), middle(new));
    println!(
        "@N one string under its pickup, ns a sample: pairs {:.1} ({:.1}..{:.1}), apart {:.1} ({:.1}..{:.1})",
        o.0, o.1, o.2, n.0, n.1, n.2
    );

    for (genre, style, number) in [
        ("black metal", "depressive", 14),
        ("black metal", "raw", 1),
        ("thall", "doom", 3),
        ("thall", "melodeath", 3),
    ] {
        let piece = match vau::styled(genre, style, number) {
            Ok(piece) => piece,
            Err(e) => {
                println!("@P {genre} {style} {number}: {e}");
                continue;
            }
        };
        let (score, _) = vau::score("page", &piece.page, vau::shelf)?;
        let render = |paired: bool| -> Result<(f64, Vec<f32>), String> {
            PAIRED.store(paired, Relaxed);
            let from = Instant::now();
            let x = measure::first(&score, 60 * 44_100).map_err(|e| e.0)?;
            Ok((from.elapsed().as_secs_f64(), x))
        };
        let (mut old, mut new, mut saved, mut apart) = (Vec::new(), Vec::new(), Vec::new(), 0usize);
        for k in 0..ROUNDS {
            let first = k % 2 == 0;
            let (a, b) = (render(first)?, render(!first)?);
            apart +=
                a.1.iter()
                    .zip(&b.1)
                    .filter(|(x, y)| x.to_bits() != y.to_bits())
                    .count();
            apart += a.1.len().abs_diff(b.1.len());
            let (o, n) = if first { (a.0, b.0) } else { (b.0, a.0) };
            saved.push(100.0 * (o - n) / o);
            old.push(o);
            new.push(n);
        }
        let (o, n, s) = (middle(old), middle(new), middle(saved));
        println!(
            "@N {genre} {style} {number}, first 60 s: pairs {:.2} s, apart {:.2} s, saved {:.1} % ({:.1}..{:.1}); samples that differ: {apart}",
            o.0, n.0, s.0, s.1, s.2
        );
    }
    Ok(())
}
