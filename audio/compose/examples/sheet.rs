//! Scratch: a world's songs, page and played notes. `sheet WORLD FIRST COUNT [rewrites]`
use compose::vau::{Sound, styled};
const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (first, count): (u64, u64) = (args[1].parse().unwrap(), args[2].parse().unwrap());
    if args.get(3).is_some_and(|a| a == "sound") {
        for n in first..first + count {
            heard(&args[0], n);
        }
        return;
    }
    if args.get(3).is_some_and(|a| a == "mix") {
        for n in first..first + count {
            mixed(&args[0], n);
        }
        return;
    }
    if args.get(3).is_some_and(|a| a == "render") {
        for n in first..first + count {
            let p = styled("breakcore", &args[0], n).unwrap();
            let audio = compose::pattern::measure::render(&p.score, 5.0).unwrap();
            let out = format!("{}-{n}.wav", args[0]);
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&out)).unwrap();
            w.push(&audio).and_then(|()| w.finish()).unwrap();
            println!(
                "RENDERED {out} {} s",
                audio.len() / 2 / compose::pattern::lower::RATE as usize
            );
        }
        return;
    }
    let mut times = Vec::new();
    for world in args[0].split(',') {
        for n in first..first + count {
            let t = std::time::Instant::now();
            let _ = compose::vau::page_as("breakcore", world, n);
            let paged = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let p = match styled("breakcore", world, n) {
                Ok(p) => p,
                Err(e) => {
                    println!("==== {world} {n} REFUSED {e}");
                    continue;
                }
            };
            let secs = t.elapsed().as_secs_f64();
            times.push(secs);
            println!("PAGED {world} {n} {paged:.3} of {secs:.3}");
            let lines = p.page.lines().count();
            println!(
                "==== {world} {n} {} (written in {secs:.3} s, {lines} lines)",
                p.name
            );
            if args.len() > 3 {
                println!("{}", p.page);
                for v in &p.versions {
                    println!("at {:.2} {}\n{}", v.from, v.said, v.text);
                }
            }
            let meter = match p.page.split_once("(meter ") {
                Some((_, r)) if r.starts_with("3/4") => 0.75,
                Some((_, r)) if r.starts_with("7/8") => 0.875,
                _ => 1.0,
            };
            let bpm = p.score.chart.bpm.get();
            println!(
                "---- played: {:.0} s",
                p.score.chart.end.to_f64() * 240.0 / bpm
            );
            for s in &p.score.chart.sections {
                let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
                println!("## {} bars {:.0}-{:.0}", s.name, a / meter + 1.0, b / meter);
                for v in p.versions.iter().filter(|v| v.from >= a && v.from < b) {
                    println!("   bar {:.0} {}", (v.from - a) / meter + 1.0, v.said);
                }
                let mut who: Vec<&str> = p.beats.iter().map(|b| b.who.as_str()).collect();
                who.sort_unstable();
                who.dedup();
                for w in who {
                    let mut line = String::new();
                    let mut any = false;
                    for k in 0..((b - a) / meter).round() as i64 {
                        let from = a + k as f64 * meter;
                        for x in p.beats.iter().filter(|x| x.who == w) {
                            let at = ((x.at - from) * 32.0).round() / 2.0;
                            if at < 0.0 || at >= 16.0 * meter {
                                continue;
                            }
                            any = true;
                            line += &match x.what {
                                Sound::Kick => format!("K{at} "),
                                Sound::Snare => format!("S{at} "),
                                Sound::Drum => ". ".into(),
                                Sound::Note(m) => {
                                    let m = m.round() as i64;
                                    let name = NAMES[m.rem_euclid(12) as usize];
                                    format!("{name}{}@{at} ", m / 12 - 1)
                                }
                            };
                        }
                        line += "| ";
                    }
                    if any {
                        println!("{w}: {line}");
                    }
                }
            }
        }
    }
    times.sort_by(f64::total_cmp);
    if let (Some(mid), Some(worst)) = (times.get(times.len() / 2), times.last()) {
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "TIMES {} songs: mean {mean:.3} median {mid:.3} worst {worst:.3}",
            times.len()
        );
    }
}

/// The end of a song as it sounds: the kit's strokes in ms from the beat, and the
/// level of the drums alone and of everybody, beat by beat over the close.
fn heard(world: &str, n: u64) {
    use compose::pattern::score::{Part, Voiced};
    let p = styled("breakcore", world, n).unwrap();
    let song = compose::vau::song("page", &p.page, compose::vau::shelf).unwrap();
    let bpm = p.score.chart.bpm.get();
    let last = p.score.chart.sections.last().unwrap();
    let (a, b) = (last.span.from().to_f64(), last.span.to().to_f64());
    println!("==== sound {world} {n}: close {a}..{b} at {bpm}");
    for (name, part) in p.score.parts() {
        if let Part::Voiced { voice, .. } = part
            && let Some(kit) = (voice.any()).downcast_ref::<Voiced<synth::instruments::node::Kit>>()
        {
            for x in kit.notes.iter().filter(|x| x.at.to_f64() > b - 2.5) {
                let at = x.at.to_f64();
                let ms = (at - at.round()) * 240_000.0 / bpm;
                println!(
                    "{name} {:?} bar {} {ms:+.2} ms vel {:.2}",
                    x.v.hit.drum,
                    at.round() + 1.0,
                    x.v.vel.get()
                );
            }
        }
    }
    let mut alone = song.clone();
    alone
        .music
        .events
        .retain(|e| e.part.as_deref().is_none_or(|w| w == "drums"));
    alone.press = (0.0, 0.0);
    let drums = compose::vau::play::score(&alone).unwrap().0;
    let rate = compose::pattern::lower::RATE as f64;
    for (what, score) in [("drums", &drums), ("all", &p.score)] {
        let audio = compose::pattern::measure::render(score, 3.0).unwrap();
        let level = |from: f64, to: f64| {
            let k = |x: f64| 2 * (x * 240.0 / bpm * rate) as usize;
            let part = audio.get(k(from)..k(to).min(audio.len())).unwrap_or(&[]);
            let power = part.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
            10.0 * (power / part.len().max(1) as f64).max(1e-12).log10()
        };
        for bar in a as usize..b as usize + 1 {
            let beats: Vec<String> = (0..8)
                .map(|k| bar as f64 + f64::from(k) / 8.0)
                .map(|t| format!("{:6.1}", level(t, t + 0.125)))
                .collect();
            println!("{what} bar {}: {}", bar + 1, beats.join(" "));
        }
        if what == "all" && b - a == 9.0 {
            let near: Vec<String> = (-4..12)
                .map(|k| b - 2.0 + f64::from(k) * 0.01 * bpm / 240.0)
                .map(|t| format!("{:5.1}", level(t, t + 0.01 * bpm / 240.0)))
                .collect();
            println!("10 ms steps from -40 ms: {}", near.join(" "));
        }
    }
}

/// How loud each player is alone in each section, and how much tape the deck runs.
fn mixed(world: &str, n: u64) {
    use compose::pattern::measure;
    let p = styled("breakcore", world, n).unwrap();
    let song = compose::vau::song("page", &p.page, compose::vau::shelf).unwrap();
    let rate = compose::pattern::lower::RATE as f32;
    let names: Vec<String> = (p.score.chart.sections.iter())
        .map(|s| format!("{:>6}", s.name))
        .collect();
    println!("==== mix {world} {n}\n{:<8}{}", "", names.join(""));
    for who in &song.players {
        let mut alone = song.clone();
        (alone.music.events).retain(|e| e.part.is_none() || e.part.as_ref() == Some(&who.name));
        alone.press = (0.0, 0.0);
        let score = compose::vau::play::score(&alone).unwrap().0;
        let audio = measure::render(&score, 1.0).unwrap();
        let bpm = score.chart.bpm.get();
        let each: Vec<String> = (score.chart.sections.iter())
            .map(|s| {
                let bars = (s.span.from().to_f64(), s.span.to().to_f64());
                format!("{:>6.1}", measure::loudness(&audio, rate, bpm, bars))
            })
            .collect();
        println!("{:<8}{}", who.name, each.join(""));
        if &*who.name == "deck" {
            let end = score.chart.end.to_f64();
            let fours: Vec<String> = (0..(end / 4.0) as usize)
                .map(|k| (4.0 * k as f64, 4.0 * (k + 1) as f64))
                .map(|b| format!("{:.0}", measure::loudness(&audio, rate, bpm, b)))
                .collect();
            println!("deck, each four: {}", fours.join(" "));
        }
    }
}
