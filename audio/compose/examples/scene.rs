//! Bench only (never merged): how one bowed player stands in whole songs,
//! bar by bar: it alone (the song less the song without it) and the rest.
use compose::pattern::measure;
use compose::vau;

fn power(x: &[f32]) -> (f64, f64) {
    let (mut all, mut edge) = (0.0, 0.0);
    let mono: Vec<f32> = x.as_chunks::<2>().0.iter().map(|c| 0.5 * (c[0] + c[1])).collect();
    let hz = f64::from(compose::pattern::lower::RATE as f32) / 4096.0;
    dsp::measure::spectra(&mono, 4096, 2048, |bins| {
        for (k, &p) in bins.iter().enumerate().skip(1) {
            let f = k as f64 * hz;
            all += f64::from(p);
            if (2000.0..6000.0).contains(&f) {
                edge += f64::from(p);
            }
        }
    });
    (10.0 * (all + 1e-20).log10(), 10.0 * (edge + 1e-20).log10())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (tag, who) = (args[0].clone(), args[1].clone());
    std::thread::scope(|scope| {
        for ask in &args[2..] {
            let (tag, who) = (tag.clone(), who.clone());
            scope.spawn(move || {
                let (text, dir) = if let Some((genre, n)) = ask.split_once('#') {
                    (vau::page(&genre.replace('-', " "), n.parse().unwrap()).unwrap(), None)
                } else {
                    let p = std::path::PathBuf::from("../audio/compose/songs").join(ask);
                    (std::fs::read_to_string(&p).unwrap(), p.parent().map(|d| d.to_path_buf()))
                };
                let words: Vec<&str> = text.split_whitespace().collect();
                let named: Vec<String> = words
                    .windows(2)
                    .filter(|w| w[0].starts_with('(') && w[1].trim_end_matches(')') == who)
                    .map(|w| w[0].trim_start_matches('(').to_string())
                    .collect();
                let books = move |f: &str| {
                    dir.iter()
                        .flat_map(|d| [d.join(format!("{f}.vau")), d.join(format!("../{f}.vau"))])
                        .find_map(|p| std::fs::read_to_string(p).ok())
                        .or_else(|| vau::shelf(f))
                };
                let (score, _) = vau::score("song", &text, books).unwrap();
                let parts: Vec<&str> = score.parts().iter().map(|p| p.0).collect();
                let Some(name) = parts.iter().copied().find(|p| named.iter().any(|n| n == p)) else {
                    println!("{ask}: no {who} among {parts:?}, page names {named:?}");
                    return;
                };
                let less = score.silenced(name).unwrap();
                let full = measure::render(&score, 2.0).unwrap();
                let rest = measure::render(&less, 2.0).unwrap();
                let own: Vec<f32> = full.iter().zip(&rest).map(|(a, b)| a - b).collect();
                let (rate, bpm) = (compose::pattern::lower::RATE as f32, score.chart.bpm.get());
                let mut out = format!("SONG {ask} player {name} bpm {bpm}\n");
                let bars = (full.len() as f64 / 2.0 / f64::from(rate) * bpm / 240.0) as usize;
                for k in 0..bars {
                    let at = |b: usize| 2 * measure::frame(b as f64, bpm, rate);
                    let span = at(k)..at(k + 1).min(full.len());
                    let (o, r) = (power(&own[span.clone()]), power(&rest[span]));
                    out += &format!("BAR {ask} {k} {:.1} {:.1} {:.1} {:.1}\n", o.0, o.1, r.0, r.1);
                }
                print!("{out}");
                let file = ask.replace(['/', '#'], "-");
                synth::play::wav::write(std::path::Path::new(&format!("{tag}-{file}.wav")), &full).unwrap();
                synth::play::wav::write(std::path::Path::new(&format!("{tag}-{file}-rest.wav")), &rest).unwrap();
                synth::play::wav::write(std::path::Path::new(&format!("{tag}-{file}-own.wav")), &own).unwrap();
            });
        }
    });
}
