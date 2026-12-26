//! Scratch: what each mashcore song plays, as a number for each player.
use compose::vau;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    for n in 93000..93200u64 {
        let p = match vau::styled("breakcore", "mashcore", n) { Ok(p) => p, Err(e) => { println!("SAME mash {n} REFUSED {}", e.replace('\n', " ")); continue } };
        let mut who: BTreeMap<&str, DefaultHasher> = BTreeMap::new();
        for b in &p.beats { format!("{:.5} {:?}", b.at, b.what).hash(who.entry(b.who.as_str()).or_default()); }
        let all: Vec<String> = who.into_iter().map(|(w, h)| format!("{w}={:x}", h.finish())).collect();
        println!("SAME mash {n} {}", all.join(" "));
    }
}
