//! Scratch: the shape of songs: scenes with seconds, heat and who plays. `shape GENRE:STYLE:NUMBER,...`
use compose::vau::{self, music::What};
fn main() {
    for w in std::env::args().nth(1).unwrap().split(',') {
        let v: Vec<&str> = w.split(':').collect();
        let (a, b): (u64, u64) = match v[2].split_once('-') { Some((a, b)) => (a.parse().unwrap(), b.parse().unwrap()), None => (v[2].parse().unwrap(), v[2].parse::<u64>().unwrap() + 1) };
        for n in a..b {
            let Ok(p) = vau::styled(v[0], v[1], n) else { println!("SHAPE {} {n} REFUSED", v[1]); continue };
            let s = vau::song("page", &p.page, vau::shelf).unwrap();
            let bar = 240.0 / f64::from(s.bpm);
            println!("SHAPE {} {n} {} bpm {} metre {} {:.1} s", v[1], p.name, s.bpm, s.meter.to_f64(), s.music.len.0.to_f64() * bar);
            for e in &s.music.events { if let What::Section { role, heat } = &e.what {
                let (f, t) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
                let mut who: Vec<&str> = p.beats.iter().filter(|b| b.at >= f - 1e-6 && b.at < t - 1e-6).map(|b| b.who.as_str()).collect(); who.sort_unstable(); who.dedup();
                println!("  SC {n} {role:6} {:5.1}-{:5.1} s {:4.1} bars heat {heat:.2} {}", f * bar, t * bar, e.len.to_f64() / s.meter.to_f64(), who.join(" "));
            } }
        }
    }
}
