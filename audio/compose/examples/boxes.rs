//! Scratch, never joined: a number for every page, and who plays a music box.
use compose::vau;

fn main() {
    let (mut boxes, mut vibes, mut other, mut epianos) = (0, 0, 0, 0);
    for genre in vau::GENRES {
        for n in 1..=40u64 {
            let Ok(page) = vau::page(genre, n) else {
                println!("REFUSED {genre} {n}");
                continue;
            };
            let mark = page.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
            let who: Vec<&str> = page
                .lines()
                .filter(|l| l.contains("music-box") || l.contains("music box"))
                .map(str::trim)
                .collect();
            for (word, count) in [("music-box", &mut boxes), ("vibes", &mut vibes), ("celeste", &mut other), ("epiano", &mut epianos)] {
                *count += usize::from(page.contains(word));
            }
            if genre == "dungeon synth" && [1, 7].contains(&n) {
                for l in page.lines() {
                    println!("TEXT {n} {l}");
                }
            }
            let style = vau::style(genre, n).unwrap_or_default();
            println!("PAGE {} {n} {style} {mark:016x} {}", genre.replace(' ', "-"), who.join(" ; "));
        }
    }
    println!("COUNT music-box {boxes} vibes {vibes} celeste {other} epiano {epianos}");
}
