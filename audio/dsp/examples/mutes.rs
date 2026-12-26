//! Scratch: what each mute takes, note by note, and where the sound lies.
use dsp::{Brass, BrassPatch, BrassTurns, Breath};

const R: f32 = 44_100.0;

fn main() {
    let own = BrassTurns::default();
    let ways = [
        ("open", own),
        ("mute", BrassTurns { mute: 1.0, ..own }),
        ("half", BrassTurns { mute: 0.5, ..own }),
        ("cup", BrassTurns { cup: 1.0, ..own }),
        ("harmon", BrassTurns { harmon: 1.0, ..own }),
        ("shut", BrassTurns { hand: 1.0, ..own }),
        ("out", BrassTurns { hand: -1.0, ..own }),
    ];
    for (name, patch) in [
        ("horn", BrassPatch::HORN),
        ("trombone", BrassPatch::TROMBONE),
        ("trumpet", BrassPatch::TRUMPET),
        ("tuba", BrassPatch::TUBA),
    ] {
        let (low, top) = patch.range();
        for (what, turns) in ways {
            let mut line = format!("{name} {what}:");
            for k in 0..6 {
                let n = (low + (top - low) * (0.08 + 0.16 * k as f32)).round();
                let mut b = Brass::new(R, patch, 7);
                b.turn(turns);
                (0..4410).for_each(|_| {
                    b.run();
                });
                b.play(Breath::Long, dsp::hz(n), 0.6, R as u64);
                let x: Vec<f32> = (0..R as usize).map(|_| b.run()).collect();
                let held = x.get(22_050..).unwrap_or(&[]);
                let level = 10.0 * (held.iter().map(|v| v * v).sum::<f32>() / 22_050.0).log10();
                // (Where it lies: how steep it is against how loud.)
                let steep: Vec<f32> = held
                    .windows(2)
                    .map(|w| w.last().unwrap_or(&0.0) - w.first().unwrap_or(&0.0))
                    .collect();
                let mean = R / std::f32::consts::TAU * dsp::measure::rms(&steep)
                    / dsp::measure::rms(held).max(1e-9);
                line += &format!(" {n}:{level:.1}/{mean:.0}Hz");
            }
            println!("{line}");
        }
    }
}
