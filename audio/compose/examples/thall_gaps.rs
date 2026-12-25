//! Throwaway: where nothing sounds in thall for more than two seconds.
use compose::vau::{self, music::What};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<u64> = (std::env::args().skip(1))
        .filter_map(|x| x.parse().ok())
        .collect();
    let mut count: BTreeMap<String, (u32, u32, u32, f64)> = BTreeMap::new();
    for n in a[0]..=a[1] {
        let style = vau::style("thall", n).unwrap_or_default();
        let c = count.entry(style.clone()).or_default();
        if c.0 >= 60 && a.len() < 3 {
            continue;
        }
        c.0 += 1;
        let page = vau::page("thall", n).unwrap();
        let song = vau::song("page", &page, vau::shelf).unwrap();
        let second = 240.0 / f64::from(song.bpm);
        let meter = song.meter.to_f64();
        let mut shut = Vec::new();
        let mut sound: Vec<(f64, f64)> = Vec::new();
        let mut parts = Vec::new();
        for e in &song.music.events {
            let (from, to) = (e.at.to_f64(), e.at.to_f64() + e.len.to_f64());
            match &e.what {
                What::Hush => shut.push((from, to, None)),
                What::Out(who) => shut.push((from, to, Some(who.clone()))),
                What::Section { role, .. } => parts.push((from, role.to_string())),
                _ => {}
            }
        }
        for e in &song.music.events {
            let from = e.at.to_f64();
            let to = match &e.what {
                What::Note { .. } => from + e.len.to_f64(),
                What::Hit { .. } => from + 0.25 / second,
                _ => continue,
            };
            let mut left = vec![(from, to)];
            for (a, b, who) in &shut {
                if who
                    .as_ref()
                    .is_some_and(|w| !w.iter().any(|w| Some(w) == e.part.as_ref()))
                {
                    continue;
                }
                left = (left.into_iter())
                    .flat_map(|(x, y)| [(x, y.min(*a)), (x.max(*b), y)])
                    .filter(|(x, y)| y > x)
                    .collect();
            }
            sound.extend(left);
        }
        sound.sort_by(|a, b| a.0.total_cmp(&b.0));
        let last = song.music.len.0.to_f64() - meter;
        let mut now = 0.0f64;
        let mut any = false;
        for (from, to) in sound {
            let long = (from.min(last) - now) * second;
            if long > 1.5 {
                let at = parts.iter().rposition(|p| p.0 <= now + 1e-6).unwrap_or(0);
                let two = long > 2.0;
                println!(
                    "GAP {n} {style} bpm {} bar {:.2} S{} {} {long:.2} s{}",
                    song.bpm,
                    now / meter + 1.0,
                    at + 1,
                    parts[at].1,
                    if two { " OVER" } else { "" }
                );
                c.1 += u32::from(two);
                any |= two;
                c.3 = c.3.max(long);
            }
            now = now.max(to);
        }
        c.2 += u32::from(any);
    }
    for (style, (songs, gaps, with, most)) in count {
        println!("COUNT {style}: {gaps} over 2 s in {with} of {songs} songs, longest {most:.2} s");
    }
}
