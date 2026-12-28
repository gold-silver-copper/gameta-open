//! Scratch: where two builds differ: `songwhere GENRE FROM TO ...`. Every 50 ms its power and four
//! random sums of it (the difference of two builds' sums is the sum of their difference), and
//! when a turned word jumps.
use compose::pattern::{measure, time::Q};
const BLOCK: usize = 4800;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let all: Vec<(String, u64)> = a.chunks(3).flat_map(|c| (c[1].parse::<u64>().unwrap()..c[2].parse().unwrap()).map(move |n| (c[0].replace('_', " "), n))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| while let Some((g, n)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let p = compose::vau::piece(g, *n).unwrap();
                let id = format!("{}-{n}", g.replace(' ', "-"));
                let bpm = p.score.chart.bpm.get();
                let mut out = format!("SH {id} bpm {bpm} end {}\n", p.score.chart.end.to_f64());
                for (k, (name, _)) in p.score.parts().iter().enumerate() {
                    for t in p.score.turned(k) {
                        let (mut at, mut was) = (Q::ZERO, None);
                        while at.to_f64() < p.score.chart.end.to_f64() {
                            let now = t.at(at);
                            if let (Some(a), Some(b)) = (was, now) {
                                if (f32::abs(a - b) > 1e-3 && ["wub", "low808", "growl", "rasp"].contains(name)) || (t.word == "voice" && a != b) {
                                    out += &format!("SJ {id} {name} {} {:.4} {a}>{b}\n", t.word, at.to_f64() * 240.0 / bpm);
                                }
                            }
                            was = now.or(was);
                            at = at.plus(Q::ratio::<1, 64>()).unwrap();
                        }
                        out += &format!("SW {id} {name} {}\n", t.word);
                    }
                }
                let x = measure::render(&p.score, 1.0).unwrap();
                let mut r = 0x9e37_79b9_7f4a_7c15u64;
                for (sec, c) in x.chunks(BLOCK * 20).enumerate() {
                    out += &format!("SP {id} {sec}");
                    for b in c.chunks(BLOCK) {
                        let mut v = [0.0f64; 5];
                        for s in b {
                            r ^= r << 13; r ^= r >> 7; r ^= r << 17;
                            let s = f64::from(*s);
                            v[0] += s * s;
                            for k in 0..4 { v[k + 1] += if r >> (20 + k) & 1 == 1 { s } else { -s }; }
                        }
                        for v in v { out += &format!(" {:016x}", v.to_bits()); }
                    }
                    out += "\n";
                }
                print!("{out}");
            });
        }
    });
}
