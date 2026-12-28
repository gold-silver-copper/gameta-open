use compose::vau;
use std::hash::{DefaultHasher, Hasher};
fn main() {
    for seed in [40, 76] {
        println!("SEED {seed}");
        let page = vau::page("black metal", seed).unwrap();
        let mut h = DefaultHasher::new();
        h.write(page.as_bytes());
        let song = vau::song("page", &page, vau::shelf).unwrap();
        let upper = song.players.iter().find(|p| &*p.name == "upper").unwrap();
        println!(
            "UPPER {seed} {:016x} {:?} {:?}",
            h.finish(),
            upper.sound,
            upper.instrument
        );
    }
}
