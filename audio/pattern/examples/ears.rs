//! A song's mix measured section by section, beside the range of the
//! owner's exports of the nearest world: what a step reads before a mix
//! value is set. Not a law: a reading.
//!
//! ```text
//! cargo run -p pattern --example ears -- --exports DIR > exports-table.md
//! cargo run -p pattern --example ears -- WORLD SEED --against exports-table.md [--parts] [--before] [OUT.wav]
//! ```
//!
//! Per section: LUFS; crest (the mono peak over its RMS); eight bands
//! (dBFS of the mono sum); snare presence (1.2–4 kHz in the loudest eighth
//! of its sixteenths, against the whole mix); break audibility (1.2–8 kHz
//! against 20–250 Hz); the low end's beat-to-beat steadiness (the spread,
//! dB, of the beats' levels under 120 Hz); the left/right lean (the band
//! that leans most, R − L in dB); lone narrow peaks (bins 200 Hz–10 kHz
//! over 15 dB above the median a sixth of an octave either side, in the
//! section's mean spectrum, that are no partial of a harmonic series with
//! another such peak: how many, and the worst); and, of ours, the loudest
//! level inside a published cut or stop (dBFS, past its first 64th of a
//! bar). With `--parts`, what each part carries: the hard sections'
//! bands re-read with it silent. The exports are read from their sheets' FORM (bars, names) and
//! tempo; a section is hard where it is a drop, switch, assault, finale or
//! slam, else quiet. An export's value for a class is the mean of its
//! sections of that class, weighted by length; a world's range is the
//! lowest and highest of its exports'.

use pattern::breakcore::{self, BcSettings, World};
use pattern::draw::Takes;
use pattern::lower::RATE;
use pattern::measure;
use std::collections::BTreeMap;
use std::process::ExitCode;

const BANDS: [(f32, f32, &str); 8] = [
    (20.0, 60.0, "20-60"),
    (60.0, 120.0, "60-120"),
    (120.0, 250.0, "120-250"),
    (250.0, 600.0, "250-600"),
    (600.0, 1_200.0, "600-1.2k"),
    (1_200.0, 4_000.0, "1.2-4k"),
    (4_000.0, 8_000.0, "4-8k"),
    (8_000.0, 20_000.0, "8-20k"),
];

/// The measures, in the order they are printed.
const KEYS: [&str; 17] = [
    "LUFS",
    "crest",
    "20-60",
    "60-120",
    "120-250",
    "250-600",
    "600-1.2k",
    "1.2-4k",
    "4-8k",
    "8-20k",
    "snare",
    "audible",
    "steady",
    "lean",
    "peaks",
    "worst peak",
    "cut",
];

fn db(p: f64) -> f64 {
    10.0 * p.max(1e-12).log10()
}

/// A song read once: its mono sum, its frames' band powers (mono, left,
/// right), and its filtered sums.
struct Song<'a> {
    audio: &'a [f32],
    rate: f32,
    mono: Vec<f32>,
    /// Frames of 4096, 2048 apart: each band's power, mono / left / right.
    frames: Vec<[[f32; 8]; 3]>,
    presence: Vec<f32>,
    low: Vec<f32>,
}

const FRAME: usize = 4096;
const HOP: usize = 2048;

fn filtered(x: &[f32], rate: f32, lo: f32, hi: f32) -> Vec<f32> {
    use dsp::Part as _;
    let (mut h1, mut h2) = (
        dsp::Biquad::highpass(rate, lo, 0.707),
        dsp::Biquad::highpass(rate, lo, 0.707),
    );
    let (mut l1, mut l2) = (
        dsp::Biquad::lowpass(rate, hi, 0.707),
        dsp::Biquad::lowpass(rate, hi, 0.707),
    );
    x.iter()
        .map(|s| l2.run(l1.run(h2.run(h1.run(*s)))))
        .collect()
}

impl Song<'_> {
    fn read(audio: &[f32], rate: f32) -> Song<'_> {
        let mono: Vec<f32> = audio
            .chunks(2)
            .map(|f| 0.5 * f.iter().sum::<f32>())
            .collect();
        let side = |k: usize| -> Vec<f32> {
            audio
                .chunks(2)
                .map(|f| f.get(k).copied().unwrap_or(0.0))
                .collect()
        };
        let bin_hz = rate / FRAME as f32;
        let mut per: [Vec<[f32; 8]>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for (slot, x) in per.iter_mut().zip([mono.clone(), side(0), side(1)]) {
            dsp::measure::spectra(&x, FRAME, HOP, |bins| {
                let mut b = [0.0f32; 8];
                for (k, p) in bins.iter().enumerate().skip(1) {
                    let hz = k as f32 * bin_hz;
                    if let Some(j) = BANDS
                        .iter()
                        .position(|(lo, hi, _)| (*lo..*hi).contains(&hz))
                        && let Some(s) = b.get_mut(j)
                    {
                        *s += p;
                    }
                }
                slot.push(b);
            });
        }
        let [m, l, r] = per;
        let frames = (m.into_iter().zip(l).zip(r))
            .map(|((m, l), r)| [m, l, r])
            .collect();
        let presence = filtered(&mono, rate, 1_200.0, 4_000.0);
        let low = filtered(&mono, rate, 10.0, 120.0);
        Song {
            audio,
            rate,
            mono,
            frames,
            presence,
            low,
        }
    }

    /// The measures of seconds `a..b` at `bpm`, with `cut` (the loudest
    /// level in a cut, where the song has any there).
    fn section(
        &self,
        (a, b): (f64, f64),
        bpm: f64,
        cut: Option<f64>,
    ) -> BTreeMap<&'static str, f64> {
        let rate = f64::from(self.rate);
        let (i, j) = (
            (a * rate) as usize,
            ((b * rate) as usize).min(self.mono.len()),
        );
        let mut out = BTreeMap::new();
        let Some(mono) = self.mono.get(i..j).filter(|m| m.len() > FRAME) else {
            return out;
        };
        let stereo = self.audio.get(2 * i..2 * j).unwrap_or(&[]);
        let power = |x: &[f32]| {
            x.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / x.len().max(1) as f64
        };
        let mix = power(mono);
        let peak = mono.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        out.insert("LUFS", f64::from(dsp::measure::loudness(stereo, self.rate)));
        out.insert("crest", db(f64::from(peak).powi(2)) - db(mix));
        // Bands: the frames inside the section.
        let (f0, f1) = (i / HOP, (j.saturating_sub(FRAME)) / HOP);
        let frames = self.frames.get(f0..f1.max(f0 + 1)).unwrap_or(&[]);
        let n = frames.len().max(1) as f64;
        let scale = 2.0 / (0.375 * (FRAME as f64).powi(2));
        let band = |c: usize, k: usize| -> f64 {
            frames
                .iter()
                .map(|f| f64::from(f.get(c).and_then(|x| x.get(k)).copied().unwrap_or(0.0)))
                .sum::<f64>()
                / n
                * scale
        };
        for (k, (_, _, name)) in BANDS.iter().enumerate() {
            out.insert(*name, db(band(0, k)));
        }
        let (lean, _) =
            (0..8)
                .map(|k| (db(band(2, k)) - db(band(1, k)), k))
                .fold(
                    (0.0f64, 0),
                    |m, x| if x.0.abs() > m.0.abs() { x } else { m },
                );
        out.insert("lean", lean);
        // Snare presence: the loudest eighth of the sixteenths in 1.2-4k.
        let six = ((rate * 15.0 / bpm) as usize).max(1);
        let mut sixteenths: Vec<f64> = (self.presence.get(i..j).unwrap_or(&[]).chunks(six))
            .map(power)
            .collect();
        sixteenths.sort_by(|x, y| y.total_cmp(x));
        let top = sixteenths
            .get(..(sixteenths.len() / 8).max(1).min(sixteenths.len()))
            .unwrap_or(&[]);
        out.insert(
            "snare",
            db(top.iter().sum::<f64>() / top.len().max(1) as f64) - db(mix),
        );
        let hi = band(0, 5) + band(0, 6);
        let lo = band(0, 0) + band(0, 1) + band(0, 2);
        out.insert("audible", db(hi) - db(lo));
        // Steadiness: the beats' levels under 120 Hz.
        let beats: Vec<f64> = (self.low.get(i..j).unwrap_or(&[]).chunks(4 * six))
            .filter(|c| c.len() == 4 * six)
            .map(|c| db(power(c)))
            .collect();
        let mean = beats.iter().sum::<f64>() / beats.len().max(1) as f64;
        let var = beats.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / beats.len().max(1) as f64;
        out.insert("steady", var.sqrt());
        // Narrow peaks in the mean spectrum of frames of 8192.
        let big = 8192usize;
        let mut mean_spec = vec![0.0f64; big / 2];
        let mut count = 0.0f64;
        dsp::measure::spectra(mono, big, big, |bins| {
            count += 1.0;
            for (m, p) in mean_spec.iter_mut().zip(bins) {
                *m += f64::from(*p);
            }
        });
        let bin_hz = rate / big as f64;
        let mut found: Vec<(f64, f64)> = Vec::new();
        let lvl: Vec<f64> = mean_spec.iter().map(|p| db(p / count.max(1.0))).collect();
        for k in ((200.0 / bin_hz) as usize)..((10_000.0 / bin_hz) as usize).min(lvl.len()) {
            let (lo, hi) = (
                (k as f64 / 1.122) as usize,
                ((k as f64 * 1.122) as usize).min(lvl.len()),
            );
            let mut around: Vec<f64> = lvl.get(lo..hi).unwrap_or(&[]).to_vec();
            around.sort_by(f64::total_cmp);
            let median = around.get(around.len() / 2).copied().unwrap_or(0.0);
            let here = lvl.get(k).copied().unwrap_or(0.0);
            let local = lvl.get(k - 1).is_none_or(|x| here >= *x)
                && lvl.get(k + 1).is_none_or(|x| here >= *x);
            if local && here - median > 15.0 {
                found.push((k as f64 * bin_hz, here - median));
            }
        }
        // (A peak with another at 2 to 6 times or a 2nd to 6th of its
        // frequency, within 1.5 %, is a partial of a pitched voice's
        // harmonic series, not a resonance: only lone peaks are counted.)
        let near = |a: f64, b: f64| (a / b - 1.0).abs() < 0.015;
        let lone: Vec<f64> = (found.iter())
            .filter(|(f, _)| {
                !found.iter().any(|(g, _)| {
                    (2..=6).any(|k| near(*g, f * f64::from(k)) || near(*g * f64::from(k), *f))
                })
            })
            .map(|(_, h)| *h)
            .collect();
        out.insert("peaks", lone.len() as f64);
        out.insert("worst peak", lone.iter().copied().fold(0.0, f64::max));
        if let Some(c) = cut {
            out.insert("cut", c);
        }
        out
    }
}

impl Song<'_> {
    /// The 1.2 to 4 kHz level of each sixteenth of the first eight bars of
    /// seconds `a..b` at `bpm` (dB): what a section's chop and hits are, to
    /// set against another's.
    fn envelope(&self, (a, b): (f64, f64), bpm: f64) -> Vec<f64> {
        let rate = f64::from(self.rate);
        let six = ((rate * 15.0 / bpm) as usize).max(1);
        let (i, j) = (
            (a * rate) as usize,
            ((b * rate) as usize).min(self.presence.len()),
        );
        let j = j.min(i + 128 * six);
        (self.presence.get(i..j).unwrap_or(&[]).chunks(six))
            .map(|c| {
                db(c.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / c.len().max(1) as f64)
            })
            .collect()
    }
}

/// The correlation of two envelopes, over the length they share.
fn correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 16 {
        return 0.0;
    }
    let (x, y) = (x.get(..n).unwrap_or(&[]), y.get(..n).unwrap_or(&[]));
    let (mx, my) = (
        x.iter().sum::<f64>() / n as f64,
        y.iter().sum::<f64>() / n as f64,
    );
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (p, q) in x.iter().zip(y) {
        sxy += (p - mx) * (q - my);
        sxx += (p - mx).powi(2);
        syy += (q - my).powi(2);
    }
    sxy / (sxx * syy).sqrt().max(1e-12)
}

/// How alike each hard section is to its earlier returns (the most alike
/// of them), its name the section's own without its number: (label, r).
fn returns(sections: &[(String, (f64, f64))], song: &Song, bpm: f64) -> Vec<(String, f64)> {
    let base = |n: &str| n.split([' ', ',']).next().unwrap_or("").to_lowercase();
    let mut out = Vec::new();
    for (k, (name, span)) in sections.iter().enumerate() {
        if !hard(name) {
            continue;
        }
        let mine = song.envelope(*span, bpm);
        let best = (sections.iter().take(k))
            .filter(|(n, _)| base(n) == base(name))
            .map(|(_, sp)| correlation(&mine, &song.envelope(*sp, bpm)))
            .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
        if let Some(r) = best {
            out.push((name.clone(), r));
        }
    }
    out
}

/// Which of our worlds an export's sheet is nearest (its third line).
fn world_of(sheet: &str) -> &'static str {
    let line = sheet.lines().nth(2).unwrap_or("").to_lowercase();
    match () {
        () if line.contains("dark/industrial") => "dark",
        () if line.contains("witch") => "witch",
        () if line.contains("metal") || line.contains("beatdown") => "metal",
        () if line.contains("melodic") => "melodic",
        () => "other",
    }
}

fn hard(name: &str) -> bool {
    let n = name.to_lowercase();
    ["drop", "switch", "assault", "finale", "slam"]
        .iter()
        .any(|h| n.starts_with(h))
}

/// An export's sections from its sheet: (name, first bar, last bar), bars from 1.
fn form(sheet: &str) -> Vec<(String, f64, f64)> {
    let mut out = Vec::new();
    let mut on = false;
    for line in sheet.lines() {
        if line.starts_with("FORM") {
            on = true;
            continue;
        }
        if !on {
            continue;
        }
        if line.trim().is_empty() {
            break;
        }
        let t = line.trim_start();
        let Some(rest) = t.strip_prefix("bars ").or_else(|| t.strip_prefix("bar ")) else {
            continue;
        };
        let (bars, name) = rest.split_once(':').unwrap_or(("", ""));
        let nums: Vec<f64> = (bars.split(|c: char| !c.is_ascii_digit()))
            .filter(|x| !x.is_empty())
            .filter_map(|x| x.parse().ok())
            .take(2)
            .collect();
        let name = name.trim().split(" [").next().unwrap_or("").to_string();
        match nums.as_slice() {
            [a] => out.push((name, *a, *a)),
            [a, b, ..] => out.push((name, *a, *b)),
            _ => {}
        }
    }
    out
}

fn tempo(sheet: &str) -> f64 {
    let lower = sheet.to_lowercase();
    (lower.split("tempo").nth(1))
        .and_then(|t| {
            t.split(|c: char| !c.is_ascii_digit() && c != '.')
                .find(|x| !x.is_empty())
        })
        .and_then(|x| x.parse().ok())
        .unwrap_or(170.0)
}

/// Each export's world, and its measures by class (hard, quiet, whole).
type Read = (
    String,
    &'static str,
    BTreeMap<(&'static str, &'static str), f64>,
);

fn exports(dir: &str) -> Result<(), String> {
    let mut paths: Vec<_> = (std::fs::read_dir(dir).map_err(|e| e.to_string())?)
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "wav"))
        .collect();
    paths.sort();
    let mut reads: Vec<Read> = Vec::new();
    for p in paths {
        let sheet = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default();
        let (world, bpm) = (world_of(&sheet), tempo(&sheet));
        let audio = play::wav::decode(&std::fs::read(&p).map_err(|e| e.to_string())?)?;
        let song = Song::read(&audio, 44_100.0);
        let bar = 240.0 / bpm;
        let mut sums: BTreeMap<(&str, &str), (f64, f64)> = BTreeMap::new();
        let secs = form(&sheet);
        let whole = song.section((0.0, audio.len() as f64 / 2.0 / 44_100.0), bpm, None);
        for (name, a, b) in &secs {
            let span = ((a - 1.0) * bar, b * bar);
            let class = if hard(name) { "hard" } else { "quiet" };
            for (k, v) in song.section(span, bpm, None) {
                let e = sums.entry((class, k)).or_default();
                e.0 += v * (span.1 - span.0);
                e.1 += span.1 - span.0;
            }
        }
        let mut m: BTreeMap<(&str, &str), f64> = sums
            .into_iter()
            .map(|(k, (s, w))| (k, s / w.max(1e-9)))
            .collect();
        let spans: Vec<(String, (f64, f64))> = (secs.iter())
            .map(|(n, a, b)| (n.clone(), ((a - 1.0) * bar, b * bar)))
            .collect();
        let rs = returns(&spans, &song, bpm);
        if !rs.is_empty() {
            m.insert(
                ("whole", "returns"),
                rs.iter().map(|r| r.1).sum::<f64>() / rs.len() as f64,
            );
        }
        for (k, v) in whole {
            m.insert(("whole", k), v);
        }
        let name = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        // (An export saved twice is one song.)
        if reads.iter().any(|r| r.2 == m) {
            eprintln!("{name}: the same as one read before, skipped");
            continue;
        }
        eprintln!("{name}: {world}, {} sections", secs.len());
        reads.push((name, world, m));
    }
    println!("# His exports, measured by `examples/ears.rs`\n");
    println!(
        "World by each sheet's sub-style: dark = dark/industrial; witch = witch house; metal = war metal, metal, beatdown; melodic = melodic/IDM; other = the rest (blackgaze, sacred, gamelan, machine, speedcore).\n"
    );
    for class in ["whole", "hard", "quiet"] {
        println!("\n## {class}\n");
        println!("| export | world | {} |", KEYS.join(" | "));
        println!("|---|---|{}", "---|".repeat(KEYS.len()));
        for (name, world, m) in &reads {
            let vals: Vec<String> = KEYS
                .iter()
                .map(|k| m.get(&(class, *k)).map_or("".into(), |v| format!("{v:.1}")))
                .collect();
            println!("| {name} | {world} | {} |", vals.join(" | "));
        }
    }
    println!("\n## Ranges (read by `ears --against`)\n\n```");
    for world in ["dark", "witch", "metal", "melodic", "all"] {
        for class in ["whole", "hard", "quiet"] {
            for k in KEYS.iter().copied().chain(["returns"]) {
                let vals: Vec<f64> = (reads.iter())
                    .filter(|r| world == "all" || r.1 == world)
                    .filter_map(|r| r.2.get(&(class, k)).copied())
                    .collect();
                if vals.is_empty() {
                    continue;
                }
                let lo = vals.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                println!(
                    "range\t{world}\t{class}\t{k}\t{lo:.2}\t{hi:.2}\t{}",
                    vals.len()
                );
            }
        }
    }
    println!("```");
    Ok(())
}

/// The ranges in a table `ears --exports` wrote: (world, class, key) to (low, high, n).
/// (world, class, key) to (low, high, how many exports).
type Ranges = BTreeMap<(String, String, String), (f64, f64, usize)>;

fn ranges(path: &str) -> Result<Ranges, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut out = BTreeMap::new();
    for line in text.lines().filter(|l| l.starts_with("range\t")) {
        let f: Vec<&str> = line.split('\t').collect();
        if let [_, w, c, k, lo, hi, n] = f.as_slice() {
            let (lo, hi, n) = (
                lo.parse().unwrap_or(0.0),
                hi.parse().unwrap_or(0.0),
                n.parse().unwrap_or(0),
            );
            out.insert((w.to_string(), c.to_string(), k.to_string()), (lo, hi, n));
        }
    }
    Ok(out)
}

fn ours(
    world: World,
    seed: u64,
    against: &str,
    out: Option<&str>,
    (parts, newest): (bool, bool),
) -> Result<(), String> {
    let table = ranges(against)?;
    let set = BcSettings {
        world: Some(world),
        newest,
        ..BcSettings::default()
    };
    let s = breakcore::breakcore(&Takes::of(seed), &set).map_err(|e| e.to_string())?;
    let audio = measure::render(&s, 2.0).map_err(|e| e.to_string())?;
    if let Some(path) = out {
        let mut w = play::wav::Writer::create_new(std::path::Path::new(path))
            .map_err(|e| format!("{path}: {e}"))?;
        w.push(&audio).map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?;
    }
    let rate = RATE as f32;
    let bpm = s.chart.bpm.get();
    let bar = 240.0 / bpm;
    let song = Song::read(&audio, rate);
    // (His war metal exports are read with his metal.)
    let name = match world {
        World::War => "metal".to_string(),
        w => format!("{w:?}").to_lowercase(),
    };
    let range = |class: &str, k: &str| {
        let pick = |w: &str| {
            table
                .get(&(w.to_string(), class.to_string(), k.to_string()))
                .filter(|r| r.2 >= 2)
        };
        pick(&name)
            .map(|r| (r, name.as_str()))
            .or_else(|| pick("all").map(|r| (r, "all")))
    };
    // The loudest level inside each section's cuts and stops.
    let cut_in = |a: f64, b: f64| -> Option<f64> {
        let levels: Vec<f64> = (s.moves().iter())
            .filter(|c| c.what == pattern::lane::Gesture::Cut)
            .map(|c| (c.span.from().to_f64(), c.span.to().to_f64()))
            .filter(|(x, _)| *x >= a && *x < b)
            .filter_map(|(x, y)| {
                let (i, j) = (
                    measure::frame(x + 1.0 / 64.0, bpm, rate),
                    measure::frame(y, bpm, rate),
                );
                let st = audio.get(2 * i..2 * j)?;
                (!st.is_empty()).then(|| {
                    db(st.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / st.len() as f64)
                })
            })
            .collect();
        levels.into_iter().reduce(f64::max)
    };
    println!(
        "{name} seed {seed}: {bpm} bpm, {:.1} s",
        audio.len() as f64 / 2.0 / f64::from(rate)
    );
    for (k, v) in s.drawn() {
        println!("{k}: {v}");
    }
    let whole = song.section((0.0, audio.len() as f64 / 2.0 / f64::from(rate)), bpm, None);
    let mut rows: Vec<(String, &str, BTreeMap<&str, f64>)> = vec![("whole".into(), "whole", whole)];
    for x in &s.chart.sections {
        let (a, b) = (x.span.from().to_f64(), x.span.to().to_f64());
        let class = if hard(x.name) { "hard" } else { "quiet" };
        rows.push((
            format!("{} {a:.0}-{b:.0}", x.name),
            class,
            song.section((a * bar, b * bar), bpm, cut_in(a, b)),
        ));
    }
    let mut outside = Vec::new();
    println!("\n| section | {} |", KEYS.join(" | "));
    println!("|---|{}", "---|".repeat(KEYS.len()));
    for (label, class, m) in &rows {
        let cells: Vec<String> = (KEYS.iter())
            .map(|k| {
                let Some(v) = m.get(k) else {
                    return String::new();
                };
                let flag = match (range(class, k), *k) {
                    (_, "cut") if *v > -60.0 => "!",
                    (Some(((lo, hi, _), _)), _) if *v < lo - 0.05 || *v > hi + 0.05 => "!",
                    _ => "",
                };
                if !flag.is_empty() {
                    let r = range(class, k).map_or("under -60".to_string(), |((lo, hi, _), w)| {
                        format!("{w} {class} {lo:.1}..{hi:.1}")
                    });
                    outside.push(format!("{label}: {k} {v:.1} (exports {r})"));
                }
                format!("{v:.1}{flag}")
            })
            .collect();
        println!("| {label} | {} |", cells.join(" | "));
    }
    println!("\n| exports ({name}) | {} |", KEYS.join(" | "));
    println!("|---|{}", "---|".repeat(KEYS.len()));
    for class in ["whole", "hard", "quiet"] {
        let cells: Vec<String> = (KEYS.iter())
            .map(|k| {
                range(class, k).map_or(String::new(), |((lo, hi, _), _)| {
                    format!("{lo:.1}..{hi:.1}")
                })
            })
            .collect();
        println!("| {class} | {} |", cells.join(" | "));
    }
    if parts {
        // What each part carries: the hard sections' bands without it,
        // against with it (dB lost where it is silent).
        let hard_spans: Vec<(f64, f64)> = (s.chart.sections.iter())
            .filter(|x| hard(x.name))
            .map(|x| (x.span.from().to_f64() * bar, x.span.to().to_f64() * bar))
            .collect();
        let mean = |song: &Song, k: &str| -> f64 {
            let v: Vec<f64> = hard_spans
                .iter()
                .filter_map(|sp| song.section(*sp, bpm, None).get(k).copied())
                .collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        let bands: Vec<&str> = BANDS.iter().map(|b| b.2).collect();
        println!(
            "\n| hard sections without | {} | snare |",
            bands.join(" | ")
        );
        println!("|---|{}---|", "---|".repeat(bands.len()));
        let with: Vec<f64> = bands
            .iter()
            .chain(&["snare"])
            .map(|k| mean(&song, k))
            .collect();
        for (name, _, _) in s.parts() {
            let quiet = s.silenced(name).map_err(|e| e.to_string())?;
            let a = measure::render(&quiet, 2.0).map_err(|e| e.to_string())?;
            let other = Song::read(&a, rate);
            let cells: Vec<String> = (bands.iter().chain(&["snare"]))
                .zip(&with)
                .map(|(k, w)| format!("{:+.1}", mean(&other, k) - w))
                .collect();
            println!("| {name} | {} |", cells.join(" | "));
        }
    }
    let spans: Vec<(String, (f64, f64))> = (s.chart.sections.iter())
        .map(|x| {
            let (a, b) = (x.span.from().to_f64(), x.span.to().to_f64());
            (x.name.to_string(), (a * bar, b * bar))
        })
        .collect();
    let rs = returns(&spans, &song, bpm);
    let his = range("whole", "returns").map_or(String::new(), |((lo, hi, _), w)| {
        format!("his {w}: {lo:.2}..{hi:.2}")
    });
    if !rs.is_empty() {
        let mean = rs.iter().map(|r| r.1).sum::<f64>() / rs.len() as f64;
        let each: Vec<String> = rs.iter().map(|(n, r)| format!("{n} {r:.2}")).collect();
        println!(
            "\nreturns (each hard section against its most alike earlier return): mean {mean:.2} ({his}); {}",
            each.join(", ")
        );
    }
    println!("\nout of range ({}):", outside.len());
    for o in outside {
        println!("- {o}");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let world = |w: &str| match w {
        "dark" => Some(World::Dark),
        "witch" => Some(World::Witch),
        "metal" => Some(World::Metal),
        "melodic" => Some(World::Melodic),
        "gaze" | "blackgaze" => Some(World::Gaze),
        "war" => Some(World::War),
        "mashcore" => Some(World::Mashcore),
        "lolicore" => Some(World::Lolicore),
        "neurofunk" => Some(World::Neurofunk),
        "raggacore" => Some(World::Raggacore),
        _ => None,
    };
    let done = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--exports", dir] => exports(dir),
        [w, seed, "--against", table, rest @ ..] => match (world(w), seed.parse()) {
            (Some(w), Ok(seed)) => {
                // (With `--before`, the song before the newest mechanism.)
                let parts = rest.contains(&"--parts");
                let newest = !rest.contains(&"--before");
                let out = rest.iter().copied().find(|r| !r.starts_with("--"));
                ours(w, seed, table, out, (parts, newest))
            }
            _ => Err(format!("{w} {seed}: not a world and a seed")),
        },
        _ => Err(
            "usage: ears --exports DIR | WORLD SEED --against TABLE [--parts] [--before] [OUT.wav]"
                .into(),
        ),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ears: {e}");
            ExitCode::FAILURE
        }
    }
}
