//! Bench only (never merged): restarted notes in the bowed parts of real songs.
fn main() {
    let songs = [
        ("baroque", 2), ("baroque", 5), ("baroque", 7), ("baroque", 8), ("thall", 3), ("thall", 5),
        ("thall", 12), ("black metal", 8), ("dungeon synth", 8), ("dungeon synth", 16),
        ("breakcore", 9), ("breakcore", 16), ("dubstep", 3), ("dubstep", 6), ("trap", 10), ("living", 3),
    ];
    std::thread::scope(|s| {
        for k in 0..4 {
            s.spawn(move || {
                for (genre, n) in songs.iter().skip(k).step_by(4) {
                    let got = compose::vau::page(genre, *n)
                        .and_then(|t| compose::vau::score("song", &t, compose::vau::shelf));
                    println!("DONE {genre} {n} {}", got.err().unwrap_or_default());
                }
            });
        }
    });
}
