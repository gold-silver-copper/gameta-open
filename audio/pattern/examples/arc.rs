//! The shape of a song's loudness: whether it has an arc. Seeds of a
//! world written and rendered, each section's loudness in order, and from
//! that what a record's shape is made of. A song a line (beginning `-`),
//! a world a line (beginning `=`), so two revisions compare at a glance.
//!
//! ```text
//! cargo run --release -p pattern --example arc -- WORLD[,WORLD..] FROM TO
//! cargo run --release -p pattern --example arc -- dark,witch,metal 1 6
//! cargo run --release -p pattern --example arc -- witch:5,dark:4
//! ```
//!
//! What it reads of a song (loudness is gated, ITU-R BS.1770, in LUFS; a
//! hard section is a drop, a switch, an assault, a finale or a slam of two
//! bars or more):
//!
//! - `end`: the last hard section over the first (LU). A record's last
//!   drop is its loudest;
//! - `spread`: the loudest hard section over the quietest (LU);
//! - `build`, `down`: each hard section over the build before it, and over
//!   the breakdown before it (LU; the least of the song);
//! - `half`: each half time under the hard section before it (LU; the
//!   least);
//! - `one level`: the share of its bars within 1.5 dB of the commonest
//!   bar level (bars' RMS, in half decibels);
//! - what an arc must not cost: the true peak, the whole song's loudness
//!   and the hard sections' crest (the mean, and the last one's own: a
//!   louder end bought by crushing it shows there).
//!
//! The first song of a run is read twice more with a fault planted in
//! what was rendered: `flat` (every section brought to one loudness) and
//! `stairs` (then the hard sections set 6 dB apart from first to last, in
//! even steps): the first must read no arc, the second one of 6 LU.
//!
//! What it cannot see: whether a level was made by the arrangement or by
//! a fader; whether a louder section is also denser or brighter (an arc a
//! listener hears is more than level); anything inside a section (a build
//! that rises reads as its mean); and it takes the writer's own names for
//! what a section is.

use pattern::breakcore::{self, BcSettings, World};
use pattern::draw::Takes;
use pattern::lower::RATE;
use pattern::{measure, teach};
use std::process::ExitCode;
use std::time::Instant;

/// A section as it was rendered: its name, its frames and its length in
/// bars.
struct Sec {
    name: &'static str,
    a: usize,
    b: usize,
    bars: f64,
}

impl Sec {
    fn hard(&self) -> bool {
        teach::hard(self.name) && self.bars >= 2.0
    }
}

/// What is read of a song.
struct Read {
    /// Each section's loudness (LUFS).
    lufs: Vec<f64>,
    end: f64,
    spread: f64,
    /// Every hard section over the build before it, the breakdown before
    /// it, and every half time under the hard section before it (LU).
    build: Vec<f64>,
    down: Vec<f64>,
    half: Vec<f64>,
    one_level: f64,
    peak: f64,
    whole: f64,
    crest: f64,
    /// The last hard section's own crest (dB).
    crest_end: f64,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn least(v: &[f64]) -> f64 {
    v.iter().copied().reduce(f64::min).unwrap_or(f64::NAN)
}

/// The middle of `v` (none: not a number).
fn median(v: &[f64]) -> f64 {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        f64::NAN
    } else {
        teach::quantile(&v, 0.5)
    }
}

/// What `audio` (two samples a frame) reads, its sections `secs` and a
/// bar `bar` frames long.
fn read(audio: &[f32], secs: &[Sec], bar: f64) -> Read {
    let rate = RATE as f32;
    let piece = |s: &Sec| teach::piece(audio, 2 * s.a, 2 * s.b);
    let lufs: Vec<f64> = (secs.iter())
        .map(|s| f64::from(dsp::measure::loudness(piece(s), rate)))
        .collect();
    let hard: Vec<f64> = (secs.iter().zip(&lufs))
        .filter(|(s, l)| s.hard() && l.is_finite())
        .map(|(_, l)| *l)
        .collect();
    let end = match (hard.first(), hard.last()) {
        (Some(first), Some(last)) if hard.len() > 1 => last - first,
        _ => f64::NAN,
    };
    let spread = hard.iter().copied().fold(f64::NEG_INFINITY, f64::max) - least(&hard);
    let (mut build, mut down, mut half) = (Vec::new(), Vec::new(), Vec::new());
    for (k, s) in secs.iter().enumerate().skip(1) {
        let (Some(before), Some(here), Some(was)) = (secs.get(k - 1), lufs.get(k), lufs.get(k - 1))
        else {
            continue;
        };
        if !(here.is_finite() && was.is_finite()) {
            continue;
        }
        match (s.hard(), before.name) {
            (true, "build") => build.push(here - was),
            (true, "breakdown") => down.push(here - was),
            _ => {}
        }
        if s.name == "half time" && before.hard() {
            half.push(was - here);
        }
    }
    // Bar by bar: the commonest level, and how much of the song is at it.
    let mono = teach::mono(audio);
    let bars: Vec<f64> = (0..)
        .map(|k| ((k as f64 * bar) as usize, ((k + 1) as f64 * bar) as usize))
        .take_while(|(_, to)| *to <= mono.len())
        .map(|(from, to)| teach::db(teach::power(teach::piece(&mono, from, to))))
        .filter(|l| *l > -60.0)
        .collect();
    let bin = |l: f64| (l * 2.0).round() as i64;
    let commonest = (bars.iter())
        .map(|l| bin(*l))
        .max_by_key(|b| bars.iter().filter(|l| bin(**l) == *b).count())
        .map_or(f64::NAN, |b| b as f64 / 2.0);
    let near = bars.iter().filter(|l| (**l - commonest).abs() <= 1.5).count();
    let crests: Vec<f64> = (secs.iter().filter(|s| s.hard()))
        .map(|s| teach::crest(piece(s)))
        .collect();
    Read {
        lufs,
        end,
        spread,
        build,
        down,
        half,
        one_level: 100.0 * near as f64 / bars.len().max(1) as f64,
        peak: 20.0 * f64::from(dsp::measure::true_peak(audio).max(1e-9)).log10(),
        whole: f64::from(dsp::measure::loudness(audio, rate)),
        crest: mean(&crests),
        crest_end: crests.last().copied().unwrap_or(f64::NAN),
    }
}

/// A reading as the numbers of a song's line.
fn numbers(r: &Read) -> String {
    format!(
        "end {:+.1} | spread {:.1} | build {:+.1} | down {:+.1} | half {:+.1} | one level \
         {:.0} % | peak {:.1} | {:.1} LUFS | crest {:.1}, the last {:.1}",
        r.end,
        r.spread,
        least(&r.build),
        least(&r.down),
        least(&r.half),
        r.one_level,
        r.peak,
        r.whole,
        r.crest,
        r.crest_end
    )
}

/// `audio` with each section's frames at its gain (dB).
fn gained(audio: &[f32], secs: &[Sec], gains: &[f64]) -> Vec<f32> {
    let mut out = audio.to_vec();
    for (s, g) in secs.iter().zip(gains) {
        let g = 10f64.powf(g / 20.0) as f32;
        for v in out.iter_mut().take(2 * s.b).skip(2 * s.a) {
            *v *= g;
        }
    }
    out
}

/// The two planted faults read on `audio`: every section brought to one
/// loudness, and then the hard sections 6 dB apart from first to last.
fn planted(audio: &[f32], secs: &[Sec], r: &Read, bar: f64) {
    let top = r.lufs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let level: Vec<f64> = (r.lufs.iter())
        .map(|l| if l.is_finite() { top - l - 6.0 } else { 0.0 })
        .collect();
    let flat = gained(audio, secs, &level);
    println!("  PLANTED flat: {}", numbers(&read(&flat, secs, bar)));
    let hard = secs.iter().filter(|s| s.hard()).count();
    let mut seen = 0usize;
    let stairs: Vec<f64> = (secs.iter().zip(&level))
        .map(|(s, g)| {
            if s.hard() {
                seen += 1;
            }
            let up = 6.0 * (seen.max(1) - 1) as f64 / (hard.max(2) - 1) as f64;
            g + up
        })
        .collect();
    let stepped = gained(audio, secs, &stairs);
    println!("  PLANTED stairs: {}", numbers(&read(&stepped, secs, bar)));
}

/// The songs asked for: each world named, with the seeds `from..=to`, or
/// with the one seed after its colon.
fn asked(worlds: &str, seeds: Option<(u64, u64)>) -> Result<Vec<(World, Vec<u64>)>, String> {
    let mut out = Vec::new();
    for word in worlds.split(',') {
        let (name, one) = word.split_once(':').map_or((word, None), |(n, s)| (n, Some(s)));
        let Some(world) = (World::ALL.into_iter())
            .find(|w| format!("{w:?}").eq_ignore_ascii_case(name))
        else {
            return Err(format!("{name}: no such world"));
        };
        let seeds = match (one, seeds) {
            (Some(s), _) => vec![s.parse().map_err(|_| format!("{s}: not a seed"))?],
            (None, Some((from, to))) => (from..=to).collect(),
            (None, None) => return Err(format!("{name}: which seeds?")),
        };
        out.push((world, seeds));
    }
    Ok(out)
}

fn run(worlds: &str, seeds: Option<(u64, u64)>) -> Result<(), String> {
    let rate = RATE as f32;
    let began = Instant::now();
    let mut first = true;
    for (world, seeds) in asked(worlds, seeds)? {
        let (from, to) = (
            seeds.first().copied().unwrap_or(0),
            seeds.last().copied().unwrap_or(0),
        );
        let mut reads = Vec::new();
        for seed in seeds {
            let set = BcSettings {
                world: Some(world),
                ..BcSettings::default()
            };
            let s = breakcore::breakcore(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
            let audio = measure::render(&s, 0.0).map_err(|e| e.to_string())?;
            let bpm = s.chart.bpm.get();
            let frames = audio.len() / 2;
            let secs: Vec<Sec> = (s.chart.sections.iter())
                .map(|x| {
                    let (a, b) = (x.span.from().to_f64(), x.span.to().to_f64());
                    Sec {
                        name: x.name,
                        a: measure::frame(a, bpm, rate).min(frames),
                        b: measure::frame(b, bpm, rate).min(frames),
                        bars: b - a,
                    }
                })
                .collect();
            let bar = 240.0 / bpm * f64::from(rate);
            let r = read(&audio, &secs, bar);
            let form = (s.drawn().iter())
                .find(|d| d.0 == "form")
                .map_or("", |d| d.1.as_str());
            let shape: Vec<String> = (secs.iter().zip(&r.lufs))
                .map(|(x, l)| format!("{} {:.0}: {l:.1}", x.name, x.bars))
                .collect();
            println!("- {world:?} {seed} | {bpm} bpm | {form} | {}", numbers(&r));
            println!("    {}", shape.join(", "));
            if first {
                planted(&audio, &secs, &r, bar);
                first = false;
            }
            reads.push(r);
        }
        let of = |f: &dyn Fn(&Read) -> f64| -> Vec<f64> { reads.iter().map(f).collect() };
        let all = |f: &dyn Fn(&Read) -> &Vec<f64>| -> Vec<f64> {
            reads.iter().flat_map(|r| f(r).iter().copied()).collect()
        };
        let ends = of(&|r| r.end);
        let (build, down, half) = (all(&|r| &r.build), all(&|r| &r.down), all(&|r| &r.half));
        let under = |v: &[f64], x: f64| v.iter().filter(|y| **y < x).count();
        println!(
            "= {world:?} {from}..{to}: end median {:+.2} LU, under 1.3 in {} of {}; spread \
             median {:.2}; build median {:+.2}, under 2 in {} of {}; down median {:+.2}, \
             under 2 in {} of {}; half median {:+.2} ({}); one level median {:.0} %; peak \
             highest {:.2}; loudness median {:.2}; crest median {:.2}, the last {:.2}",
            median(&ends),
            under(&ends, 1.3),
            ends.iter().filter(|x| x.is_finite()).count(),
            median(&of(&|r| r.spread)),
            median(&build),
            under(&build, 2.0),
            build.len(),
            median(&down),
            under(&down, 2.0),
            down.len(),
            median(&half),
            half.len(),
            median(&of(&|r| r.one_level)),
            of(&|r| r.peak).into_iter().fold(f64::NEG_INFINITY, f64::max),
            median(&of(&|r| r.whole)),
            median(&of(&|r| r.crest)),
            median(&of(&|r| r.crest_end)),
        );
    }
    println!("  took {:.0} s", began.elapsed().as_secs_f64());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [worlds, from, to] => match (from.parse(), to.parse()) {
            (Ok(from), Ok(to)) => run(worlds, Some((from, to))),
            _ => Err("usage: arc WORLD[,WORLD..] FROM TO".into()),
        },
        [songs] => run(songs, None),
        _ => Err("usage: arc WORLD[,WORLD..] FROM TO | arc WORLD:SEED[,..]".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("arc: {e}");
            ExitCode::FAILURE
        }
    }
}
