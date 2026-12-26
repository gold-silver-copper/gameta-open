//! Scratch: which songs the engine will not lower.
use compose::vau;
fn main() {
    let (mut asked, mut bad) = (0, 0);
    for g in vau::GENRES {
        for n in 0..100 {
            let Ok(p) = vau::piece(g, n) else { println!("PAGE {g} {n}"); continue };
            asked += 1;
            if let Err(e) = compose::pattern::lower::lower(&p.score) { bad += 1; println!("SILENT {g} {n}: {}", e.0); }
        }
    }
    let p = vau::page("trap", 42).unwrap();
    for l in p.lines().filter(|l| l.contains("(lead ") && l.contains("level")) { println!("TRAP42 {l}"); }
    println!("ASKED {asked}, {bad} not played");
}
