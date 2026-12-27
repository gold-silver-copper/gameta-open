//! Bench only (never merged): what putting a planned part back costs.
use dsp::Restore as _;
use dsp::cello::{Ask, Cellist, Size, Turns};

fn main() {
    for (notes, turned) in [(200u32, false), (1200, false), (400, true)] {
        let asks: Vec<Ask> = (0..notes).map(|k| Ask { vibrato: 1.0, ..Ask::new(0.1 + 0.4 * f64::from(k), 0.38, 50.0 + (k * 5 % 12) as f32) }).collect();
        let line = |a: f32, b: f32| (0..notes).map(|k| (0.4 * f64::from(k), if k % 2 == 0 { a } else { b })).collect::<Vec<_>>();
        let turns = if turned { Turns { force: line(0.7, 1.5), place: line(-0.5, 0.5), ..Turns::default() } } else { Turns::default() };
        let (made, _) = Cellist::rehearsed_turned(&Size::CELLO, 96_000.0, 1, &asks, 0, &turns);
        let mut player = made.clone();
        (0..10_000).for_each(|_| _ = player.run_pair());
        let mut took: Vec<f64> = (0..200)
            .map(|_| {
                let from = std::time::Instant::now();
                std::hint::black_box(&mut player).restore(&made);
                from.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        took.sort_by(f64::total_cmp);
        println!("SEEK notes {notes} turned {turned}: {:.1} us, worst {:.1} (a block of 256 is 5333)", took[100], took[199]);
    }
}
