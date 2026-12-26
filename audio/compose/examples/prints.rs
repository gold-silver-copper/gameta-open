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
    let all = [
        ("pluggnb", 500),
        ("pluggnb", 503),
        ("pluggnb", 511),
        ("ukdrill", 511),
        ("ukdrill", 523),
    ];
    for (style, n) in all {
        let p = compose::vau::styled("trap", style, n).unwrap();
        let song = compose::vau::song("page", &p.page, compose::vau::shelf).unwrap();
        let events = format!("{:?}", song.music.events);
        let print = |s: String| {
            let mut h = DefaultHasher::new();
            s.hash(&mut h);
            h.finish()
        };
        println!(
            "FIVE {style} {n} page {:016x} notes {:016x} marks {:016x}; slurred {} slid {}",
            print(p.page.clone()),
            print(format!("{} {:?}", held(&p.score), p.beats)),
            print(events.clone()),
            events.matches("joined: true").count(),
            events.matches("word: \"slide\"").count(),
        );
    }
}
