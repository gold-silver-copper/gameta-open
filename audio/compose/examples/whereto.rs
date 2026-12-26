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
    let idle = |on: u32| dsp::cello::string::IDLE.store(on, SeqCst);
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let mut small = size;
        small.body.to = small.body.from + 1.0;
        let mut best = [f64::MAX; 4];
        for _ in 0..5 {
            for (k, (s, i)) in [(&size, 0), (&size, 1), (&small, 0), (&small, 1)].into_iter().enumerate() {
                idle(i);
                best[k] = best[k].min(play(s, 4.0).1);
            }
        }
        println!(
            "TIME {} whole {:.0} | without idle strings {:.0} | without the drawn body {:.0} | neither {:.0}",
            size.name, best[0], best[1], best[2], best[3]
        );
        idle(0);
        let full = play(&size, 9.0).0;
        idle(1);
        let less = play(&size, 9.0).0;
        idle(0);
        let at = |t: f32| (t * 48_000.0) as usize;
        let show = |v: &[f32]| v.iter().map(|x| format!("{x:+.1}")).collect::<Vec<_>>().join(" ");
        for (what, a, b) in [("bowed", 0.2, 7.2), ("ring 0.1-0.5 s", 7.4, 7.8), ("ring 0.5-1.5 s", 7.8, 8.8)] {
            let (x, y) = (bands(&full[at(a)..at(b)]), bands(&less[at(a)..at(b)]));
            let d: Vec<f32> = x.iter().zip(&y).map(|(x, y)| y - x).collect();
            let rel: Vec<f32> = x.iter().map(|v| v - x.iter().fold(f32::MIN, |m, z| m.max(*z))).collect();
            println!("LOSS {} {what}: change {} | level {}", size.name, show(&d), show(&rel));
        }
    }
    let _ = STRINGS;
}
