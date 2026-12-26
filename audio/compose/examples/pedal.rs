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
        ("trap", "ukdrill pluggnb atlanta rage phonk"),
        ("breakcore", "mashcore"),
        ("dungeon synth", "crypt procession"),
        ("witch house", "drag hex chapel static"),
    ] {
        for style in styles.split_whitespace() {
            for n in
                (93040..93080).chain([500, 503, 511, 523].into_iter().filter(|k| match style {
                    "pluggnb" => *k != 523,
                    "ukdrill" => *k == 511 || *k == 523,
                    _ => false,
                }))
            {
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
                dump!("SWINGS {}", vau::play::band_swings(&song));

                let end = song.music.len.0.to_f64();
                dump!("END {end} {}", song.meter.to_f64());
                for p in &song.players {
                    dump!("ROLE {} {:?} {:?}", p.name, p.chair, p.instrument);
                }
                for e in &song.music.events {
                    let name = e.part.as_deref().unwrap_or("-");
                    let a = e.at.to_f64();
                    let l = e.len.to_f64();
                    match &e.what {
                        What::Section { role, heat } => dump!("SEC {a} {role} {heat}"),
                        What::Hush => dump!("HUSH {a} {l}"),
                        What::Out(w) => dump!("GAP {a} {l} {w:?}"),
                        What::Hit {
                            drum: synth::instruments::node::Drum::Kick,
                            ..
                        } => dump!("K {a}"),
                        What::Note { pitch, joined, .. } => {
                            let slow = vau::turned::own(e)
                                .iter()
                                .find_map(|x| match &x.what {
                                    What::Turn {
                                        word,
                                        to: Some((v, _)),
                                        ..
                                    } if word.as_ref() == "slide" => Some(*v),
                                    _ => None,
                                })
                                .unwrap_or(-1.0);
                            let (b, m) = vau::play::swung_span(e.at, e.len, song.swing).unwrap();
                            dump!(
                                "N {name} {a} {l} {pitch} {} {slow} {} {}",
                                *joined as u8,
                                b.to_f64(),
                                m.to_f64()
                            );
                        }
                        _ => (),
                    }
                }
                let (score, said) = match vau::play::score(&song) {
                    Ok(p) => p,
                    Err(e) => {
                        dump!("REFUSED {style} {n} {}", e.0);
                        continue;
                    }
                };
                for w in said {
                    dump!("SAY {w}");
                }
                for (i, (name, part)) in score.parts().iter().enumerate() {
                    let turns = score.turned(i);
                    for t in turns.iter().filter(|t| t.word == "slide") {
                        dump!("SLIDE {name}|{:?}", t.line.points());
                    }
                    if let Part::Tape { tape, .. } = part {
                        for c in &tape.phrases {
                            dump!(
                                "TAPE {name}|{} {}",
                                c.at.to_f64(),
                                c.step.to_f64() * c.ground.len() as f64
                            );
                        }
                        continue;
                    }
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
                            .map(|(a, l, _)| (a.to_f64(), l.to_f64()))
                            .collect(),
                        Part::Wobble(w) => w
                            .notes
                            .iter()
                            .map(|q| (q.at.to_f64(), q.len.to_f64()))
                            .collect(),
                        Part::Guitars(g) => g
                            .notes
                            .iter()
                            .map(|q| (q.at.to_f64(), q.len.to_f64()))
                            .collect(),
                        Part::Pads(w) => w
                            .notes
                            .iter()
                            .map(|q| (q.at.to_f64(), q.len.to_f64()))
                            .collect(),
                        _ => {
                            dump!("OTHER {name}");
                            continue;
                        }
                    };
                    for (a, l) in t {
                        dump!("PART {name}|{a} {l}");
                    }
                }
                println!("DONE {style} {n}");
                dump!("DONE {style} {n}");
            }
        }
    }
}
