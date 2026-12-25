//! Throwaway: two marks by their first definitions, before and now.
#![allow(clippy::all)]
use compose::vau::{self, eval, music::What, play::Song, read};
use std::collections::BTreeMap;
use std::rc::Rc;

fn old(name: &str) -> Option<String> {
    Some(match name {
        "baroque" => include_str!("old/baroque.vau").into(),
        "baroque-fugue" => include_str!("old/fugue.vau").into(),
        "baroque-concerto" => include_str!("old/concerto.vau").into(),
        _ => return vau::shelf(name),
    })
}

fn old_page(n: u64) -> Result<String, String> {
    let g = "baroque";
    let mut ev = eval::Eval::new(Box::new(old));
    ev.song.seed = seed::mix(seed::from_text(g), n);
    ev.number = n;
    ev.book = seed::from_text(g);
    let here = eval::Here {
        names: Rc::new(eval::Names::default()),
        world: Rc::new(eval::World::default()),
    };
    let e = |f: read::Fault| f.to_string();
    ev.learn(vau::WORDS, &here).map_err(e)?;
    ev.text(g, &old(g).unwrap(), &here).map_err(e)?;
    let call = read::read(g, "(write)").map_err(e)?;
    match ev.eval(&call[0], &here).map_err(e)? {
        eval::Value::Code(c) => Ok(read::page(&c.list().unwrap()[1..].to_vec())),
        _ => Err("no page".into()),
    }
}

fn marks(n: u64, s: &Song, concerto: bool) -> (bool, bool, f64) {
    let mut parts: BTreeMap<String, Vec<(f64, f64, f32)>> = BTreeMap::new();
    let mut sections = Vec::new();
    for e in &s.music.events {
        let (at, len) = (e.at.to_f64(), e.len.to_f64());
        match &e.what {
            What::Note { pitch, .. } => {
                let who = e.part.as_deref().unwrap_or("").to_owned();
                parts.entry(who).or_default().push((at, len, *pitch));
            }
            What::Section { role, .. } => sections.push((role.to_string(), at, at + len)),
            _ => {}
        }
    }
    for v in parts.values_mut() {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    }
    let end = sections.last().unwrap().2;
    let mut held = true;
    for who in [
        "treble", "alto", "tenor", "violins", "violas", "cellos", "bass",
    ] {
        let Some(v) = parts.get(who) else { continue };
        let l = v.last().unwrap();
        let on = (l.2.round() as i32 - s.key).rem_euclid(12);
        if !(matches!(on, 0 | 3 | 4 | 7) && l.1 >= 0.5) {
            held = false;
            let inst = format!(
                "{:?}",
                s.players
                    .iter()
                    .find(|p| &*p.name == who)
                    .map(|p| &p.instrument)
            );
            let tail: Vec<String> = v[v.len().saturating_sub(4)..]
                .iter()
                .map(|x| {
                    format!(
                        "{:.2}+{:.2}={}",
                        x.0,
                        x.1,
                        (x.2 as i32 - s.key).rem_euclid(12)
                    )
                })
                .collect();
            println!(
                "   B8 {n} {who} {} on +{on}, song ends {end:.2}: {}",
                &inst[..inst.len().min(60)],
                tail.join(" ")
            );
        }
    }
    if !concerto {
        return (held, true, 0.0);
    }
    let none = Vec::new();
    let keys = parts.get("keys").unwrap_or(&none);
    let (mut struck, mut worst) = (true, 0.0f64);
    for (role, a, b) in &sections {
        let late = b - (b - a) / 4.0;
        struck &= keys.iter().any(|k| k.0 >= late - 1e-6 && k.0 < *b);
        let mut upto = *a;
        for k in keys.iter().filter(|k| k.0 >= a - 1e-6 && k.0 < *b) {
            if k.0 - upto > worst {
                worst = k.0 - upto;
            }
            upto = upto.max(k.0 + k.1);
        }
        if b - upto > worst {
            worst = b - upto;
        }
        if b - upto > 0.6 {
            println!("   B7 {n} {role} {a:.1}..{b:.1}: keys stop at {upto:.2}");
        }
    }
    (held, struck, worst)
}

fn main() {
    for (name, before) in [("BEFORE", true), ("NOW", false)] {
        println!("== {name}");
        for want in ["fugue", "concerto"] {
            let (mut all, mut held, mut struck, mut silent, mut n) = (0, 0, 0, 0, 500);
            let mut worst = 0.0f64;
            while all < 60 {
                n += 1;
                if vau::style("baroque", n - 1).as_deref() != Some(want) {
                    continue;
                }
                let n = n - 1;
                let (page, shelf): (_, fn(&str) -> Option<String>) = if before {
                    (old_page(n), old)
                } else {
                    (vau::page("baroque", n), vau::shelf)
                };
                let song =
                    page.and_then(|p| vau::song("page", &p, shelf).map_err(|e| e.to_string()));
                all += 1;
                match song {
                    Ok(s) => {
                        let m = marks(n, &s, want == "concerto");
                        held += u32::from(m.0);
                        struck += u32::from(m.1);
                        silent += u32::from(m.2 > 0.6);
                        worst = worst.max(m.2);
                    }
                    Err(e) => println!("   {n} refused {e}"),
                }
            }
            println!(
                "{name} {want}: old B8 {held}/{all}; old B7 {struck}/{all}; keys silent over 0.6 bar {silent}/{all}, longest {worst:.2} bars; last song {n}"
            );
        }
    }
}
