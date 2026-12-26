use compose::vau;
fn main() {
    for (g, all) in [("breakcore", &[76u64, 80][..]), ("dungeon synth", &[7, 10, 14, 18][..]), ("baroque", &[1, 17][..])] {
        for n in all { println!("SONG {g} {n}"); if let Err(e) = vau::piece(g, *n) { println!("REFUSED {e}"); } }
    }
}
