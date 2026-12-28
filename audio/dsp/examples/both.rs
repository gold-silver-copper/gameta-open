//! Scratch: the old models and the one tube, timed in turn in one process.
use std::{hint::black_box, time::Instant};
const RATE: f32 = 48_000.0;
const N: usize = 48_000;
macro_rules! wind {
    ($wind:path, $patch:path, $breath:path, $n:expr) => {{
        let mut w = <$wind>::new(RATE, $patch, 7);
        w.play(
            $breath,
            440.0 * 2f32.powf(($n - 69.0) / 12.0),
            0.7,
            10_000_000,
        );
        for _ in 0..N / 4 {
            black_box(w.run());
        }
        let t = Instant::now();
        for _ in 0..N {
            black_box(w.run());
        }
        t.elapsed().as_secs_f64()
    }};
}
macro_rules! organ {
    ($m:ident $(:: $p:ident)*, $reg:ident) => {{
        use $m $(:: $p)*::{Organ, Press, Registration};
        let mut o = Organ::new(RATE, Registration::$reg);
        for n in [50.0, 57.0, 62.0, 65.0f32] {
            let n = if stringify!($reg) == "PEDAL" { n - 12.0 } else { n };
            o.play(Press::Note, 440.0 * 2f32.powf((n - 69.0) / 12.0), 10_000_000);
        }
        for _ in 0..N / 4 {
            black_box(o.run());
        }
        let t = Instant::now();
        for _ in 0..N {
            black_box(o.run());
        }
        t.elapsed().as_secs_f64()
    }};
}
fn said(name: &str, mut pairs: Vec<(f64, f64)>) {
    let mut each: Vec<f64> = pairs.iter().map(|(a, b)| b / a).collect();
    each.sort_by(f64::total_cmp);
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let old = pairs[pairs.len() / 2].0;
    let q = |x: f64| 100.0 * (each[(x * (each.len() - 1) as f64) as usize] - 1.0);
    println!(
        "BOTH {name:<12} old {:.3} % of a core  new {:+.1} % ({:+.1} .. {:+.1})",
        100.0 * old,
        q(0.5),
        q(0.1),
        q(0.9)
    );
}
macro_rules! woods {
    ($($p:ident $n:expr),*) => {$(
        said(stringify!($p), (0..41).map(|_| (
            wind!(dsp::old::wind::Wind, dsp::old::wind::Patch::$p, dsp::old::tube::Breath::Long, $n),
            wind!(dsp::Wind, dsp::WindPatch::$p, dsp::Breath::Long, $n),
        )).collect());
    )*};
}
macro_rules! organs {
    ($($p:ident),*) => {$(
        said(stringify!($p), (0..41).map(|_| (organ!(dsp::old::organ, $p), organ!(dsp::organ, $p))).collect());
    )*};
}
fn main() {
    for _ in 0..2 {
        woods!(CLARINET 60.0, CLARINET 76.0, OBOE 67.0, CHANTER 72.0, FLUTE 69.0, FLUTE 81.0, SHAKUHACHI 67.0);
        organs!(ORGAN, PADS, PEDAL);
    }
}
