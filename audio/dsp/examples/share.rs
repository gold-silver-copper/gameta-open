//! Bench only (never merged): two notes on one viola, against a viola to each: where a partial goes missing.
use dsp::cello::{Ask, Cellist, Size, Turns};
fn level(x: &[f32], hz: f32, rate: f32) -> f32 {
    [0.996f32, 0.998, 1.0, 1.002, 1.004].map(|c| { let w = std::f32::consts::TAU * hz * c / rate; let (mut a, mut b) = (0.0f64, 0.0f64); for (i, v) in x.iter().enumerate() { let h = f64::from(*v) * (std::f64::consts::PI * i as f64 / x.len() as f64).sin().powi(2); a += h * f64::from((w * i as f32).cos()); b += h * f64::from((w * i as f32).sin()); } 10.0 * ((a * a + b * b) as f32).log10() }).into_iter().fold(f32::MIN, f32::max)
}
fn main() {
    let rate = 88_200.0f32;
    for (what, low, high) in [("E3+B4, B4 is its third partial", 52.0f32, 71.0f32), ("E3+C5, nothing in common near", 52.0, 72.0), ("A3+E5, third partial", 57.0, 76.0), ("G#3+G#4, octave", 56.0, 68.0)] {
        for seed in 1..4u32 {
            let lines: Vec<Vec<Ask>> = [low, high].map(|p| vec![Ask { vibrato: 0.0, ..Ask::new(0.1, 3.0, p) }]).to_vec();
            let turns = Turns::default();
            let mut alone: Vec<Cellist> = lines.iter().map(|l| Cellist::planned(&Size::VIOLA, rate, seed, l, Size::VIOLA.ear, &turns)).collect();
            let mut one = Cellist::shared(&Size::VIOLA, rate, seed, &lines, &turns);
            let run = |all: &mut Vec<Cellist>| { let mut out = Vec::new(); for _ in 0..(3.0 * rate) as usize { let mut s = 0.0; for c in all.iter_mut() { let x = c.run(); s += x[0] + x[1]; } out.push(s); } out };
            let (a, b) = (run(&mut alone), run(&mut one));
            let hz = dsp::hz(high);
            let by: Vec<String> = [0.5f32, 1.0, 1.5, 2.0, 2.5].iter().map(|t| { let r = (t * rate) as usize..((t + 0.45) * rate) as usize; format!("{:+.1}", level(&b[r.clone()], hz, rate) - level(&a[r], hz, rate)) }).collect();
            println!("SHARE {what}, hand {seed}: on {} violas; the upper note against each alone, dB: {}", one.len(), by.join(" "));
        }
    }
}
