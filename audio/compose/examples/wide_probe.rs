//! Scratch: how often the pad's width would jump, tied to each of these players.
use compose::vau;
fn main() {
    for n in 96001..96011u64 {
        let page = vau::page_as("witch house", "chapel", n).unwrap();
        let at = page.find("(hands close)").unwrap();
        for who in ["asis", "drums", "growl", "low808"] {
            let mine = match who {
                "asis" => page.clone(),
                _ => format!("{}(wide (while {who} 2 1.3)) {}", &page[..at], &page[at..]),
            };
            let made = vau::song("page", &mine, vau::shelf)
                .map_err(|e| e.to_string())
                .and_then(|s| vau::play::score(&s).map_err(|e| e.0));
            let s = match made {
                Ok(s) => s,
                Err(e) => {
                    println!("WIDE {n} {who} refused {e}");
                    continue;
                }
            };
            let Some((_, p)) = s.0.parts().iter().find(|p| p.0 == "organ") else {
                println!("WIDE {n} {who} no organ");
                continue;
            };
            let Some(line) = &p.out().wide else {
                println!("WIDE {n} {who} still {}", p.out().track.width);
                continue;
            };
            let pts: Vec<(f64, f32)> = line.points().iter().map(|p| (p.0.to_f64(), p.1)).collect();
            let value = |t: f64| {
                let k = pts.partition_point(|p| p.0 <= t);
                if k == 0 {
                    return pts[0].1;
                }
                let a = pts[k - 1];
                pts.get(k).map_or(a.1, |b| {
                    a.1 + (b.1 - a.1) * (((t - a.0) / (b.0 - a.0).max(1e-9)) as f32)
                })
            };
            for x in &s.0.chart.sections {
                let (from, to) = (x.span.from().to_f64(), x.span.to().to_f64());
                let steps = ((to - from) * 64.0) as usize;
                let v: Vec<bool> = (0..steps)
                    .map(|k| value(from + (k as f64 + 0.5) / 64.0) > 1.65)
                    .collect();
                let on = v.iter().filter(|x| **x).count() as f64 / v.len().max(1) as f64;
                let jumps = v.windows(2).filter(|w| w[0] != w[1]).count();
                println!(
                    "WIDE {n} {who} {} {:.0} on {:.2} jumps {jumps}",
                    x.name.replace(' ', "-"),
                    to - from,
                    on
                );
            }
        }
    }
}
