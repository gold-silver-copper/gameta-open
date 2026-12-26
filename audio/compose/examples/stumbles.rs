use compose::vau;
fn main() {
    for n in [80211, 80228] {
        let p = vau::living(n).unwrap();
        println!("NUMBER {n}");
        for l in p.page.lines().filter(|l| l.contains("trip") || l.contains("reply") || l.contains("accident")) { println!("  PAGE {l}"); }
        for v in p.versions.iter().filter(|v| ["trip", "reply", "stumble"].contains(&v.phrase.as_str())) { println!("  AT {} {} {} BECAME {}", v.from, v.phrase, v.said, v.text.replace('\n', " ")); }
    }
}
