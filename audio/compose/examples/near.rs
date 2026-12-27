//! Scratch: hot openings as they would be with more in them: how near their drop.
use compose::pattern::{lower::RATE, measure};
use compose::vau;
fn by(page: &str) -> f32 {
    let (score, _) = vau::score("page", page, vau::shelf).unwrap();
    let s = vau::song("page", page, vau::shelf).unwrap();
    let chart = &score.chart;
    let from = chart.sections.iter().find(|x| x.name.starts_with("full")).unwrap().span.from().to_f64();
    let (bpm, bar) = (chart.bpm.get(), s.meter.to_f64());
    let heard = measure::first(&score, measure::frame(from + 8.0 * bar, bpm, RATE as f32)).unwrap();
    let l = |b| measure::loudness(&heard, RATE as f32, bpm, b);
    l((from, from + 8.0 * bar)) - l((0.0, 4.0 * bar))
}
fn main() {
    for (w, n) in [("lolicore", 93000), ("lolicore", 93003), ("lolicore", 93010), ("lolicore", 93008), ("lolicore", 93013), ("lolicore", 93024), ("lolicore", 93021), ("lolicore", 93030), ("lolicore", 93036), ("lolicore", 93038), ("lolicore", 93043), ("lolicore", 93040), ("lolicore", 93054), ("lolicore", 93049), ("lolicore", 93306), ("lolicore", 93303), ("lolicore", 93308), ("raggacore", 93006), ("raggacore", 93004), ("raggacore", 93001), ("raggacore", 93008), ("raggacore", 93009), ("raggacore", 93014), ("raggacore", 93011), ("raggacore", 93015), ("raggacore", 93016), ("raggacore", 93017), ("raggacore", 93018), ("raggacore", 93019), ("raggacore", 93020), ("raggacore", 93022), ("raggacore", 93026), ("raggacore", 93027), ("raggacore", 93029), ("raggacore", 93031), ("raggacore", 93030), ("raggacore", 93032), ("raggacore", 93034), ("raggacore", 93033), ("raggacore", 93035), ("raggacore", 93037), ("raggacore", 93039), ("raggacore", 93042), ("raggacore", 93044), ("raggacore", 93045), ("raggacore", 93046), ("raggacore", 93048), ("raggacore", 93049), ("raggacore", 93051), ("raggacore", 93050), ("raggacore", 93053), ("raggacore", 93055), ("raggacore", 93058), ("raggacore", 93057), ("raggacore", 93059), ("raggacore", 93301), ("raggacore", 93302), ("raggacore", 93303), ("raggacore", 93306), ("raggacore", 93304), ("raggacore", 93307), ("raggacore", 93309)] {
        let page = vau::styled("breakcore", w, n).unwrap().page;
        let more = page.replacen("(loop door)", "(loop break)", 1).replacen("(but bass keys)", "(but bass)", 1);
        println!("NEAR {w} {n} is {:.1} with more {:.1}", by(&page), by(&more));
    }
}
