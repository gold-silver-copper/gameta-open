//! Scratch: how raggacore's pages name who has the tune.
fn main() {
    let mut all = std::collections::BTreeMap::new();
    for n in 93_000..93_100u64 {
        let p = compose::vau::styled("breakcore", "raggacore", n).unwrap().page;
        let b = p.find("(players").unwrap(); let at = b + p[b..].find("(lead ").unwrap();
        let w: String = p[at..].chars().take(60).collect::<String>().replace('\n', " ");
        *all.entry(w.split_whitespace().take(2).collect::<Vec<_>>().join(" ")).or_insert(0) += 1;
        if n < 93_004 { println!("LEAD {n} {w} | {}", &p[p.find("(key ").unwrap()..][..16]); }
    }
    println!("LEADS {all:?}");
}
