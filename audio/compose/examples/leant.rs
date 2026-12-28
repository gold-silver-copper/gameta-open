//! Scratch: whose songs have a chord that leans brought down.
use compose::vau;
fn main() {
    let n: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    for (genre, style) in [("breakcore", "gaze"), ("breakcore", "metal"), ("breakcore", "dark"), ("breakcore", "war"), ("thall", "doom"), ("thall", "deathcore"), ("thall", "melodeath"), ("thall", "void"), ("dubstep", "deep"), ("dubstep", "colorbass"), ("dubstep", "tearout")] {
        for k in 93_040..93_040 + n {
            let ok = vau::styled(genre, style, k).is_ok();
            println!("SONG|{genre} {style}|{k}|{ok}");
        }
    }
    for genre in vau::GENRES {
        for k in 58_000..58_000 + n {
            let ok = vau::piece(genre, k).is_ok();
            println!("SONG|{genre}|{k}|{ok}");
        }
    }
}
