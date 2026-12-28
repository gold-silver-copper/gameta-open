//! Scratch: pages by a hash, what pluggnb costs, and songs as WAV at -18 LUFS.
use ::synth::mixer::{Config, Host, Render};
use ::synth::song::{EngineFrame, Q, Song, SongFrame};
use compose::pattern::{lower, lower::RATE, measure};
use compose::vau;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write as _;
use std::time::Instant;
fn cost(s: &Song, end: usize) -> [f64; 3] {
    let r = lower::RATE as usize; let mut block = [0f32; 2 * Q];
    [1usize, 2, 3].map(|k| {
        let (mut h, e) = Host::new(&Config { rate: lower::RATE, channels: 2, plans: 16, garbage: 4096, live: 0, ..Config::default() }).unwrap();
        h.seek_at(s, EngineFrame(0), SongFrame((end * k / 4).saturating_sub(2 * r) as u64)).unwrap();
        let mut render = Render::new(e);
        for _ in 0..r / Q { render.pull(&mut block, 2); }
        let (mut sum, n) = (0f64, 3 * r / Q);
        for _ in 0..n { let t = Instant::now(); render.pull(&mut block, 2); sum += t.elapsed().as_nanos() as f64 / 1000.0; }
        sum / n as f64
    })
}

fn main() {
    let side = std::env::args().nth(1).unwrap();
    for style in ["atlanta", "ukdrill", "phonk", "rage", "pluggnb"] {
        let mut h = DefaultHasher::new(); for n in 0..80u64 { vau::styled("trap", style, n).unwrap().page.hash(&mut h); } println!("PAGES {style} 80 songs {:016x}", h.finish());
    }
    let cost_of = |p: &str| { let (score, _) = vau::score("page", p, vau::shelf).unwrap(); let s = lower::lower(&score).map_err(|e| e.0).unwrap(); let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), RATE as f32); let mut v: Vec<f64> = (0..3).map(|_| cost(&s, end).iter().sum::<f64>() / 3.0).collect(); v.sort_by(f64::total_cmp); v[1] };
    for k in 0..2 { println!("CLOCK {k} {:.1}", cost_of(&vau::styled("trap", "atlanta", 5).unwrap().page)); if k == 0 { for n in 0..14u64 { println!("DEAR pluggnb {n} {:.1}", cost_of(&vau::styled("trap", "pluggnb", n).unwrap().page)); } } }
    for n in 93_111..93_119u64 { let p = vau::styled("trap", "pluggnb", n).unwrap().page; let who: Vec<String> = p.split("(left-by ").skip(1).map(|s| s.split(')').next().unwrap().to_owned()).collect();
        let held = p.find("(held ").map(|a| p[a..].chars().take(110).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")); println!("BED {n} leaves {who:?}; sevens {}; {held:?}; {:?}", p.contains(" seven)"), p.find("(phrase sound-of-held ").map(|a| p[a + 23..].chars().take(30).collect::<String>())); }
    for (style, n) in [("pluggnb", 93_111u64), ("pluggnb", 93_112), ("pluggnb", 93_113), ("pluggnb", 93_114)] {
        let p = vau::styled("trap", style, n).unwrap(); let (score, _) = vau::score("page", &p.page, vau::shelf).unwrap(); let w = [style.to_owned()];
        let audio = measure::render(&score, 2.0).unwrap();
        let rate = RATE as usize;
        let a = 0usize;
        let b = audio.len();
        let mut cut: Vec<f32> = audio[a..b].to_vec();
        let frames = cut.len() / 2;
        for (k, x) in cut.iter_mut().enumerate() {
            let k = k / 2;
            let into = (k as f32 / (0.4 * rate as f32)).min(1.0);
            let out = ((frames - k) as f32 / (1.5 * rate as f32)).min(1.0);
            *x *= into * out;
        }
        let was = dsp::measure::loudness(&cut, rate as f32);
        let gain = 10f32.powf((-18.0 - was) / 20.0);
        for x in &mut cut { *x *= gain; }
        let now = dsp::measure::loudness(&cut, rate as f32);
        println!("MINUTE {} {style} {n} {} whole: {:.1} s, {was:.2} to {now:.2} LUFS, true peak {:.2} dBTP", side, p.name, frames as f64 / rate as f64, dsp::measure::true_peak(&cut).max(1e-9).log10() * 20.0);
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}-{style}-{n}.wav", side)).unwrap());
        let bytes = (cut.len() * 2) as u32;
        f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + bytes).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&(RATE as u32).to_le_bytes()).unwrap(); f.write_all(&(RATE as u32 * 4).to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap(); f.write_all(&bytes.to_le_bytes()).unwrap();
        for x in &cut { f.write_all(&((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
    }
}
