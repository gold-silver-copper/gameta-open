//! Scratch: a print of every song's score, page and lights, and its time.
use std::hash::{DefaultHasher, Hash, Hasher};
/// All a score holds, without its running number: that counts the scores this
/// program has made, and says nothing of the song.
fn held(s: &compose::pattern::score::Score) -> String {
    let all = format!("{s:?}");
    let end = all.rfind(", id: ").expect("a score has a number");
    all[..end].to_owned()
}

fn main() {
    // (Two hundred of breakcore, and of its witch world two hundred.)
    let mut witches = 0;
    for n in 0..4000u64 {
        let style = compose::vau::style("breakcore", n).unwrap_or_default();
        let witch = style == "witch" && witches < 200;
        witches += usize::from(witch);
        if n >= 200 && !witch {
            if witches >= 200 { break; }
            continue;
        }
        let p = match compose::vau::piece("breakcore", n) {
            Ok(p) => p,
            Err(e) => { println!("REFUSED breakcore {n} {style} {e}"); continue }
        };
        // (What each switch was given: where its middle ends, if it has one.)
        for s in p.steps.iter().filter(|s| s.said.starts_with("(develop switch")) {
            let wrote: Vec<&str> = s.wrote.split_whitespace().take(3).collect();
            println!("MIDDLE breakcore {n} {style} bar {:.2} {}", s.from + 1.0, wrote.join(" "));
        }
        let mut h = DefaultHasher::new();
        format!("{} {:?} {}", held(&p.score), p.beats, p.page).hash(&mut h);
        println!("PRINT breakcore {n} {style} {:016x}", h.finish());
        let mut s = DefaultHasher::new();
        format!("{} {:?}", held(&p.score), p.beats).hash(&mut s);
        println!("NOTES breakcore {n} {style} {:016x} 4/4", s.finish());
    }
}
