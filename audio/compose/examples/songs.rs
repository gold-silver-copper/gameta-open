//! Bench only (never merged): the law's page under seven weights: how often the string
//! lets go, what the bow does, and how bright it is.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
fn main() {
    let grown = "0.5 0.5 0.5 0.5 2 2 2 2";
    for force in ["0.35", "0.5", "0.7", "1", "1.4", "2", "2.8", grown] {
        let text = format!("(song t (bpm 120) (key d minor) (players (it cello)) (section 2 full (it (shaped bow-force (shape {force}) (tune (1 8))))))");
        EXACT.with_borrow_mut(Vec::clear);
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        compose::pattern::lower::lower(&score).unwrap();
        for (size, seed0, asks, turns) in EXACT.with_borrow_mut(std::mem::take).into_iter().take(1) {
            for extra in 0..6u32 {
                let rate = 44_100.0 * size.over as f32;
                let (mut p, _) = Cellist::rehearsed_turned(&size, rate, seed0.wrapping_add(1000 * extra), &asks, 0, &turns);
                let (s, hz) = (usize::from(p.lies()[0].string), dsp::hz(asks[0].pitch));
                let mut line = String::new();
                for _ in 0..8 {
                    let n = (0.5 * rate) as usize / 2;
                    let (mut goes, mut was, mut held, mut bow, mut x) = (0u32, false, 1.0f32, [0.0f32; 3], Vec::new());
                    for _ in 0..n {
                        let y = p.run_pair();
                        let now = p.cello().felt(s).1 != 0.0;
                        if now && !was && held > 0.05 { goes += 1; }
                        held = if now { 0.0 } else { held + 2.0 * hz / rate }; was = now;
                        let b = p.bow(); bow[0] += b.force; bow[1] += b.place; bow[2] += b.speed.abs();
                        x.push(0.25 * (y[0][0] + y[0][1] + y[1][0] + y[1][1]));
                    }
                    let hi: f32 = x.windows(3).map(|w| (w[2] - w[0]).powi(2)).sum::<f32>();
                    let all: f32 = x.iter().map(|v| v * v).sum::<f32>();
                    let k = n as f32;
                    line += &format!(" [{:.2} F{:.2} b{:.4} v{:.3} br{:.3}]", goes as f32 / (0.5 * hz), bow[0] / k, bow[1] / k, bow[2] / k, (hi / all.max(1e-20)).sqrt());
                }
                println!("SLF {force} hand {extra} pitch {:.0} string {s} loud {:.1}:{line}", asks[0].pitch, asks[0].loud);
            }
        }
    }
}
