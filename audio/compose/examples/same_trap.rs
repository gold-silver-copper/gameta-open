//! Scratch: what each trap song plays, as a number.
use compose::vau::{self, music::What};
use std::hash::{DefaultHasher, Hash, Hasher};
fn h(s: &str) -> u64 { let mut h = DefaultHasher::new(); s.hash(&mut h); h.finish() }
/// Without the number a reel has among the song's versions: its name only.
fn plain(s: String) -> String { let mut out = String::new(); let mut rest = s.as_str(); while let Some((a, b)) = rest.split_once(", rewritten ") { out += a; rest = b.trim_start_matches(|c: char| c.is_ascii_digit()); } out + rest }
fn main() {
    for st in ["atlanta", "pluggnb", "ukdrill", "phonk", "rage"] { for n in 93000..93100u64 {
        let _ = vau::steps_seen(); let p = match vau::styled("trap", st, n) { Ok(p) => p, Err(e) => { println!("SAME {st} {n} REFUSED {}", e.replace('\n', " ").chars().take(300).collect::<String>()); continue } };
        let song = vau::song("page", &p.page, vau::shelf).unwrap();
        let players: Vec<String> = song.players.iter().map(|p| format!("{:?} {:?}", p.name, p.channel)).collect();
        let ev: Vec<String> = song.music.events.iter().map(|e| match &e.what { What::Read(r) => format!("{:?} {:?} {:?} {} {:?}", e.at, e.len, e.part, r.said(), r.cue), w => format!("{:?} {:?} {:?} {w:?}", e.at, e.len, e.part) }).collect();
        let notes: Vec<String> = p.beats.iter().map(|b| format!("{b:?}")).collect();
        println!("STEPS {st} {n} {}", vau::steps_seen()); println!("SAME {st} {n} {} band {:x} events {} {:x} beats {:x} lines {}", p.name.replace(' ', "-"), h(&format!("{players:?} {} {}", song.bpm, song.key)), ev.len(), h(&plain(ev.join(";"))), h(&notes.join(";")), p.page.lines().count());
    } }
}
