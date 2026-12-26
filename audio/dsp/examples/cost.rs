//! Scratch: what one player costs, three versions in turn on one machine.
use std::time::Instant;

const R: f32 = 44_100.0;

macro_rules! timed {
    ($m:path, $patch:ident, $n:expr) => {{
        use $m as brass;
        let t = Instant::now();
        let mut b = brass::Brass::new(R, brass::Patch::$patch, 7);
        let made = t.elapsed();
        b.play(brass::Breath::Long, dsp::hz($n), 0.8, u64::MAX / 4);
        let t = Instant::now();
        let sum: f32 = (0..(5.0 * R) as usize).map(|_| b.run().abs()).sum();
        (
            t.elapsed().as_secs_f64() * 1e3,
            made.as_secs_f64() * 1e3,
            sum,
        )
    }};
}

fn main() {
    macro_rules! size {
        ($patch:ident, $n:expr) => {{
            let mut all = [const { Vec::new() }; 3];
            let mut made = [0.0f64; 3];
            for _ in 0..9 {
                for (k, (ms, new, sum)) in [
                    timed!(dsp::brass_old, $patch, $n),
                    timed!(dsp::brass_first, $patch, $n),
                    timed!(dsp::brass, $patch, $n),
                ]
                .into_iter()
                .enumerate()
                {
                    assert!(sum.is_finite());
                    all[k].push(ms);
                    made[k] = new;
                }
            }
            let mid = all.map(|mut v: Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[4]
            });
            println!(
                "{:9} 5 s of one player: old {:.1} ms, first {:.1} ({:.2}x), now {:.1} ({:.2}x) | made in {:.1} {:.1} {:.1} ms",
                stringify!($patch), mid[0], mid[1], mid[1] / mid[0], mid[2], mid[2] / mid[0], made[0], made[1], made[2]
            );
        }};
    }
    size!(HORN, 55.0);
    size!(TROMBONE, 52.0);
    size!(TRUMPET, 67.0);
    size!(TUBA, 40.0);
}
