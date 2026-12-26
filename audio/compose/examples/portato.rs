//! Bench only (never merged): one long note, and the same with two joined repeats.
use dsp::cello::{Ask, Cellist, Size};

fn main() {
    let rate = 88_200.0f32;
    // (As the tower's cello turns a velocity into how loud, at energy 0.5.)
    let loud = |vel: f32| 20.0 * (0.25 + 0.75 * vel).log10();
    let ask = |at: f64, len: f64, vel: f32, slur: bool| Ask {
        slur,
        loud: loud(vel),
        vibrato: 0.55,
        ..Ask::new(at, len, 50.0)
    };
    let one = vec![ask(0.2, 3.0, 0.7, false)];
    let three = vec![ask(0.2, 1.0, 0.7, false), ask(1.2, 1.0, 0.55, true), ask(2.2, 1.0, 0.6, true)];
    for seed in [1u32, 2, 4] {
        for (name, asks) in [("one", &one), ("three", &three)] {
            let mut p = Cellist::of(&Size::CELLO, rate, seed, asks);
            let string = usize::from(p.lies()[0].string);
            println!("{name} seed {seed} lies {:?}", p.lies());
            let step = (0.02 * rate) as usize;
            for k in 0..165 {
                let (mut v, mut f, mut h, mut goes, mut was) = (0.0, 0.0, 0.0f32, 0, false);
                for _ in 0..step {
                    let x = p.run()[0];
                    let b = p.bow();
                    let slides = p.cello().felt(string).1 != 0.0;
                    goes += usize::from(slides && !was);
                    was = slides;
                    v += b.speed;
                    f += b.force;
                    h += x * x;
                }
                let n = step as f32;
                println!(
                    "P {name} {seed} {:.2} speed {:.3} force {:.3} level {:.1} goes {goes}",
                    k as f32 * 0.02, v / n, f / n, 10.0 * (h / n + 1e-12).log10()
                );
            }
        }
    }
}
