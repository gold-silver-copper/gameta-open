//! Scratch: whole songs, equally loud, and their pages.
//!   whole GENRE:STYLE:N...
use compose::{pattern::measure, vau};

fn main() {
    for spec in std::env::args().skip(1) {
        let p: Vec<&str> = spec.split(':').collect();
        let (genre, style, mut n) = (p[0].replace('_', " "), p[1], p[2].parse().unwrap());
        // (A living song has the style its number draws: the next one of that style.)
        while genre == "living" && vau::style(&genre, n).as_deref() != Some(style) {
            n += 1;
        }
        let page = vau::page_as(&genre, style, n).unwrap();
        let s = vau::song("page", &page, vau::shelf).unwrap();
        let (score, _) = vau::play::score(&s).unwrap();
        let mut x = measure::render(&score, 3.0).unwrap();
        let rate = compose::pattern::lower::RATE as f32;
        let by = 10f32.powf((-18.0 - dsp::measure::loudness(&x, rate)) / 20.0);
        x.iter_mut().for_each(|v| *v *= by);
        let secs = 240.0 / f64::from(s.bpm);
        println!(
            "{genre}/{style} {n}: {} a minute, {:.0} s",
            s.bpm,
            x.len() as f32 / 2.0 / rate
        );
        for e in &s.music.events {
            if let vau::music::What::Section { role, .. } = &e.what {
                println!("  {role} at {:.1} s", e.at.to_f64() * secs);
            }
        }
        let name = format!("{}-{style}-{n}", genre.replace(' ', "-"));
        std::fs::write(format!("{name}.vau"), &page).unwrap();
        let path = format!("{name}.wav");
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path)).unwrap();
        w.push(&x).and_then(|()| w.finish()).unwrap();
    }
}
