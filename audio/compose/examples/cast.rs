//! Scratch: who plays in two songs.
fn main() {
    for n in [84, 4] {
        let p = compose::vau::piece("thall", n).unwrap();
        let end = p.page.find("(players").unwrap_or(p.page.len());
        let text: String = p.page[..end].split_whitespace().collect::<Vec<_>>().join(" ");
        for part in text.split("(phrase sound-of-").skip(1) {
            println!("CAST thall {n} | {}", part.chars().take(110).collect::<String>());
        }
        for l in p.page[end..].lines().take(14) {
            println!("CAST thall {n} | > {}", l.trim());
        }
    }
}
