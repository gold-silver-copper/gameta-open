//! Scratch: trap's pages, a file each.
fn main() {
    for n in 1..=100 {
        if let Ok(p) = compose::vau::page("trap", n) {
            std::fs::write(format!("trap-{n}.vau"), p).unwrap();
        }
    }
}
