//! Scratch: a world's songs, page and played notes. `sheet WORLD FIRST COUNT [rewrites]`
use compose::vau::{Sound, styled};
const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (first, count): (u64, u64) = (args[1].parse().unwrap(), args[2].parse().unwrap());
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
