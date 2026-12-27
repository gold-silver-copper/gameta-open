//! Scratch: which songs are refused, their forms, and two pages.
use compose::vau::{self, music::What};
fn main() {
    let w: Vec<String> = std::env::args().skip(1).collect();
    for (g, st) in w[0].split(',').map(|x| x.split_once(':').unwrap()) { for n in 93040..93080u64 {
        let p = match vau::styled(g, st, n) { Ok(p) => p, Err(e) => { println!("REFUSED {st} {n} {}", e.replace('\n', " ").chars().take(300).collect::<String>()); continue } };
        let s = vau::song("page", &p.page, vau::shelf).unwrap();
        let form: Vec<String> = s.music.events.iter().filter_map(|e| match &e.what { What::Section { role, .. } => Some(format!("{role}{}", (e.len.to_f64() / s.meter.to_f64()).round())), _ => None }).collect();
        println!("FORM {st} {n} {:.0}s | {}", s.music.len.0.to_f64() * 240.0 / f64::from(s.bpm), form.join(" "));
        if n < 93041 { println!("PAGE {st} {n}\n{}", p.page); }
    } }
}
