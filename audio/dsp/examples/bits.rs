//! Bench only (never merged): checksums of what every size plays, a sample and
//! two at a time, to hold one commit against another to the bit.
use dsp::cello::{Ask, Cellist, Size, Turns};
fn main() {
    for size in [Size::VIOLIN, Size::VIOLA, Size::CELLO, Size::BASS, Size::LOW] {
        let rate = 44_100.0 * size.over as f32;
        for seed in 1..5u32 {
            let mut at = 0.1;
            let asks: Vec<Ask> = (0..14u32).map(|k| {
                let len = [0.12, 0.5, 1.7, 5.0, 0.3, 0.9][((k + seed) % 6) as usize];
                let a = Ask { vibrato: 0.3 * (k % 5) as f32, loud: -(((k * 5 + seed) % 11) as f32), slur: k % 3 == 1, slide: if k % 6 == 1 { 0.2 } else { 0.0 }, ..Ask::new(at, len, size.midi((k % 4) as usize) + ((k * 7 + seed) % 10) as f32) };
                at += len + if k % 4 == 3 { 0.4 } else { 0.0 };
                a
            }).collect();
            let turns = if seed % 2 == 0 { Turns::default() } else { Turns { force: vec![(0.0, 1.0), (4.0, 1.7), (9.0, 0.7)], place: vec![(0.0, 0.0), (6.0, -0.5)], mute: vec![(3.0, 0.0), (5.0, 1.0)], age: vec![(0.0, 0.0), (8.0, 0.8)], rock: vec![(0.0, 1.0), (7.0, 1.4)], unsteady: vec![(0.0, 1.0), (5.0, 3.0)], vibrato: vec![(0.0, 1.0), (6.0, 3.0)], ..Turns::default() } };
            let (made, _) = Cellist::rehearsed_turned(&size, rate, seed, &asks, 0, &turns);
            let n = ((at + 1.0) * f64::from(rate)) as usize / 2;
            for from in [0.0, 5.3] {
                let sum = |pairs: bool| {
                    let mut p = made.clone();
                    p.take_up(from);
                    let (mut h, mut loud) = (0xcbf2_9ce4_8422_2325u64, 0.0f32);
                    for _ in 0..n {
                        let x = if pairs { p.run_pair() } else { [p.run(), p.run()] };
                        for v in x.into_iter().flatten() { h = (h ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3); loud = loud.max(v.abs()); }
                    }
                    format!("{h:016x} loudest {loud:.5}")
                };
                println!("BITS {} {seed} from {from}: ones {} pairs {}", size.name, sum(false), sum(true));
            }
        }
    }
}
