//! Throwaway: a critic's dump of five worlds' songs. It fails to print.

use super::*;
use crate::vau::eval::{Eval, Here, Names, Value, World};
use crate::vau::music::Music;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::rc::Rc;

fn shelf_for(w: &'static str) -> impl Fn(&str) -> Option<String> + Clone + 'static {
    move |name: &str| match name {
        "worlds" => Some(format!("(let dialect '{w})")),
        _ => books::shelf(name),
    }
}

fn written(w: &'static str, number: u64) -> Result<String, String> {
    let shelf = shelf_for(w);
    let text = shelf("breakcore").ok_or("no breakcore")?;
    let mut ev = Eval::new(Box::new(shelf));
    ev.song.seed = seed::mix(seed::from_text("breakcore"), number);
    ev.number = number;
    ev.book = seed::from_text("breakcore");
    let here = Here {
        names: Rc::new(Names::default()),
        world: Rc::new(World::default()),
    };
    let told = |f: crate::vau::read::Fault| format!("{number}: {f}");
    ev.learn(crate::vau::WORDS, &here).map_err(told)?;
    ev.text("breakcore", &text, &here).map_err(told)?;
    let call = read("breakcore", "(write)").map_err(told)?;
    match ev.eval(&call[0], &here).map_err(told)? {
        Value::Code(c) => {
            let all = c.list().unwrap_or_default().iter().skip(1).cloned();
            Ok(page(&crate::vau::metre::fitted(all.collect())))
        }
        other => Err(format!("{number}: wrote {}", other.kind())),
    }
}

fn after(page: &str, key: &str, n: usize) -> String {
    page.find(key)
        .map(|i| {
            page[i..]
                .chars()
                .take(n)
                .collect::<String>()
                .replace('\n', " ")
        })
        .unwrap_or_default()
}

fn of_part(s: &Song, who: &str) -> Music {
    Music {
        len: s.music.len,
        events: (s.music.events.iter())
            .filter(|e| e.part.as_deref() == Some(who))
            .cloned()
            .collect(),
        told: Vec::new(),
    }
}

fn kind_of(text: &str, role: &str) -> &'static str {
    if text.contains("scene-chopped") {
        "switch"
    } else if text.contains("scene-stabbed") {
        "assault"
    } else if text.contains("(deck (loop tape))") {
        "finale"
    } else {
        match role {
            "rise" => "build",
            "still" => "relief",
            "open" => "open",
            "close" => "close",
            "quiet" if text.contains("(over other-way)") => "bridge",
            "quiet" => "ride",
            _ => "full?",
        }
    }
}

#[test]
fn critic_dump() {
    let mut out = String::new();
    let parts = ["drums", "kick", "bass", "lead", "keys", "pad", "deck"];
    let mut seeds: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let mut hands: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for w in ["melodic", "mashcore", "lolicore", "neurofunk", "raggacore"] {
        let mut by_kind: BTreeMap<&str, (f64, BTreeMap<&str, f64>, f64, f64)> = BTreeMap::new();
        let _ = writeln!(out, "===== {w}");
        for n in 500..520u64 {
            let page = match written(w, n) {
                Ok(p) => p,
                Err(e) => {
                    let _ = writeln!(out, "{n} WRITE FAIL {e}");
                    continue;
                }
            };
            let s = match song("page", &page, shelf_for(w)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(out, "{n} PLAY FAIL {e}");
                    continue;
                }
            };
            seeds.entry(n).or_default().push(after(&page, "(seed ", 12));
            hands
                .entry(n)
                .or_default()
                .push(after(&page, "(phrase cutting", 400));
            if n == 500 {
                let _ = writeln!(out, "--- page {w} 500 (first 140 lines)");
                for l in page.lines().take(140) {
                    let _ = writeln!(out, "| {}", l.chars().take(220).collect::<String>());
                }
            }
            let drums = of_part(&s, "drums");
            let any = crate::vau::tape::edits("any", &drums)
                .unwrap_or_default()
                .replace('|', "");
            let any: Vec<char> = any.chars().collect();
            let mut starts: Vec<(i64, String)> = Vec::new();
            for e in &s.music.events {
                if let What::Section { role, .. } = &e.what {
                    starts.push(((e.at.to_f64() * 16.0) as i64, role.to_string()));
                }
            }
            let texts: Vec<&str> = page.split("(section ").skip(1).collect();
            let end = (s.music.len.0.to_f64() * 16.0) as i64;
            let mut form = Vec::new();
            for (k, (at, role)) in starts.iter().enumerate() {
                let to = starts.get(k + 1).map_or(end, |x| x.0);
                let bars = ((to - at) / 16).max(1) as f64;
                let kind = kind_of(texts.get(k).copied().unwrap_or(""), role);
                form.push(format!("{kind}{}", (to - at) / 16));
                let e = by_kind.entry(kind).or_default();
                e.0 += 1.0;
                for p in parts {
                    let m = of_part(&s, p);
                    let c = (m.events.iter())
                        .filter(|x| {
                            let t = (x.at.to_f64() * 16.0) as i64;
                            t >= *at
                                && t < to
                                && matches!(
                                    x.what,
                                    What::Note { .. } | What::Read(_) | What::Hit { .. }
                                )
                        })
                        .count() as f64;
                    *e.1.entry(p).or_default() += c / bars;
                }
                let edits = (*at..to)
                    .filter(|i| any.get(*i as usize) == Some(&'x'))
                    .count() as f64;
                e.2 += edits / bars;
                let holes = (*at..to)
                    .filter(|i| any.get(*i as usize).is_some_and(|c| *c != '.'))
                    .count() as f64;
                e.3 += holes / (bars * 16.0);
            }
            let _ = writeln!(
                out,
                "{n} {} {} {} | {} | theme {}",
                after(&page, "(bpm ", 9),
                after(&page, "(key ", 22),
                after(&page, "(meter ", 10),
                form.join(" "),
                after(&page, "(phrase theme", 160)
            );
            let _ = writeln!(
                out,
                "    players {}",
                after(&page, "(players", 700)
                    .split_whitespace()
                    .filter(|x| !x.starts_with('(') || x.len() > 3)
                    .take(60)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
        let _ = writeln!(
            out,
            "--- {w} by scene kind: sections; per bar onsets of {parts:?}; drum edits a bar; share edited"
        );
        for (k, (c, ps, e, h)) in &by_kind {
            let row: Vec<String> = parts
                .iter()
                .map(|p| format!("{:.1}", ps.get(p).unwrap_or(&0.0) / c))
                .collect();
            let _ = writeln!(
                out,
                "  {k:<8} {c:>3} {} | {:.2} | {:.2}",
                row.join(" "),
                e / c,
                h / c
            );
        }
    }
    let _ = writeln!(out, "===== seeds by number across worlds");
    for (n, s) in &seeds {
        let _ = writeln!(out, "{n} {s:?}");
    }
    let _ = writeln!(out, "===== cutting hands by number, same across worlds?");
    for (n, h) in &hands {
        let same = h.windows(2).all(|w| w[0] == w[1]);
        let _ = writeln!(
            out,
            "{n} same {same} {}",
            h.first()
                .map(|x| x.chars().take(200).collect::<String>())
                .unwrap_or_default()
        );
    }
    panic!("{out}");
}

#[test]
fn critic_cuts_across_worlds() {
    let mut out = String::new();
    let mut same = (0usize, 0usize);
    let mut other = (0usize, 0usize);
    let mut firsts: BTreeMap<(u64, &str), Vec<String>> = BTreeMap::new();
    for n in 500..512u64 {
        for w in ["melodic", "mashcore", "lolicore", "neurofunk", "raggacore"] {
            let Ok(page) = written(w, n) else { continue };
            let Ok(s) = song("page", &page, shelf_for(w)) else {
                continue;
            };
            let drums = of_part(&s, "drums");
            let any = crate::vau::tape::edits("any", &drums)
                .unwrap_or_default()
                .replace('|', "");
            let mut starts: Vec<(i64, String)> = Vec::new();
            for e in &s.music.events {
                if let What::Section { role, .. } = &e.what {
                    starts.push(((e.at.to_f64() * 16.0) as i64, role.to_string()));
                }
            }
            let texts: Vec<&str> = page.split("(section ").skip(1).collect();
            let end = (s.music.len.0.to_f64() * 16.0) as i64;
            let mut seen: Vec<&str> = Vec::new();
            for (k, (at, role)) in starts.iter().enumerate() {
                let to = starts.get(k + 1).map_or(end, |x| x.0);
                let text = texts.get(k).copied().unwrap_or("");
                let kind = kind_of(text, role);
                if seen.contains(&kind) {
                    continue;
                }
                seen.push(kind);
                let bars: Vec<String> = (0..((to - at) / 16).min(4))
                    .map(|b| any.chars().skip((*at + 16 * b) as usize).take(16).collect())
                    .collect();
                let drumline = text
                    .split("(drums")
                    .nth(1)
                    .map(|x| x.split_whitespace().take(6).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                firsts.entry((n, kind)).or_default().push(bars.join("|"));
                if n < 503 && matches!(kind, "open" | "switch" | "assault") {
                    let _ = writeln!(
                        out,
                        "{n} {w:<9} {kind:<7} bar {:>3} {} | drums{}",
                        at / 16 + 1,
                        bars.join("|"),
                        drumline
                    );
                }
            }
        }
    }
    // (The same kind of scene, first heard, the same number in two worlds; and
    // two numbers apart in one world.)
    let keys: Vec<(u64, &str)> = firsts.keys().copied().collect();
    for (n, kind) in &keys {
        let a = &firsts[&(*n, *kind)];
        for i in 0..a.len() {
            for j in i + 1..a.len() {
                same.1 += 1;
                same.0 += usize::from(a[i] == a[j]);
            }
        }
        if let Some(b) = firsts.get(&(n + 1, *kind)) {
            for x in a {
                for y in b {
                    other.1 += 1;
                    other.0 += usize::from(x == y);
                }
            }
        }
    }
    let _ = writeln!(
        out,
        "identical edits of a kind's first scene: same number, two worlds {same:?}; next number {other:?}"
    );
    panic!("{out}");
}
