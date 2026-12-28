//! Scratch: where the corners of a swept hand fall.
fn main() {
    const R: usize = 44_100;
    let hz = |n: f32| 440.0 * 2f32.powf((n - 69.0) / 12.0);
    for (name, patch, base) in [
        ("tuba", dsp::BrassPatch::TUBA, 38.0f32),
        ("trumpet", dsp::BrassPatch::TRUMPET, 62.0),
        ("horn", dsp::BrassPatch::HORN, 50.0),
    ] {
        for still in [true, false] {
            let mut b = dsp::Brass::new(R as f32, patch, 7);
            let mut x = Vec::new();
            let mut hands = Vec::new();
            for i in 0..8 * R / 2 {
                let t = i as f32 / (R / 2) as f32;
                for (at, n, slur) in [
                    (0.0, 0.0, false),
                    (1.0, 3.0, true),
                    (2.0, 7.0, false),
                    (4.0, 5.0, false),
                ] {
                    if i == (at * (R / 2) as f32) as usize {
                        b.play(
                            if slur {
                                dsp::Breath::Slur
                            } else {
                                dsp::Breath::Long
                            },
                            hz(base + n),
                            0.7,
                            if at < 4.0 { 40_000 } else { 80_000 },
                        );
                    }
                }
                let hand = match t {
                    t if still || t >= 6.0 => 0.0,
                    t if t < 2.0 => t - 1.0,
                    t if t < 4.0 => -1.0,
                    _ => 1.0,
                };
                if i % 64 == 0 {
                    b.turn(dsp::BrassTurns {
                        hand,
                        ..Default::default()
                    });
                }
                x.push(b.run());
                hands.push(hand);
            }
            let mut c: Vec<(f32, usize)> = (2..x.len() - 2)
                .map(|i| ((x[i + 2] - 2.0 * x[i] + x[i - 2]).abs(), i))
                .collect();
            c.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut shown: Vec<usize> = Vec::new();
            for (v, i) in c {
                if shown.len() < 7 && shown.iter().all(|s| s.abs_diff(i) > 900) {
                    shown.push(i);
                    let near: Vec<String> = (i.saturating_sub(8)..i + 9)
                        .step_by(2)
                        .map(|j| format!("{:.3}", x.get(j).copied().unwrap_or(0.0)))
                        .collect();
                    let l = (x[i.saturating_sub(400)..(i + 400).min(x.len())]
                        .iter()
                        .map(|v| v * v)
                        .sum::<f32>()
                        / 800.0)
                        .sqrt();
                    println!(
                        "CORNER {name} {} {v:.4} at beat {:.3} hand {:+.3} level {l:.3} [{}]",
                        if still { "still" } else { "swept" },
                        i as f32 / (R / 2) as f32,
                        hands[i],
                        near.join(" ")
                    );
                }
            }
        }
    }
}
