use compose::pattern::score::Voiced;
use compose::vau::music::What;
use compose::{pattern::score::Part, vau};
use synth::instruments::node::Kit;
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
            "gaze war witch dark metal mashcore melodic lolicore neurofunk raggacore",
        ),
        ("dubstep", "deep brostep tearout riddim colorbass"),
        ("dungeon synth", "crypt procession"),
        ("baroque", "concerto fugue"),
        ("living", "living"),
    ] {
        for style in styles.split_whitespace() {
            for n in 93040..93080 {
                dump!("ID {style} {n}");
                let song = {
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
                dump!("SWING {}", song.swing);
                let Ok((score, _)) = vau::play::score(&song) else {
                    dump!("REFUSED {style} {n} score");
                    continue;
                };
                if !matches!(genre, "trap" | "dubstep" | "witch house" | "living")
                    && style != "neurofunk"
                {
                    dump!("DONE {style} {n}");
                    continue;
                }
                for p in &song.players {
                    dump!("ROLE {} {:?}", p.name, p.chair);
                }
                for e in &song.music.events {
                    if let Some(w) = e.part.as_deref() {
                        match e.what {
                            What::Note { .. } => dump!("ASK {} Note {}", w, e.at.to_f64()),
                            What::Hit { drum, .. } => {
                                dump!("ASK {} {:?} {}", w, drum, e.at.to_f64())
                            }
                            _ => (),
                        }
                    }
                }
                for (name, part) in score.parts() {
                    if let Part::Voiced { voice, .. } = part
                        && let Some(kit) = voice.any().downcast_ref::<Voiced<Kit>>()
                    {
                        for h in &kit.notes {
                            dump!("HIT {}|{:?} {}", name, h.v.hit.drum, h.at.to_f64());
                        }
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
                    dump!("PART {name}|{t:?}");
                }
                println!("DONE {style} {n}");
                dump!("DONE {style} {n}");
            }
        }
    }
}
