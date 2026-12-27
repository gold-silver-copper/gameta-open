//! Scratch: raggacores note by note, and their pages.
use compose::vau::{self, music::What};
use std::io::Write as _;
fn main() {
    let mut f = std::io::BufWriter::new(std::fs::File::create("notes.txt").unwrap());
    let jobs = (0..200u64).map(|n| (true, n)).chain((93_040..93_080).map(|n| (false, n)));
    for (any, n) in jobs {
        if any && !vau::page("breakcore", n).unwrap().contains("(style lolicore)") && !vau::page("breakcore", n).unwrap().contains("(style raggacore)") && !vau::page("breakcore", n).unwrap().contains("(style mashcore)") { continue }
        let p = if any { vau::piece("breakcore", n) } else { vau::styled("breakcore", "mashcore", n) }.unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        for l in p.page.lines() { writeln!(f, "P\t{n}\t{l}").unwrap(); }
        for e in &s.music.events { if let What::Section { role, heat } = &e.what { writeln!(f, "S\t{n}\t{:.4}\t{:.4}\t{role}\t{heat:.3}", e.at.to_f64(), e.len.to_f64()).unwrap(); } }

    }
}
