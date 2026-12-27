//! Scratch: what trap and witch house play, song by song, and how loud a few are.
use compose::pattern::measure;
use compose::vau;
use std::hash::{DefaultHasher, Hash, Hasher};

const BOOKS: [(&str, &str); 9] = [
    ("trap", "atlanta"),
    ("trap", "phonk"),
    ("trap", "pluggnb"),
    ("trap", "rage"),
    ("trap", "ukdrill"),
    ("witch house", "chapel"),
    ("witch house", "drag"),
    ("witch house", "hex"),
    ("witch house", "static"),
];

fn main() {
    for (genre, style) in BOOKS {
        for n in 0..100 {
            let p = match vau::styled(genre, style, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("REFUSED {style} {n} {e}");
                    continue;
                }
            };
            let mut h = DefaultHasher::new();
            format!("{:?} {:?}", p.beats, p.score.chart.end).hash(&mut h);
            println!("BEATS {style} {n} {:016x}", h.finish());
        }
    }
    for three in BOOKS.chunks(3) {
        std::thread::scope(|s| {
            let all: Vec<_> = three
                .iter()
                .map(|(genre, style)| {
                    s.spawn(move || {
                        let mut out = String::new();
                        for n in 0..2 {
                            let p = vau::styled(genre, style, n).unwrap();
                            let audio = measure::render(&p.score, 0.0).unwrap();
                            let rate = compose::pattern::lower::RATE as f32;
                            let bpm = p.score.chart.bpm.get();
                            out += &format!(
                                "LOUD {style} {n} {:.2}",
                                dsp::measure::loudness(&audio, rate)
                            );
                            for s in &p.score.chart.sections {
                                let bars = (s.span.from().to_f64(), s.span.to().to_f64());
                                out +=
                                    &format!(" {:.2}", measure::loudness(&audio, rate, bpm, bars));
                            }
                            out.push('\n');
                        }
                        out
                    })
                })
                .collect();
            for t in all {
                print!("{}", t.join().unwrap());
            }
        });
    }
}
