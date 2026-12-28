//! Scratch: a print of every song written by hand, and of each word turned in it.
use std::hash::{DefaultHasher, Hash, Hasher};
fn print(x: &str) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}
fn main() {
    let songs = [
        (
            "debt-collector",
            include_str!("../songs/hand/debt-collector.vau"),
        ),
        (
            "event-horizon",
            include_str!("../songs/hand/event-horizon.vau"),
        ),
        (
            "glass-apartment",
            include_str!("../songs/hand/glass-apartment.vau"),
        ),
        (
            "glass-engine",
            include_str!("../songs/hand/glass-engine.vau"),
        ),
        ("iron-tide", include_str!("../songs/hand/iron-tide.vau")),
        (
            "kept-stumble",
            include_str!("../songs/hand/kept-stumble.vau"),
        ),
        ("lamp-river", include_str!("../songs/hand/lamp-river.vau")),
        (
            "nine-winters",
            include_str!("../songs/hand/nine-winters.vau"),
        ),
        ("paper-lungs", include_str!("../songs/hand/paper-lungs.vau")),
        ("razor-psalm", include_str!("../songs/hand/razor-psalm.vau")),
        (
            "the-toll-road",
            include_str!("../songs/hand/the-toll-road.vau"),
        ),
        ("torn-open", include_str!("../songs/hand/torn-open.vau")),
    ];
    for (name, page) in songs {
        let song = compose::vau::song(name, page, compose::vau::shelf)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let (score, _) = compose::vau::play::score(&song).unwrap();
        println!("HAND {name} all {:016x}", print(&format!("{score:?}")));
        println!(
            "HAND {name} chart {:016x}",
            print(&format!("{:?}", score.chart))
        );
        for (k, (part, what)) in score.parts().iter().enumerate() {
            println!(
                "HAND {name} {part} notes {:016x}",
                print(&format!("{what:?}"))
            );
            for t in score.turned(k) {
                println!(
                    "HAND {name} {part} {} {:016x}",
                    t.word,
                    print(&format!("{t:?}"))
                );
            }
        }
    }
}
