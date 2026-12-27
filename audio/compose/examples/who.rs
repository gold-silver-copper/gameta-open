//! Scratch. Which dark breakcore ends with somebody alone.
fn main() {
    let (mut dark, mut shown) = (0, 0);
    for n in 1..=400 {
        let Ok(page) = compose::vau::page("breakcore", n) else { continue };
        if !page.contains("(use \"world-dark\")") { continue }
        dark += 1;
        let flat = page.split_whitespace().collect::<Vec<_>>().join(" ");
        let bow = flat.contains("(dynamics ((0 0) (2 0) (4 -12))");
        let voice = flat.contains("(4 -9))") || flat.contains("(5 -9))");
        println!("END breakcore {n} bow {bow} voice {voice}");
        if (bow || voice) && shown < 2 {
            shown += 1;
            let from = flat.char_indices().rev().nth(700).map_or(0, |c| c.0);
            println!("TAIL {n} {}", flat.get(from..).unwrap_or(""));
        }
    }
    println!("END all {dark} dark");
}
