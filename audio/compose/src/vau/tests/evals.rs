//! Scratch: what an evaluation costs.
use super::super::books::shelf;
use super::super::eval::{Eval, Here, Names, World};
use super::super::read::read;
use super::super::{WORDS, page, told};
use std::rc::Rc;
use std::time::Instant;

fn ms(n: u32, mut f: impl FnMut()) -> f64 {
    f();
    let t = Instant::now();
    for _ in 0..n { f(); }
    t.elapsed().as_secs_f64() * 1e3 / f64::from(n)
}

#[test]
fn evals() {
    let here = || Here { names: Rc::new(Names::default()), world: Rc::new(World::default()) };
    println!("EVAL read the words {:.2} ms", ms(50, || { read("words", WORDS).unwrap(); }));
    println!("EVAL learn the words {:.2} ms", ms(50, || { Eval::new(Box::new(shelf)).learn(WORDS, &here()).unwrap(); }));
    let bare = "(song t (bpm 120) (key d minor) (players (lead cello)) (section 1 full (lead (tune (1 4)))))";
    println!("EVAL a bare song {:.2} ms", ms(50, || { told("page", bare, shelf, false).unwrap(); }));
    for b in ["craft", "rewriting", "forms", "splicing", "bending", "trapping", "tremolo", "voices"] {
        if shelf(b).is_none() { continue; }
        let p = format!("(use \"{b}\") {bare}");
        println!("EVAL with {b} {:.2} ms", ms(20, || { let _ = told("page", &p, shelf, false); }));
    }
    for (g, n) in [("breakcore", 93040u64), ("trap", 93040), ("thall", 93040), ("baroque", 93040), ("baroque", 93041), ("living", 93040), ("living", 93041), ("living", 93042), ("dungeon synth", 93040)] {
        let p = page(g, n).unwrap();
        let uses: Vec<&str> = p.lines().filter(|l| l.starts_with("(use")).collect();
        println!("EVAL {g} {n} heard {:.2} ms as written {:.2} ms, writes its page {:.2} ms, {} chars {uses:?}",
            ms(5, || { told("page", &p, shelf, false).unwrap(); }), ms(5, || { told("page", &p, shelf, true).unwrap(); }), ms(5, || { page(g, n).unwrap(); }), p.len());
    }
    panic!("(printed)");
}
