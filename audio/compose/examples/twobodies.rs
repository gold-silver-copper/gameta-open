//! Bench only (never merged): a bowed body without and with its floor, turn
//! and turn about on one machine.
use dsp::cello::Size;
use std::hint::black_box;
use std::time::Instant;

const BLOCK: usize = 512; // 256 samples heard, at twice the rate

fn wave(k: usize) -> [f32; 4] {
    let saw = |p: f32| 0.1 * (2.0 * (k as f32 / p).fract() - 1.0);
    [saw(1347.0), saw(899.0), saw(600.0), saw(401.0)]
}

macro_rules! timed {
    ($body:expr, $blocks:expr) => {{
        let mut body = $body;
        let from = Instant::now();
        for k in 0..$blocks * BLOCK {
            black_box(body.run(black_box(wave(k))));
        }
        from.elapsed().as_secs_f64() * 1e6 / $blocks as f64
    }};
}

fn main() {
    let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    println!("MACHINE {}", info.lines().find(|l| l.starts_with("model name")).unwrap_or("?"));
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let z = size.strings.map(|s| s.z);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for turn in 0..60 {
            let his = || timed!(dsp::cello::his::Body::of(&size.body, 88_200.0, z, 1), 200);
            let ours = || timed!(dsp::cello::body::Body::of(&size.body, 88_200.0, z, 1), 200);
            if turn % 2 == 0 {
                a.push(his());
                b.push(ours());
            } else {
                b.push(ours());
                a.push(his());
            }
        }
        a.sort_by(f64::total_cmp);
        b.sort_by(f64::total_cmp);
        println!(
            "BODY {} without floor: best {:.1} median {:.1} | with: best {:.1} median {:.1} | {:+.1} %",
            size.name, a[0], a[30], b[0], b[30], 100.0 * (b[30] / a[30] - 1.0)
        );
    }
}
