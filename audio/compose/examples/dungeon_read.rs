//! Throwaway: what is played in songs of dungeon synth, bar by bar.
use compose::vau::{self, music::What};
use std::collections::BTreeMap;
type Lines = BTreeMap<String, Vec<(f64, f64, f32)>>;

fn main() {
    let a: Vec<u64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    for n in a[0]..=a[1] {
        let page = vau::page("dungeon synth", n).unwrap();
        println!("==== {n}");
        for l in page.split("(section").next().unwrap().lines() {
            println!("  | {l}");
        }
        let s = match vau::song("page", &page, vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                println!("REFUSED {e}");
                continue;
            }
        };
        let m = s.meter.to_f64();
        let mut told: Vec<String> = Vec::new();
        for (k, c) in s.music.events.iter().enumerate() {
            let What::Section { role, heat } = &c.what else {
                continue;
            };
            let (from, len) = (c.at.to_f64(), c.len.to_f64());
            println!(
                "-- {k} {role} {heat:.2} {:.0} bars from {:.0}",
                len / m,
                from / m
            );
            let mut who: Lines = BTreeMap::new();
            let mut hits: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            for e in &s.music.events {
                let at = e.at.to_f64();
                if at < from - 1e-9 || at >= from + len - 1e-9 {
                    continue;
                }
                let part = e.part.as_deref().unwrap_or("?").to_owned();
                match &e.what {
                    What::Note { pitch, .. } => {
                        who.entry(part)
                            .or_default()
                            .push((at - from, e.len.to_f64(), *pitch))
                    }
                    What::Hit { .. } => hits.entry(part).or_default().push(at - from),
                    What::Out(w) => println!("   out {w:?} at {:.1}", (at - from) / m),
                    What::Hush => println!("   hush at {:.1}", (at - from) / m),
                    _ => {}
                }
            }
            for (w, h) in hits {
                println!(
                    "   {w}: {} strokes, {:.1} a bar",
                    h.len(),
                    h.len() as f64 / (len / m)
                );
            }
            for (w, mut v) in who {
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let mut out = String::new();
                let show = (len / m).round().min(16.0) as usize;
                for b in 0..show {
                    let (lo, hi) = (b as f64 * m - 1e-6, (b + 1) as f64 * m - 1e-6);
                    let mut was = -1.0;
                    for x in v.iter().filter(|x| x.0 >= lo && x.0 < hi) {
                        let p = vau::ground::name(x.2.round() as i32);
                        if (x.0 - was).abs() < 1e-6 {
                            out.push_str(&format!("+{p}"));
                        } else {
                            out.push_str(&format!(" {p}:{}", (x.1 * 400.0).round() / 100.0));
                        }
                        was = x.0;
                    }
                    out.push_str(" |");
                }
                let line = format!("{w}:{out}");
                match told.iter().position(|t| *t == line) {
                    Some(i) => println!("   {w}: as line {i} ({} notes)", v.len()),
                    None => {
                        println!("   [{}] {line}", told.len());
                        told.push(line);
                    }
                }
            }
        }
    }
}
