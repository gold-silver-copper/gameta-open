//! Scratch: what one player of a woodwind costs, old and new in turn.
use std::time::Instant;

const R: f32 = 44_100.0;

macro_rules! timed {
    ($m:path, $patch:ident, $n:expr) => {{
        use $m as wind;
        let mut w = wind::Wind::new(R, wind::Patch::$patch, 7);
        w.play(wind::Breath::Long, dsp::hz($n), 0.7, u64::MAX / 4);
        let t = Instant::now();
        let sum: f32 = (0..(5.0 * R) as usize).map(|_| w.run().abs()).sum();
        assert!(sum.is_finite());
        t.elapsed().as_secs_f64() * 1e3
    }};
}

fn main() {
    macro_rules! size {
        ($patch:ident, $n:expr) => {{
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for _ in 0..11 {
                a.push(timed!(dsp::wind_old, $patch, $n));
                b.push(timed!(dsp::wind, $patch, $n));
            }
            a.sort_by(f64::total_cmp);
            b.sort_by(f64::total_cmp);
            println!(
                "{} 5 s: old {:.1} ms, now {:.1} ({:.2}x)",
                stringify!($patch),
                a[5],
                b[5],
                b[5] / a[5]
            );
        }};
    }
    size!(CLARINET, 60.0);
    size!(OBOE, 70.0);
    size!(FLUTE, 72.0);
}
