use compose::pattern::score::Part;
use compose::vau::{self, music::What};
fn main() {
    for (genre, style, count) in [
        ("thall", "deathcore", 40),
        ("thall", "void", 40),
        ("thall", "doom", 40),
        ("thall", "melodeath", 40),
        ("black metal", "raw", 40),
        ("black metal", "atmospheric", 40),
        ("black metal", "depressive", 40),
        ("dubstep", "brostep", 40),
        ("dubstep", "tearout", 40),
        ("dubstep", "riddim", 40),
        ("dubstep", "colorbass", 40),
        ("dubstep", "deep", 40),
        ("breakcore", "neurofunk", 40),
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
                if *name == "guitars"
                    && let Part::Guitars(g) = part
                {
                    let mut at: Vec<_> = g.notes.iter().map(|n| n.at).collect();
                    at.sort();
                    at.dedup();
                    println!(
                        "AXE {:?}",
                        at.iter().map(|q| q.to_f64()).collect::<Vec<_>>()
                    );
                }
            }
            println!("DONE {style} {n}");
        }
    }
}
