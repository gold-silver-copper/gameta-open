//! Bench only (never merged): a song's bowed parts by themselves, dry, and
//! what the bow does.
use dsp::cello::{Cellist, player::HEARD};

fn main() {
    let tag = std::env::args().nth(1).unwrap_or_default();
    for n in [3u64, 36] {
        let name = format!("s{n}");
        let label = name.clone();
        std::thread::Builder::new()
            .name(label)
            .stack_size(64 << 20)
            .spawn(move || {
                let text = compose::vau::page("black metal", n).unwrap();
                compose::vau::score("song", &text, compose::vau::shelf).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
        let mut last = std::collections::BTreeMap::new();
        for (l, who, seed, size, asks) in HEARD.lock().unwrap().drain(..) {
            if l == name && !asks.is_empty() {
                last.insert(who, (seed, size, asks));
            }
        }
        for (who, (seed, size, asks)) in last {
            let mut p = Cellist::of(size, 88_200.0, seed, &asks);
            for (a, l) in asks.iter().zip(p.lies()) {
                println!("ASK {tag} {n} {who} at {:.2} len {:.2} pitch {:.0} slur {} loud {:.1} string {} finger {}", a.at, a.len, a.pitch, a.slur, a.loud, l.string, l.finger);
            }
            let frames = ((p.ends() + 0.5) * 88_200.0) as usize / 2;
            let mut out = Vec::with_capacity(frames * 2);
            for k in 0..frames {
                let [a, b] = p.run_pair();
                let x = 0.05 * (a[0] + b[0]);
                out.extend([x, x]);
                if k % 2205 == 0 {
                    let b = p.bow();
                    println!("BOW {tag} {n} {who} {:.2} {:.4} {:.3} {:.4}", k as f32 / 44_100.0, b.speed, b.force, b.place);
                }
            }
            synth::play::wav::write(std::path::Path::new(&format!("{tag}-{n}-{who}.wav")), &out).unwrap();
        }
    }
}
