//! Scratch: how far each instrument bends, and how loud it may be, by the engine.
use compose::vau;
fn main() {
    let mut words = std::collections::BTreeSet::new();
    let mut dirs = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/songs"))];
    while let Some(d) = dirs.pop() {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = f.path();
            if p.is_dir() { dirs.push(p) } else if let Ok(t) = std::fs::read_to_string(&p) {
                words.extend(t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '#')).filter(|w| w.len() > 2).map(str::to_owned));
            }
        }
    }
    let song = |i: &str, set: &str, what: &str| format!("(song t (bpm 120) (key d minor) (players (it {i} {set})) (section 4 full (it (loop {what}))))");
    let lower = |p: &str| -> Option<bool> {
        let (score, _) = vau::score("page", p, vau::shelf).ok()?;
        Some(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compose::pattern::lower::lower(&score).is_ok())).unwrap_or(false))
    };
    let mut many = 0;
    for w in &words {
        if vau::score("page", &song(w, "", "(tune (1 4))"), vau::shelf).is_err() { continue; }
        many += 1;
        let mut bad = Vec::new();
        if lower(&song(w, "", "(tune (1 4))")) == Some(false) { bad.push("PLAIN".to_owned()); }
        for by in ["-24", "-13", "-7", "-3", "-1", "1", "3", "7", "13", "24"] {
            if lower(&song(w, "", &format!("(tune (1 4 (bend {by})))"))) == Some(false) { bad.push(format!("bend {by}")); }
        }
        for db in ["-90", "-60", "-30", "6", "12", "15", "18", "21", "24"] {
            if lower(&song(w, &format!("(level {db})"), "(tune (1 4))")) == Some(false) { bad.push(format!("level {db}")); }
        }
        if !bad.is_empty() { println!("HOLE {w}: {bad:?}"); }
    }
    assert!(many > 30, "{many}");
    println!("ASKED {many} instruments of {} words", words.len());
}
