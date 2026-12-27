//! Scratch. FROM TO: which song has which player, by the words of its page.
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().expect("N")).collect();
    let words = ["cello", "viola", "horn", "trombone", "trumpet", "tuba", "tonewheels", "clavinet", "vibraphone", "marimba", "alone", "dark", "depressive"];
    for genre in compose::vau::GENRES {
        for n in a[0]..=a[1] {
            let page = compose::vau::page(genre, n).unwrap_or_default();
            let has: Vec<&str> = words.into_iter().filter(|w| page.split(|c: char| c.is_whitespace() || "()'".contains(c)).any(|x| x == *w)).collect();
            let head: String = page.lines().take(3).collect::<Vec<_>>().join(" ").chars().take(150).collect();
            if !has.is_empty() { println!("WHO {genre} {n} {has:?} | {head}"); }
        }
    }
}
