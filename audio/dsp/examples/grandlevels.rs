//! Scratch (never merged): how loud each key is, alone and in chords.
use dsp::{Keystroke, Piano};

const R: f32 = 48_000.0;

fn loud(notes: &[f32], secs: f32) -> f32 {
    let mut g = Piano::new(R, 0x9A0D);
    for (k, n) in notes.iter().enumerate() {
        g.play(
            Keystroke::Note,
            dsp::hz(*n),
            0.8,
            (3.75 * R) as u64,
            Some(k as u64 + 1),
        );
    }
    let x: Vec<f32> = (0..(secs * R) as usize)
        .flat_map(|_| {
            let (l, r) = g.run();
            [l, r]
        })
        .collect();
    dsp::measure::loudness(&x, R)
}

fn main() {
    for n in 21..=108 {
        println!("key {n}: {:.1} {:.1}", loud(&[n as f32], 2.0), loud(&[n as f32], 6.0));
    }
    for c in [
        &[56.0f32, 59.0, 63.0, 68.0][..],
        &[56.0, 59.0],
        &[63.0, 68.0],
        &[56.0, 68.0],
        &[48.0, 55.0, 60.0, 64.0],
        &[57.0, 60.0, 64.0, 69.0],
    ] {
        let sum = |s: f32| {
            let e: f32 = c.iter().map(|n| 10f32.powf(loud(&[*n], s) / 10.0)).sum();
            10.0 * e.log10()
        };
        println!(
            "chord {c:?}: 2 s {:.1} (sum {:.1}), 6 s {:.1} (sum {:.1})",
            loud(c, 2.0),
            sum(2.0),
            loud(c, 6.0),
            sum(6.0)
        );
    }
}
