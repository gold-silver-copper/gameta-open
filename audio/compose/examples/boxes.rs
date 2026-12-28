//! Scratch, never joined: a number for every page, and who plays a music box.
use compose::vau;

fn main() {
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
                .filter(|l| l.contains(" music-box"))
                .map(str::trim)
                .collect();
            let style = vau::style(genre, n).unwrap_or_default();
            println!("PAGE {} {n} {style} {mark:016x} {}", genre.replace(' ', "-"), who.join(" ; "));
        }
    }
}
