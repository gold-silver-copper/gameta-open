//! Scratch, never merged: a scooped lead note many times over: how its bands fall.
use dsp::{Biquad, Part as _};
use synth::instruments::node::guitar::{LEAD, LEAD_GUITAR};

fn main() {
    let rate = 48_000.0f32;
    for (name, patch, scoop) in [
        ("lead guitar", LEAD_GUITAR.patch, true),
        ("lead guitar, unscooped", LEAD_GUITAR.patch, false),
        ("lead", LEAD.patch, false),
    ] {
        let patch = dsp::GuitarPatch { scoop: scoop && patch.scoop, double: 0.0, ..patch };
        for pitch in 64..84 {
            for seed in 0..12u32 {
                let mut guitar = dsp::Guitar::for_node(rate, patch, dsp::hz(26.0), 100 + seed, 8);
                let mut amp = dsp::guitar::rig(rate, patch.voicing.unwrap());
                let mut x = Vec::new();
                // (One note before it, as in a tune.)
                for (k, note) in [pitch - 3, pitch].into_iter().enumerate() {
                    guitar.release(k as u64);
                    guitar.start(k as u64 + 1, dsp::Touch::Picked, (dsp::hz(note as f32), 0.85), 24_000, false, 0);
                    x = (0..24_000).map(|_| amp.run(guitar.run_takes()[0])).collect::<Vec<f32>>();
                }
                let band = |low: f32, high: f32| {
                    let mut f = [
                        Biquad::highpass(rate, low, 0.54),
                        Biquad::highpass(rate, low, 1.31),
                        Biquad::lowpass(rate, high, 0.54),
                        Biquad::lowpass(rate, high, 1.31),
                    ];
                    let e: f32 = x.iter().map(|x| f.iter_mut().fold(*x, |x, f| f.run(x)).powi(2)).sum();
                    10.0 * (e / x.len() as f32).max(1e-12).log10()
                };
                println!("@B {name}|{pitch}|{seed}|{:.2}|{:.2}|{:.2}|{:.2}", band(60.0, 9000.0), band(140.0, 800.0), band(800.0, 2000.0), band(2000.0, 3200.0));
            }
        }
    }
}
