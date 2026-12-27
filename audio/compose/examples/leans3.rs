//! Scratch: a cello's long note, held; leaned on twice; and as three bows.
use compose::pattern::measure;
fn main() {
    let side = std::env::args().nth(1).unwrap_or_default();
    for ease in [0.8f32, 0.9, 1.0] {
        dsp::cello::player::EASE.store(ease.to_bits(), std::sync::atomic::Ordering::SeqCst);
    for (name, steps) in [
        ("held", "x---------------|----------------"),
        ("leaned", "x-----------~---|--------~-------"),
            ] {
        let page = format!(
            "(song leans (bpm 66) (key d minor) (hall 2.4 1) (players (lead cello (level 4) (room -10)))
             (section 4 quiet 0.5 (lead (seq (pulse \"{steps}\" (tune (1 8))) (pulse \"{steps}\" (tune (3 8)))))))"
        );
        let (score, said) = compose::vau::score(name, &page, compose::vau::shelf).unwrap_or_else(|e| panic!("{e}"));
        println!("{name}: {said:?}");
        let audio = measure::render(&score, 3.0).unwrap_or_else(|e| panic!("{e:?}"));
        let path = format!("{side}-{name}-{ease}.wav");
        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&path)).unwrap();
        w.push(&audio).unwrap();
        w.finish().unwrap();
    }
    }
}
