//! Scratch: the stop before a song's last loud scene, eight seconds either side.
//!   stops GENRE:STYLE:FIRST:MOST...   the first of these songs that has one
use compose::pattern::measure;
use compose::vau::{self, music::What};

fn main() {
    for spec in std::env::args().skip(1) {
        let p: Vec<&str> = spec.split(':').collect();
        let (genre, style) = (p[0].replace('_', " "), p[1]);
        let (first, most): (u64, usize) = (p[2].parse().unwrap(), p[3].parse().unwrap());
        let own = |n: &u64| genre != "living" || vau::style(&genre, *n).as_deref() == Some(style);
        let mut found = false;
        for n in (first..).filter(own).take(most) {
            let page = vau::page_as(&genre, style, n).unwrap();
            let s = vau::song("page", &page, vau::shelf).unwrap();
            let secs = 240.0 / f64::from(s.bpm);
            let full = |e: &&vau::music::Event| matches!(&e.what, What::Section { role, .. } if &**role == "full");
            let Some(line) = s
                .music
                .events
                .iter()
                .filter(full)
                .map(|e| e.at.to_f64())
                .max_by(f64::total_cmp)
            else {
                continue;
            };
            let stop = s
                .music
                .events
                .iter()
                .filter(|e| e.what == What::Hush)
                .find(|e| {
                    (e.at.to_f64() + e.len.to_f64() - line).abs() < 1e-6
                        && (0.55..=1.0).contains(&(e.len.to_f64() * secs))
                });
            let Some(stop) = stop else { continue };
            let from = stop.at.to_f64();
            println!(
                "{genre}/{style} {n}: {} a minute, {:.2} s of stop at {:.1} s",
                s.bpm,
                (line - from) * secs,
                from * secs
            );
            let (score, _) = vau::play::score(&s).unwrap();
            let audio = measure::render(&score, 3.0).unwrap();
            let rate = compose::pattern::lower::RATE as f32;
            let at = |t: f64| (2 * (t.max(0.0) * f64::from(rate)) as usize).min(audio.len());
            let mut x = audio[at(from * secs - 8.0)..at(line * secs + 8.0)].to_vec();
            // (What is left in the stop, a tenth of a second at a time.)
            let mut t = from * secs;
            while t < line * secs - 0.01 {
                let part = &audio[at(t)..at((t + 0.1).min(line * secs))];
                let power = part.iter().map(|v| v * v).sum::<f32>() / part.len().max(1) as f32;
                print!(" {:.0}", 10.0 * (power + 1e-12).log10());
                t += 0.1;
            }
            println!(" dB");
            let by = 10f32.powf((-18.0 - dsp::measure::loudness(&x, rate)) / 20.0);
            let len = x.len() / 2;
            for (i, v) in x.iter_mut().enumerate() {
                let k = i / 2;
                let g = (k as f32 / (rate * 0.02)).min(1.0)
                    * ((len - k) as f32 / (rate * 0.8)).min(1.0);
                *v *= by * g;
            }
            let name = format!("{}-{style}-{n}", genre.replace(' ', "-"));
            let path = format!("{name}.wav");
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path)).unwrap();
            w.push(&x).and_then(|()| w.finish()).unwrap();
            found = true;
            break;
        }
        if !found {
            println!("{genre}/{style}: none of {most} from {first}");
        }
    }
}
