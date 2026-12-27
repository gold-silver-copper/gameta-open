//! Bench only (never merged): the violin of a song by herself, dry.
use compose::vau;
use dsp::cello::{Cellist, player::EXACT};
const RATE: f32 = 88_200.0;
fn main() {
    std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
        for n in [93_041u64, 93_053] {
            let text = vau::page_as("breakcore", "gaze", n).unwrap();
            let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
            EXACT.with_borrow_mut(Vec::clear);
            compose::pattern::lower::lower(&score).unwrap();
            for (k, (size, seed, asks, turns)) in EXACT.with_borrow_mut(std::mem::take).into_iter().enumerate() {
                println!("PART {n} {k} {} {} notes body {:?}", size.name, asks.len(), turns.body);
                if size.name != "violin" { continue; }
                for a in &asks { println!("ASK {n} {k} at {:.2} len {:.2} pitch {:.1} loud {:.1} slur {}", a.at, a.len, a.pitch, a.loud, a.slur); }
                let (mut p, _) = Cellist::rehearsed_turned(&size, RATE, seed, &asks, 0, &turns);
                let frames = ((p.ends() + 0.5) * f64::from(RATE)) as usize / 2;
                let mut out = Vec::with_capacity(frames * 2);
                for _ in 0..frames { let [a, b] = p.run_pair(); let x = 0.05 * (a[0] + b[0] + a[1] + b[1]); out.extend([x, x]); }
                synth::play::wav::write(std::path::Path::new(&format!("dry-{n}-{k}.wav")), &out).unwrap();
            }
        }
    }).unwrap().join().unwrap();
}
