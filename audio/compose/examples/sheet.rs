//! Scratch: what the radio plays. `sheet N..` renders them; first, two hundred songs as numbers.
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    let render: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    for n in 0..200 {
        let style = compose::vau::style("breakcore", n).unwrap();
        let p = compose::vau::piece("breakcore", n).unwrap();
        let mut h = DefaultHasher::new();
        for b in &p.beats {
            format!("{b:?}").hash(&mut h);
        }
        println!("HASH {n} {style} {:016x} {}", h.finish(), p.beats.len());
        if render.contains(&n) {
            for l in p.page.lines() {
                println!("PAGE {n}|{l}");
            }
            for v in &p.versions {
                println!("EDIT {n}|{:.2} {}", v.from, v.said.replace('\n', " "));
            }
            for s in &p.score.chart.sections {
                let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                let mut who = std::collections::BTreeMap::<&str, usize>::new();
                for x in p
                    .beats
                    .iter()
                    .filter(|x| x.at >= a - 1e-6 && x.at < b - 1e-6)
                {
                    *who.entry(&x.who).or_default() += 1;
                }
                println!("SCENE {n}|{} {a}-{b} {who:?}", s.name);
            }
            let audio = compose::pattern::measure::render(&p.score, 5.0).unwrap();
            let out = format!("breakcore-{n}.wav");
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&out)).unwrap();
            w.push(&audio).and_then(|()| w.finish()).unwrap();
        }
    }
}
