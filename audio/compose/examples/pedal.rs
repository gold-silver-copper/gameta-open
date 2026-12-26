use compose::pattern::score::Part;
use compose::vau::{self, music::What};
fn main() {
    for (genre, style, count) in [
        ("dubstep", "brostep", 40),
        ("dubstep", "tearout", 40),
        ("dubstep", "riddim", 40),
        ("dubstep", "colorbass", 40),
        ("dubstep", "deep", 40),
    ] {
        for n in 93040..93040 + count {
            println!("ID {style} {n}");
            let Ok(page) = vau::page_as(genre, style, n) else {
                println!("REFUSED {style} {n} page");
                continue;
            };
            let Ok(song) = vau::song("page", &page, vau::shelf) else {
                println!("REFUSED {style} {n} song");
                continue;
            };
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&page, &mut hash);
            println!(
                "CLOCK {} {} {}",
                song.bpm,
                song.meter.to_f64(),
                std::hash::Hasher::finish(&hash)
            );
            for e in &song.music.events {
                if let What::Section { role, .. } = &e.what {
                    println!("SC {} {} {}", e.at.to_f64(), role, e.by.line);
                }
            }
            println!(
                "ASK {:?}",
                vau::tape::strokes(&song.music)
                    .unwrap()
                    .iter()
                    .filter_map(
                        |(at, d, _)| (*d == synth::instruments::node::Drum::Kick).then_some(*at)
                    )
                    .collect::<Vec<_>>()
            );
            let Ok((score, _)) = vau::play::score(&song) else {
                println!("REFUSED {style} {n} score");
                continue;
            };
            for (name, part) in score.parts() {
                let role = name.split_whitespace().next().unwrap();
                if !matches!(role, "sub" | "growl" | "wub" | "held" | "drums") {
                    continue;
                }
                let times: Vec<f64> = match part {
                    Part::Voiced { voice, .. } => {
                        if let Some(kit)=voice.any().downcast_ref::<compose::pattern::score::Voiced<synth::instruments::node::Kit>>(){kit.notes.iter().filter(|q|q.v.hit.drum==synth::instruments::node::Drum::Kick).map(|q|q.at.to_f64()).collect()}else{voice.placed().iter().map(|q|q.0.to_f64()).collect()}
                    }
                    Part::Wobble(w) => w.notes.iter().map(|q| q.at.to_f64()).collect(),
                    Part::Pads(w) => w.notes.iter().map(|q| q.at.to_f64()).collect(),
                    _ => continue,
                };
                println!("PLACED {role} {times:?}");
            }
            for role in ["sub", "growl", "wub", "drums"] {
                let asked: Vec<_> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_deref() == Some(role)
                            && matches!(
                                e.what,
                                What::Note { .. }
                                    | What::Hit {
                                        drum: synth::instruments::node::Drum::Kick,
                                        ..
                                    }
                            )
                    })
                    .map(|e| e.at.to_f64())
                    .collect();
                println!("WROTE {role} {asked:?}");
            }
            println!("DONE {style} {n}");
        }
    }
}
