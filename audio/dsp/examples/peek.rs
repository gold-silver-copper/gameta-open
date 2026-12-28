//! Scratch: one lost note, as its player sees it.
fn main() {
    const R: f32 = 44_100.0;
    let hz = |n: f32| 440.0 * 2f32.powf((n - 69.0) / 12.0);
    let rms = |x: &[f32]| {
        20.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32)
            .sqrt()
            .max(1e-9)
            .log10()
    };
    for (name, patch, notes) in [
        (
            "trumpet",
            dsp::BrassPatch::TRUMPET,
            [54.0, 57.0, 59.0, 60.0, 62.0, 64.0, 65.0, 67.0, 70.0, 74.0],
        ),
        (
            "trombone",
            dsp::BrassPatch::TROMBONE,
            [41.0, 45.0, 48.0, 50.0, 53.0, 55.0, 58.0, 60.0, 65.0, 70.0],
        ),
        (
            "horn",
            dsp::BrassPatch::HORN,
            [36.0, 41.0, 45.0, 48.0, 52.0, 55.0, 58.0, 62.0, 67.0, 72.0],
        ),
        (
            "tuba",
            dsp::BrassPatch::TUBA,
            [29.0, 32.0, 35.0, 38.0, 41.0, 44.0, 47.0, 50.0, 53.0, 57.0],
        ),
    ] {
        for (what, k) in [("mute", 0), ("harmon", 1), ("hand", 2)] {
            for s in [
                0.0, 0.125, 0.25, 0.375, 0.5, 0.5625, 0.59, 0.625, 0.66, 0.75, 0.875, 1.0,
            ] {
                let mut said = String::new();
                for n in notes {
                    let mut b = dsp::Brass::new(R, patch, 7);
                    let mut t = dsp::BrassTurns {
                        unsteady: 0.0,
                        ..Default::default()
                    };
                    match k {
                        0 => t.mute = s,
                        1 => t.harmon = s,
                        _ => t.hand = s,
                    }
                    b.turn(t);
                    (0..4410).for_each(|_| {
                        b.run();
                    });
                    b.play(dsp::Breath::Long, hz(n), 0.6, 1 << 30);
                    let x: Vec<f32> = (0..35_280).map(|_| b.run()).collect();
                    let l = rms(&x[17_640..]);
                    said += &format!(" {l:4.0}");
                    if l < -45.0 {
                        println!("PEEK {name} {n} {what} {s}: {l:.0} dB, {}", b.peek(hz(n)));
                    }
                }
                println!("LINE {name:<8} {what:<6} {s:<5} {said}");
            }
        }
    }
}
