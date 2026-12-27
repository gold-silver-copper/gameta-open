//! Scratch: raggacores note by note, and their pages.
use compose::vau;
use std::io::Write as _;
fn main() {
    let mut f = std::io::BufWriter::new(std::fs::File::create("notes.txt").unwrap());
    let jobs = (93_040u64..93_064).map(|n| ("phonk", n));
    for (st, n) in jobs {
        let page = vau::page_as("trap", st, n).unwrap();
        let i = page.find("(phrase break-beat").unwrap(); writeln!(f, "P\t{n}\t{}", page[i..i + 420].replace("\n", " ")).unwrap();
    }
}
