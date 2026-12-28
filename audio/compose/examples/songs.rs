//! Bench only (never merged): the law's page under seven weights: how often the string
//! lets go, what the bow does, and how bright it is.
use compose::vau;
use dsp::cello::{Cellist, Size, Wood, player::EXACT, size::TRY};
const OLD_BOX: Wood = Wood {
            signature: [
                (98.0, 18.0, 0.35, 1.4),
                (138.0, 30.0, 0.12, 0.3),
                (172.0, 22.0, 1.5, 1.6),
                (192.0, 22.0, 2.4, 1.8),
                (224.0, 35.0, 0.8, 1.0),
                (263.0, 35.0, 1.1, 1.2),
                (298.0, 32.0, 0.8, 0.9),
                (335.0, 32.0, 1.0, 1.0),
            ],
            from: 360.0,
            apart: 17.0,
            to: 14_000.0,
            many: 2000.0,
            ready: 0.7,
            plates: 0.6,
            bridge: 2300.0,
            hill: 1.4,
            solid: 0.8,
            bounce: 20_000.0,
            sharp: (36.0, 24.0),
            large: 400.0,
            lobed: 500.0,
        };
fn main() {
    let grown = "0.5 0.5 0.5 0.5 2 2 2 2";
    for (what, set, box_) in [("new", [1.0f32, 1.0, 1.0], false), ("no-node", [0.0, 1.0, 1.0], false), ("old-speed", [1.0, 0.75, 1.0], false), ("no-arm", [1.0, 1.0, 0.0], false), ("old-box", [1.0, 1.0, 1.0], true)] {
    for (t, v) in TRY.iter().zip(set) { t.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed); }
    for force in ["0.4", "0.5", "0.7", "1", "1.4", "2", "2.2", grown] {
        let text = format!("(song t (bpm 120) (key d minor) (players (it cello)) (section 2 full (it (shaped bow-force (shape {force}) (tune (1 8))))))");
        EXACT.with_borrow_mut(Vec::clear);
        let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
        compose::pattern::lower::lower(&score).unwrap();
        for (size, seed0, asks, turns) in EXACT.with_borrow_mut(std::mem::take).into_iter().take(1) {
            let size = if box_ { Size { body: OLD_BOX, ..size } } else { size };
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
                println!("SLF {what} {force} hand {extra} pitch {:.0} string {s} loud {:.1}:{line}", asks[0].pitch, asks[0].loud);
            }
        }
    }
    }
}
