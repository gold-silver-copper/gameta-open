//! Scratch: a song from its start to the end of its first drop (30 s at least), levelled by that drop. `way_in TAG WORLD:N...`
use compose::pattern::{lower::RATE, measure};
use compose::vau;
use std::io::Write as _;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for w in &a[1..] {
        let (world, n) = w.split_once(':').unwrap();
        let p = vau::styled("breakcore", world, n.parse().unwrap()).unwrap();
        let (chart, rate) = (&p.score.chart, RATE as f32);
        let bpm = chart.bpm.get();
        let drop = chart.sections.iter().find(|x| x.name.starts_with("full")).unwrap().span;
        let (from, to) = (drop.from().to_f64(), drop.to().to_f64());
        let secs = (to * 240.0 / bpm).max(30.0);
        let audio = measure::first(&p.score, (secs * f64::from(rate)) as usize).unwrap();
        let of = |b| measure::loudness(&audio, rate, bpm, b);
        let (open, full) = (of((0.0, 4.0)), of((from, to)));
        let gain = 10f32.powf((-16.0 - full) / 20.0);
        let frames = audio.len() / 2;
        let cut: Vec<f32> = audio.iter().enumerate().map(|(k, x)| x * gain * ((frames - k / 2) as f32 / (1.0 * rate)).min(1.0)).collect();
        let peak = cut.iter().fold(0f32, |m, x| m.max(x.abs()));
        println!("WAYIN {} {world} {n} {:.1} s, drop at {:.1} s, open {open:.1} drop {full:.1} peak {peak:.2}", a[0], frames as f32 / rate, from * 240.0 / bpm);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}-{world}-{n}.wav", a[0])).unwrap());
        let bytes = (cut.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + bytes).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap();
        for x in [16u32.to_le_bytes(), [1, 0, 2, 0], RATE.to_le_bytes(), (RATE * 4).to_le_bytes(), [4, 0, 16, 0]] { f.write_all(&x).unwrap(); }
        f.write_all(b"data").unwrap(); f.write_all(&bytes.to_le_bytes()).unwrap();
        for x in &cut { f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
    }
}
