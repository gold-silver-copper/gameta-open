//! Scratch. FROM TO: which song has which player, by the words of its page.
fn main() {
    for n in [6, 13, 21, 35, 40, 59] {
        let page = compose::vau::page("breakcore", n).unwrap_or_default();
        let bow = page.contains("(4 -12)");
        let voice = page.contains("(dynamics ((0 0) (3 0) (5 -9))") || page.contains("(dynamics ((0 0) (2 0) (4 -9))");
        println!("END breakcore {n} bow {bow} voice {voice}");
    }
    for (genre, n) in [("black metal", 1), ("black metal", 3), ("black metal", 5), ("baroque", 9), ("baroque", 32), ("dungeon synth", 25), ("dungeon synth", 23), ("trap", 2), ("trap", 7), ("dubstep", 1), ("dubstep", 2), ("dubstep", 3), ("dubstep", 4), ("dubstep", 5), ("dubstep", 6)] {
        let page = compose::vau::page(genre, n).unwrap_or_default();
        for l in page.lines().filter(|l| ["cello", "trumpet", "horn", "trombone", "tuba", "tonewheels"].iter().any(|w| l.contains(w)) && l.contains("(level")) {
            println!("HIRE {genre} {n} {}", l.trim().chars().take(200).collect::<String>());
        }
    }
}
