//! Scratch: every kit a book draws, one line each. `BOOK:FROM:COUNT`
use compose::vau;
fn main() {
    for arg in std::env::args().skip(1) {
        let arg = arg.replace('_', " ");
        let a: Vec<&str> = arg.split(':').collect();
        let (from, count): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
        for n in from..from + count {
            let style = vau::style(a[0], n).unwrap_or_default();
            let Ok(page) = vau::page(a[0], n) else {
                println!("KIT {} {n} {style} refused", a[0]);
                continue;
            };
            println!("SONG {} {n} {style}", a[0].replace(' ', "-"));
            for (at, _) in page.match_indices("kit (kick-tune") {
                let from = page[..at].rfind('(').unwrap();
                let (mut deep, mut end) = (0, page.len());
                for (i, c) in page[from..].char_indices() {
                    deep += i32::from(c == '(') - i32::from(c == ')');
                    if deep == 0 {
                        end = from + i + 1;
                        break;
                    }
                }
                let kit = page[from..end]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("KIT {} {n} {style} {kit}", a[0].replace(' ', "-"));
            }
        }
    }
}
