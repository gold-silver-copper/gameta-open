//! Scratch: what each part of one guitar takes, ms a second of sound (the best of five).
use dsp::{Cab, Guitar, Part, Touch, resample::Resampler};
use std::{hint::black_box, time::Instant};
use synth::instruments::node::guitar::PRESETS;
fn best(mut f: impl FnMut()) -> f64 {
    (0..5).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1000.0 }).fold(f64::MAX, f64::min)
}
fn main() {
    let rate = 48_000usize;
    for name in ["guitar", "thall", "eight string", "bassgtr"] {
        let p = PRESETS.iter().find(|p| p.name == name).unwrap();
        for notes in [1usize, 3] {
            let make = || {
                let mut g = Guitar::for_node(rate as f32, p.patch, 28.0, 7, 8);
                for k in 0..notes { g.start(k as u64 + 1, Touch::Picked, (dsp::hz(40.0 + 7.0 * k as f32), 0.8), u64::MAX / 8, false, 0); }
                g
            };
            let mut x = vec![0.0f32; rate];
            let strings = best(|| { let mut g = make(); for v in x.iter_mut() { *v = g.run_takes()[0]; } });
            let v = p.patch.voicing.unwrap();
            let rig = best(|| { let mut r = dsp::guitar::rig(rate as f32, v); for s in &x { black_box(r.run(*s)); } });
            let mut amp = dsp::Amp::new(rate as f32);
            let amp_ms = best(|| for s in &x { black_box(amp.run(*s)); });
            let mut cab = Cab::new(rate as f32);
            let cab_ms = best(|| for s in &x { black_box(cab.run(*s)); });
            let mut re = Resampler::<4>::new();
            let over = best(|| for s in &x { for u in re.up(*s) { re.push(black_box(u)); } black_box(re.down()); });
            println!("BILL {name:13} {notes} notes: strings {strings:6.2} | rig {rig:6.2} (amp {amp_ms:6.2}, of it resampling {over:5.2}; cab {cab_ms:5.2})");
        }
    }
}
