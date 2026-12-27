//! Scratch: each player of a song alone. `sheet WORLD:NUMBER..`
fn main() {
    for a in std::env::args().skip(1) {
        let (w, n) = a.split_once(':').unwrap();
        let p = compose::vau::styled("breakcore", w, n.parse().unwrap()).unwrap();
        let song = compose::vau::song("page", &p.page, compose::vau::shelf).unwrap();
        println!("PAGE {a}\n{}\nEND PAGE", p.page);
        for s in &p.score.chart.sections {
            println!(
                "PART {a} {} {} {} {}",
                s.name.replace(' ', "-"),
                s.span.from().to_f64(),
                s.span.to().to_f64(),
                p.score.chart.bpm.get()
            );
        }
        for who in &song.players {
            let mut alone = song.clone();
            (alone.music.events).retain(|e| e.part.is_none() || e.part.as_ref() == Some(&who.name));
            alone.press = (0.0, 0.0);
            let Ok((score, _)) = compose::vau::play::score(&alone) else {
                continue;
            };
            let audio = compose::pattern::measure::render(&score, 1.0).unwrap();
            let out = format!("{w}-{n}-{}.wav", who.name);
            let mut f = synth::play::wav::Writer::create_new(std::path::Path::new(&out)).unwrap();
            f.push(&audio).and_then(|()| f.finish()).unwrap();
        }
    }
}
