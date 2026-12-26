//! Bench only (never merged): where a bowed player's time goes, and what its
//! idle strings give the ear.
use dsp::cello::{Ask, Cellist, STRINGS, Size};
use std::sync::atomic::Ordering::SeqCst;

const RATE: f32 = 96_000.0;

fn part(size: &Size) -> Vec<Ask> {
    let ups = [2.0, 4.0, 5.0, 7.0, 9.0, 7.0, 5.0, 4.0, 14.0, 12.0, 9.0, 2.0];
    (0..12)
        .map(|k| Ask {
            slur: k % 3 != 0,
            vibrato: 0.6,
            ..Ask::new(0.1 + 0.6 * f64::from(k as u32), 0.6, size.midi(1) + ups[k])
        })
        .collect()
}

fn play(size: &Size, seconds: f32) -> (Vec<f32>, f64) {
    let mut p = Cellist::of(size, RATE, 1, &part(size));
    let n = (seconds * RATE / 2.0) as usize;
    let mut out = Vec::with_capacity(n);
    let from = std::time::Instant::now();
    for _ in 0..n {
        let [a, b] = p.run_pair();
        out.push(0.5 * (a[0] + b[0]));
    }
    // (Microseconds a block of 256 at 48 kHz.)
    (out, from.elapsed().as_secs_f64() * 1e6 / (n as f64 / 256.0))
}

fn bands(x: &[f32]) -> Vec<f32> {
    let edges = [40.0f32, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12_800.0];
    let mut p = vec![1e-20f64; edges.len() - 1];
    dsp::measure::spectra(x, 8192, 4096, |b| {
        for (k, v) in b.iter().enumerate() {
            let hz = k as f32 * 48_000.0 / 8192.0;
            if let Some(j) = (0..p.len()).find(|j| hz >= edges[*j] && hz < edges[*j + 1]) {
                p[j] += f64::from(*v);
            }
        }
    });
    p.iter().map(|v| 10.0 * v.log10() as f32).collect()
}

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_default();
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let best = (0..7).map(|_| play(&size, 4.0).1).fold(f64::MAX, f64::min);
        // (The same player on eight modes: what this change does not touch.)
        let mut small = size;
        small.body.to = small.body.from + 1.0;
        let rest = (0..7).map(|_| play(&small, 4.0).1).fold(f64::MAX, f64::min);
        println!("TIME {tag} {} whole {best:.0} without the drawn body {rest:.0} body {:.2} of the rest", size.name, (best - rest) / rest);
        for (what, more) in [("plain", 0.0f32), ("nudged", 0.01)] {
            for phrase in 0..12u32 {
                let asks: Vec<Ask> = part(&size)
                    .into_iter()
                    .map(|a| Ask { loud: a.loud + more - (phrase % 2) as f32 * 4.0, pitch: a.pitch + (phrase / 4) as f32 * 3.0, ..a })
                    .collect();
                let mut p = Cellist::of(&size, RATE, 1 + phrase % 4, &asks);
                let x: Vec<f32> = (0..432_000).map(|_| { let [a, b] = p.run_pair(); 0.5 * (a[0] + b[0]) }).collect();
                println!("BANDS {what} {} {phrase} {}", size.name, bands(&x[..350_000]).iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" "));
                println!("RING {what} {} {phrase} {}", size.name, bands(&x[354_000..420_000]).iter().map(|v| format!("{v:.2}")).collect::<Vec<_>>().join(" "));
            }
        }
        let _ = STRINGS;
    }
    // The body alone, struck: old and new sample by sample.
    let mut body = dsp::cello::body::Body::of(&Size::CELLO.body, 96_000.0, [1.44, 1.0, 0.67, 0.56], 1);
    let sum: Vec<f32> = (0..48_000)
        .map(|k| body.run([if k == 0 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]).1[0])
        .collect();
    for k in [10usize, 100, 1000, 3000, 10_000, 30_000] {
        println!("STRUCK {tag} {k} {:.9e}", sum[k]);
    }
}
