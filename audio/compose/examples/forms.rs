//! Scratch: how many forms a style has, by natural and by forced draws.
use compose::vau::{piece, style, styled};
use std::collections::{BTreeMap, BTreeSet};
fn form(p: &compose::vau::Piece) -> String {
    let keep = if p.page.contains("(meter 3/4)") || p.page.contains("(meter 0.75)") { 0.75 } else { 1.0 };
    let all = p.score.chart.sections.iter().map(|s| {
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        let role = s.name.split(' ').next().unwrap_or("");
        format!("{role} {:.0}", (b - a) / keep)
    });
    all.collect::<Vec<_>>().join(", ")
}
fn say(what: &str, all: &[String]) {
    let n = |v: &[String]| v.iter().collect::<BTreeSet<_>>().len();
    let ten = all.windows(10).map(n).min().unwrap_or(0);
    println!("FORMS {what}: {} in {}, {ten} in ten", n(all), all.len());
    let mut by: BTreeMap<&String, usize> = BTreeMap::new();
    all.iter().for_each(|f| *by.entry(f).or_default() += 1);
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|x| std::cmp::Reverse(x.1));
    by.iter().take(4).for_each(|(f, k)| println!("   {k} {f}"));
}
fn main() -> Result<(), String> {
    let g = "black metal";
    for s in ["depressive", "atmospheric", "raw"] {
        let own: Vec<u64> = (94_000..94_400).filter(|n| style(g, *n).as_deref() == Some(s)).take(40).collect();
        println!("numbers {s} {own:?}");
        let natural = own.iter().map(|n| piece(g, *n).map(|p| form(&p))).collect::<Result<Vec<_>, _>>()?;
        say(&format!("{s} natural"), &natural);
        let forced = |ns: &[u64]| ns.iter().map(|n| styled(g, s, *n).map(|p| form(&p))).collect::<Result<Vec<_>, _>>();
        say(&format!("{s} forced, the same numbers"), &forced(&own)?);
        for from in [93_000, 93_040, 94_000] {
            say(&format!("{s} forced from {from}"), &forced(&(from..from + 40).collect::<Vec<u64>>())?);
        }
    }
    Ok(())
}
