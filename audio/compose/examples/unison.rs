use compose::{
    pattern::{
        lower::RATE,
        measure::render,
        score::{Part, Score, Voiced},
    },
    vau,
};
use dsp::measure::{db, loudness, power};
use std::collections::BTreeMap;
use synth::instruments::node::{self, Listed, pad};
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    for g in vau::GENRES {
        for n in 61000..61100 {
            if !args.is_empty() && !args.contains(&format!("{}-{n}", g.replace(' ', "_"))) {
                continue;
            }
            let song = vau::piece(g, n).unwrap();
            let score = &song.score;
            let style = vau::style(g, n).unwrap();
            let measure = g == "breakcore" && matches!(n, 61047 | 61059 | 61066 | 61021 | 61022);
            let mut guitars = Score::new(score.chart.clone());
            for (who, p) in score.parts() {
                let tag = format!("{style} {n} {who}");
                let overlaps = |notes: Vec<_>, reason: &str| {
                    let mut same = Vec::new();
                    let mut short = Vec::new();
                    for w in notes.windows(2) {
                        let [(a, d), (b, _)] = w else {
                            continue;
                        };
                        if a == b {
                            same.push(*a);
                        } else if *a + *d > *b + 1e-8 {
                            short.push((*a, *d, *b));
                        }
                    }
                    if !same.is_empty() || !short.is_empty() {
                        println!(
                            "overlap {tag} {reason} n={} same={} {:?} short={} {:?}",
                            notes.len(),
                            same.len(),
                            same.first(),
                            short.len(),
                            short.first()
                        );
                    }
                };
                match p {
                    Part::Pads(x) => {
                        let Some(preset) = pad::PRESETS
                            .iter()
                            .find(|a| a.pad == x.setting && a.restrike == pad::Restrike::Continues)
                        else {
                            continue;
                        };
                        let mut ends = BTreeMap::new();
                        let mut adds = Vec::new();
                        for note in &x.notes {
                            let at = note.at.to_f64();
                            let h = note.v.pitch.get();
                            if let Some(end) = ends.insert(h, at + note.len.to_f64())
                                && at - end < 0.1
                            {
                                adds.push((at, h, at - end));
                            }
                        }
                        println!(
                            "cloud {tag} {} n={} repeated={} first={:?}",
                            preset.name,
                            x.notes.len(),
                            adds.len(),
                            adds.first()
                        );
                        if measure {
                            let mut solo = Score::new(score.chart.clone());
                            solo.pads(who, x.clone()).unwrap();
                            let r = render(&solo, 5.).unwrap();
                            println!(
                                "solo {tag} {:.4} {:.4}",
                                loudness(&r, RATE as f32),
                                db(power(&r))
                            );
                        }
                    }
                    Part::Guitars(x) if x.guitar.patch.choke => {
                        let mut notes = x
                            .notes
                            .iter()
                            .map(|n| (n.at.to_f64(), n.len.to_f64()))
                            .collect::<Vec<_>>();
                        if !x.guitar.patch.single {
                            notes.dedup_by(|a, b| a.0 == b.0);
                        } else if measure {
                            guitars.guitars(who, x.clone()).unwrap();
                        }
                        overlaps(
                            notes,
                            if x.guitar.patch.single {
                                "single"
                            } else {
                                "choke"
                            },
                        );
                    }
                    Part::Wobble(x) => overlaps(
                        x.notes
                            .iter()
                            .map(|n| (n.at.to_f64(), n.len.to_f64()))
                            .collect(),
                        "wobble",
                    ),
                    Part::Voiced { voice, .. } => {
                        macro_rules! check {
                            ($k:ty) => {
                                if let Some(x) = voice.any().downcast_ref::<Voiced<$k>>()
                                    && x.recipe.mono()
                                {
                                    overlaps(
                                        x.notes
                                            .iter()
                                            .map(|n| (n.at.to_f64(), n.len.to_f64()))
                                            .collect(),
                                        stringify!($k),
                                    );
                                }
                            };
                        }
                        check!(node::Band);
                        check!(node::Gabber);
                        check!(node::Brass);
                        check!(node::Woodwind);
                    }
                    _ => (),
                }
            }
            if measure {
                if !guitars.parts().is_empty() {
                    let r = render(&guitars, 5.).unwrap();
                    println!(
                        "strings {style} {n} {:.4} {:.4}",
                        loudness(&r, RATE as f32),
                        db(power(&r))
                    );
                }
                let r = render(score, 5.).unwrap();
                println!(
                    "mix {style} {n} {:.4} {:.4}",
                    loudness(&r, RATE as f32),
                    db(power(&r))
                );
            }
        }
    }
}
