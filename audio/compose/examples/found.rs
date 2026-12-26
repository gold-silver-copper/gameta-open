//! Scratch: the accidents of a page over many seeds.
use compose::vau;
fn main() {
    let text = include_str!("../songs/hand/kept-stumble.vau");
    let mut args = std::env::args().skip(1);
    let count: u64 = args.next().and_then(|a| a.parse().ok()).unwrap_or(200);
    for n in 0..count {
        let page = text.replace("(seed 80160)", &format!("(seed {})", 80200 + n));
        let t = std::time::Instant::now();
        let song = match vau::song("page", &page, vau::shelf) { Ok(s) => s, Err(e) => { println!("REFUSED {n} {e}"); continue } };
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let all: Vec<&str> = song.versions.iter().filter(|v| v.phrase == "stumble").map(|v| v.text.as_str()).collect();
        println!("FOUND {n} {:.0} {}", ms, all.join(" "));
        if n == 0 { for v in &song.versions { println!("V bar {:.0} {} -> {}", v.from + 1.0, v.said, v.text.replace('\n', " ")); } }
    }
    match vau::score("page", text, vau::shelf) {
        Ok((s, said)) => println!("SCORE {:.0} s {said:?}", s.chart.end.to_f64() * 240.0 / s.chart.bpm.get()),
        Err(e) => println!("SCORE REFUSED {e}"),
    }
}
