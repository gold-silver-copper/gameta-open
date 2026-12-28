//! Bench only (never merged): each player of two songs alone, a print of every twentieth of a second.
use compose::{pattern::{lower::RATE, measure}, vau};
use std::hash::{DefaultHasher, Hash, Hasher};
use vau::music::What;
fn main() {
    for n in [2u64, 6] {
        let page = vau::page("dubstep", n).unwrap();
        let p = vau::piece("dubstep", n).unwrap();
        let x = measure::render(&p.score, 3.0).unwrap();
        synth::play::wav::write(std::path::Path::new(&format!("dubstep-{n}.wav")), &x).unwrap();
        let song = vau::song("page", &page, vau::shelf).unwrap();
        for l in page.lines().filter(|l| l.contains("sound-of-")) { println!("PAGE {n} {}", l.trim()); }
        for p in &song.players {
            let mut alone = song.clone();
            alone.music.events.retain(|e| e.part.is_none() || e.part.as_deref() == Some(&*p.name));
            alone.press = (0.0, 0.0);
            let Ok((score, _)) = vau::play::score(&alone) else { println!("WHO {n} {} no score", p.name); continue };
            let Ok(x) = measure::render(&score, 0.5) else { continue };
            println!("WHO {n} {} {}", p.name, format!("{:?}", p.instrument).chars().take(70).collect::<String>());
            for (w, pieces) in &p.sounds { println!("TURNS {n} {} {w} {}", p.name, pieces.iter().take(24).map(|q| format!("{:.3}-{:.3}:{:.2}>{:.2}", q.at.to_f64(), q.end.to_f64(), q.from, q.to)).collect::<Vec<_>>().join(" ")); }
            let bpm = score.chart.bpm.get();
            println!("NOTES {n} {} {}", p.name, alone.music.events.iter().filter(|e| e.part.is_some()).filter_map(|e| match &e.what { What::Note { pitch, .. } => Some(format!("{:.3}+{:.3}:{pitch}", e.at.to_f64() * 240.0 / bpm, e.len.to_f64() * 240.0 / bpm)), _ => None }).filter(|s| s.split('+').next().unwrap().parse::<f64>().unwrap() < 66.0).collect::<Vec<_>>().join(" "));
            let k = RATE as usize / 20 * 2;
            println!("BLOCKS {n} {} {}", p.name, x.chunks(k).map(|c| { let mut h = DefaultHasher::new(); c.iter().for_each(|x| x.to_bits().hash(&mut h)); format!("{:04x}", h.finish() & 0xffff) }).collect::<Vec<_>>().join(""));
        }
    }
}
