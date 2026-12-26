use compose::{
    pattern::{lower::RATE, measure},
    vau,
};
fn main() {
    for (style, n) in [("crypt", 93041), ("procession", 93043)] {
        let p = vau::styled("dungeon synth", style, n).unwrap();
        let score = &p.score;
        let bpm = score.chart.bpm.get();
        let end = score.chart.end.to_f64();
        let rate = RATE as f32;
        let full = measure::render(score, 4.).unwrap();
        println!("FULL {style} {n} {end} {bpm}");
        let db = |x: &[f32]| {
            10. * (x.iter().map(|a| f64::from(*a).powi(2)).sum::<f64>() / x.len() as f64)
                .max(1e-15)
                .log10()
        };
        let from = 2 * measure::frame(end, bpm, rate);
        for (i, x) in full[from - RATE as usize * 2..]
            .chunks(RATE as usize)
            .enumerate()
        {
            println!("TAIL {i} {:.2}", db(x));
        }
        for (name, _) in score.parts() {
            if !matches!(*name, "lead" | "second" | "organ" | "monks") {
                continue;
            }
            let mut delta = measure::render(&score.silenced(name).unwrap(), 4.).unwrap();
            for (x, y) in delta.iter_mut().zip(&full) {
                *x -= *y;
            }
            for s in &score.chart.sections {
                let a = s.span.from().to_f64();
                let b = s.span.to().to_f64();
                let first = 2 * measure::frame(a, bpm, rate);
                let last = 2 * measure::frame(b, bpm, rate);
                let f = db(&full[first..last]);
                let m = db(&delta[first..last]);
                println!(
                    "MIX {style} {n} {name} {a} {b} {:.2} {:.2} {:.2}",
                    f,
                    m,
                    m - f
                );
            }
        }
    }
}
