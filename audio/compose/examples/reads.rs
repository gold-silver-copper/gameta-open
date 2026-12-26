//! Scratch: every read of phonk's tape.
use compose::vau::{self, music::What};
fn main() {
    for n in [93001u64, 93003] {
        let p = vau::styled("trap", "phonk", n).unwrap();
        let song = vau::song("page", &p.page, vau::shelf).unwrap();
        for v in p.versions.iter().filter(|v| v.phrase == "habit" || v.phrase == "cuts") { println!("VER {n} {:.2} {} => {}", v.from, v.said, v.text.split_whitespace().collect::<Vec<_>>().join(" ")); }
        for e in &song.music.events { if let What::Read(r) = &e.what { println!("READ {n} {:.4} {:.4} {:?} {} cue {:?} reel {}", e.at.to_f64(), e.len.to_f64(), e.part, r.said(), r.cue, r.reel.name); } }
    }
}
