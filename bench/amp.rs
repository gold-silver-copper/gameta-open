//! Scratch: what the amp and its parts take, ms a second of sound (the best of seven).
use dsp::{Amp, Biquad, Cab, Drive, Part, TruePeak, Wobble, resample::Resampler};
use std::{hint::black_box, time::Instant};
fn best(mut f: impl FnMut()) -> f64 {
    (0..7).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 }).fold(f64::MAX, f64::min)
}
fn main() {
    let rate = 48_000.0f32;
    let x: Vec<f32> = (0..48_000).map(|i| { let t = i as f32 / rate; (1..12).map(|k| (std::f32::consts::TAU * 82.4 * k as f32 * t).sin() / k as f32).sum::<f32>() * 0.3 }).collect();
    let mut amp = Amp::new(rate);
    let (mut cab, mut drive, mut peak) = (Cab::new(rate), Drive::new(rate), TruePeak::default());
    let a = best(|| for s in &x { black_box(amp.run(*s)); });
    let c = best(|| for s in &x { black_box(cab.run(*s)); });
    let d = best(|| for s in &x { black_box(drive.run(*s)); });
    let p = best(|| for s in &x { black_box(peak.read(*s)); });
    let mut up = Resampler::<4>::new();
    let u = best(|| for s in &x { black_box(up.up(*s)); });
    let faint: Vec<f32> = x.iter().map(|v| v * 1e-22).collect();
    let f = best(|| for s in &faint { black_box(peak.read(*s)); });
    let _ = (Biquad::lowpass(rate, 1.0, 1.0), std::any::type_name::<Wobble>());
    println!("AMP {a:6.2} | cab {c:5.2} | drive {d:6.2} | true peak {p:5.2} | up alone {u:5.2} | true peak, faint {f:5.2}");
}
