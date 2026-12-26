//! Scratch: some stumbles, when they trip and on what.
use compose::vau;
fn main() {
    for n in 96400..96440 {
        let p = match vau::living(n) { Ok(p) => p, Err(e) => { println!("REFUSED {n} {e}"); continue } };
        let v = p.versions.iter().find(|v| v.phrase == "stumble");
        let reply = p.versions.iter().find(|v| v.phrase == "reply");
        let bpm = p.page.split("(bpm ").nth(1).and_then(|t| t.split(')').next()).unwrap_or("?").to_owned();
        if let Err(e) = compose::pattern::lower::lower(&p.score) { println!("SILENT {n} {}", e.0); }
        println!("STUMBLE {n} {} bpm {bpm} stops at bar {:?} {:?} answer {:?}", vau::style("living", n).unwrap_or_default(), v.map(|v| v.from), v.map(|v| v.text.clone()), reply.map(|v| v.text.clone()));
        let (_, song) = p.page.split_once("(section ").unwrap_or_default();
        let scenes = p.page.split("(phrase together").nth(1).and_then(|t| t.split_once("(song ")).map_or(song, |t| t.1);
        let order: Vec<&str> = scenes.split(['(', ')', ' ', '\n']).filter(|w| ["walks", "topples", "alone", "together", "accident"].contains(w)).collect();
        println!("PLAN {n} {}", order.join(" "));
    }
}
