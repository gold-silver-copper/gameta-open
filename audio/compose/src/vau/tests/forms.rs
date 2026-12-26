//! Scratch: how many forms forty songs of a style have.
use super::super::{GENRES, page, style};
use super::scenes;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn forms() {
    std::thread::scope(|sc| {
        for genre in GENRES {
            sc.spawn(move || {
                let mut by: BTreeMap<String, Vec<u64>> = BTreeMap::new();
                for n in 94_000..94_600u64 {
                    let v = by.entry(style(genre, n).unwrap_or_default()).or_default();
                    if v.len() < 40 { v.push(n); }
                }
                let mut out = String::new();
                for (kind, numbers) in &by {
                    let mut told: [Vec<String>; 4] = Default::default();
                    let (mut new, mut count) = (0, 0);
                    for n in numbers {
                        let p = page(genre, *n).unwrap();
                        new += usize::from(p.contains("(rewrite "));
                        let all = scenes(&p);
                        count += all.len();
                        let say = |f: &dyn Fn(&super::Scene) -> String| all.iter().map(f).collect::<Vec<_>>().join(" ");
                        told[0].push(say(&|s| format!("{} {}", s.role, s.bars)));
                        told[1].push(say(&|s| s.role.clone()));
                        told[2].push(say(&|s| format!("{}", s.bars)));
                        told[3].push(say(&|s| {
                            let mut who: Vec<String> = s.lines.iter().map(|l| l.head().map_or_else(|| l.to_string(), str::to_owned)).filter(|w| !matches!(&**w, "over" | "out" | "breath" | "rewrite" | "at")).collect();
                            who.sort();
                            format!("{} {} {}", s.role, s.bars, who.join("+"))
                        }));
                    }
                    let different = |v: &Vec<String>| v.iter().collect::<BTreeSet<_>>().len();
                    let mut most: BTreeMap<&String, usize> = BTreeMap::new();
                    for f in &told[0] { *most.entry(f).or_default() += 1; }
                    let top = most.values().max().copied().unwrap_or(0);
                    // How many forms ten songs in a row have, at the least.
                    let ten = told[0].windows(10).map(|w| w.iter().collect::<BTreeSet<_>>().len()).min().unwrap_or(0);
                    out += &format!("FORM {genre}|{kind}|{}|{new}|{}|{}|{}|{}|{top}|{ten}|{:.1}\n", numbers.len(), different(&told[0]), different(&told[1]), different(&told[2]), different(&told[3]), count as f64 / numbers.len().max(1) as f64);
                }
                println!("{out}");
            });
        }
    });
    panic!("(printed)");
}
