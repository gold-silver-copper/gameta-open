//! Scratch: the form of each song, where its glide is, and what it plays.
use compose::vau::{self, music::What};
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    for (g, st) in [("trap","pluggnb"),("trap","ukdrill"),("trap","atlanta"),("trap","phonk"),("trap","rage"),("witch-house","drag"),("witch-house","static"),("witch-house","chapel"),("witch-house","hex")] { for n in (93000..93100u64).chain(500..530) {
        let p = match vau::styled(if g == "trap" { "trap" } else { "witch house" }, st, n) { Ok(p) => p, Err(e) => { println!("RISE {st} {n} REFUSED {}", e.replace('\n', " ")); continue } };
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let glide = s.music.events.iter().find(|e| e.part.as_deref() == Some("low808") && matches!(e.what, What::Note { joined: true, .. })).map(|e| e.at.to_f64());
        let mut h = DefaultHasher::new(); for b in &p.beats { format!("{b:?}").hash(&mut h); }
        let form: Vec<String> = s.music.events.iter().filter_map(|e| match &e.what { What::Section { role, .. } => { let (a, l) = (e.at.to_f64(), e.len.to_f64()); let g = glide.is_some_and(|g| a <= g && g < a + l); Some(format!("{role}{l}{}", if g { "*" } else { "" })) } _ => None }).collect();
        println!("RISE {st} {n} {:x} {} {:.1} | {}", h.finish(), p.name.replace(' ', "-"), glide.map_or(0.0, |g| g * 240.0 / f64::from(s.bpm)), form.join(" "));
    } }
}
