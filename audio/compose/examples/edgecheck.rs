use compose::{
    pattern::{lower::RATE, measure},
    vau,
};
fn main() {
    let p = vau::piece("witch house", 15).unwrap();
    let rate = RATE as f64;
    let end = p.score.chart.end.to_f64();
    let bpm = p.score.chart.bpm.get();
    let style = vau::style("witch house", 15);
    let audio = measure::render(&p.score, 6.0).unwrap();
    let sample = |s: f64| 2 * ((end * 240.0 / bpm + s) * rate).round() as usize;
    let db = |x: &[f32]| {
        10.0 * (x.iter().map(|a| f64::from(*a).powi(2)).sum::<f64>() / x.len() as f64)
            .max(1e-15)
            .log10()
    };
    println!("EDGE {style:?} {end} {bpm} {RATE} {}", audio.len());
    for sec in [0., 0.5, 1., 1.5, 2., 2.5, 3., 3.5, 4., 4.5, 5., 5.5] {
        let pos = sample(sec);
        let next = sample(sec + 0.5);
        let last = &audio[pos - 2..pos];
        println!(
            "EDGE {sec} next500={:.3} prev20={:.3} last={last:?}",
            db(&audio[pos..next]),
            db(&audio[sample(sec - 0.02)..pos])
        );
    }
}
