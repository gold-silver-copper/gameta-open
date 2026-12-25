//! Throwaway: bars of baroque songs, voice by voice.
use compose::vau::{self, music::What};
use std::collections::BTreeMap;
fn name(p: f32) -> String {
    vau::ground::name(p.round() as i32)
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (from, to): (u64, u64) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let full: u64 = a[2].parse().unwrap();
    for n in from..to {
        let style = vau::style("baroque", n).unwrap_or_default();
        let page = match vau::page("baroque", n) {
            Ok(p) => p,
            Err(e) => {
                println!("#### {n} REFUSED {e}");
                continue;
            }
        };
        let t = std::time::Instant::now();
        let song = match vau::song("page", &page, vau::shelf) {
            Ok(s) => s,
            Err(e) => {
                println!("#### {n} {style} REFUSED {e}");
                if n < from + full {
                    println!("{page}");
                }
                continue;
            }
        };
        let ms = t.elapsed().as_millis();
        println!(
            "#### {n} {style} {} bars, {ms} ms",
            song.music.len.0.to_f64()
        );
        if n >= from + full {
            continue;
        }
        println!("{page}");
        let mut bars: BTreeMap<(i64, String), Vec<(f64, f64, f32)>> = BTreeMap::new();
        let mut heads: BTreeMap<i64, String> = BTreeMap::new();
        for e in &song.music.events {
            let at = e.at.to_f64();
            let bar = at.floor() as i64;
            match &e.what {
                What::Section { role, heat } => {
                    heads
                        .entry(bar)
                        .or_default()
                        .push_str(&format!("[{role} {heat}] "));
                }
                What::Stands(c) => {
                    heads.entry(bar).or_default().push_str(&format!("{c} "));
                }
                What::Note { pitch, .. } => {
                    let who = e.part.as_deref().unwrap_or("-").to_owned();
                    let b = (at - bar as f64) * 4.0;
                    bars.entry((bar, who))
                        .or_default()
                        .push((b, e.len.to_f64() * 4.0, *pitch));
                }
                _ => {}
            }
        }
        let end = bars.keys().map(|k| k.0 + 1).max().unwrap_or(0);
        for b in 0..end {
            println!(
                "bar {} {}",
                b + 1,
                heads.get(&b).cloned().unwrap_or_default()
            );
            for p in &song.players {
                if let Some(v) = bars.get(&(b, p.name.to_string())) {
                    let mut v = v.clone();
                    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let l: Vec<String> = v
                        .iter()
                        .map(|x| format!("{:.2}:{}/{:.2}", x.0, name(x.2), x.1))
                        .collect();
                    println!("   {:<8}{}", p.name, l.join(" "));
                }
            }
        }
    }
}
