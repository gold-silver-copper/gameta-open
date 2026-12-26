//! Scratch: some stumbles, when they trip and on what.
use compose::vau;
fn main() {
    for n in 96400..96440 {
        let p = match vau::living(n) { Ok(p) => p, Err(e) => { println!("REFUSED {n} {e}"); continue } };
        let v = p.versions.iter().find(|v| v.phrase == "stumble");
        let reply = p.versions.iter().find(|v| v.phrase == "reply");
        let bpm = p.page.split("(bpm ").nth(1).and_then(|t| t.split(')').next()).unwrap_or("?").to_owned();
        println!("STUMBLE {n} {} bpm {bpm} stops at bar {:?} {:?} answer {:?}", vau::style("living", n).unwrap_or_default(), v.map(|v| v.from), v.map(|v| v.text.clone()), reply.map(|v| v.text.clone()));
    }
}
