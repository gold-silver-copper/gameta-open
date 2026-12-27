//! Scratch: raggacores note by note, and their pages.
use compose::vau::{self, music::What};
use std::io::Write as _;
fn main() {
    let mut f = std::io::BufWriter::new(std::fs::File::create("notes.txt").unwrap());
    let jobs = [4u64, 43, 98, 120, 132, 159, 178, 186].map(|n| (true, n)).into_iter().chain((93_000..93_060).chain(93_300..93_310).map(|n| (false, n)));
    for (any, n) in jobs {
        let p = if any { vau::piece("breakcore", n) } else { vau::styled("breakcore", "raggacore", n) }.unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        for l in p.page.lines() { writeln!(f, "P\t{n}\t{l}").unwrap(); }
        for e in &s.music.events { if let What::Section { role, heat } = &e.what { writeln!(f, "S\t{n}\t{:.4}\t{:.4}\t{role}\t{heat:.3}", e.at.to_f64(), e.len.to_f64()).unwrap(); } }
        for b in &p.beats { writeln!(f, "N\t{n}\t{:.5}\t{}\t{:?}", b.at, b.who, b.what).unwrap(); }
    }
}
