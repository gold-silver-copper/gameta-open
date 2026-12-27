//! Scratch: raggacores note by note, and their pages.
use compose::vau;
use std::io::Write as _;
fn main() {
    let mut f = std::io::BufWriter::new(std::fs::File::create("notes.txt").unwrap());
    let jobs = [("phonk", 93_063u64), ("pluggnb", 93_064), ("rage", 93_062), ("ukdrill", 93_065), ("atlanta", 93_061)];
    for (st, n) in jobs {
        let page = vau::page_as("trap", st, n).unwrap();
        for l in page.lines() { writeln!(f, "P\t{n}\t{l}").unwrap(); }
    }
}
