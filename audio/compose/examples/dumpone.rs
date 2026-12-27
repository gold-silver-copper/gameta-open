//! Scratch: what the drums have in some bars of one song.
use compose::pattern::score::{Part, Voice as _};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let g = a[0].replace('_', " ");
    let n: u64 = a[1].parse().unwrap();
    let (from, to): (f64, f64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let p = compose::vau::piece(&g, n).unwrap();
    println!("ONE style {}", compose::vau::style(&g, n).unwrap_or_default());
    for l in p.page.lines() {
        println!("ONE PAGE {l}");
    }
    for s in &p.steps {
        if s.to > from - 1.0 && s.from < to {
            println!("ONE STEP {:.3}-{:.3} {:?} SAID {} WROTE {}", s.from + 1.0, s.to + 1.0, s.who, s.said.chars().take(300).collect::<String>(), s.wrote.chars().take(400).collect::<String>());
        }
    }
    println!("ONE VERSIONS {}", p.versions.len());
    for (i, v) in p.versions.iter().enumerate() {
        println!("ONE VERSION {i} {} from {:.3} {}", v.phrase, v.from + 1.0, v.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>());
    }
    for l in &p.lit {
        if l.to > from - 1.0 && l.from < to && l.who.as_deref() == Some("drums") {
            println!("ONE LIT {:.4}-{:.4} line {} col {} version {:?}", l.from + 1.0, l.to + 1.0, l.line, l.col, l.version);
        }
    }
    for b in &p.beats {
        if b.at >= from - 1.0 && b.at < to {
            println!("ONE BEAT {:.4} {} {:?}", b.at + 1.0, b.who, b.what);
        }
    }
    for (name, part) in p.score.parts() {
        match part {
            Part::Tape { tape, .. } => {
                println!("ONE TAPE {name} bpm {:?} length {:?} fit {:?} inside {} marks {:?}", tape.take.bpm, tape.take.length, tape.fit, tape.inside, tape.take.marks.iter().map(|m| (m.0.to_f64(), m.1)).collect::<Vec<_>>());
                for c in &tape.phrases {
                    let at = c.at.to_f64();
                    let end = at + c.step.to_f64() * c.ground.len() as f64;
                    if end > from - 1.0 && at < to {
                        println!("ONE CUTS {name} from {:.3} to {:.3} step {:.4} ground {:?} plays {:?}", at + 1.0, end + 1.0, c.step.to_f64(), c.ground, c.plays);
                    }
                }
            }
            Part::Voiced { voice, .. } => {
                let own: Vec<_> = voice.placed().iter().map(|x| (x.0.to_f64() + 1.0, x.1.to_f64(), x.2)).filter(|x| x.0 >= from && x.0 < to + 1.0).collect();
                println!("ONE VOICE {name} {own:?}");
            }
            _ => println!("ONE OTHER {name}"),
        }
    }
}
