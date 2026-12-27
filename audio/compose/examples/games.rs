//! Bench only (never merged): a game's own music, as a player of it hears it.
use compose::door::{BAROQUE, Band, DUNGEON_SYNTH, Music, Out, Param};

fn main() {
    let side = std::env::args().nth(1).unwrap_or_default();
    for genre in [&BAROQUE, &DUNGEON_SYNTH] {
        let out = Out::manual();
        let mut music = Music::start(&out, &Band::of(genre), 3);
        music.settle();
        music.set(Param::Intensity, 1.0);
        music.settle();
        let mut heard = Vec::new();
        for k in 0..60 * 75 {
            music.frame(1.0 / 60.0);
            heard.extend(music.advance(1.0 / 60.0));
            if k % 60 == 0 {
                music.settle();
            }
        }
        let name = format!("{side}-{}.wav", genre.name.replace(' ', "-"));
        println!("{name}: {} s", heard.len() / 2 / synth::play::SR as usize);
        synth::play::wav::write(std::path::Path::new(&name), &heard).unwrap();
    }
}
