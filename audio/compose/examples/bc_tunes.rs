//! Throwaway: what is played: flights as tape positions, top lines, forms.
use compose::vau::{self, music::What};
use std::collections::BTreeMap;
fn main() {
    if let Ok(p) = vau::page("breakcore", 59_108) {
        println!("PAGE59108 {:?}", vau::style("breakcore", 59_108));
        for l in p.lines().rev().take(14) {
            println!("PAGE59108 {l}");
        }
    }
    for n in 50_000u64..50_012 {
        let Ok(p) = vau::piece("breakcore", n) else {
            continue;
        };
        let Ok(s) = vau::song("page", &p.page, vau::shelf) else {
            continue;
        };
        let bar = s.meter.to_f64();
        for which in ["first", "again"] {
            let open = format!("(flown {which} ");
            let Some(at) = p.steps.iter().find(|x| x.said.starts_with(&open)) else {
                continue;
            };
            let end = at.from + 4.0 * bar;
            let mut tape = Vec::new();
            let mut bass = Vec::new();
            for e in &s.music.events {
                let t = e.at.to_f64();
                if t < end - 0.5 - 1e-6 || t > end - 1e-6 {
                    continue;
                }
                match &e.what {
                    What::Read(r) if e.part.as_deref() == Some("drums") => {
                        let from = r.start(e.len).map_or(0.0, |q| q.to_f64());
                        tape.push(format!(
                            "{:.0}{}{}",
                            r.cue as f64 + 16.0 * from,
                            if r.onward() { "" } else { "<" },
                            if r.cents != 0 {
                                format!("+{}", r.cents / 100)
                            } else {
                                String::new()
                            }
                        ));
                    }
                    What::Note { pitch, .. } if e.part.as_deref() == Some("bass") => {
                        bass.push(*pitch as i32)
                    }
                    _ => {}
                }
            }
            println!(
                "FLOWN {n} {} {which} bar {:.0}: tape {} bass {bass:?}",
                vau::style("breakcore", n).unwrap_or_default(),
                end / bar,
                tape.join(" ")
            );
        }
    }
    let worlds = ["lolicore", "dark", "witch", "metal", "gaze"];
    let mut had = BTreeMap::<String, u32>::new();
    let mut tally = BTreeMap::<(String, &str), BTreeMap<String, u32>>::new();
    for n in 50_100u64..50_800 {
        let w = vau::style("breakcore", n).unwrap_or_default();
        if !worlds.contains(&&*w) || *had.get(&w).unwrap_or(&0) >= 20 {
            continue;
        }
        *had.entry(w.clone()).or_default() += 1;
        let Ok(p) = vau::piece("breakcore", n) else {
            println!("ERR {n}");
            continue;
        };
        let Ok(s) = vau::song("page", &p.page, vau::shelf) else {
            continue;
        };
        let form: Vec<&str> = p.score.chart.sections.iter().map(|s| s.name).collect();
        let mut add = |what, said: String| {
            *tally
                .entry((w.clone(), what))
                .or_default()
                .entry(said)
                .or_default() += 1
        };
        add("form", form.join(" "));
        // The lead's first sixteen notes, and all the players' highest.
        for (what, who) in [("lead", Some("lead")), ("top", None)] {
            let mut at = BTreeMap::<i64, i32>::new();
            for e in &s.music.events {
                if let What::Note { pitch, .. } = e.what
                    && (who.is_none() || e.part.as_deref() == who)
                {
                    let k = (e.at.to_f64() * 960.0).round() as i64;
                    let x = at.entry(k).or_insert(0);
                    *x = (*x).max(pitch as i32);
                }
            }
            let v: Vec<(i64, i32)> = at.into_iter().take(16).collect();
            let turn: String = v
                .windows(2)
                .map(|x| match x[1].1.cmp(&x[0].1) {
                    std::cmp::Ordering::Less => 'd',
                    std::cmp::Ordering::Equal => '=',
                    _ => 'u',
                })
                .collect();
            let gaps: Vec<String> = v
                .windows(2)
                .map(|x| ((x[1].0 - x[0].0) / 60).to_string())
                .collect();
            add(
                if who.is_some() {
                    "lead contour"
                } else {
                    "top contour"
                },
                turn,
            );
            add(
                if who.is_some() {
                    "lead rhythm"
                } else {
                    "top rhythm"
                },
                gaps.join(" "),
            );
            let _ = what;
        }
    }
    for ((w, what), all) in tally {
        println!(
            "SAME {w} {what}: {} kinds, commonest {} of 20",
            all.len(),
            all.values().max().unwrap_or(&0)
        );
    }
}
