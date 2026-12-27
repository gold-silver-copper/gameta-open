//! Bench only (never merged): every character on one riff; four bars as it is, four as a song might draw it.
use dsp::wobble::{Mouth::{self, *}, Patch};
use synth::instruments::node::wobble::{CHARACTERS, turned};
const RATE: f32 = 44_100.0;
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
const OWN: [f32; 10] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
fn main() {
    let words = ["fold", "throat", "voice", "rough", "vowel", "bite", "bright", "spread", "chest", "hiss"];
    let today = Patch { detune: 28.0, unison: 24.0, noise: 0.025, cutoff: (95.0, 2900.0), resonance: 4.3, talk: 0.0, drive: 4.1, body: 0.45,
        after: (110.0, 4000.0), after_q: 2.0, open: 1.55, sub: 0.72, warmth: 0.18, ..Patch::WOBBLE };
    let mut all = vec![("today".to_string(), today)];
    all.extend(CHARACTERS.iter().enumerate().map(|(k, c)| (format!("{:02} {}", k + 1, c.name), c.patch)));
    for (k, fold, rough, throat) in [(1usize, 0.35, 0.8, 0.5), (2, 0.35, 0.8, 0.5), (3, 0.3, 1.0, 0.0), (6, 1.0, 0.6, 0.0), (10, 0.7, 0.6, 0.4), (11, 0.6, 0.3, 0.0)] {
        let c = &CHARACTERS[k - 1];
        let mut t = OWN;
        (t[0], t[3], t[1]) = (fold, rough, throat);
        all.push((format!("{k:02}b {} with its edge", c.name), turned(c.patch, (3.0, t))));
    }
    for (name, patch) in &all {
        let x = riff(*patch);
        say(name, &x);
        for (what, m) in [("shut", Mouth::Shut), ("open", Mouth::Open)] {
            let mut w = dsp::Wobble::new(RATE, *patch);
            w.start(m, dsp::hz(33.0), 1.0, 88_200, 0);
            let y: Vec<f32> = (0..88_200).flat_map(|_| { let (l, r) = w.run_stereo(); [l, r] }).collect();
            say(&format!("{name} {what}"), &y[22_050..]);
        }
        synth::play::wav::write(std::path::Path::new(&format!("{}.wav", name.replace(' ', "-"))), &x).unwrap();
        if name.contains("edge") { continue; }
        let at = |db: f32, t: [f32; 10]| dsp::measure::loudness(&riff(turned(*patch, (db, t))), RATE) - dsp::measure::loudness(&x, RATE);
        print!("SLOPE {name} | drive {:.1} {:.1}", at(-6.0, OWN), at(6.0, OWN));
        for (k, w) in words.iter().enumerate().filter(|(k, _)| *k != 2) {
            let (lo, hi) = if k == 7 { (0.4, 2.0) } else { (-0.7, 0.7) };
            let turn = |v: f32| { let mut t = OWN; t[k] = v; t };
            print!(" | {w} {:.1} {:.1}", at(0.0, turn(lo)), at(0.0, turn(hi)));
        }
        println!();
    }
}
