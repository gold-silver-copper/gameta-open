use compose::{pattern::score::Part, vau};
use synth::instruments::Kind;
fn main() {
    use std::io::Write;
    let mut output = std::fs::File::create("drums.txt").unwrap();
    drop(output);
    let mut output = std::fs::OpenOptions::new()
        .append(true)
        .open("drums.txt")
        .unwrap();
    macro_rules! dump{($($t:tt)*)=>{{let line=format!($($t)*);writeln!(output,"{}",line).unwrap();}}}
    for (genre, styles) in [
        ("thall", "melodeath deathcore doom void"),
        ("black metal", "raw atmospheric depressive"),
        ("trap", "atlanta ukdrill pluggnb phonk rage"),
        ("witch house", "hex drag chapel static"),
        (
            "breakcore",
            "gaze war witch dark metal mashcore melodic lolicore neurofunk raggacore rag_old",
        ),
        ("dubstep", "deep brostep tearout riddim colorbass"),
        ("dungeon synth", "crypt procession"),
        ("baroque", "concerto fugue"),
        ("living", "living"),
    ] {
        for style in styles.split_whitespace() {
            for n in 93040..93080 {
                dump!("ID {style} {n}");
                let song = if style == "rag_old" {
                    vau::old_rag(n)
                } else {
                    let p = if genre == "living" {
                        vau::page(genre, n)
                    } else {
                        vau::page_as(genre, style, n)
                    };
                    let Ok(page) = p else {
                        dump!("REFUSED {style} {n} page");
                        continue;
                    };
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    page.hash(&mut h);
                    dump!("PAGE {}", h.finish());
                    vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())
                };
                let Ok(song) = song else {
                    dump!("REFUSED {style} {n} song");
                    continue;
                };
                dump!("BPM {}", song.bpm);
                let Ok((score, _)) = vau::play::score(&song) else {
                    dump!("REFUSED {style} {n} score");
                    continue;
                };
                if matches!(genre, "trap" | "witch house" | "dubstep") {
                    for p in &song.players {
                        if p.chair != Kind::Bass {
                            continue;
                        }
                        for (name, part) in score.parts() {
                            if name.split_whitespace().next() != Some(p.name.as_ref()) {
                                continue;
                            }
                            let t: Vec<_> = match part {
                                Part::Voiced { voice, .. } => voice
                                    .placed()
                                    .into_iter()
                                    .map(|(a, _, _)| a.to_f64())
                                    .collect(),
                                Part::Wobble(w) => w.notes.iter().map(|q| q.at.to_f64()).collect(),
                                Part::Guitars(g) => g.notes.iter().map(|q| q.at.to_f64()).collect(),
                                Part::Pads(w) => w.notes.iter().map(|q| q.at.to_f64()).collect(),
                                _ => {
                                    dump!("OTHER {name}");
                                    continue;
                                }
                            };
                            dump!("BASS {name}|{t:?}");
                        }
                    }
                }
                println!("DONE {style} {n}");
                dump!("DONE {style} {n}");
            }
        }
    }
}
