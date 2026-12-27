//! Scratch: how each of the 200 breakcores of the law begins.
use compose::vau::{self, music::What};
fn main() {
    for n in 0..200u64 {
        let p = vau::piece("breakcore", n).unwrap();
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let style = p.page.split("(style ").nth(1).unwrap().split(')').next().unwrap();
        let (heat, bars) = s.music.events.iter().filter_map(|e| match &e.what { What::Section { heat, .. } => Some((e.at.to_f64(), *heat, e.len.to_f64())), _ => None }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1, x.2)).unwrap();
        println!("HOT {n} {style} {heat:.2} {bars}");
    }
}
