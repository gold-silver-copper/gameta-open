//! Bench only (never merged): a print of what every instrument and every kind of it
//! sounds like, and of every song's score.
use compose::vau;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use synth::instruments::node::sounds::{Draw, of};
fn each(n: usize, f: impl Fn(usize) -> Vec<String> + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n { break }
                let said = f(i);
                if !said.is_empty() { println!("{}", said.join("\n")); }
            });
        }
    });
}
fn sounds(row: &str, set: &str) -> Option<u64> {
    let mut h = DefaultHasher::new();
    let mut any = false;
    for line in ["(low (low (tune (1 1) (5 1/2) (4 1/2) (1 1) (3 1))))", "(tune (1 1) (3 1/2) (5 1/2) (8 1) (5 1))", "(high (tune (1 2) (5 2)))", "(chords (1 2) (5 2))", "(grid (kick \"X---X---\") (snare \"--X---X-\") (hats \"x-x-x-x-\") (clap \"----X---\"))"] {
        let page = format!("(song t (bpm 120) (key d minor) (players (v {row} {set})) (section 1 full (v {line})))");
        let Ok(song) = vau::song("t", &page, |_| None) else { continue };
        let Ok(score) = vau::play::score(&song) else { continue };
        let Ok(x) = compose::pattern::measure::render(&score.0, 0.3) else { continue };
        any = true;
        for s in &x { s.to_bits().hash(&mut h); }
    }
    any.then(|| h.finish())
}
fn held(s: &compose::pattern::score::Score) -> String {
    let all = format!("{s:?}");
    let end = all.rfind(", id: ").unwrap_or(all.len());
    all[..end].replace("follow: 1.0, ", "")
}
#[allow(dead_code)]
/// Every `(row ...)` in a page, of the rows this bench asks after.
fn asked(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    for row in ["glass", "strings", "acid", "struck-acid"] {
        for (at, _) in page.match_indices(&format!("({row} (")) {
            let mut deep = 0;
            let end = page[at..].char_indices().find(|(_, c)| { deep += i32::from(*c == '(') - i32::from(*c == ')'); deep == 0 });
            let said = &page[at..at + end.map_or(0, |e| e.0 + 1)];
            out.push(said.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    out
}
fn main() {
    let names = vau::play::instruments();
    let mut all: Vec<(String, String, String)> = Vec::new();
    for row in &names {
        all.push((row.clone(), "plain".into(), String::new()));
        for draw in of(row) {
            let Draw::Of(kinds) = draw else { continue };
            for (kind, words) in kinds.iter() {
                let set: Vec<String> = words.iter().map(|(w, a, b)| format!("({w} {:.2})", 0.5 * (a + b))).collect();
                all.push((row.clone(), (*kind).to_owned(), set.join(" ")));
            }
        }
    }
    each(all.len(), |i| {
        let (row, kind, set) = &all[i];
        vec![match sounds(row, set) { Some(h) => format!("SOUND {row} {kind} {h:016x}"), None => format!("SOUND {row} {kind} nothing") }]
    });
    let songs: Vec<(&str, u64)> = vau::GENRES.iter().flat_map(|g| (0..100).map(move |n| (*g, n))).collect();
    each(songs.len(), |i| {
        let (g, n) = songs[i];
        let p = match vau::piece(g, n) { Ok(p) => p, Err(e) => return vec![format!("REFUSED {g} {n} {e}")] };
        let g = g.replace(' ', "-");
        let (mut page, mut notes) = (DefaultHasher::new(), DefaultHasher::new());
        p.page.hash(&mut page);
        format!("{} {:?}", held(&p.score), p.beats).hash(&mut notes);
        let mut out = vec![format!("SONG {g} {n} page {:016x} score {:016x}", page.finish(), notes.finish())];
        let flat = p.page.lines().map(|l| l.split(';').next().unwrap_or("")).collect::<Vec<_>>().join(" ");
        let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
        // (Each way `deep` is said, its numbers taken out; and each voice a growl is put to.)
        for (at, _) in flat.match_indices("deep ").filter(|(at, _)| flat[..*at].ends_with(['(', ' '])) {
            let from = flat[..at].char_indices().rev().take(24).last().map_or(0, |x| x.0);
            let said: String = flat[from..].chars().take(44).map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
            out.push(format!("DEEP {g} {n} {said}"));
        }
        out.push(format!("VOICES {g} {n} {}", flat.matches("(set voice ").count()));
        let far = ["lead", "upper", "second", "horn", "bow"].iter().map(|w| flat.match_indices(&format!("({w} ")).filter(|(at, _)| { let mut d = 0; let end = flat[*at..].char_indices().find(|(_, c)| { d += i32::from(*c == '(') - i32::from(*c == ')'); d == 0 }).map_or(0, |e| e.0); flat[*at..at + end].contains("(far ") }).count()).sum::<usize>();
        let leads = ["saw-lead", "square-lead"].iter().filter(|l| flat.split(['(', ')', ' ']).any(|w| w == **l)).copied().collect::<Vec<_>>().join("+");
        out.push(format!("CAUSE {g} {n} {} far {far} of {} leads {}", vau::style(songs[i].0, n).unwrap_or_default(), flat.matches("(far ").count(), if leads.is_empty() { "-" } else { &leads }));
        out
    });
}
