//! The forms breakcore writes, read without rendering: for each world and
//! each seed of a range, the song's form as a line (its sections and their
//! bars); then, of each world, how many distinct forms its seeds have, how
//! many pairs of seeds share their first 32 bars, how each kind of
//! section's length spreads, and the longest stretch of one kind of section
//! unbroken; and, of each seed, in how many worlds it has a form it has in
//! another.
//!
//! With `--returns WORLD SEED` (as often as wanted), that song is rendered
//! and each return of a kind of section is set against the first of its
//! kind: how alike the two are sample for sample (a correlation over the
//! bars both have), and how far apart in spectrum (dB, a third of an
//! octave at a time).
//!
//! `--fault` is the judge's own check: every seed is given the range's
//! first seed's song, and each world must then read one distinct form.
//!
//! ```text
//! cargo run --release -p pattern --example forms -- FROM TO [--fault] [--returns WORLD SEED]...
//! ```

use pattern::breakcore::{self, BcGroup, BcSettings, World};
use pattern::draw::Takes;
use pattern::lower::RATE;
use pattern::measure;
use pattern::score::Score;
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

/// A form: each section's name and bars, in order.
type Form = Vec<(&'static str, i64)>;

fn written(world: World, seed: u64) -> Result<Score<BcGroup>, String> {
    let set = BcSettings {
        world: Some(world),
        ..BcSettings::default()
    };
    breakcore::breakcore(&Takes::of(seed), &set).map_err(|e| format!("{world:?} {seed}: {e}"))
}

/// What the writer calls the form, and the form.
fn form_of(score: &Score<BcGroup>) -> (String, Form) {
    let name = (score.drawn().iter())
        .find(|d| d.0 == "form")
        .map_or(String::new(), |d| d.1.clone());
    let form = (score.chart.sections.iter())
        .map(|x| {
            let bars = x.span.to().to_f64() - x.span.from().to_f64();
            (x.name, bars.round() as i64)
        })
        .collect();
    (name, form)
}

fn line(form: &Form) -> String {
    let rows: Vec<String> = form.iter().map(|(n, b)| format!("{n} {b}")).collect();
    rows.join(" | ")
}

/// A form's first `bars` bars: its sections up to there, the last cut off
/// where they end.
fn head(form: &Form, bars: i64) -> Form {
    let mut left = bars;
    let mut out = Vec::new();
    for (name, b) in form {
        if left <= 0 {
            break;
        }
        out.push((*name, (*b).min(left)));
        left -= b;
    }
    out
}

/// The longest stretch of one kind of section with nothing between: its
/// kind and its bars.
fn longest(form: &Form) -> (&'static str, i64) {
    let mut best = ("", 0);
    let mut run = ("", 0);
    for (name, b) in form {
        run = if run.0 == *name {
            (run.0, run.1 + b)
        } else {
            (*name, *b)
        };
        if run.1 > best.1 {
            best = run;
        }
    }
    best
}

/// One world's forms read: printed, and each seed's form given back.
fn world_read(world: World, seeds: (u64, u64), fault: bool) -> Result<Vec<Form>, String> {
    println!("\n== {world:?}");
    let mut forms = Vec::new();
    for seed in seeds.0..=seeds.1 {
        let score = written(world, if fault { seeds.0 } else { seed })?;
        let (name, form) = form_of(&score);
        let bars: i64 = form.iter().map(|r| r.1).sum();
        println!(
            "  {seed:3} {:3} bpm {bars:3} bars [{name}] {}",
            score.chart.bpm.get().round(),
            line(&form)
        );
        forms.push(form);
    }
    let n = forms.len();
    let distinct: BTreeSet<String> = forms.iter().map(line).collect();
    let mut sharing = 0;
    let mut pairs = 0;
    for (k, a) in forms.iter().enumerate() {
        for b in forms.iter().skip(k + 1) {
            pairs += 1;
            sharing += usize::from(head(a, 32) == head(b, 32));
        }
    }
    println!("= {world:?}: distinct forms among {n}: {}", distinct.len());
    println!("= {world:?}: pairs of seeds with the same first 32 bars: {sharing} of {pairs}");
    let mut spread: BTreeMap<&str, BTreeMap<i64, usize>> = BTreeMap::new();
    for (name, b) in forms.iter().flatten() {
        *spread.entry(*name).or_default().entry(*b).or_default() += 1;
    }
    for (name, lengths) in &spread {
        let said: Vec<String> = lengths.iter().map(|(b, c)| format!("{b}: {c}")).collect();
        println!("  {name} bars: {}", said.join(", "));
    }
    let first_hard = |f: &Form| {
        (f.iter())
            .find(|r| matches!(r.0, "drop" | "switch" | "assault" | "finale"))
            .map(|r| r.1)
    };
    let mut firsts: BTreeMap<i64, usize> = BTreeMap::new();
    for b in forms.iter().filter_map(first_hard) {
        *firsts.entry(b).or_default() += 1;
    }
    let most = firsts.values().copied().max().unwrap_or(0);
    println!("= {world:?}: the first hard section's bars: {firsts:?}; the commonest in {most} of {n}");
    let stretch = (forms.iter().map(longest))
        .max_by_key(|x| x.1)
        .unwrap_or(("", 0));
    println!(
        "= {world:?}: longest stretch of one kind unbroken: {} bars of {}",
        stretch.1, stretch.0
    );
    Ok(forms)
}

/// The level of each third of an octave of `mono` from 50 Hz to 12.5 kHz
/// (dB; none where there is too little of it to read).
fn thirds(mono: &[f32]) -> Vec<f64> {
    let frame = 4096;
    let mut power = vec![0.0f64; 25];
    let mut frames = 0usize;
    dsp::measure::spectra(mono, frame, frame / 2, |bins| {
        frames += 1;
        for (k, p) in bins.iter().enumerate().skip(1) {
            let hz = k as f64 * f64::from(RATE) / frame as f64;
            let third = (3.0 * (hz / 50.0).log2()).floor();
            if third >= 0.0
                && let Some(slot) = power.get_mut(third as usize)
            {
                *slot += f64::from(*p);
            }
        }
    });
    power
        .iter()
        .map(|p| 10.0 * (p / frames.max(1) as f64).max(1e-12).log10())
        .collect()
}

/// `bars` bars of `mono` from bar `from`, a bar being `bar` samples.
fn cut(mono: &[f32], bar: f64, from: f64, bars: f64) -> &[f32] {
    let (a, b) = ((from * bar) as usize, ((from + bars) * bar) as usize);
    mono.get(a..b.min(mono.len())).unwrap_or(&[])
}

/// A song rendered, each return of a kind of section against the first of
/// its kind.
fn returns(world: World, seed: u64) -> Result<(), String> {
    let score = written(world, seed)?;
    let (name, form) = form_of(&score);
    println!("\n== returns, {world:?} {seed} [{name}] {}", line(&form));
    let audio = measure::render(&score, 0.0).map_err(|e| e.to_string())?;
    let mono: Vec<f32> = audio
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[l, r]| 0.5 * (l + r))
        .collect();
    let bar = f64::from(RATE) * 240.0 / score.chart.bpm.get();
    let mut firsts: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let (mut worst_alike, mut least_apart) = (0.0f64, f64::MAX);
    for sec in &score.chart.sections {
        let (from, bars) = (
            sec.span.from().to_f64(),
            sec.span.to().to_f64() - sec.span.from().to_f64(),
        );
        if !matches!(
            sec.name,
            "drop" | "switch" | "assault" | "finale" | "breakdown" | "tease" | "half time"
        ) {
            continue;
        }
        let Some((first, first_bars)) = firsts.get(sec.name).copied() else {
            firsts.insert(sec.name, (from, bars));
            continue;
        };
        let both = bars.min(first_bars);
        let (a, b) = (cut(&mono, bar, first, both), cut(&mono, bar, from, both));
        let dot: f64 = a.iter().zip(b).map(|(x, y)| f64::from(x * y)).sum();
        let energy = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        let alike = dot / (energy(a) * energy(b)).sqrt().max(1e-12);
        let (sa, sb) = (thirds(a), thirds(b));
        let loud = sa.iter().chain(&sb).copied().fold(f64::MIN, f64::max);
        let heard: Vec<f64> = (sa.iter().zip(&sb))
            .filter(|(x, y)| x.max(**y) > loud - 40.0)
            .map(|(x, y)| (x - y).abs())
            .collect();
        let apart = heard.iter().sum::<f64>() / heard.len().max(1) as f64;
        println!(
            "  {} at bar {from:.0} ({bars:.0} bars) against the first at bar {first:.0} ({first_bars:.0} bars): alike {alike:.3} sample for sample, {apart:.2} dB apart in spectrum",
            sec.name
        );
        worst_alike = worst_alike.max(alike);
        least_apart = least_apart.min(apart);
    }
    if least_apart < f64::MAX {
        println!("= returns, {world:?} {seed}: most alike {worst_alike:.3} sample for sample; least apart {least_apart:.2} dB in spectrum");
    } else {
        println!("= returns, {world:?} {seed}: no kind of section returns");
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: forms FROM TO [--fault] [--returns WORLD SEED]...";
    let seed = |k: usize| -> Result<u64, String> {
        args.get(k)
            .and_then(|a| a.parse().ok())
            .ok_or_else(|| usage.to_string())
    };
    let seeds = (seed(0)?, seed(1)?);
    let fault = args.iter().any(|a| a == "--fault");
    if fault {
        println!("THE PLANTED FAULT: every seed is given seed {}'s song.", seeds.0);
    }
    let mut all: Vec<Vec<Form>> = Vec::new();
    for world in World::ALL {
        all.push(world_read(world, seeds, fault)?);
    }
    // Each seed across the worlds.
    println!("\n== one seed in every world");
    let (mut alone, mut same_pairs, mut pairs) = (0, 0, 0);
    let count = (seeds.1 + 1).saturating_sub(seeds.0) as usize;
    for k in 0..count {
        let lines: Vec<String> = all.iter().filter_map(|w| w.get(k)).map(line).collect();
        let distinct: BTreeSet<&String> = lines.iter().collect();
        for (i, a) in lines.iter().enumerate() {
            for b in lines.iter().skip(i + 1) {
                pairs += 1;
                same_pairs += usize::from(a == b);
            }
        }
        alone += usize::from(distinct.len() == lines.len());
        println!(
            "  seed {}: {} distinct forms in {} worlds",
            seeds.0 + k as u64,
            distinct.len(),
            lines.len()
        );
    }
    println!("= seeds whose form is no two worlds': {alone} of {count}");
    println!("= pairs of worlds with one seed's form the same: {same_pairs} of {pairs}");
    let total: usize = all.iter().map(Vec::len).sum();
    let distinct: BTreeSet<String> = all.iter().flatten().map(line).collect();
    println!("= distinct forms among all {total} songs: {}", distinct.len());
    for (k, a) in args.iter().enumerate() {
        if a != "--returns" {
            continue;
        }
        let named = args.get(k + 1).map(|w| w.to_lowercase());
        let world = World::ALL
            .into_iter()
            .find(|w| Some(format!("{w:?}").to_lowercase()) == named)
            .ok_or_else(|| usage.to_string())?;
        returns(world, seed(k + 2)?)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("forms: {e}");
            ExitCode::FAILURE
        }
    }
}
