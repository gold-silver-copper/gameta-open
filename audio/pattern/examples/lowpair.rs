//! A judge for the cure put where a song's kick and sub meet: the same
//! written song lowered with no cure, with the sub ducked under the kick,
//! with the two split at a crossover and with the quieter of the two
//! yielding where they oppose, each read the same way, side by side.
//! Where the duck or the yield costs bottom it is read once more with
//! that much given back to the pair.
//!
//! ```text
//! cargo run --release -p pattern --example lowpair -- GENRE[:STYLE] SEED
//! ```
//!
//! What it reads, of the kick and the sub each rendered alone (the other
//! still sounding into the meeting, its own strip closed; mono; through a
//! master that does nothing), and of the mix:
//!
//! 1 the pair stroke by stroke: over the eighth note each kick starts, the
//!   30 to 120 Hz level of kick and sub together against the louder of the
//!   two alone as they are with no cure. The strokes read are fixed with
//!   no cure on (both sound in the eighth, over -50 dB, neither 12 dB
//!   under the other), so a cure cannot make the count smaller;
//! 2 the bottom: the 30 to 120 Hz level of the pair's sum over the hard
//!   sections;
//! 3 what must not move: the mix's true peak, loudness and hard-section
//!   crest, and the kick stem's peak.
//!
//! A cure is good where 1 is better, 2 is not a decibel down and 3 has
//! not moved.

use dsp::lowend::Cure;
use pattern::draw::{Group, Takes};
use pattern::lower::{self, RATE, Tapes};
use pattern::measure;
use pattern::score::{Part, Score};
use pattern::settings::{Kind, Settings, Value};
use pattern::teach;
use pattern::{breakcore, dubstep, thall, trap};
use std::process::ExitCode;
use std::time::Instant;

/// `score` rendered with the parts at `muted` left out, two samples a
/// frame, two seconds past its end.
fn render<G: Group>(score: &Score<G>, muted: &[usize]) -> Result<Vec<f32>, String> {
    let (song, _) = lower::lower_seen(score, muted, false, None, &mut Tapes::default())
        .map_err(|e| e.to_string())?;
    let rate = RATE as f32;
    let end = measure::frame(score.chart.end.to_f64(), score.chart.bpm.get(), rate)
        + 2 * RATE as usize;
    let late = song.latency() as usize;
    let all = mixer::render(&song, end + late, 2).map_err(|e| format!("{e:?}"))?;
    let ch = (all.len() / (end + late).max(1)).max(1);
    Ok(all
        .chunks(ch)
        .skip(late)
        .flat_map(|f| {
            [
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            ]
        })
        .collect())
}

/// One lowering of the song, heard: the kick and the sub alone (mono, as
/// they are and in 30 to 120 Hz), and the mix.
struct Heard {
    name: String,
    cure: Cure,
    lift: f32,
    kick: Vec<f32>,
    kick_low: Vec<f32>,
    sub_low: Vec<f32>,
    mix: Vec<f32>,
}

/// `score` with `cure` and `lift` where its kick and its sub meet, heard.
fn heard<G: Group>(score: &Score<G>, cure: Cure, lift: f32) -> Result<Heard, String> {
    let rate = RATE as f32;
    let score = score.cured(cure, lift);
    let mix = render(&score, &[])?;
    // (The stems: every other part left out, the pair's other half still
    // sounding into the meeting with its own strip closed, the master
    // doing nothing.)
    let others: Vec<usize> = (score.parts().iter().enumerate())
        .filter(|(_, p)| p.0 != "kick" && p.0 != "sub")
        .map(|(i, _)| i)
        .collect();
    let alone = |closed: &str| -> Result<Vec<f32>, String> {
        let mut s = score.silenced(closed).map_err(|e| e.to_string())?;
        s.chart.desk.master = dsp::MasterSettings {
            shelf_db: 0.0,
            ratio: 1.0,
            makeup_db: 0.0,
            drive: 0.0,
            ceiling_db: -0.1,
            ..s.chart.desk.master
        };
        Ok(teach::mono(&render(&s, &others)?))
    };
    let (kick, sub) = (alone("sub")?, alone("kick")?);
    let low = |x: &[f32]| teach::band(x, rate, Some(30.0), Some(120.0));
    let name = match cure {
        Cure::Off => "off".to_string(),
        Cure::Start => "start".to_string(),
        Cure::Duck => format!("duck {lift:+.1}"),
        Cure::Split => format!("split {lift:+.1}"),
        Cure::Yield => format!("yield {lift:+.1}"),
    };
    Ok(Heard {
        name,
        cure,
        lift,
        kick_low: low(&kick),
        sub_low: low(&sub),
        kick,
        mix,
    })
}

/// The frames the kick part's strokes start on.
fn strokes<G: Group>(score: &Score<G>) -> Vec<usize> {
    let (bpm, rate) = (score.chart.bpm.get(), RATE as f32);
    let mut at: Vec<usize> = (score.parts().iter())
        .filter(|p| p.0 == "kick")
        .filter_map(|p| match &p.2 {
            Part::Voiced { voice, .. } => Some(voice.placed()),
            _ => None,
        })
        .flatten()
        .map(|(at, _, _)| measure::frame(at.to_f64(), bpm, rate))
        .collect();
    at.sort_unstable();
    at.dedup();
    at
}

/// What is read of one lowering.
struct Read {
    /// Each fixed stroke's pair against the louder alone with no cure (dB).
    pair: Vec<f64>,
    /// The pair's sum in the band over the hard sections (dB).
    bottom: f64,
    peak: f64,
    lufs: f64,
    crest: f64,
    kick_peak: f64,
    unsteady: f64,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// The spread (standard deviation) of `v`.
fn spread(v: &[f64]) -> f64 {
    let m = mean(v);
    mean(&v.iter().map(|x| (x - m) * (x - m)).collect::<Vec<_>>()).sqrt()
}

/// What `h` reads: `fixed` are the strokes read (each its first frame and
/// the power of the louder alone there with no cure), `hard` the hard
/// sections in frames, `eighth` and `beat` in frames.
fn read(h: &Heard, fixed: &[(usize, f64)], hard: &[(usize, usize)], notes: (usize, usize)) -> Read {
    let rate = RATE as f32;
    let (eighth, beat) = notes;
    let both: Vec<f32> = (h.kick_low.iter().zip(&h.sub_low))
        .map(|(k, s)| k + s)
        .collect();
    let pair = (fixed.iter())
        .map(|(at, louder)| {
            teach::db(teach::power(teach::piece(&both, *at, at + eighth))) - teach::db(*louder)
        })
        .collect();
    let (mut sum, mut frames) = (0.0, 0.0);
    let (mut crests, mut unsteady) = (Vec::new(), Vec::new());
    let whole = teach::mono(&h.mix);
    let low = teach::band(&whole, rate, Some(30.0), Some(120.0));
    for (a, b) in hard {
        let n = teach::piece(&both, *a, *b).len() as f64;
        sum += teach::power(teach::piece(&both, *a, *b)) * n;
        frames += n;
        crests.push(teach::crest(teach::piece(&h.mix, 2 * a, 2 * b)));
        unsteady.push(teach::steadiness(
            teach::piece(&low, *a, *b),
            teach::piece(&whole, *a, *b),
            beat,
        ));
    }
    let amp = |x: f32| 20.0 * f64::from(x.max(1e-9)).log10();
    Read {
        pair,
        bottom: teach::db(sum / f64::max(frames, 1.0)),
        peak: amp(dsp::measure::true_peak(&h.mix)),
        lufs: f64::from(dsp::measure::loudness(&h.mix, rate)),
        crest: mean(&crests),
        kick_peak: amp(dsp::measure::peak(&h.kick)),
        unsteady: mean(&unsteady),
    }
}

/// A line of the table: `name`, then each reading's `value`.
fn line(name: &str, reads: &[Read], value: impl Fn(&Read) -> f64) {
    let cells: Vec<String> = (reads.iter())
        .map(|r| format!("{:>11.2}", value(r)))
        .collect();
    println!("= {name:<44}{}", cells.join(""));
}

fn judge<G: Group>(
    asked: &str,
    score: Result<Score<G>, pattern::time::Refused>,
) -> Result<(), String> {
    let score = score.map_err(|e| e.to_string())?;
    let Some(met) = score.met() else {
        return Err("no kick and sub meet in this song".into());
    };
    let (bpm, rate) = (score.chart.bpm.get(), RATE as f32);
    let bar = 240.0 / bpm * f64::from(rate);
    let notes = ((bar / 8.0).round() as usize, (bar / 4.0).round() as usize);
    let began = Instant::now();
    let off = heard(&score, Cure::Off, 0.0)?;
    let frames = off.kick_low.len();
    let hard: Vec<(usize, usize)> = (score.chart.sections.iter())
        .filter(|s| teach::hard(s.name))
        .map(|s| {
            let at = |q: f64| measure::frame(q, bpm, rate).min(frames);
            (at(s.span.from().to_f64()), at(s.span.to().to_f64()))
        })
        .collect();
    // The strokes read, fixed with no cure on.
    let all = strokes(&score);
    let fixed: Vec<(usize, f64)> = (all.iter())
        .filter_map(|at| {
            let window = |x: &[f32]| teach::power(teach::piece(x, *at, at + notes.0));
            let (k, s) = (window(&off.kick_low), window(&off.sub_low));
            let sound = k > 1e-5 && s > 1e-5 && (teach::db(k) - teach::db(s)).abs() <= 12.0;
            sound.then_some((*at, k.max(s)))
        })
        .collect();
    let mut heards = vec![
        off,
        heard(&score, Cure::Duck, 0.0)?,
        heard(&score, Cure::Split, 0.0)?,
        heard(&score, Cure::Yield, 0.0)?,
    ];
    let mut reads: Vec<Read> = (heards.iter())
        .map(|h| read(h, &fixed, &hard, notes))
        .collect();
    // (Where a cure cost bottom, the same cure with that much given back.)
    let base = reads.first().map_or(f64::NAN, |r| r.bottom);
    for (cure, k) in [(Cure::Duck, 1), (Cure::Yield, 3)] {
        let lost = base - reads.get(k).map_or(f64::NAN, |r| r.bottom);
        if lost > 0.3 {
            let lift = ((lost * 10.0).round() / 10.0).min(6.0) as f32;
            let h = heard(&score, cure, lift)?;
            reads.push(read(&h, &fixed, &hard, notes));
            heards.push(h);
        }
    }
    // (And the song as it is written, where that is none of these.)
    let same = |h: &Heard| h.cure == met.cure && (h.lift - met.lift).abs() < 0.05;
    if !heards.iter().any(same) {
        let h = heard(&score, met.cure, met.lift)?;
        reads.push(read(&h, &fixed, &hard, notes));
        heards.push(h);
    }
    println!(
        "lowpair: {asked}: {bpm} bpm, {:.1} bars; its meeting as written: {:?}, lifted {:+.1} dB",
        score.chart.end.to_f64(),
        met.cure,
        met.lift
    );
    for (k, v) in score.drawn() {
        if *k == "world" || *k == "kick" {
            println!("  drew {k}: {v}");
        }
    }
    println!(
        "  {} kick strokes written; {} read (both sound in the eighth with no cure on, \
         neither 12 dB under the other); {} hard sections, {:.1} s of them",
        all.len(),
        fixed.len(),
        hard.len(),
        hard.iter().map(|(a, b)| b - a).sum::<usize>() as f64 / f64::from(rate)
    );
    let names: Vec<String> = (heards.iter())
        .map(|h| format!("{:>11}", h.name))
        .collect();
    if let Some(h) = heards.iter().find(|h| same(h)) {
        println!("  as written: the column {}", h.name);
    }
    println!("  {:<44}{}", "", names.join(""));
    println!("1 THE PAIR, STROKE BY STROKE (dB against the louder alone with no cure)");
    line("pair, worst stroke", &reads, |r| {
        r.pair.iter().copied().fold(f64::NAN, f64::min)
    });
    line("pair, tenth percentile", &reads, |r| {
        teach::quantile(&r.pair, 0.1)
    });
    line("pair, median", &reads, |r| teach::quantile(&r.pair, 0.5));
    line("pair, best stroke", &reads, |r| {
        r.pair.iter().copied().fold(f64::NAN, f64::max)
    });
    line("pair, spread (standard deviation)", &reads, |r| {
        spread(&r.pair)
    });
    line("strokes 3 dB or more under the louder (%)", &reads, |r| {
        100.0 * r.pair.iter().filter(|x| **x <= -3.0).count() as f64 / r.pair.len().max(1) as f64
    });
    println!("2 THE BOTTOM (dBFS, 30 to 120 Hz, the pair's sum over the hard sections)");
    line("bottom, hard sections", &reads, |r| r.bottom);
    println!("3 WHAT MUST NOT MOVE");
    line("mix true peak (dBTP)", &reads, |r| r.peak);
    line("mix loudness (LUFS)", &reads, |r| r.lufs);
    line("mix crest, hard sections (dB)", &reads, |r| r.crest);
    line("kick stem peak (dBFS)", &reads, |r| r.kick_peak);
    line("mix low end unsteady, hard sections (dB)", &reads, |r| {
        r.unsteady
    });
    println!(
        "  took {:.0} s for {} lowerings",
        began.elapsed().as_secs_f64(),
        heards.len()
    );
    Ok(())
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

fn run(args: &[String]) -> Result<(), String> {
    let [genre, seed] = args else {
        return Err("usage: lowpair GENRE[:STYLE] SEED".into());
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
    let asked = format!("{genre} seed {seed}");
    match name {
        "breakcore" => judge(
            &asked,
            breakcore::breakcore(&Takes::of(seed), &settings(style)?),
        ),
        "dubstep" => judge(&asked, dubstep::dubstep(&Takes::of(seed), &settings(style)?)),
        "thall" | "metal" => judge(&asked, thall::thall(&Takes::of(seed), &settings(style)?)),
        "trap" => judge(&asked, trap::trap(&Takes::of(seed), &settings(style)?)),
        other => Err(format!("{other}: no such genre here")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lowpair: {e}");
            ExitCode::FAILURE
        }
    }
}
