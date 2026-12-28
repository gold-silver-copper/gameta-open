//! Bench only (never merged): a held chord on one cello, against one to every note.
use compose::{pattern::{score::Part, tower::cello::PerformedCello}, vau};
use dsp::cello::{Ask, Cellist, Size, Turns};
use std::{hint::black_box, time::Instant};
fn main() {
    std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
        for (genre, n, size, from) in [("thall", 84u64, Size::CELLO, 148.0f64), ("thall", 4, Size::CELLO, 110.0), ("thall", 84, Size::CELLO, 33.0)] {
            let text = vau::page(genre, n).unwrap();
            let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
            for (name, part) in score.parts() {
                let Part::Voiced { .. } = part else { continue };
                let Some(p) = part.voice::<PerformedCello>() else { continue };
                let lines: Vec<Vec<Ask>> = p.lines().to_vec();
                if lines.len() < 2 { println!("CHORD {genre} {n} from {from} {name}: one line"); continue; }
                let rate = 44_100.0 * size.over as f32;
                let turns = Turns::default();
                let live = |a: f64, b: f64| lines.iter().map(|l| l.iter().map(|x| ((x.at + x.len).min(b) - x.at.max(a)).max(0.0)).sum::<f64>()).collect::<Vec<_>>();
                println!("CHORD {genre} {n} from {from}: seconds bowed of ten, by line {:.1?}", live(from, from + 10.0));
                let start = |mut all: Vec<Cellist>| { for c in &mut all { c.take_up(from); } all };
                let t = Instant::now();
                let new = start(Cellist::shared(&size, rate, 1, &lines, &turns));
                let plan = t.elapsed().as_secs_f64() * 1e3;
                let old = start(lines.iter().map(|l| Cellist::planned(&size, rate, 1, l, size.ear, &turns)).collect());
                let pairs = (10.0 * rate) as usize / 2;
                let cost = |made: &Vec<Cellist>| (0..5).map(|_| { let mut all = made.clone(); let t = Instant::now(); for _ in 0..pairs { for c in &mut all { black_box(c.run_pair()); } } t.elapsed().as_secs_f64() / 10.0 * 1e3 }).fold(f64::INFINITY, f64::min);
                let (a, b, a2, b2) = (cost(&old), cost(&new), cost(&old), cost(&new));
                println!("CHORD {genre} {n} from {from} {name}: {} lines on {} instruments; {:.1} ms a second before, {:.1} now, {:.0} %; planned in {plan:.2} ms", lines.len(), new.len(), a.min(a2), b.min(b2), 100.0 * b.min(b2) / a.min(a2));
            }
        }
    }).unwrap().join().unwrap();
}
