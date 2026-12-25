//! Throwaway: seconds without a drop between a song's first and last.
use compose::vau::{self, read::Form};
use std::collections::BTreeMap;
fn main() {
    let mut all = BTreeMap::<String, Vec<(f64, f64, u64)>>::new();
    for n in 50_000u64..50_600 {
        let w = vau::style("breakcore", n).unwrap_or_default();
        if all.get(&w).is_some_and(|v| v.len() >= 20) {
            continue;
        }
        let Ok(p) = vau::page("breakcore", n) else {
            println!("ERR {n}");
            continue;
        };
        let trees = vau::read::read("p", &p).unwrap_or_default();
        let num = |n: &vau::read::Node, k: usize| match n
            .list()
            .and_then(|l| l.get(k))
            .map(|x| &x.form)
        {
            Some(Form::Num(q, _)) => q.to_f64(),
            _ => 1.0,
        };
        let song: Vec<_> = trees
            .iter()
            .filter(|t| t.head() == Some("song"))
            .flat_map(|t| t.list().unwrap_or_default())
            .collect();
        let of = |h: &str| {
            song.iter()
                .find(|x| x.head() == Some(h))
                .map_or(1.0, |x| num(x, 1))
        };
        let bar = 240.0 * of("meter") / of("bpm");
        let (mut gap, mut most, mut dropped, mut total) = (0.0, 0.0f64, false, 0.0);
        for s in song.iter().filter(|x| x.head() == Some("section")) {
            let secs = num(s, 1) * bar;
            total += secs;
            if s.list().and_then(|l| l.get(2)).and_then(|x| x.word()) == Some("full") {
                if dropped {
                    most = most.max(gap);
                }
                (gap, dropped) = (0.0, true);
            } else {
                gap += secs;
            }
        }
        all.entry(w).or_default().push((most, total, n));
    }
    for (w, mut v) in all {
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mid, top) = (v.get(v.len() / 2), v.last());
        let short = v.iter().map(|x| x.1).fold(f64::MAX, f64::min);
        let long = v.iter().map(|x| x.1).fold(0.0, f64::max);
        println!(
            "GAP {w} {} songs: median {:.0} s, most {:.0} s ({}); songs last {short:.0} to {long:.0} s",
            v.len(),
            mid.map_or(0.0, |x| x.0),
            top.map_or(0.0, |x| x.0),
            top.map_or(0, |x| x.2)
        );
    }
}
