//! Scratch: songs whole. `sheet WORLD:NUMBER..`
fn main() {
    for a in std::env::args().skip(1) {
        let (w, n) = a.split_once(':').unwrap();
        let p = compose::vau::styled("breakcore", w, n.parse().unwrap()).unwrap();
        let audio = compose::pattern::measure::render(&p.score, 5.0).unwrap();
        let mut f =
            synth::play::wav::Writer::create_new(std::path::Path::new(&format!("{w}-{n}.wav")))
                .unwrap();
        f.push(&audio).and_then(|()| f.finish()).unwrap();
        println!("WHOLE {a} {}", audio.len() / 88_200);
    }
}
