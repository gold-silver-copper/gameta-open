//! Scratch: two songs as Next plays them: the end of a drop, cut, and the other from its first bar.
use ::synth::mixer::{Config, Host, Render};
use ::synth::song::{EngineFrame, Q, SongFrame};
use compose::pattern::{lower, lower::RATE, measure};
use compose::vau;
use std::io::Write as _;
fn main() {
    let r = RATE as usize;
    for (k, (a, b)) in [(62u64, 65u64), (5, 8)].into_iter().enumerate() { for (what, press) in [("now", "3.5"), ("less", "2.5")] {
        let made = |n: u64| {
            let page = vau::page("trap", n).unwrap(); let plug = page.contains("(style pluggnb)");
            assert_eq!(page.contains("(press 3.5 0.1)"), plug, "{n}");
            let page = page.replace("(press 3.5 0.1)", &format!("(press {press} 0.1)"));
            let style = page.split_once("(style ").unwrap().1.split_once(')').unwrap().0.to_owned();
            let (score, _) = vau::score("page", &page, vau::shelf).unwrap();
            let bpm = score.chart.bpm.get(); let fr = |x: f64| measure::frame(x, bpm, RATE as f32);
            let d = score.chart.sections.iter().find(|s| s.name.starts_with("full")).unwrap().span;
            (lower::lower(&score).map_err(|e| e.0).unwrap(), fr(d.from().to_f64()), fr(d.to().to_f64()), style)
        };
        let (sa, _, end, stya) = made(a); let (sb, drop, _, styb) = made(b);
        let (mut host, e) = Host::new(&Config { rate: RATE, channels: 2, plans: 16, garbage: 4096, live: 0, ..Config::default() }).unwrap();
        host.seek_at(&sa, EngineFrame(0), SongFrame(0)).unwrap(); let mut render = Render::new(e);
        let mut x: Vec<f32> = Vec::new(); let mut block = [0f32; 2 * Q];
        // (A second before the drop is over, so that no seam is in it.)
        let at = (end - r) / Q; for _ in 0..at { render.pull(&mut block, 2); x.extend(block); }
        host.seek_at(&sb, EngineFrame((at * Q) as u64), SongFrame(0)).unwrap();
        let more = (drop + 8 * r) / Q + 1; for _ in 0..more { render.pull(&mut block, 2); x.extend(block); }
        let stats = host.read().unwrap(); assert_eq!((stats.faults, stats.refused), (0, 0));
        let cut = at * Q; let from = cut - 8 * r;
        let loud = |a: usize, b: usize| dsp::measure::loudness(&x[2 * a..2 * b], RATE as f32);
        let (l1, l2, l3) = (loud(from, cut), loud(cut, cut + drop), loud(cut + drop, cut + drop + 8 * r));
        // (One gain for all of them: the step between songs is what is asked.)
        let g = 10f32.powf(-7.0 / 20.0); let y: Vec<f32> = x[2 * from..].iter().enumerate().map(|(i, v)| { let i = i / 2; let n = x.len() / 2 - from; v * g * (i as f32 / (0.3 * r as f32)).min(1.0) * ((n - i) as f32 / (r as f32)).min(1.0) }).collect();
        println!("NEXT pair{} {what}: trap:{a} {stya} into trap:{b} {styb}: {:.1} s; its drop {l1:.1} LUFS, then the opening {l2:.1} for {:.1} s, then the drop {l3:.1}; from drop to drop {:+.1}", k + 1, y.len() as f64 / 2.0 / r as f64, drop as f64 / r as f64, l3 - l1);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("pair{}-{what}.wav", k + 1)).unwrap()); let n = (y.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + n).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap(); f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&RATE.to_le_bytes()).unwrap(); f.write_all(&(RATE * 4).to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap(); f.write_all(b"data").unwrap(); f.write_all(&n.to_le_bytes()).unwrap();
        for v in &y { f.write_all(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
    } }
}
