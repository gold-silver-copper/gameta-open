//! Scratch: all of a few black metal songs, to be held side by side.
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    let h = |s: String| { let mut h = DefaultHasher::new(); s.hash(&mut h); h.finish() };
    let warm = std::env::args().nth(1).as_deref() == Some("warm");
    if warm { for n in 0..57 { let _ = compose::vau::piece("black metal", n); } }
    for n in [57u64, 59, 60] {
        let p = compose::vau::piece("black metal", n).unwrap();
        println!("DUMP {n} page {:016x} beats {:016x} score {:016x}", h(p.page.clone()), h(format!("{:?}", p.beats)), h(format!("{:?}", p.score)));
        for l in p.page.lines() { println!("DUMP {n} P {l}"); }
        for (name, part) in p.score.parts() { println!("DUMP {n} S {name} {:016x}", h(format!("{part:?}"))); }
        for b in p.beats.iter().take(60) { println!("DUMP {n} B {b:?}"); }
    }
}
