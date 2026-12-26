//! Scratch: what each song plays, as a number. `sheet WORLD FIRST COUNT`
use std::hash::{DefaultHasher, Hash, Hasher};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, count): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    for n in first..first + count {
        let p = compose::vau::styled("breakcore", &a[0], n).unwrap();
        let mut h = DefaultHasher::new();
        for b in &p.beats {
            format!("{b:?}").hash(&mut h);
        }
        let form: Vec<String> = (p.score.chart.sections.iter())
            .map(|s| format!("{}{}", &s.name[..1], s.span.to().to_f64() - s.span.from().to_f64()))
            .collect();
        println!("HASH {n} {:016x} {}", h.finish(), form.join(" "));
    }
}
