//! Scratch: songs of a trap style through the engine, and what they measure.
use compose::pattern::lower::RATE;
use compose::pattern::measure;
use compose::vau;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    for w in a.chunks(3) {
        let (style, first, count): (&str, u64, u64) = (&w[0], w[1].parse().unwrap(), w[2].parse().unwrap());
        for n in first..first + count {
            let p = vau::styled("trap", style, n).unwrap();
            let (score, said) = vau::score("page", &p.page, vau::shelf).unwrap();
            let audio = measure::render(&score, 2.0).unwrap();
            let rate = RATE as f32;
            let bad = audio.iter().filter(|x| !x.is_finite()).count();
            let mono: Vec<f32> = audio.chunks(2).map(|f| 0.5 * f.iter().sum::<f32>()).collect();
            let band = |lo: f32, hi: f32| -> f64 {
                use dsp::Part as _;
                let (mut h1, mut h2) = (dsp::Biquad::highpass(rate, lo, 0.707), dsp::Biquad::highpass(rate, lo, 0.707));
                let (mut l1, mut l2) = (dsp::Biquad::lowpass(rate, hi, 0.707), dsp::Biquad::lowpass(rate, hi, 0.707));
                let e: f64 = mono.iter().map(|x| f64::from(l2.run(l1.run(h2.run(h1.run(*x))))).powi(2)).sum();
                10.0 * (e / mono.len() as f64).max(1e-12).log10()
            };
            // The longest hush inside it.
            let step = RATE as usize / 10;
            let db: Vec<f64> = mono.chunks(step).map(|c| 10.0 * (c.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / c.len() as f64).max(1e-12).log10()).collect();
            let (mut run, mut most) = (0, 0);
            for x in &db[..db.len().saturating_sub(40)] { run = if *x < -60.0 { run + 1 } else { 0 }; most = most.max(run); }
            println!("RENDER {style} {n} {}: {:.1} s, {:.1} LUFS, true peak {:.2} dBTP, {bad} bad samples, longest hush {:.1} s; dB 20-60 {:.1}, 60-120 {:.1}, 120-400 {:.1}, 400-2k {:.1}, 2-6k {:.1}, 6-16k {:.1}; said {said:?}",
                p.name, audio.len() as f64 / 2.0 / f64::from(RATE), dsp::measure::loudness(&audio, rate), dsp::measure::true_peak(&audio).max(1e-9).log10() * 20.0, most as f64 / 10.0,
                band(20.0, 60.0), band(60.0, 120.0), band(120.0, 400.0), band(400.0, 2000.0), band(2000.0, 6000.0), band(6000.0, 16000.0));
        }
    }
}
