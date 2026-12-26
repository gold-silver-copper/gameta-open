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

#[allow(dead_code)]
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

fn cents(x: &[f32], hz: f32) -> f32 {
    let r = 48_000.0;
    let like = |lag: usize| -> f32 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
    let (lo, hi) = ((r / hz / 1.06) as usize, (r / hz * 1.06) as usize + 1);
    let best = (lo..=hi).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    1200.0 * (r / (best as f32 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12)) / hz).log2()
}

fn main() {
    let size = Size::LOW;
    for rate in [96_000.0f32, 48_000.0] {
        let over = (rate / 48_000.0) as usize;
        let mut best = f64::MAX;
        for phrase in 0..12u32 {
            let asks: Vec<Ask> = part(&size)
                .into_iter()
                .map(|a| Ask { loud: a.loud - (phrase % 2) as f32 * 4.0, pitch: a.pitch + (phrase / 4) as f32 * 3.0, ..a })
                .collect();
            let mut p = Cellist::of(&size, rate, 1 + phrase % 4, &asks);
            let (mut x, mut twice) = (Vec::new(), 0);
            let from = std::time::Instant::now();
            for _ in 0..432_000 {
                let [a, b] = p.run_pair();
                if over == 2 {
                    x.push(0.5 * (a[0] + b[0]));
                } else {
                    x.push(a[0]);
                    x.push(b[0]);
                }
                if x.len() >= 432_000 {
                    break;
                }
            }
            best = best.min(from.elapsed().as_secs_f64() * 1e6 / (x.len() as f64 / 256.0));
            let off: Vec<String> = asks
                .iter()
                .map(|a| {
                    let (f, t) = (((a.at + 0.25) * 48_000.0) as usize, ((a.at + a.len - 0.03) * 48_000.0) as usize);
                    let c = cents(&x[f..t], dsp::hz(a.pitch));
                    twice += usize::from(c.abs() > 60.0);
                    format!("{c:.0}")
                })
                .collect();
            println!("LOWRATE {rate} {phrase} off {} bands {}", off.join(","), bands(&x[..350_000]).iter().map(|v| format!("{v:.1}")).collect::<Vec<_>>().join(" "));
        }
        println!("LOWTIME {rate} {best:.0}");
    }
    let _ = (STRINGS, play);
}
