use compose::pattern::score::{Part, Voiced};
use compose::vau::{self, Sound, music::What};
use synth::instruments::node;
fn main() {
    for style in ["war", "lolicore"] {
        for n in 93040..93080 {
            let p = match vau::styled("breakcore", style, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {style} {n} {e}");
                    continue;
                }
            };
            let song = vau::song("page", &p.page, vau::shelf).unwrap();
            let meter = song.meter.to_f64();
            let end = p.score.chart.end.to_f64();
            let mut scenes = Vec::new();
            let mut chords = Vec::new();
            for e in &song.music.events {
                match &e.what {
                    What::Section { role, heat, .. } => {
                        scenes.push((e.at.to_f64(), role.to_string(), *heat))
                    }
                    What::Stands(ch) => {
                        chords.push((e.at.to_f64(), (ch.root - song.key).rem_euclid(12), ch.tones))
                    }
                    _ => (),
                }
            }
            scenes.sort_by(|a, b| a.0.total_cmp(&b.0));
            chords.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (from, _, heat) = scenes.last().unwrap();
            let mut hot = 0;
            let mut peak = 0;
            let mut strict = 0;
            let mut full = 0;
            for (_, r, h) in &scenes {
                full = if r == "full" { full + 1 } else { 0 };
                strict = strict.max(full);
                hot = if r == "full" || (r == "close" && *h >= 0.62) {
                    hot + 1
                } else {
                    0
                };
                peak = peak.max(hot);
            }
            println!(
                "CASE {style} {n} {meter} {end} {from} {heat} {strict} {peak} {} {} {:?}",
                song.key,
                song.bpm,
                chords.last().unwrap()
            );
            println!("SCENES {:?}", scenes);
            println!("PRIOR {style} {n} {:?}", vau::prior(style, n, &p));
            if style != "war" || *heat < 0.62 || meter == 1. {
                continue;
            }
            for ev in &song.music.events {
                if ev.at.to_f64() >= *from && matches!(&ev.what, What::Read(_)) {
                    println!("READ {} {} {:?}", ev.at.to_f64(), ev.len.to_f64(), ev.part);
                }
            }
            let notes: Vec<_> = p
                .beats
                .iter()
                .filter(|b| b.at >= *from - 0.25)
                .map(|b| {
                    (
                        &b.who,
                        b.at,
                        match b.what {
                            Sound::Note(x) => x.round() as i32,
                            Sound::Kick => -1,
                            Sound::Snare => -2,
                            Sound::Drum => -3,
                        },
                    )
                })
                .collect();
            println!("FINAL {notes:?}");
            for (name, part) in p.score.parts() {
                let mut hits = Vec::new();
                match part {
                    Part::Voiced { voice, .. } => {
                        if let Some(kit) = voice.any().downcast_ref::<Voiced<node::Kit>>() {
                            for q in &kit.notes {
                                hits.push((
                                    q.at.to_f64(),
                                    q.len.to_f64(),
                                    if q.v.hit.drum == node::Drum::Kick {
                                        -1
                                    } else {
                                        -3
                                    },
                                ));
                            }
                        } else {
                            for (at, len, _) in voice.placed() {
                                hits.push((at.to_f64(), len.to_f64(), 0));
                            }
                        }
                    }
                    Part::Wobble(w) => {
                        for q in &w.notes {
                            hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                        }
                    }
                    Part::Pads(w) => {
                        for q in &w.notes {
                            hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                        }
                    }
                    Part::Tape { tape, .. } => {
                        for c in &tape.phrases {
                            hits.push((c.at.to_f64(), c.step.to_f64() * c.ground.len() as f64, -4));
                        }
                    }
                    Part::Guitars(g) => {
                        for q in &g.notes {
                            hits.push((q.at.to_f64(), q.len.to_f64(), q.v.pitch.get()));
                        }
                    }
                    _ => println!("OTHER {name}"),
                };
                hits.retain(|(a, l, _)| a + l >= *from - 0.25);
                if !hits.is_empty() {
                    println!("PART {name}|{hits:?}");
                }
            }
        }
    }
}
