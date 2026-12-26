//! Scratch: who strikes when in the bars of iron songs where the kick moved.
use compose::vau::{self, Sound};
use std::collections::BTreeMap;
fn main() {
    for a in std::env::args().skip(1) {
        let n: u64 = a.parse().unwrap();
        let p = vau::living(n).unwrap();
        for l in p.page.lines().filter(|l| ["(phrase axe", "(phrase habit", "(bass bassgtr", "(guitars ", "(twin "].iter().any(|w| l.contains(w))) {
            println!("IRON {n} page {}", l.trim());
        }
        let mut bars: BTreeMap<(i64, String), [char; 16]> = BTreeMap::new();
        for b in &p.beats {
            let at = b.at + 0.012;
            let bar = at.floor() as i64 + 1;
            if !(27..=38).contains(&bar) { continue; }
            let step = (((at - at.floor()) * 16.0) as usize).min(15);
            let what = match b.what { Sound::Kick => "kick", Sound::Snare => "snare", Sound::Note(_) => "note", _ => continue };
            bars.entry((bar, format!("{} {what}", b.who))).or_insert(['-'; 16])[step] = 'x';
        }
        for ((bar, who), s) in &bars { println!("IRON {n} {bar} {who} {}", s.iter().collect::<String>()); }
    }
}
