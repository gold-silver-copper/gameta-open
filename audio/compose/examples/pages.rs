//! Scratch: the pages of songs, as their books write them.
//!   pages GENRE:STYLE:FIRST:COUNT...
use compose::vau;

fn main() {
    for spec in std::env::args().skip(1) {
        let p: Vec<&str> = spec.split(':').collect();
        let (genre, style) = (p[0], p[1]);
        let (first, count): (u64, usize) = (p[2].parse().unwrap(), p[3].parse().unwrap());
        let own = |n: &u64| genre != "living" || vau::style(genre, *n).as_deref() == Some(style);
        for n in (first..).filter(own).take(count) {
            println!("==== {genre}/{style} {n}");
            match if style == "own" { vau::page(genre, n) } else { vau::page_as(genre, style, n) } {
                Ok(page) => println!("{page}"),
                Err(e) => println!("REFUSED {e}"),
            }
        }
        println!("==== end/of 0");
    }
}
