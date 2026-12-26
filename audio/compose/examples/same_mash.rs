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
        if [93004u64,93009,93022,93024,93030,93032,93048,93051,93053,93055,93057,93065,93070,93085,93096,93099,93103,93112,93116,93126,93133,93138,93147,93152,93154,93178,93181,93185,93196].contains(&n) {
            let full = p.score.chart.sections.iter().find(|s| s.name.starts_with("full")).map_or(0.0, |s| s.span.from().to_f64());
            println!("DROP {n} {full:.4}");
            for b in &p.beats { println!("BEAT {n} {} {:.4} {:?}", b.who, b.at, b.what); }
        }
    }
}
