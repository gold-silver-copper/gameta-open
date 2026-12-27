//! Bench only (never merged): the notes two laws of the bow ask, on any commit.
use dsp::cello::{Ask, Cellist, Size, Turns};
const R: f32 = 88_200.0;
type Stray = (usize, f32, f32, f32, f32, bool);
fn goes(slid: &[bool], period: f32) -> f32 {
    let (mut n, mut was, mut since) = (0u32, false, 1e9f32);
    for s in slid { if *s && !was && since > 0.05 * period { n += 1; } since = if *s { 0.0 } else { since + 1.0 }; was = *s; }
    n as f32 * period / slid.len() as f32
}
fn main() {
    let all: Vec<(Size, Vec<Stray>)> = vec![
        (Size::VIOLIN, vec![(1, 3.0, -5.0, -0.6, 0.7, false), (3, 3.0, 0.0, -0.6, 1.4, false), (3, 3.0, -5.0, 0.0, 1.0, false), (3, 9.0, 0.0, -0.6, 1.8, true), (3, 9.0, 0.0, 0.0, 1.8, true), (3, 9.0, 0.0, 0.5, 1.8, true), (2, 5.0, 0.0, -0.6, 1.8, true), (2, 5.0, 0.0, 0.0, 1.8, true), (2, 5.0, 0.0, 0.5, 1.8, true), (1, 3.0, 0.0, 0.0, 1.8, true), (1, 3.0, 0.0, 0.5, 1.8, true), (3, 3.0, 0.0, -0.6, 1.8, true)]),
        (Size::VIOLA, vec![(1, 3.0, 0.0, -0.6, 0.7, true), (1, 3.0, 0.0, -0.6, 1.0, true), (2, 5.0, -5.0, -0.6, 0.7, true), (2, 5.0, -5.0, -0.6, 0.7, false), (2, 5.0, -5.0, -0.6, 1.0, false), (1, 3.0, 0.0, -0.6, 0.7, false), (3, 9.0, 0.0, -0.6, 1.8, true), (3, 9.0, 0.0, 0.0, 1.8, true), (3, 9.0, 0.0, 0.5, 1.8, true), (1, 3.0, 0.0, -0.6, 1.4, false), (2, 5.0, 0.0, -0.6, 1.8, true), (2, 5.0, 0.0, 0.0, 1.8, true)]),
        (Size::CELLO, vec![(3, 3.0, -5.0, -0.6, 0.7, false), (1, 3.0, 0.0, -0.6, 1.4, true), (1, 3.0, 0.0, -0.6, 1.4, false), (1, 3.0, -5.0, -0.6, 1.8, false), (3, 9.0, -5.0, -0.6, 1.8, false), (1, 3.0, 0.0, -0.6, 1.8, true), (3, 3.0, -5.0, 0.0, 0.7, false), (1, 3.0, 0.0, 0.0, 1.8, true), (3, 9.0, 0.0, -0.6, 1.8, true), (3, 9.0, 0.0, 0.0, 1.8, true), (3, 9.0, 0.0, 0.5, 1.8, true), (3, 3.0, 0.0, -0.6, 1.8, true)]),
        (Size::BASS, vec![(2, 5.0, -5.0, 0.5, 0.7, false), (1, 3.0, -5.0, -0.6, 1.8, true), (1, 3.0, -5.0, -0.6, 1.8, false), (1, 3.0, -5.0, -0.6, 1.4, false), (1, 3.0, 0.0, -0.6, 1.0, false), (2, 5.0, -5.0, -0.6, 1.0, false), (1, 3.0, -5.0, -0.6, 1.0, true), (1, 3.0, -5.0, -0.6, 1.0, false), (2, 5.0, -5.0, 0.0, 0.7, false), (2, 5.0, 0.0, -0.6, 1.8, true), (2, 5.0, 0.0, 0.0, 1.8, true), (2, 5.0, 0.0, 0.5, 1.8, true)])];
    for (size, strays) in all {
        for (string, up, loud, place, force, slid) in strays {
            let note = size.midi(string) + up; let hz = dsp::hz(note);
            let one = |at: f64, len: f64, pitch: f32| Ask { loud, vibrato: 0.46, string: Some(string as u8), ..Ask::new(at, len, pitch) };
            let slide = if slid { 0.3 } else { 0.0 };
            let asks = [one(0.1, 1.0, note + 2.0), Ask { slur: slid, slide, ..one(1.1, 1.9, note) }];
            let turns = Turns { force: vec![(0.0, force)], place: vec![(0.0, place)], ..Turns::default() };
            let mut said = Vec::new();
            for seed in 7..13 {
                let (mut p, _) = Cellist::rehearsed_turned(&size, R, seed, &asks, 0, &turns);
                let mut s = Vec::new();
                for k in 0..(2.9 * R / 2.0) as usize { p.run_pair(); if 2.0 * k as f32 >= 1.5 * R { s.push(p.cello().felt(string).1 != 0.0); } }
                let period = 0.5 * R / hz;
                let g: Vec<f32> = s.chunks_exact((8.0 * period) as usize).map(|c| goes(c, period)).collect();
                said.push(g.iter().filter(|g| !(0.7..=1.4).contains(*g)).count() as f32 / g.len() as f32);
            }
            println!("STRAY {} s{string}+{up} loud {loud} place {place} force {force} slid {slid}: {}", size.name, said.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "));
        }
        // Nine notes of one line, every third the middle one: how loud each is and the bow's pace.
        for lens in [[2.7f64, 7.2, 2.7], [1.0, 4.0, 1.0], [0.5, 3.0, 0.5], [2.0, 2.0, 2.0], [4.0, 4.0, 4.0]] {
            for seed in 1..4 {
                let mut at = 0.2; let mut spans = Vec::new();
                let asks: Vec<Ask> = (0..9).map(|k| { let len = lens[k % 3]; spans.push((at, len)); at += len; Ask { loud: -3.0, vibrato: 0.3, string: Some(2), ..Ask::new(at - len, len, size.midi(2) + 2.0) } }).collect();
                let (mut p, _) = Cellist::rehearsed_turned(&size, R, seed, &asks, 0, &Turns::default());
                let (mut e, mut v, mut n) = ([0.0f64; 9], [0.0f32; 9], [0u32; 9]);
                let mut i = 0;
                for k in 0..((at + 0.05) * f64::from(R) / 2.0) as usize {
                    let t = 2.0 * k as f64 / f64::from(R);
                    while i + 1 < 9 && t >= spans[i + 1].0 { i += 1; }
                    let h = p.run_pair();
                    if t > spans[i].0 + 0.2 * spans[i].1 && t < spans[i].0 + 0.9 * spans[i].1 { for x in h.into_iter().flatten() { e[i] += f64::from(x * x); } v[i] += p.bow().speed.abs(); n[i] += 1; }
                }
                let l: Vec<f64> = (0..9).map(|i| 10.0 * (e[i] / f64::from(n[i])).log10()).collect();
                let m = l.iter().sum::<f64>() / 9.0;
                println!("PACE {} {lens:?} dB {} | pace {}", size.name, l.iter().map(|x| format!("{:+.1}", x - m)).collect::<Vec<_>>().join(" "), (0..9).map(|i| format!("{:.2}", v[i] / n[i] as f32)).collect::<Vec<_>>().join(" "));
            }
        }
    }
}
