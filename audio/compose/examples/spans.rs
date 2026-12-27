//! Scratch: how far a black metal tune goes, in degrees, in all it becomes.
use compose::vau::{
    self, Sound,
    read::{Node, read},
};
use std::collections::BTreeMap;

fn degrees(n: &Node, out: &mut Vec<i64>) {
    let Some(l) = n.list() else { return };
    if n.head() == Some("tune") {
        for note in &l[1..] {
            if let Some(d) = note.list().and_then(|x| x.first()) {
                out.extend(d.to_string().parse::<i64>().ok());
            }
        }
    } else {
        l.iter().for_each(|x| degrees(x, out));
    }
}

fn main() -> Result<(), String> {
    for style in ["raw", "atmospheric", "depressive"] {
        for n in 0..200 {
            let p = vau::styled("black metal", style, n)?;
            let key = p
                .page
                .split("(key ")
                .nth(1)
                .and_then(|k| k.split(')').next());
            let mut span = Vec::new();
            for phrase in ["theme", "motif", "line"] {
                let mut all = Vec::new();
                for t in read("p", &p.page).map_err(|e| e.to_string())? {
                    let l = t.list().unwrap_or_default();
                    if t.head() == Some("phrase") && l[1].word() == Some(phrase) {
                        degrees(&t, &mut all);
                    }
                }
                for v in p.versions.iter().filter(|v| v.phrase == phrase) {
                    for t in read("v", &v.text).map_err(|e| e.to_string())? {
                        degrees(&t, &mut all);
                    }
                }
                span.push(format!(
                    "{phrase}:{:?}:{:?}",
                    all.iter().min(),
                    all.iter().max()
                ));
            }
            let mut who: BTreeMap<&str, (f32, f32)> = BTreeMap::new();
            for b in &p.beats {
                if let Sound::Note(m) = b.what {
                    let w = who.entry(&b.who).or_insert((m, m));
                    *w = (w.0.min(m), w.1.max(m));
                }
            }
            let song = vau::play::instruments();
            let hired: Vec<String> = (p.page.lines())
                .filter(|l| {
                    l.contains("sound-of-") || l.contains("(players") || l.contains("(level")
                })
                .flat_map(|l| {
                    l.split(['(', ')', ' '])
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|w| {
                    song.contains(w)
                        || w.starts_with("sound-of-")
                        || [
                            "bow", "upper", "held", "wall", "mate", "guitars", "bass", "drums",
                        ]
                        .contains(&w.as_str())
                })
                .collect();
            println!(
                "@@ {style} {n} | {} | {} | {who:?} | {hired:?}",
                key.unwrap_or(""),
                span.join(" ")
            );
        }
    }
    Ok(())
}
