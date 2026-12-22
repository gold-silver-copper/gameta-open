use super::*;
use ::synth::play::Render;

const BPM: f32 = 125.0;
const STYLES: [&str; 7] = [
    "uhrwerk",
    "dampf",
    "himmel",
    "krieg",
    "null",
    "rechnen",
    "rueckkehr",
];

fn render(shots: &[Shot], bars: u32) -> Vec<f32> {
    let mut werk = Werk::new(BPM, shots);
    let frames = (bars as f32 * 240.0 / BPM * ::synth::play::SR) as usize;
    let mut out = vec![0.0f32; frames * 2];
    for chunk in out.chunks_mut(512) {
        werk.render(chunk);
    }
    out
}

/// (rms, brightness Hz, how much the level moves): a sound's rough shape.
fn shape(x: &[f32]) -> (f32, f32, f32) {
    let mono: Vec<f32> = x
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect();
    let e: f64 = mono.iter().map(|s| f64::from(s * s)).sum::<f64>() / mono.len().max(1) as f64;
    let d: f64 = mono
        .windows(2)
        .map(|w| f64::from((w[1] - w[0]).powi(2)))
        .sum::<f64>()
        / mono.len().max(1) as f64;
    // The mean frequency from the derivative's energy (for a sine it is its frequency).
    let bright = (f64::from(::synth::play::SR) / std::f64::consts::TAU * (d / e.max(1e-12)).sqrt()) as f32;
    // The level in 20 ms frames: how much it pulses.
    let frames: Vec<f32> = mono
        .chunks(882)
        .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let mean = frames.iter().sum::<f32>() / frames.len().max(1) as f32;
    let var = frames.iter().map(|f| (f - mean).powi(2)).sum::<f32>() / frames.len().max(1) as f32;
    (e.sqrt() as f32, bright, var.sqrt() / mean.max(1e-9))
}

#[test]
fn every_style_sounds_its_own() {
    let dir = std::env::var("WERK_WAV").unwrap_or_default();
    let mut shapes = vec![];
    for style in STYLES {
        // A long shot, so the return is not yet ending in the bars heard.
        let shots = [Shot {
            bars: 12,
            style: style.into(),
            mood: Mood::March,
        }];
        let out = render(&shots, 4);
        assert!(out.iter().all(|s| s.is_finite()), "{style}: not finite");
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak <= 1.0, "{style}: peak {peak}");
        let (rms, bright, pulse) = shape(&out);
        eprintln!("{style:10} peak {peak:.3} rms {rms:.4} bright {bright:7.0} Hz pulse {pulse:.3}");
        assert!(rms > 0.005, "{style}: silent ({rms})");
        if !dir.is_empty() {
            ::synth::play::wav::write(
                &std::path::Path::new(&dir).join(format!("{style}.wav")),
                &out,
            )
            .unwrap_or_else(|e| panic!("{e}"));
        }
        shapes.push((style, rms.ln(), bright.ln(), pulse));
    }
    // Every two styles differ in loudness, colour or pulse.
    for (i, a) in shapes.iter().enumerate() {
        for b in shapes.iter().skip(i + 1) {
            let d = ((a.1 - b.1).powi(2) + (a.2 - b.2).powi(2) + (a.3 - b.3).powi(2)).sqrt();
            assert!(d > 0.15, "{} and {} sound alike ({d:.3})", a.0, b.0);
        }
    }
}

#[test]
fn acts_crossfade_and_the_score_ends_on_a_tick() {
    let shots: Vec<Shot> = [
        ("uhrwerk", Mood::Clock),
        ("dampf", Mood::Battle),
        ("rueckkehr", Mood::Triumph),
    ]
    .into_iter()
    .map(|(style, mood)| Shot {
        bars: 4,
        style: style.into(),
        mood,
    })
    .collect();
    let out = render(&shots, 12);
    assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    let bar = out.len() / 12;
    let rms = |from: usize, to: usize| {
        let s = out.get(from..to).unwrap_or(&[]);
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    };
    // Into the steam: no jump at the cut (the first beat of the act fades in).
    let before = rms(4 * bar - bar / 4, 4 * bar);
    let after = rms(4 * bar, 4 * bar + bar / 4);
    eprintln!("cut: before {before:.4} after {after:.4}");
    assert!(after < 4.0 * before.max(0.01), "a hard switch at the act");
    // The last bar is one tick and its ring: quiet next to the bars before.
    let last = rms(11 * bar, 12 * bar);
    let full = rms(8 * bar, 9 * bar);
    eprintln!("end: full {full:.4} last {last:.4}");
    assert!(last < 0.25 * full, "the end does not thin out");
}
