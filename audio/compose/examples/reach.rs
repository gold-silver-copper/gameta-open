//! Bench only (never merged): what each row no page can hire would add. Every row
//! of the catalogue plays its own role's phrase; how far is it from the nearest
//! row of that role a page can hire?
use synth::fx::desk::{Desk, Space};
use synth::song::{Beat, SongBuilder, SongFrame, Tempo, TempoMap};
const RATE: u32 = 48_000;
/// The variety law's ear (vau::tests::sounds), its floor at 50 dB.
fn ear(mono: &[f32]) -> Vec<f64> {
    let hz = |i: usize| ((10f64.powf((1.4253 + 37.8742 * i as f64 / 24.0) / 21.4) - 1.0) / 0.004_37) as f32;
    let bands: Vec<(f32, f32)> = (0..24).map(|i| (hz(i), hz(i + 1))).collect();
    let power = dsp::measure::band_power(mono, RATE as f32, 4_096, 2_048, &bands);
    let all: f64 = power.iter().map(|p| f64::from(*p)).sum();
    power.iter().map(|p| (10.0 * (f64::from(*p) / all.max(1e-20)).max(1e-20).log10()).max(-50.0)).collect()
}
fn main() {
    let hired = compose::vau::play::instruments();
    let mut all = Vec::new();
    for e in synth::instruments::node::catalogue() {
        let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, Tempo::hold(120_000).unwrap())]).unwrap();
        let mut s = SongBuilder::new(map);
        let mut desk = Desk::new(&mut s, Space::default());
        if let Err(why) = e.tour(&mut s, &mut desk, 0) { println!("NO {}: {why}", e.name()); continue }
        let song = s.build().unwrap();
        let frames = 7 * RATE as usize;
        let x = synth::mixer::render(&song, frames, 2).unwrap();
        let ch = x.len() / frames;
        let mono: Vec<f32> = x.chunks(ch).map(|f| 0.5 * (f[0] + f[1])).collect();
        let stereo: Vec<f32> = x.chunks(ch).flat_map(|f| [f[0], f[1]]).collect();
        let name = e.name().replace(' ', "-");
        let page = hired.contains(&name);
        if !page { synth::play::wav::write(std::path::Path::new(&format!("reach-{name}.wav")), &stereo).unwrap(); }
        all.push((name, e.kind(), format!("{:?}", e.role()), page, ear(&mono), dsp::measure::loudness(&stereo, RATE as f32)));
    }
    for (name, kind, role, page, a, l) in &all {
        if *page { continue }
        let mut near: Vec<(f64, &str)> = all.iter().filter(|o| o.3 && o.2 == *role).map(|o| ((a.iter().zip(&o.4).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / 24.0).sqrt(), o.0.as_str())).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let high: f64 = a.iter().skip(19).map(|d| 10f64.powf(d / 10.0)).sum();
        println!("REACH {kind} {name} ({role}) {l:.1} LUFS, over 6 kHz {:.1} dB, nearest {}", 10.0 * high.max(1e-9).log10(), near.iter().take(3).map(|n| format!("{:.1} {}", n.0, n.1)).collect::<Vec<_>>().join(", "));
    }
}
