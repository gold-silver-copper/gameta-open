//! One whole generated song, as it comes out of the master, to a WAV file,
//! with what it measures: its length, its loudness and true peak, its level
//! a second at a time (RMS of the mono sum: the median, the loud and the
//! quiet seconds) and its crest, and each section's loudness.
//!
//! ```text
//! cargo run -p pattern --example song -- GENRE[:STYLE] SEED OUT.wav
//! cargo run -p pattern --example song -- trap:haunted 2 haunted.wav
//! ```
//!
//! Refuses to write over a file that is there.

use compose::pattern::draw::{Group, Takes};
use compose::pattern::lower::RATE;
use compose::pattern::measure;
use compose::pattern::score::{Part, Score};
use compose::pattern::settings::{Kind, Settings, Value};
use compose::pattern::{breakcore, dubstep, thall, trap};
use std::path::Path;
use std::process::ExitCode;

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
}

/// What `audio` measures, as lines.
fn measures<G: Group>(score: &Score<G>, audio: &[f32]) -> Vec<String> {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let mono: Vec<f64> = audio
        .chunks(2)
        .map(|f| 0.5 * f64::from(f.iter().sum::<f32>()))
        .collect();
    let second = RATE as usize;
    let mut rms: Vec<f32> = mono
        .chunks(second)
        .filter(|c| c.len() == second)
        .map(|c| db((c.iter().map(|x| x * x).sum::<f64>() / c.len() as f64).sqrt()) as f32)
        .collect();
    rms.sort_by(f32::total_cmp);
    let all = db((mono.iter().map(|x| x * x).sum::<f64>() / mono.len().max(1) as f64).sqrt());
    let peak = db(mono.iter().fold(0.0f64, |m, x| m.max(x.abs())));
    let mut out = vec![
        format!(
            "{:.1} s at {bpm} bpm, {:.1} bars",
            audio.len() as f64 / 2.0 / f64::from(rate),
            score.chart.end.to_f64()
        ),
        format!(
            "{:.1} LUFS, true peak {:.1} dBTP; RMS {all:.1} dBFS (seconds: median {:.1}, p95 {:.1}, p10 {:.1}); crest {:.1} dB",
            dsp::measure::loudness(audio, rate),
            dsp::measure::true_peak(audio).max(1e-9).log10() * 20.0,
            measure::percentile(&rms, 0.5),
            measure::percentile(&rms, 0.95),
            measure::percentile(&rms, 0.10),
            peak - all,
        ),
    ];
    for p in score.parts() {
        if let (name, _, Part::Tape { tape, .. }) = p {
            let take = tape.take.bpm.get();
            let record = 12.0 * (bpm / take).log2();
            let fit = match tape.fit {
                compose::pattern::score::Fit::Record => format!("{record:.2} semitones up as a record"),
                compose::pattern::score::Fit::Hybrid { semis } => {
                    format!("{semis:.2} semitones up, the rest of the way ({record:.2}) in grains")
                }
            };
            out.push(format!("{name}: a take at {take} bpm, heard {fit}"));
            let mut edits: std::collections::BTreeMap<String, usize> = Default::default();
            let plays = (tape.phrases.iter()).flat_map(|c| c.plays.iter());
            for e in plays.flat_map(|pl| pl.edits.iter()) {
                let kind = format!("{e:?}");
                let kind = kind.split([' ', '(']).next().unwrap_or("").to_string();
                *edits.entry(kind).or_default() += 1;
            }
            let count = tape.phrases.iter().map(|c| c.plays.len()).sum::<usize>();
            out.push(format!("  {count} plays edited: {edits:?}"));
        }
    }
    let band = |side: usize, lo: f32, hi: f32| -> Vec<f32> {
        use dsp::Part as _;
        let (mut h1, mut h2) = (
            dsp::Biquad::highpass(rate, lo, 0.707),
            dsp::Biquad::highpass(rate, lo, 0.707),
        );
        let (mut l1, mut l2) = (
            dsp::Biquad::lowpass(rate, hi, 0.707),
            dsp::Biquad::lowpass(rate, hi, 0.707),
        );
        (audio.chunks(2))
            .map(|f| {
                let x = match side {
                    0 => f.first().copied().unwrap_or(0.0),
                    1 => f.get(1).copied().unwrap_or(0.0),
                    _ => 0.5 * f.iter().sum::<f32>(),
                };
                l2.run(l1.run(h2.run(h1.run(x))))
            })
            .collect()
    };
    let (sub, mids, top) = (
        band(2, 20.0, 60.0),
        band(2, 1_200.0, 4_000.0),
        band(2, 4_000.0, 8_000.0),
    );
    let (top_l, top_r) = (band(0, 4_000.0, 8_000.0), band(1, 4_000.0, 8_000.0));
    let rms = |x: &[f32], a: f64, b: f64| -> f64 {
        let (i, j) = (measure::frame(a, bpm, rate), measure::frame(b, bpm, rate));
        let x = x.get(i..j.min(x.len())).unwrap_or(&[]);
        db((x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt())
    };
    out.push("  section    bars          LUFS   20-60Hz 1.2-4k 4-8k  (dB RMS; 4-8k R-L)".into());
    for s in &score.chart.sections {
        let (a, b) = (s.span.from().to_f64(), s.span.to().to_f64());
        out.push(format!(
            "  {:<10} {a:>5.0}..{b:<5.0} {:>6.1} {:>7.1} {:>6.1} {:>5.1} ({:+.1})",
            s.name,
            measure::loudness(audio, rate, bpm, (a, b)),
            rms(&sub, a, b),
            rms(&mids, a, b),
            rms(&top, a, b),
            rms(&top_r, a, b) - rms(&top_l, a, b),
        ));
    }
    out
}

fn settings<S: Settings>(style: Option<&str>) -> Result<S, String> {
    let mut set = S::default();
    let Some(style) = style else {
        return Ok(set);
    };
    for (field, spec) in S::FIELDS {
        if (spec.path.ends_with(".style") || spec.path.ends_with(".world"))
            && let Kind::Choice { names } = spec.kind
            && let Some(i) = names.iter().position(|s| s.replace(' ', "") == style)
        {
            set.set(*field, Value::Choice(i))
                .map_err(|e| e.to_string())?;
            return Ok(set);
        }
    }
    Err(format!("unknown style {style}"))
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let [genre, seed, out] = args else {
        return Err("usage: song GENRE[:STYLE] SEED OUT.wav".into());
    };
    let seed: u64 = seed.parse().map_err(|_| format!("{seed}: not a seed"))?;
    let (name, style) = genre
        .split_once(':')
        .map_or((genre.as_str(), None), |(n, s)| (n, Some(s)));
    let style = match style {
        Some("witch") => Some("witchhouse"),
        Some("gaze") => Some("blackgaze"),
        Some("war") => Some("warmetal"),
        other => other,
    };
    match name {
        "breakcore" => write(
            genre,
            seed,
            out,
            breakcore::breakcore(&Takes::of(seed), &settings(style)?),
        ),
        "dubstep" => write(
            genre,
            seed,
            out,
            dubstep::dubstep(&Takes::of(seed), &settings(style)?),
        ),
        "thall" | "metal" => write(
            genre,
            seed,
            out,
            thall::thall(&Takes::of(seed), &settings(style)?),
        ),
        "trap" => write(
            genre,
            seed,
            out,
            trap::trap(&Takes::of(seed), &settings(style)?),
        ),
        "baroque" | "blackmetal" | "black-metal" | "dungeonsynth" | "dungeon-synth" => {
            let canonical = match name {
                "blackmetal" => "black metal",
                "dungeonsynth" => "dungeon synth",
                other => other,
            };
            let spec = compose::pattern::tower::styles::resolve(
                canonical,
                style,
                None,
                compose::pattern::tower::lens::HybridMode::None,
                None,
                seed,
            )
            .ok_or_else(|| format!("{name}: unknown genre"))?;
            let arr = compose::pattern::tower::compose::compose(&spec, seed, None)
                .map_err(|e| e.to_string())?;
            let band = spec.band.build_for(&arr.plan, seed);
            let (score, _) = band.perform(&arr).map_err(|e| e.to_string())?;
            write(genre, seed, out, Ok(score))
        }
        other => Err(format!("{other}: no such genre here")),
    }
}

fn write<G: Group>(
    genre: &str,
    seed: u64,
    out: &str,
    score: Result<Score<G>, compose::pattern::time::Refused>,
) -> Result<(), String> {
    let score = score.map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    let audio = measure::render(&score, 2.0).map_err(|e| e.to_string())?;
    let elapsed = start.elapsed().as_secs_f64();
    let length = audio.len() as f64 / (2.0 * f64::from(RATE));
    println!("{genre} {seed}: render {elapsed:.3} s ({:.4} s/s)", elapsed / length);
    let path = Path::new(out);
    let mut w =
        synth::play::wav::Writer::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
    w.push(&audio)
        .and_then(|()| w.finish())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{genre} {seed} -> {}", path.display());
    let drew: Vec<String> = (score.drawn().iter())
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
    println!("drew {}", drew.join(", "));
    for line in measures(&score, &audio) {
        println!("{line}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("song: {e}");
            ExitCode::FAILURE
        }
    }
}
