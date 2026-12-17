//! How alike a world's songs are: twelve seeds of each world written and
//! rendered, each one's draws (what the writer says it drew, its sections,
//! its hand of moves), its loudness and crest, and over its first 30 s its
//! onsets on its sixteenth grid and its chroma; then, within each world,
//! how alike every two seeds are (onsets by Jaccard, chroma by cosine).
//! With `--old DIR`, the same measures of the exports in DIR (WAV files
//! with a `.txt` sheet beside each, which gives the tempo).
//!
//! ```text
//! cargo run -p pattern --example variety -- [SEEDS [WORLD]]
//! cargo run -p pattern --example variety -- --old DIR
//! ```

use pattern::breakcore::{self, BcSettings, World};
use pattern::draw::Takes;
use pattern::lower::RATE;
use pattern::measure;
use std::collections::BTreeMap;
use std::process::ExitCode;

/// What the measures read of a song.
struct Read {
    lufs: f32,
    crest: f64,
    onsets: Vec<bool>,
    chroma: [f64; 12],
}

/// The measures of `audio` (interleaved stereo at `rate`) at `bpm`.
fn read(audio: &[f32], rate: f32, bpm: f64) -> Read {
    let mono: Vec<f32> = audio
        .chunks(2)
        .map(|f| 0.5 * f.iter().sum::<f32>())
        .collect();
    let power = mono.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / mono.len().max(1) as f64;
    let peak = mono.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    let crest = 20.0 * f64::from(peak.max(1e-9)).log10() - 10.0 * power.max(1e-12).log10();
    let head = mono
        .get(..mono.len().min((30.0 * rate) as usize))
        .unwrap_or(&[]);
    // Onsets: a sixteenth louder than the one before by 3 dB.
    let six = (f64::from(rate) * 15.0 / bpm) as usize;
    let levels: Vec<f64> = head
        .chunks(six.max(1))
        .map(|c| {
            10.0 * (c.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / c.len() as f64)
                .max(1e-12)
                .log10()
        })
        .collect();
    let onsets = (0..levels.len())
        .map(|k| {
            k > 0
                && levels.get(k).copied().unwrap_or(0.0) - levels.get(k - 1).copied().unwrap_or(0.0)
                    > 3.0
        })
        .collect();
    // Chroma: Goertzel at every MIDI note 36..96 over frames of 4096.
    let mut chroma = [0.0f64; 12];
    for frame in head.chunks(4096).step_by(2) {
        for note in 36..96 {
            let hz = 440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
            let w = 2.0 * std::f64::consts::PI * hz / f64::from(rate);
            let c = 2.0 * w.cos();
            let (mut s1, mut s2) = (0.0f64, 0.0f64);
            for x in frame {
                let s0 = f64::from(*x) + c * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            let mag = s1 * s1 + s2 * s2 - c * s1 * s2;
            if let Some(slot) = chroma.get_mut((note % 12) as usize) {
                *slot += mag.max(0.0).sqrt();
            }
        }
    }
    Read {
        lufs: dsp::measure::loudness(audio, rate),
        crest,
        onsets,
        chroma,
    }
}

fn jaccard(a: &[bool], b: &[bool]) -> f64 {
    let (mut both, mut either) = (0, 0);
    for (x, y) in a.iter().zip(b) {
        both += usize::from(*x && *y);
        either += usize::from(*x || *y);
    }
    if either == 0 {
        1.0
    } else {
        both as f64 / either as f64
    }
}

fn cosine(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = |v: &[f64; 12]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    dot / (n(a) * n(b)).max(1e-12)
}

/// How alike the songs of a set are: (mean, highest) of onsets and of
/// chroma over every two, and the pairs that are near twins in both.
fn alike(reads: &[(String, Read)]) -> Vec<String> {
    let (mut on, mut ch) = (Vec::new(), Vec::new());
    let mut twins = Vec::new();
    for (i, (na, a)) in reads.iter().enumerate() {
        for (nb, b) in reads.iter().skip(i + 1) {
            let (j, c) = (jaccard(&a.onsets, &b.onsets), cosine(&a.chroma, &b.chroma));
            on.push(j);
            ch.push(c);
            if j > 0.6 && c > 0.97 {
                twins.push(format!("{na} ~ {nb} (onsets {j:.2}, chroma {c:.3})"));
            }
        }
    }
    let stat = |v: &[f64]| {
        let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
        let most = v.iter().copied().fold(0.0f64, f64::max);
        (mean, most)
    };
    let (om, ox) = stat(&on);
    let (cm, cx) = stat(&ch);
    let mut out = vec![format!(
        "pairs: onsets mean {om:.2} highest {ox:.2}; chroma mean {cm:.3} highest {cx:.3}"
    )];
    out.extend(twins.into_iter().map(|t| format!("near twins: {t}")));
    out
}

fn ours(seeds: u64, only: Option<&str>) -> Result<(), String> {
    let rate = RATE as f32;
    let named = |w: &World| only.is_none_or(|o| format!("{w:?}").eq_ignore_ascii_case(o));
    for world in World::ALL.into_iter().filter(named) {
        println!("\n## {world:?}\n");
        println!(
            "| seed | bpm | mode | lead break | other | kick | lead | sections (bars) | hand (moves) | LUFS | crest |"
        );
        println!("|---|---|---|---|---|---|---|---|---|---|---|");
        let mut reads = Vec::new();
        for seed in 1..=seeds {
            let set = BcSettings {
                world: Some(world),
                ..BcSettings::default()
            };
            let s = breakcore::breakcore(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
            let said: BTreeMap<&str, String> = s.drawn().iter().cloned().collect();
            let get = |k: &str| said.get(k).cloned().unwrap_or_default();
            let form: Vec<String> = (s.chart.sections.iter())
                .map(|x| {
                    format!(
                        "{} {:.0}",
                        x.name,
                        x.span.to().to_f64() - x.span.from().to_f64()
                    )
                })
                .collect();
            let mut hand: BTreeMap<String, usize> = BTreeMap::new();
            for c in s.moves() {
                let k = format!("{:?}", c.what);
                let k = k.split([' ', '{']).next().unwrap_or("").to_lowercase();
                *hand.entry(k).or_default() += 1;
            }
            let hand: Vec<String> = hand.iter().map(|(k, n)| format!("{k} {n}")).collect();
            let audio = measure::render(&s, 0.0).map_err(|e| e.to_string())?;
            let r = read(&audio, rate, s.chart.bpm.get());
            println!(
                "| {seed} | {} | {} | {} | {} | {} | {} | {}: {} | {} | {:.1} | {:.1} |",
                s.chart.bpm.get(),
                get("mode"),
                get("lead break"),
                get("other break"),
                get("kick"),
                get("lead"),
                get("form"),
                form.join(", "),
                hand.join(", "),
                r.lufs,
                r.crest
            );
            reads.push((format!("{seed}"), r));
        }
        println!();
        for line in alike(&reads) {
            println!("{line}");
        }
    }
    Ok(())
}

fn old(dir: &str) -> Result<(), String> {
    let mut reads = Vec::new();
    println!("| export | bpm | sheet | LUFS | crest |");
    println!("|---|---|---|---|---|");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "wav"))
        .collect();
    paths.sort();
    for p in paths {
        let sheet = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default();
        let lower = sheet.to_lowercase();
        let bpm = lower
            .split("tempo")
            .nth(1)
            .and_then(|t| {
                t.split(|c: char| !c.is_ascii_digit() && c != '.')
                    .find(|x| !x.is_empty())
            })
            .and_then(|x| x.parse::<f64>().ok())
            .unwrap_or(170.0);
        let first = sheet
            .lines()
            .find(|l| l.contains("Form"))
            .unwrap_or("")
            .chars()
            .take(110)
            .collect::<String>();
        let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
        let audio = play::wav::decode(&bytes)?;
        let r = read(&audio, 44_100.0, bpm);
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        println!(
            "| {name} | {bpm} | {first} | {:.1} | {:.1} |",
            r.lufs, r.crest
        );
        reads.push((name, r));
    }
    println!();
    for line in alike(&reads) {
        println!("{line}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [flag, dir] if flag == "--old" => old(dir),
        [n, rest @ ..] if rest.len() <= 1 => n
            .parse()
            .map_err(|_| format!("{n}: not a count"))
            .and_then(|n| ours(n, rest.first().map(String::as_str))),
        [] => ours(12, None),
        _ => Err("usage: variety [SEEDS [WORLD]] | --old DIR".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("variety: {e}");
            ExitCode::FAILURE
        }
    }
}
