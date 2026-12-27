//! Bench only (never merged): every character on one riff; four bars as it is, four as a song might draw it.
use dsp::wobble::{Mouth::{self, *}, Patch};
use synth::instruments::node::wobble::{CHARACTERS, WOBBLE, WobblePreset};
const RATE: f32 = 48_000.0;
const RIFF: &[(u32, u32, f32, Mouth)] = &[
    (0, 4, 29.0, Wub), (4, 4, 29.0, Wub), (8, 2, 29.0, Wub), (10, 2, 29.0, Wub), (12, 4, 32.0, Opening),
    (16, 8, 29.0, SlowToFast), (24, 3, 27.0, Closing), (27, 3, 27.0, Closing), (30, 2, 41.0, Open),
    (32, 6, 29.0, TwoWubs), (38, 2, 29.0, Closing), (40, 8, 34.0, Swell),
    (48, 2, 29.0, Closing), (50, 2, 29.0, Closing), (52, 4, 36.0, Wub), (56, 2, 41.0, Closing), (58, 5, 29.0, FastToSlow),
];
fn riff(patch: Patch) -> Vec<f32> {
    let mut w = dsp::Wobble::new(RATE, patch);
    let step = 60.0 / 140.0 / 4.0 * RATE;
    let mut out = Vec::new();
    for (k, &(at, len, pitch, mouth)) in RIFF.iter().enumerate() {
        let (from, off) = ((at as f32 * step) as usize, ((at + len) as f32 * step) as usize - 900);
        let next = RIFF.get(k + 1).map_or((64.0 * step) as usize, |n| (n.0 as f32 * step) as usize);
        if w.sounds() { w.handoff(); }
        w.start(mouth, dsp::hz(pitch), 0.95, (off - from) as u64, 0);
        for i in from..next {
            if i == off { w.let_go(); }
            let (l, r) = w.run_stereo();
            out.extend([l, r]);
        }
    }
    out
}
fn say(name: &str, x: &[f32]) {
    let lufs = dsp::measure::loudness(x, RATE);
    let mid: Vec<f32> = x.as_chunks::<2>().0.iter().map(|[l, r]| 0.5 * (l + r)).collect();
    let edges = [(30.0, 60.0), (60.0, 120.0), (120.0, 250.0), (250.0, 500.0), (500.0, 1000.0), (1000.0, 2000.0), (2000.0, 4000.0), (4000.0, 6000.0), (6000.0, 16000.0)];
    let p = dsp::measure::band_power(&mid, RATE, 4096, 1024, &edges);
    let all: f32 = p.iter().sum();
    let db: Vec<String> = p.iter().map(|v| format!("{:.0}", 10.0 * (v / all).max(1e-9).log10())).collect();
    println!("BASS {name} | {lufs:.1} LUFS peak {:.2} | {}", x.iter().fold(0.0f32, |a, b| a.max(b.abs())), db.join(" "));
}
fn main() {
    let today = Patch { detune: 28.0, unison: 24.0, noise: 0.025, cutoff: (95.0, 2900.0), resonance: 4.3, talk: 0.0, drive: 4.1, body: 0.45,
        after: (110.0, 4000.0), after_q: 2.0, open: 1.55, sub: 0.72, warmth: 0.18, ..Patch::WOBBLE };
    let mut all: Vec<(String, WobblePreset, WobblePreset)> = vec![("today".into(), WobblePreset { patch: today, ..WOBBLE }, WobblePreset { patch: today, ..WOBBLE })];
    for (k, c) in CHARACTERS.iter().enumerate() {
        let mut dice = dsp::White::new(77 + k as u32);
        let brought = c.drawn(|| 0.5 + 0.5 * dice.sample());
        let drawn = brought.iter().fold(c.preset, |p, (w, x)| p.with(w, *x).unwrap());
        println!("DRAWN {} {brought:.2?}", c.preset.name);
        // (How far its loudness goes over its ranges, and what a second costs.)
        let mut at = Vec::new();
        for _ in 0..12 {
            let p = c.drawn(|| 0.5 + 0.5 * dice.sample()).iter().fold(c.preset, |p, (w, x)| p.with(w, *x).unwrap());
            at.push(dsp::measure::loudness(&riff(p.patch), RATE));
        }
        println!("RANGE {} {:.1} to {:.1} LUFS", c.preset.name, at.iter().copied().fold(f32::MAX, f32::min), at.iter().copied().fold(f32::MIN, f32::max));
        all.push((format!("{:02} {}", k + 1, c.preset.name), c.preset, drawn));
    }
    for (name, a, b) in all {
        let from = std::time::Instant::now();
        let first = riff(a.patch);
        let cost = from.elapsed().as_secs_f64() / (first.len() as f64 / 2.0 / f64::from(RATE));
        let second = riff(b.patch);
        say(&name, &first);
        say(&format!("{name} (drawn)"), &second);
        println!("COST {name} {:.2} % of real time", 100.0 * cost);
        let x: Vec<f32> = first.into_iter().chain(second).collect();
        synth::play::wav::write(std::path::Path::new(&format!("{}.wav", name.replace(' ', "-"))), &x).unwrap();
    }
}
