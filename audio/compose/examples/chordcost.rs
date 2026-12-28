//! Bench only (never merged): a held chord on one cello, against one to every note.
use compose::{pattern::{score::Part, tower::cello::PerformedCello}, vau};
use dsp::cello::{Ask, Section, Size, Turns, player::STATE};
fn main() {
    std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
        for (genre, n_song, size, from) in [("thall", 84u64, Size::CELLO, 148.0f64), ("thall", 4, Size::CELLO, 110.0), ("thall", 84, Size::CELLO, 33.0), ("thall", 3, Size::VIOLA, 91.0), ("dubstep", 4, Size::LOW, 60.0), ("dungeon synth", 7, Size::LOW, 60.0)] {
            let text = vau::page(genre, n_song).unwrap();
            let (score, _) = vau::score("song", &text, vau::shelf).unwrap();
            for (name, part) in score.parts() {
                let Part::Voiced { .. } = part else { continue };
                let Some(p) = part.voice::<PerformedCello>() else { continue };
                let lines: Vec<Vec<Ask>> = p.lines().to_vec();
                if lines.len() < 2 { println!("CHORD {genre} {n_song} from {from} {name}: one line"); continue; }
                let rate = 44_100.0 * size.over as f32;
                let turns = Turns::default();
                let live = |a: f64, b: f64| lines.iter().map(|l| l.iter().map(|x| ((x.at + x.len).min(b) - x.at.max(a)).max(0.0)).sum::<f64>()).collect::<Vec<_>>();
                println!("CHORD {genre} {n_song} from {from}: seconds bowed of ten, by line {:.1?}", live(from, from + 10.0));
                let mut all = Section::planned(&size, rate, 1, &lines, &turns);
                all.take_up(from);
                let mut chords: std::collections::BTreeMap<String, u32> = Default::default();
                let (mut open, mut fingered, mut bowed, mut one, mut n, mut most) = (0u64, 0u64, 0u64, 0u64, 0u64, 0usize);
                for k in 0..(10.0 * rate) as usize / 2 {
                    STATE.with_borrow_mut(Vec::clear);
                    all.run_pair();
                    if k % 44 != 0 { continue; }
                    STATE.with_borrow(|now| {
                        n += 1;
                        for s in now { for x in s { match x { 0 => open += 1, 1 => fingered += 1, 2 => bowed += 1, _ => {} } } }
                        let share = (0..4).filter(|s| now.iter().any(|c| c[*s] == 0)).count();
                        one += share as u64; most = most.max(share);
                        *chords.entry(now.iter().map(|c| c.iter().map(|x| ['.', 'f', 'B', '-'][usize::from(*x)]).collect::<String>()).collect::<Vec<_>>().join(" ")).or_default() += 1;
                    });
                }
                let by = |x: u64| x as f64 / n as f64;
                println!("COUNT {genre} {n_song} from {from} {name}: {} cellos; strings at a time: bowed {:.2}, fingered and idle {:.2}, open and idle {:.2}, which are {:.2} different ones: {:.2} fewer", lines.len(), by(bowed), by(fingered), by(open), by(one), by(open) - by(one));
                let mut top: Vec<_> = chords.into_iter().collect(); top.sort_by_key(|c| std::cmp::Reverse(c.1));
                for (what, much) in top.into_iter().take(9) { println!("COUNT   {:.0} % {what}", 100.0 * f64::from(much) / n as f64); }
            }
        }
    }).unwrap().join().unwrap();
}
