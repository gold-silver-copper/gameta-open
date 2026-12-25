use compose::{
    pattern::{lower::RATE, measure::render},
    vau,
};
use dsp::measure::{band_power, loudness};
fn main() {
    let rate = RATE as f32;
    for n in [61007, 61012, 61000, 61008, 61002, 61005] {
        let song = vau::piece("dubstep", n).unwrap();
        let style = vau::style("dubstep", n).unwrap();
        let audio = render(&song.score, 5.).unwrap();
        let (m, s): (Vec<_>, Vec<_>) = audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[l, r]| ((l + r) * 0.5, (l - r) * 0.5))
            .unzip();
        let high = |x: &[f32]| band_power(x, rate, 2048, 512, &[(5000., rate / 2.)])[0];
        let power = |x: &[f32]| x.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
        println!(
            "ride {style} {n} high {:.4} side {:.4} LUFS {:.4}",
            10. * (high(&m) + high(&s)).log10(),
            10. * (power(&s) / power(&m)).log10(),
            loudness(&audio, rate)
        );
    }
}
