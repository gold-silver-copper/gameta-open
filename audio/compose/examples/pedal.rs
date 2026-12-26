use compose::pattern::score::Part;
use compose::vau::{self, music::What};
fn main() {
    for (genre, style, count) in [
        ("breakcore", "neurofunk", 40),
        ("breakcore", "mashcore", 40),
        ("breakcore", "metal", 40),
        ("witch house", "drag", 40),
        ("dubstep", "brostep", 40),
        ("dubstep", "tearout", 40),
        ("dubstep", "riddim", 40),
        ("dubstep", "colorbass", 40),
        ("dubstep", "deep", 40),
        ("trap", "phonk", 40),
        ("trap", "pluggnb", 40),
        ("trap", "atlanta", 40),
        ("trap", "ukdrill", 40),
        ("trap", "rage", 40),
        ("witch house", "hex", 40),
        ("witch house", "chapel", 40),
        ("witch house", "static", 40),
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
                if let Part::Tape { tape, .. } = part {
                    for cut in &tape.phrases {
                        if !song.music.events.iter().any(|e| {
                            matches!(&e.what,What::Section {role,..} if role.as_ref()=="full")
                                && e.at == cut.at
                        }) {
                            continue;
                        }
                        let Some(&step) = cut.ground.first() else {
                            continue;
                        };
                        let at = step as f64 / 16.;
                        let mut first = 1.;
                        let mut kick = 1.;
                        for (a, m) in &tape.take.marks {
                            let x = a.to_f64() - at;
                            if (0.0..0.03125).contains(&x) {
                                first = f64::min(first, x);
                                if matches!(m, compose::pattern::score::Mark::Kick) {
                                    kick = f64::min(kick, x);
                                }
                            }
                        }
                        let p = cut.plays.iter().find(|p| p.step == 0);
                        println!(
                            "CUT {}|{} {} {} {} {:?}",
                            name,
                            cut.at.to_f64(),
                            step,
                            first,
                            kick,
                            p
                        );
                    }
                }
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
            for (name, part) in score.parts() {
                let role = name.split_whitespace().next().unwrap();
                if !matches!(
                    role,
                    "sub" | "growl" | "wub" | "held" | "drums" | "kick" | "low808"
                ) {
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
            for role in ["sub", "growl", "wub", "drums", "kick", "low808"] {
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
