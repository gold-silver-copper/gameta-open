//! A teacher's report on one whole generated song: what `pattern::teach`
//! measures of it, a measure a line, each with its number and its unit,
//! section by section where that says more; the lines that begin `=` are
//! the song's marks, the numbers a change to the program is judged by.
//!
//! ```text
//! cargo run --release -p pattern --example teacher -- GENRE[:STYLE] SEED [OUT.wav] [--plant FAULT] [--moves] [--stems] [--lags]
//! cargo run --release -p pattern --example teacher -- breakcore 1 --plant all
//! ```
//!
//! With `--lags`, compare the thirty-second levels of bars in each hard
//! section at fixed lags as well as against the better of the two preceding
//! bars. Silent stems are omitted; dry means edits off, chop retained.
//! With `--moves`, every published move is a line: its bar, the deck it
//! was read on, what was read of it. With `--stems`, the kick, the sub,
//! the other parts, each break deck, each deck with its edits taken off
//! and each deck's take played straight in reel order are written as
//! `stem-NAME.wav` beside the report, for another reader to check a claim.
//!
//! What it reads: 1 loudness and crest by section, and how far each hard
//! section's first two bars stand over the last bar of the quiet one
//! before it; 2 whether the kick and the sub fight (each rendered alone
//! through a master that does nothing, and their sum set against the two
//! apart, 30 to 120 Hz), and how steady the low end is beat to beat; 3 how
//! much of the time the top is harsh, and how loud the top is against the
//! song; 4 how far apart the sections are, against how far apart the two
//! halves of one section are, and how alike the bars inside one are; 5
//! what each move the editor publishes does to the sound, on the deck
//! that plays it (rendered alone), each reading beside the same reading
//! where no move is; 6 the clicks: the jumps in the mix that are not a
//! kick's stroke nor a stroke the deck plays with its edits taken off,
//! with how small a jump the reader reads in this song; 7 what the render
//! cost against the song's length.
//!
//! `--plant FAULT` damages what was rendered, after rendering, at each of
//! several sizes, and reads it again: the proof that a measure catches
//! what it is for, and from what size. The faults: `clicks` (eight jumps),
//! `cancel` (the sub part turned over against the kick, and the mix's
//! lows taken down on every other beat of the hard sections), `harsh`
//! (3 to 8 kHz up), `same` (the breakdown part a copy of the drop),
//! `loud-flat` (the quiet sections brought part of the way up to the hard
//! ones), `late` (the sound late against the grid, by amounts that do not
//! divide it), `loop` (the longest hard section part its first bar round
//! and round), or `all`. With an OUT.wav, the song is written (the
//! largest planted fault, where one fault is planted); it refuses to
//! write over a file that is there.

use pattern::draw::{Group, Takes};
use pattern::lower::RATE;
use pattern::measure;
use pattern::score::{Edit, Out, Part, Score, Strip};
use pattern::settings::{Kind, Settings, Value};
use pattern::teach::{self, Landing, Source, Stroke, Tick};
use pattern::{breakcore, dubstep, thall, trap};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

/// A fault `--plant` knows: its sizes, smallest first, and the marks it
/// is for.
struct Fault {
    name: &'static str,
    sizes: &'static [f64],
    marks: &'static [&'static str],
}

const SPECTRUM: &str = "nearest hard section and quiet one, spectrum over the top 30 dB";
const ARRIVAL: &str = "arrival, two bars in over the last bar before (mean)";
const UNSTEADY: &str = "low end unsteady beat to beat, hard sections (mean)";
const RECORD: &str = "strokes landed less null within 3 ms, decks as a record";
const STROKE: &str = "kick and sub at a kick's stroke, over the louder alone (tenth percentile)";
const PAIRS: &str = "hard and quiet sections no further apart in spectrum than the steadier's halves";

/// (A lateness under 0 is a part of a bar: -24, a 24th.)
static FAULTS: [Fault; 7] = [
    Fault {
        name: "clicks",
        sizes: &[0.05, 0.1, 0.2, 0.5],
        marks: &["clicks, hard sections", "clicks, quiet sections"],
    },
    Fault {
        name: "cancel",
        sizes: &[0.25, 0.5, 0.75],
        marks: &[
            "kick and sub together (median)",
            "kick and sub fighting",
            STROKE,
            UNSTEADY,
        ],
    },
    Fault {
        name: "harsh",
        sizes: &[1.0, 3.0, 9.0],
        marks: &[
            "top against whole (median)",
            "top against the song's level (95th percentile)",
            "harsh",
        ],
    },
    Fault {
        name: "same",
        sizes: &[0.25, 0.5, 1.0],
        marks: &[PAIRS, SPECTRUM, "nearest hard section and quiet one, strokes"],
    },
    Fault {
        name: "loud-flat",
        sizes: &[0.25, 0.5, 1.0],
        marks: &[ARRIVAL],
    },
    Fault {
        name: "late",
        sizes: &[3.0, 7.0, -24.0, -32.0],
        marks: &[
            RECORD,
            "cut, drop from just before (median)",
            "gate, depth less the same gate where none is (median)",
        ],
    },
    Fault {
        name: "loop",
        sizes: &[0.25, 0.5, 1.0],
        marks: &["bars alike inside a section (most)"],
    },
];

/// The jumps whose reading is measured in every song.
const JUMPS: [f32; 4] = [0.05, 0.1, 0.2, 0.5];

/// A break deck rendered alone (mono), through a master that does
/// nothing.
#[derive(Clone)]
struct Deck {
    name: &'static str,
    grains: bool,
    sound: Vec<f32>,
    /// The same deck with its moves' edits taken off its plays: what its
    /// drums and its chop sound like with no editor.
    plain: Option<Vec<f32>>,
    /// The same take played in reel order on the same steps, no chop and
    /// no pitch: what its drums sound like with no join.
    straight: Option<Vec<f32>>,
}

/// The parts of a song rendered alone (mono), through a master that does
/// nothing.
#[derive(Clone)]
struct Stems {
    kick: Vec<f32>,
    sub: Vec<f32>,
    decks: Vec<Deck>,
    /// The decks' sum.
    breaks: Vec<f32>,
    /// Every other part together: what is neither kick, sub nor break.
    rest: Vec<f32>,
    /// The sub alone with the cure where it meets the kick turned off,
    /// where the score has one.
    sub_uncured: Option<Vec<f32>>,
    /// What could not be rendered, and why.
    notes: Vec<String>,
}

/// The ticks of the stems.
#[derive(Clone, Default)]
struct StemTicks {
    kick: Vec<Tick>,
    sub: Vec<Tick>,
    rest: Vec<Tick>,
    decks: Vec<Vec<Tick>>,
    plain: Vec<Option<Vec<Tick>>>,
    straight: Vec<Option<Vec<Tick>>>,
    /// What each tick of each deck is.
    sources: Vec<Vec<Source>>,
}

/// What is judged: the song as it comes out of the master, and its stems
/// (and their ticks) where the song has the parts for them.
#[derive(Clone)]
struct Heard {
    mix: Vec<f32>,
    stems: Option<Stems>,
    ticks: StemTicks,
}

/// A mark: one number of the whole song.
struct Mark {
    name: String,
    value: f64,
    unit: String,
    /// The least change of it that is a change.
    moved: f64,
}

/// A report: its lines, and the marks among them.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    marks: Vec<Mark>,
}

impl Report {
    fn say(&mut self, line: String) {
        self.lines.push(line);
    }

    fn mark(&mut self, name: &str, value: f64, unit: &str, moved: f64) {
        self.lines.push(format!("= {name}: {value:.2} {unit}"));
        self.marks.push(Mark {
            name: name.to_string(),
            value,
            unit: unit.to_string(),
            moved,
        });
    }
}

/// A section, in bars and in frames.
struct Sec {
    name: &'static str,
    label: String,
    weight: teach::Weight,
    hard: bool,
    bars: f64,
    a: usize,
    b: usize,
}

/// Strokes counted.
#[derive(Default)]
struct Tally {
    moves: usize,
    strokes: usize,
    landed: usize,
    soft: usize,
    null: usize,
    lags: Vec<f64>,
    sizes: Vec<f64>,
    all: Vec<Stroke>,
}

impl Tally {
    fn add(&mut self, strokes: &[Stroke]) {
        self.moves += 1;
        for s in strokes {
            self.strokes += 1;
            self.landed += usize::from(s.landing == Landing::Landed);
            self.soft += usize::from(s.landing == Landing::Soft);
            self.null += usize::from(s.null == Landing::Landed);
            self.sizes.push(s.onset.size);
            self.all.push(*s);
            if s.onset.size >= teach::SOFT_RISE {
                self.lags.push(s.onset.lag);
            }
        }
    }

    /// The strokes that landed less those the points between found, in
    /// points of a hundred.
    fn less_null(&self) -> f64 {
        share(self.landed, self.strokes) - share(self.null, self.strokes)
    }

    /// The same where a stroke may be `within` ms off its grid.
    fn less_null_within(&self, within: f64) -> f64 {
        let on = self.all.iter().filter(|s| s.landed(within).0).count();
        let null = self.all.iter().filter(|s| s.landed(within).1).count();
        share(on, self.all.len()) - share(null, self.all.len())
    }

    /// How far off its grid a rise is, either way (ms, the median).
    fn off(&self) -> f64 {
        middle(&self.lags.iter().map(|l| l.abs()).collect::<Vec<f64>>())
    }

    fn said(&self) -> String {
        format!(
            "{} strokes of {} moves: landed {:.0} %, soft {:.0} %, the points between {:.0} %; \
             landed less null {:+.0} points within 3 ms, {:+.0} within 6, {:+.0} within 12; \
             where a rise is found it is {:+.1} ms from the grid (median), {:.1} ms off it \
             either way (median); the rise {:.1} dB (median)",
            self.strokes,
            self.moves,
            share(self.landed, self.strokes),
            share(self.soft, self.strokes),
            share(self.null, self.strokes),
            self.less_null(),
            self.less_null_within(6.0),
            self.less_null_within(12.0),
            middle(&self.lags),
            self.off(),
            middle(&self.sizes),
        )
    }
}

fn share(found: usize, of: usize) -> f64 {
    if of == 0 {
        f64::NAN
    } else {
        100.0 * found as f64 / of as f64
    }
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn middle(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        teach::quantile(v, 0.5)
    }
}

fn least(v: &[f64]) -> f64 {
    v.iter().copied().reduce(f64::min).unwrap_or(f64::NAN)
}

fn most(v: &[f64]) -> f64 {
    v.iter().copied().reduce(f64::max).unwrap_or(f64::NAN)
}

/// The sections of `score`, none past `frames`.
fn sections<G: Group>(score: &Score<G>, frames: usize) -> Vec<Sec> {
    let (bpm, rate) = (score.chart.bpm.get(), RATE as f32);
    (score.chart.sections.iter())
        .map(|s| {
            let (from, to) = (s.span.from().to_f64(), s.span.to().to_f64());
            Sec {
                name: s.name,
                label: format!("{} {from:.0}..{to:.0}", s.name),
                weight: teach::weight(s.name),
                hard: teach::hard(s.name),
                bars: to - from,
                a: measure::frame(from, bpm, rate).min(frames),
                b: measure::frame(to, bpm, rate).min(frames),
            }
        })
        .collect()
}

/// A jump of `size` put into `v` (`ch` samples a frame) at frame `at`: a
/// step that sinks back over a few milliseconds.
fn jump(v: &mut [f32], ch: usize, at: usize, size: f32) {
    for (i, f) in v.chunks_mut(ch.max(1)).skip(at).take(220).enumerate() {
        let step = size * (-(i as f32) / 44.0).exp();
        for x in f {
            *x += step;
        }
    }
}

/// How often a jump of each of [`JUMPS`] planted in `mono` is read as a
/// tick: (the jump, how many read and of how many in the hard sections,
/// the same in the others). The places are a third of a second apart,
/// each moved by a different part of a tenth, none within 50 ms of a
/// tick the song has already.
fn rates(mono: &[f32], clean: &[Tick], secs: &[Sec], rate: f32) -> Vec<(f32, [usize; 4])> {
    let mut places: Vec<(usize, bool)> = Vec::new();
    let (mut at, mut seed) = ((0.25 * rate) as usize, 12_345u32);
    let room = (0.2 * rate) as usize;
    while at + room < mono.len() {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let place = at + (seed >> 8) as usize % (0.1 * rate) as usize;
        let near = clean.iter().any(|t| t.at.abs_diff(place) < (0.05 * rate) as usize);
        if let (Some(s), false) = (secs.iter().find(|s| (s.a..s.b).contains(&place)), near) {
            places.push((place, s.hard));
        }
        at += (0.33 * rate) as usize;
    }
    (JUMPS.iter())
        .map(|size| {
            let mut y = mono.to_vec();
            for (place, _) in &places {
                jump(&mut y, 1, *place, *size);
            }
            let ticks = teach::ticks(&y, rate);
            let mut n = [0usize; 4];
            for (place, hard) in &places {
                let read = ticks.iter().any(|t| t.at.abs_diff(*place) <= 44);
                let k = if *hard { 0 } else { 2 };
                if let Some(c) = n.get_mut(k + 1) {
                    *c += 1;
                }
                if let (true, Some(c)) = (read, n.get_mut(k)) {
                    *c += 1;
                }
            }
            (*size, n)
        })
        .collect()
}

/// What is asked of a reading.
#[derive(Clone, Copy)]
struct Asks {
    /// Every move a line.
    moves: bool,
    /// How small a jump is read, measured (four more readings of the mix).
    rates: bool,
}

/// What the teacher reads of `h`, the song of `score`.
fn report<G: Group>(score: &Score<G>, h: &Heard, asks: Asks) -> Report {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let bar = 240.0 / bpm * f64::from(rate);
    let at = |bar: f64| measure::frame(bar, bpm, rate);
    let mono = teach::mono(&h.mix);
    let secs = sections(score, mono.len());
    let seconds = mono.len() as f64 / f64::from(rate);
    let mut r = Report::default();

    // 1 Loudness.
    r.say(
        "1 LOUDNESS (an arrival is read two ways. Section against section, each by a \
         meter with a gate: good is 5 to 7 LU, where the owner's exports' sections sit. \
         And the hard section's first two bars over the last bar before it, with no gate, \
         so a rest counts as a rest: more is more of an arrival, and no figure is called \
         good, since none was measured of his. A build between the two is passed over. \
         For this a section is hard where it is within 3 LU of the loudest. A hard \
         section's crest: 7 dB or more)"
            .into(),
    );
    let whole = f64::from(dsp::measure::loudness(&h.mix, rate));
    let peak = 20.0 * f64::from(dsp::measure::true_peak(&h.mix).max(1e-9)).log10();
    let weighted = teach::k_weighted(&h.mix, rate);
    let (mut crests, mut crests_at) = (Vec::new(), Vec::new());
    let mut loud: Vec<f64> = Vec::new();
    for s in &secs {
        let stereo = teach::piece(&h.mix, 2 * s.a, 2 * s.b);
        let lufs = f64::from(dsp::measure::loudness(stereo, rate));
        loud.push(lufs);
        let (crest, crest_at) = (teach::crest(stereo), teach::crest_at(stereo, 0.9999));
        r.say(format!(
            "  {}: {lufs:.1} LUFS, crest {crest:.1} dB (by its 99.99th percentile peak \
             {crest_at:.1} dB)",
            s.label
        ));
        if s.hard {
            crests.push(crest);
            crests_at.push(crest_at);
        }
    }
    // (For an arrival a section is hard by its loudness, not its name:
    // within 3 LU of the loudest section of two bars or more. A ramp is a
    // ramp by its name.)
    let top = (secs.iter().zip(&loud))
        .filter(|(s, l)| s.bars >= 2.0 && l.is_finite())
        .map(|(_, l)| *l)
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<teach::Weight> = (secs.iter().zip(&loud))
        .map(|(s, l)| match s.weight {
            teach::Weight::Ramp => teach::Weight::Ramp,
            _ if *l >= top - 3.0 => teach::Weight::Hard,
            _ => teach::Weight::Quiet,
        })
        .collect();
    for (s, w) in secs.iter().zip(&weights) {
        if (*w == teach::Weight::Hard) != s.hard && s.weight != teach::Weight::Ramp {
            r.say(format!(
                "  {} is {} by its loudness, not by its name",
                s.label,
                if *w == teach::Weight::Hard { "hard" } else { "quiet" }
            ));
        }
    }
    let (mut by, mut alone, mut whole_by) = (Vec::new(), Vec::new(), Vec::new());
    for (k, j, ramp) in teach::arrivals(&weights) {
        let (Some(here), Some(before)) = (secs.get(k), secs.get(j)) else {
            continue;
        };
        let one = bar.round() as usize;
        let after = teach::k_level(&weighted, here.a, (here.a + 2 * one).min(here.b));
        // (Section against section, as a meter with a gate reads each.)
        let sections = match (loud.get(k), loud.get(j)) {
            (Some(a), Some(b)) if a.is_finite() && b.is_finite() => a - b,
            _ => f64::NAN,
        };
        if ramp {
            let level = teach::k_level(&weighted, before.a, (before.a + one).min(before.b));
            r.say(format!(
                "  arrival after a build alone, {}: its first two bars {:+.1} LU over the \
                 first bar of {}; section against section {sections:+.1} LU",
                here.label,
                after - level,
                before.label
            ));
            alone.push(after - level);
        } else {
            let level = teach::k_level(&weighted, before.b.saturating_sub(one), before.b);
            r.say(format!(
                "  arrival {}: its first two bars {:+.1} LU over the last bar of {}; section \
                 against section {sections:+.1} LU",
                here.label,
                after - level,
                before.label
            ));
            by.push(after - level);
            if sections.is_finite() {
                whole_by.push(sections);
            }
        }
    }
    r.mark("loudness", whole, "LUFS", 1.0);
    r.mark("true peak", peak, "dBTP", 0.5);
    r.mark("crest", teach::crest(&h.mix), "dB", 1.0);
    r.mark(
        "crest, by the 99.99th percentile peak",
        teach::crest_at(&h.mix, 0.9999),
        "dB",
        1.0,
    );
    r.mark("crest, hard sections (mean)", mean(&crests), "dB", 1.0);
    r.mark(
        "crest, hard sections, by the 99.99th percentile peak (mean)",
        mean(&crests_at),
        "dB",
        1.0,
    );
    r.mark("arrival contrast (mean)", mean(&whole_by), "LU", 1.5);
    r.mark("arrival contrast (least)", least(&whole_by), "LU", 1.5);
    r.mark(ARRIVAL, mean(&by), "LU", 1.5);
    r.mark(
        "arrival, two bars in over the last bar before (least)",
        least(&by),
        "LU",
        1.5,
    );
    r.mark(
        "arrival after a build alone (mean)",
        mean(&alone),
        "LU",
        1.5,
    );

    // 2 Kick against sub.
    r.say(
        "2 KICK AGAINST SUB (good: together at 0 dB or over, no eighth under -3 dB; the low \
         end steady beat to beat; with under 50 eighths where both sound there is nothing \
         to judge and those marks are NaN. A cure of the low end is judged by the marks \
         at a kick's stroke: they are read over every kick the score writes with a sub \
         note under it, whatever the sound there has become)"
            .into(),
    );
    let eighth = (bar / 8.0).round() as usize;
    match &h.stems {
        Some(st) => {
            let kick = teach::band(&st.kick, rate, Some(30.0), Some(120.0));
            let sub = teach::band(&st.sub, rate, Some(30.0), Some(120.0));
            for s in secs.iter().filter(|s| s.hard) {
                let f = teach::fight(
                    teach::piece(&kick, s.a, s.b),
                    teach::piece(&sub, s.a, s.b),
                    eighth,
                );
                r.say(format!(
                    "  {}: together {:+.1} dB (median of {} eighths both sound in), worst \
                     tenth {:+.1} dB, {:.0} % lose 3 dB or more",
                    s.label,
                    f.median,
                    f.windows,
                    f.worst,
                    100.0 * f.fights
                ));
            }
            let f = teach::fight(&kick, &sub, eighth);
            r.say(format!(
                "  the stems' peaks: kick {:.1}, sub {:.1}, breaks {:.1} dBFS",
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.kick))),
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.sub))),
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.breaks))),
            ));
            let enough = |x: f64| if f.windows >= 50 { x } else { f64::NAN };
            let of = format!("of {} eighths", f.windows);
            r.mark("kick and sub both sounding", f.windows as f64, "eighths", 20.0);
            r.mark(
                "kick and sub together (median)",
                enough(f.median),
                &format!("dB, {of}"),
                1.0,
            );
            r.mark(
                "kick and sub together (worst tenth)",
                enough(f.worst),
                &format!("dB, {of}"),
                1.5,
            );
            r.mark(
                "kick and sub fighting",
                enough(100.0 * f.fights),
                &format!("%, {of}"),
                5.0,
            );
        }
        None => r.say("  not read: this song has no kick and sub to render alone".into()),
    }
    if let Some(st) = &h.stems {
        let kick = teach::band(&st.kick, rate, Some(30.0), Some(120.0));
        let sub = teach::band(&st.sub, rate, Some(30.0), Some(120.0));
        // (Where the score writes the notes of a part of a voice.)
        let placed = |name: &str| -> Vec<(f64, f64)> {
            (score.parts().iter())
                .filter(|p| p.0 == name)
                .filter_map(|(_, _, p)| match p {
                    Part::Voiced { voice, .. } => Some(voice.placed()),
                    _ => None,
                })
                .flatten()
                .map(|(from, len, _)| (from.to_f64(), from.to_f64() + len.to_f64()))
                .collect()
        };
        let subs = placed("sub");
        let windows: Vec<(usize, usize)> = (placed("kick").iter())
            .filter(|(k, _)| subs.iter().any(|(a, b)| *a < k + 0.125 && *b > *k))
            .map(|(k, _)| (at(*k), at(k + 0.125)))
            .collect();
        let pair = teach::pair_levels(&kick, &sub, &windows);
        let spread = {
            let m = mean(&pair);
            mean(&pair.iter().map(|x| (x - m).powi(2)).collect::<Vec<f64>>()).sqrt()
        };
        let tenth = if pair.is_empty() {
            f64::NAN
        } else {
            teach::quantile(&pair, 0.1)
        };
        let (mut energy, mut frames) = (0.0f64, 0usize);
        for s in secs.iter().filter(|s| s.hard) {
            let both = teach::piece(&kick, s.a, s.b)
                .iter()
                .zip(teach::piece(&sub, s.a, s.b));
            energy += both.map(|(a, b)| f64::from(a + b).powi(2)).sum::<f64>();
            frames += s.b - s.a;
        }
        r.mark(
            "kick strokes with a sub note under them",
            pair.len() as f64,
            "strokes",
            1.0,
        );
        // (Under 50 strokes there is nothing to judge.)
        let enough = |x: f64| if pair.len() >= 50 { x } else { f64::NAN };
        r.mark(
            "kick and sub at a kick's stroke, over the louder alone (worst)",
            enough(least(&pair)),
            "dB",
            1.0,
        );
        r.mark(STROKE, enough(tenth), "dB", 1.0);
        r.mark(
            "kick and sub at a kick's stroke, over the louder alone (spread)",
            enough(spread),
            "dB",
            0.5,
        );
        // (Whether the cure where the two meet is in the stems that are
        // read: the sub alone, with it and without, over the same strokes.)
        if let (Some(m), Some(dry)) = (score.met(), &st.sub_uncured) {
            let dry = teach::band(dry, rate, Some(30.0), Some(120.0));
            let over = |x: &[f32]| -> Vec<f64> {
                (windows.iter())
                    .map(|(a, b)| teach::level(x, *a, *b))
                    .collect()
            };
            let (with, without) = (over(&sub), over(&dry));
            let by: Vec<f64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
            r.say(format!(
                "  the kick and the sub meet under {:?}: over those strokes the sub's stem \
                 reads {:+.1} dB (median), {:+.1} (most) against the same stem with the cure \
                 off: the stems are read {} the cure",
                m.cure,
                middle(&by),
                least(&by),
                if middle(&by).abs() > 0.2 || least(&by) < -1.0 {
                    "after"
                } else {
                    "as if without"
                }
            ));
            r.mark(
                "sub under a kick's stroke, what the cure takes (median)",
                middle(&by),
                "dB",
                1.0,
            );
        }
        r.mark(
            "kick and sub's sum, 30 to 120 Hz, hard sections (mean level)",
            teach::db(energy / frames.max(1) as f64),
            "dBFS",
            1.0,
        );
    }
    let low = teach::band(&mono, rate, Some(30.0), Some(120.0));
    let mut unsteady = Vec::new();
    for s in secs.iter().filter(|s| s.hard) {
        let u = teach::unsteady(
            teach::piece(&low, s.a, s.b),
            teach::piece(&mono, s.a, s.b),
            (bar / 4.0).round() as usize,
        );
        r.say(format!(
            "  {}: low end {u:.1} dB unsteady beat to beat",
            s.label
        ));
        unsteady.push(u);
    }
    r.mark(UNSTEADY, mean(&unsteady), "dB", 1.0);

    // 3 Harshness.
    r.say(format!(
        "3 HARSHNESS (good: less; a frame is harsh where 3 to 8 kHz holds over {:.1} % of \
         it, pink noise's share. A share is of the frame's own power: more sub under the \
         same top reads less harsh. The top against the song's level does not move with \
         what is under it)",
        100.0 * teach::PINK_TOP
    ));
    let song = teach::db(teach::power(&mono));
    for s in &secs {
        let x = teach::harsh(teach::piece(&mono, s.a, s.b), rate, teach::PINK_TOP);
        r.say(format!(
            "  {}: harsh {:.1} % of the time; top against whole {:.1} dB (median), {:.1} dB \
             (95th percentile); top against the song's level {:.1} dB (median)",
            s.label,
            100.0 * x.over,
            x.median,
            x.loud,
            x.level - song
        ));
    }
    let x = teach::harsh(&mono, rate, teach::PINK_TOP);
    r.mark("harsh", 100.0 * x.over, "% of the time", 2.0);
    r.mark("top against whole (median)", x.median, "dB", 2.0);
    r.mark("top against whole (95th percentile)", x.loud, "dB", 2.0);
    r.mark(
        "top against the song's level (median)",
        x.level - song,
        "dB",
        2.0,
    );
    r.mark(
        "top against the song's level (95th percentile)",
        x.level_loud - song,
        "dB",
        2.0,
    );

    // 4 How different the sections are.
    r.say(
        "4 SECTIONS APART (good: further, and further than a section's own two halves \
         are; spectrum in dB over 18 half-octave bands, none read further than 30 dB under \
         the loudest; strokes as the share of a bar's sixteenths that differ, lows and \
         tops; inside a section, bars well under 1 alike)"
            .into(),
    );
    let thud = teach::band(&mono, rate, None, Some(200.0));
    let top = teach::band(&mono, rate, Some(1_000.0), None);
    let print = |a: usize, b: usize| -> (Vec<f64>, Vec<f64>) {
        let mut strokes = teach::onsets(teach::piece(&thud, a, b), bar / 16.0).to_vec();
        strokes.extend(teach::onsets(teach::piece(&top, a, b), bar / 16.0));
        (teach::shape(teach::piece(&mono, a, b), rate), strokes)
    };
    let apart = |p: &(Vec<f64>, Vec<f64>), q: &(Vec<f64>, Vec<f64>)| -> (f64, f64) {
        (
            teach::apart(&p.0, &q.0),
            teach::pattern_apart(&p.1, &q.1),
        )
    };
    let prints: Vec<(Vec<f64>, Vec<f64>)> = secs.iter().map(|s| print(s.a, s.b)).collect();
    let between = |i: usize, j: usize| -> Option<(f64, f64)> {
        Some(apart(prints.get(i)?, prints.get(j)?))
    };
    let mut halves = Vec::new();
    let mut own: Vec<Option<f64>> = Vec::new();
    for s in &secs {
        if s.bars < 4.0 {
            own.push(None);
            continue;
        }
        let half = s.a + ((s.bars / 2.0).floor() * bar).round() as usize;
        let d = apart(&print(s.a, half), &print(half, s.b));
        r.say(format!(
            "  {}: its two halves are spectrum {:.1} dB, strokes {:.2} apart",
            s.label, d.0, d.1
        ));
        halves.push(d);
        own.push(Some(d.0));
    }
    // (What a section's own halves differ by, the middle one's where it
    // is too short to have halves.)
    let floor = middle(&halves.iter().map(|d| d.0).collect::<Vec<f64>>());
    let own_of = |i: usize| own.get(i).copied().flatten().unwrap_or(floor);
    let mut inside = 0usize;
    let (mut next, mut returns, mut turned) = (Vec::new(), Vec::new(), Vec::new());
    let mut named: Vec<(f64, f64)> = Vec::new();
    for (j, s) in secs.iter().enumerate() {
        // (A section of under two bars has no pattern to set against.)
        if s.bars < 2.0 {
            continue;
        }
        let before = (0..j)
            .rev()
            .find(|i| secs.get(*i).is_some_and(|p| p.bars >= 2.0));
        if let Some(i) = before
            && let (Some(d), Some(p)) = (between(i, j), secs.get(i))
        {
            r.say(format!(
                "  {} from {}: spectrum {:.1} dB, strokes {:.2}",
                s.label, p.label, d.0, d.1
            ));
            next.push(d);
        }
        for (i, p) in secs.iter().enumerate().take(j) {
            let Some(d) = between(i, j).filter(|_| p.bars >= 2.0) else {
                continue;
            };
            if p.name == s.name {
                r.say(format!(
                    "  {} from its return {}: spectrum {:.1} dB, strokes {:.2}",
                    s.label, p.label, d.0, d.1
                ));
                returns.push(d);
            } else {
                named.push(d);
                let ramp = teach::Weight::Ramp;
                if p.hard != s.hard && p.weight != ramp && s.weight != ramp {
                    turned.push(d);
                    if d.0 <= own_of(i).min(own_of(j)) {
                        r.say(format!(
                            "  {} and {} are no further apart in spectrum ({:.1} dB) than \
                             the two halves of the steadier of them",
                            p.label, s.label, d.0
                        ));
                        inside += 1;
                    }
                }
            }
        }
    }
    let firsts = |v: &[(f64, f64)]| -> Vec<f64> { v.iter().map(|d| d.0).collect() };
    let seconds_of = |v: &[(f64, f64)]| -> Vec<f64> { v.iter().map(|d| d.1).collect() };
    // (What the two halves of the section most like itself differ by is
    // what a mark may move by and mean nothing: a copy reads no nearer.)
    let null = (middle(&firsts(&halves)), middle(&seconds_of(&halves)));
    let nearest = (least(&firsts(&halves)), least(&seconds_of(&halves)));
    let (by_spectrum, by_strokes) = (
        if nearest.0.is_finite() { nearest.0.max(0.5) } else { 0.5 },
        if nearest.1.is_finite() { nearest.1.max(0.03) } else { 0.03 },
    );
    r.say(format!(
        "  nearest two sections of different names: spectrum {:.1} dB, strokes {:.2} (not \
         a mark: it reads inside what a section's halves differ by)",
        least(&firsts(&named)),
        least(&seconds_of(&named))
    ));
    r.mark(
        "a section's halves apart, spectrum over the top 30 dB (median)",
        null.0,
        "dB",
        0.5,
    );
    r.mark(
        "a section's halves apart, strokes (median)",
        null.1,
        "of a bar",
        0.03,
    );
    r.mark(
        "a section's halves apart, spectrum over the top 30 dB (least)",
        nearest.0,
        "dB",
        0.5,
    );
    r.mark(
        "section from the one before, spectrum over the top 30 dB (mean)",
        mean(&firsts(&next)),
        "dB",
        by_spectrum,
    );
    r.mark(
        "section from the one before, strokes (mean)",
        mean(&seconds_of(&next)),
        "of a bar",
        by_strokes,
    );
    r.mark(PAIRS, inside as f64, "pairs", 1.0);
    r.mark(SPECTRUM, least(&firsts(&turned)), "dB", by_spectrum);
    r.mark(
        "nearest hard section and quiet one, strokes",
        least(&seconds_of(&turned)),
        "of a bar",
        by_strokes,
    );
    r.mark(
        "a return from its first, spectrum over the top 30 dB (mean)",
        mean(&firsts(&returns)),
        "dB",
        by_spectrum,
    );
    r.mark(
        "a return from its first, strokes (mean)",
        mean(&seconds_of(&returns)),
        "of a bar",
        by_strokes,
    );
    let mut alike = Vec::new();
    for s in secs.iter().filter(|s| s.bars >= 4.0) {
        let lows = teach::sameness(teach::piece(&thud, s.a, s.b), bar);
        let tops = teach::sameness(teach::piece(&top, s.a, s.b), bar);
        if let (Some(l), Some(t)) = (lows, tops) {
            r.say(format!(
                "  {}: bars alike {:.2} (lows {l:.2}, tops {t:.2})",
                s.label,
                0.5 * (l + t)
            ));
            alike.push(0.5 * (l + t));
        }
    }
    r.mark("bars alike inside a section (mean)", mean(&alike), "r", 0.05);
    r.mark("bars alike inside a section (most)", most(&alike), "r", 0.05);

    // 5 Edits against the grid.
    r.say(
        "5 EDITS AGAINST THE GRID (each move read on the break deck that plays it, alone, \
         where the song has them; a cut in the mix. Good: a cut drops 60 dB or more from \
         just before it; a stop falls further than the same slice does unbraked; a gate \
         is deeper than the same gate laid where none is; strokes land on their grid and \
         the points between them do not)"
            .into(),
    );
    let decks: Vec<(&'static str, &[f32])> = (h.stems.iter())
        .flat_map(|s| s.decks.iter().map(|d| (d.name, d.sound.as_slice())))
        .collect();
    let claims = teach::claims(score, &mono, &decks, rate);
    let mut kinds: BTreeMap<&str, Vec<&teach::Claim>> = BTreeMap::new();
    for c in &claims {
        kinds.entry(c.what).or_default().push(c);
    }
    let read = |c: &&teach::Claim| c.reading.is_some() || !c.strokes.is_empty();
    let counted: Vec<String> = (kinds.iter())
        .filter(|(_, of)| !of.iter().any(read))
        .map(|(what, of)| format!("{what} {}", of.len()))
        .collect();
    r.say(format!(
        "  moves read: {} of {} published (counted only: {})",
        claims.iter().filter(|c| read(c)).count(),
        claims.len(),
        counted.join(", ")
    ));
    r.mark(
        "moves read",
        claims.iter().filter(|c| read(c)).count() as f64,
        "moves",
        1.0,
    );
    r.mark("moves published", claims.len() as f64, "moves", 1.0);
    if asks.moves {
        for c in &claims {
            // The usual null is another bar with no move there. Ask also
            // how this very span fell on the same deck with edits removed.
            if c.what == "stop"
                && let Some(deck) = h.stems.iter().flat_map(|s| &s.decks).find(|d| Some(d.name) == c.deck)
                && let Some(plain) = &deck.plain
            {
                let (a, b) = (at(c.bar), at(c.bar + c.bars));
                let dry = teach::fall(plain, a, b);
                let wet = teach::fall(&deck.sound, a, b);
                r.say(format!(
                    "  stop at {:.4} for {:.0} steps: fall {wet:.2}, edits off {dry:.2}, difference {:.2} dB",
                    c.bar, c.bars * 16.0, wet - dry
                ));
            }
            let strokes: Vec<String> = (c.strokes.iter())
                .map(|s| {
                    let mark = match s.landing {
                        Landing::Landed => "on",
                        Landing::Soft => "soft",
                        Landing::Missed => "no",
                    };
                    format!("{mark} {:+.1} ms {:.0} dB", s.onset.lag, s.onset.size)
                })
                .collect();
            r.say(format!(
                "  move at bar {:.4} for {:.4}: {} on {}{}: read {:?}, second half {:?}, \
                 drop {:?}, where no move is {:?}; strokes: {}",
                c.bar,
                c.bars,
                c.what,
                c.deck.unwrap_or("no one deck"),
                if c.grains { " (in grains)" } else { "" },
                c.reading,
                c.also,
                c.drop,
                c.null,
                strokes.join("; ")
            ));
        }
    }
    let nothing: &[&teach::Claim] = &[];
    let of_kind = |what: &str| kinds.get(what).map_or(nothing, |v| v.as_slice());
    let readings = |what: &str| -> Vec<f64> { of_kind(what).iter().filter_map(|c| c.reading).collect() };
    let seconds_half = |what: &str| -> Vec<f64> { of_kind(what).iter().filter_map(|c| c.also).collect() };
    let drops = |what: &str| -> Vec<f64> { of_kind(what).iter().filter_map(|c| c.drop).collect() };
    let nulls = |what: &str| -> Vec<f64> { of_kind(what).iter().filter_map(|c| c.null).collect() };
    // (A reading less the same reading where no move is, move by move.)
    let less = |what: &str| -> Vec<f64> {
        (of_kind(what).iter())
            .filter_map(|c| Some(c.reading? - c.null?))
            .collect()
    };
    for what in ["cut", "barrage"] {
        let (inside, drop) = (readings(what), drops(what));
        if inside.is_empty() {
            continue;
        }
        let bins: Vec<usize> = [(60.0, f64::INFINITY), (40.0, 60.0), (20.0, 40.0), (-999.0, 20.0)]
            .iter()
            .map(|(lo, hi)| drop.iter().filter(|d| (*lo..*hi).contains(*d)).count())
            .collect();
        r.say(format!(
            "  {what}: {} read; level inside past the first 64th {:.1} dB (median), {:.1} \
             (loudest); second half {:.1} (loudest); drop from just before {:.1} dB \
             (median), {:.1} (least); by drop: 60 dB or more, 40 to 60, 20 to 40, under \
             20: {bins:?}",
            inside.len(),
            middle(&inside),
            most(&inside),
            most(&seconds_half(what)),
            middle(&drop),
            least(&drop),
        ));
        let weak: Vec<String> = (of_kind(what).iter())
            .filter(|c| c.drop.is_some_and(|d| d < 40.0))
            .map(|c| {
                format!(
                    "{:.4} (inside {:.1}, second half {:.1}, drop {:.1})",
                    c.bar,
                    c.reading.unwrap_or(f64::NAN),
                    c.also.unwrap_or(f64::NAN),
                    c.drop.unwrap_or(f64::NAN)
                )
            })
            .collect();
        if !weak.is_empty() {
            r.say(format!(
                "    a drop under 40 dB, at bar: {}",
                weak.join(", ")
            ));
        }
    }
    let owns: Vec<f64> = of_kind("cut").iter().filter_map(|c| c.own).collect();
    if !owns.is_empty() {
        r.say(format!(
            "  cut, on the deck that rests: level inside {:.1} dB (median), {:.1} (loudest) \
             of {}",
            middle(&owns),
            most(&owns),
            owns.len()
        ));
    }
    if let Some(st) = &h.stems {
        // (A cut that is not silent in the mix: which part sounds in it.)
        for c in of_kind("cut") {
            let loud = |x: Option<f64>| x.is_some_and(|l| l > teach::SILENT);
            if !loud(c.reading) && !loud(c.also) {
                continue;
            }
            let (a, b) = (at(c.bar + 1.0 / 64.0), at(c.bar + c.bars));
            let mut by: Vec<(&str, f64)> = vec![
                ("the kick", teach::level(&st.kick, a.min(b), b)),
                ("the sub", teach::level(&st.sub, a.min(b), b)),
                ("the other parts", teach::level(&st.rest, a.min(b), b)),
            ];
            by.extend((st.decks.iter()).map(|d| (d.name, teach::level(&d.sound, a.min(b), b))));
            by.sort_by(|x, y| y.1.total_cmp(&x.1));
            let said: Vec<String> = by.iter().map(|(n, l)| format!("{n} {l:.1}")).collect();
            r.say(format!(
                "    cut at bar {:.4} (resting: {}): the mix inside {:.1} dB, second half \
                 {:.1}; alone, loudest first: {}",
                c.bar,
                c.deck.unwrap_or("no one deck"),
                c.reading.unwrap_or(f64::NAN),
                c.also.unwrap_or(f64::NAN),
                said.join(", ")
            ));
        }
    }
    for (what, least_good) in [("stop", -teach::STOP_FALL), ("gate", teach::GATE_DEPTH)] {
        let (here, away) = (readings(what), nulls(what));
        if here.is_empty() {
            continue;
        }
        let good = |v: &[f64]| {
            (v.iter())
                .filter(|x| if what == "stop" { **x <= least_good } else { **x >= least_good })
                .count()
        };
        r.say(format!(
            "  {what}: {} read: {:.1} dB (median), {} of them past {least_good:.0} dB; the \
             same reading where no move is: {:.1} dB (median of {}), {} of them past it",
            here.len(),
            middle(&here),
            good(&here),
            middle(&away),
            away.len(),
            good(&away),
        ));
    }
    let mut by_fit: [Tally; 2] = [Tally::default(), Tally::default()];
    let mut by_deck: BTreeMap<(&str, bool), Tally> = BTreeMap::new();
    let mut by_kind: BTreeMap<(&str, bool), Tally> = BTreeMap::new();
    for c in claims.iter().filter(|c| !c.strokes.is_empty()) {
        if let Some(t) = by_fit.get_mut(usize::from(c.grains)) {
            t.add(&c.strokes);
        }
        let deck = (c.deck.unwrap_or("no one deck"), c.grains);
        by_deck.entry(deck).or_default().add(&c.strokes);
        by_kind
            .entry((c.what, c.grains))
            .or_default()
            .add(&c.strokes);
    }
    for ((deck, grains), t) in &by_deck {
        let fit = match (*grains, teach::GRAINS_STRUCK) {
            (true, true) => "in grains, each stroke struck (read as a record, over 4 ms)",
            (true, false) => "in grains (read over half a grain)",
            (false, _) => "as a record",
        };
        r.say(format!("  {deck}, played {fit}: {}", t.said()));
    }
    for ((what, grains), t) in &by_kind {
        let fit = if *grains { "in grains" } else { "as a record" };
        r.say(format!("  {what}, {fit}: {}", t.said()));
    }
    for s in &secs {
        let inside = |c: &&teach::Claim| {
            let f = measure::frame(c.bar, bpm, rate);
            (s.a..s.b).contains(&f)
        };
        let n = claims.iter().filter(inside).count();
        r.say(format!(
            "  {}: {:.2} moves a bar",
            s.label,
            n as f64 / s.bars.max(1e-9)
        ));
    }
    let cut = readings("cut");
    r.mark("level inside a cut (median)", middle(&cut), "dB", 6.0);
    r.mark("level inside a cut (loudest)", most(&cut), "dB", 6.0);
    r.mark(
        "level in a cut's second half (loudest)",
        most(&seconds_half("cut")),
        "dB",
        6.0,
    );
    r.mark(
        "cut, drop from just before (median)",
        middle(&drops("cut")),
        "dB",
        6.0,
    );
    r.mark(
        "cut, drop from just before (least)",
        least(&drops("cut")),
        "dB",
        6.0,
    );
    r.mark(
        "cut, level inside on the deck that rests (loudest)",
        most(&owns),
        "dB",
        6.0,
    );
    r.mark(
        "barrage, decks' level inside (loudest)",
        most(&readings("barrage")),
        "dB",
        6.0,
    );
    r.mark(
        "barrage, decks' drop from just before (least)",
        least(&drops("barrage")),
        "dB",
        6.0,
    );
    r.mark("stop, fall (median)", middle(&readings("stop")), "dB", 3.0);
    r.mark(
        "stop, fall less the same slice unbraked (median)",
        middle(&less("stop")),
        "dB",
        3.0,
    );
    let gates = readings("gate");
    let deep = gates.iter().filter(|d| **d >= teach::GATE_DEPTH).count();
    r.mark(
        "gate found as claimed",
        share(deep, gates.len()),
        "% of them",
        10.0,
    );
    r.mark(
        "gate, depth less the same gate where none is (median)",
        middle(&less("gate")),
        "dB",
        3.0,
    );
    for (k, fit) in [(0, "decks as a record"), (1, "decks in grains")] {
        let Some(t) = by_fit.get(k) else {
            continue;
        };
        let of = format!("of {} strokes", t.strokes);
        for within in [3.0, 6.0, 12.0] {
            r.mark(
                &format!("strokes landed less null within {within} ms, {fit}"),
                t.less_null_within(within),
                &format!("points, {of}"),
                10.0,
            );
        }
        r.mark(
            &format!("stroke off its grid where a rise is found, {fit} (median)"),
            t.off(),
            "ms",
            2.0,
        );
        r.mark(
            &format!("stroke rise, {fit} (median)"),
            middle(&t.sizes),
            "dB",
            2.0,
        );
    }

    // 6 Clicks.
    r.say(
        "6 CLICKS (good: none. A tick is a jump in the mix that stands 12 dB over what \
         bends within 40 ms of it. A tick where a break deck ticks and the same deck with \
         its edits taken off does not is an edit's click, unless the take played straight \
         ticks at that place in that slice (a drum struck again, passed); where both tick \
         it is a drum's stroke where the take played straight ticks there too (passed), \
         and a join's click where it does not; a tick at the head of a stroke struck \
         again that the straight take does not have is counted by itself (the drum's \
         attack or the strike's own edge: the sound does not say); where only the kick \
         ticks it is the \
         kick's stroke and is passed; any other is a click, the sub's or another part's \
         where that part alone ticks there, and where no part alone does it is what the \
         master makes of them (a flat top its clip leaves) or of their sum. A minute is a \
         minute of those sections)"
            .into(),
    );
    let all = teach::ticks(&mono, rate);
    let near = (0.0015 * rate) as usize;
    let has = |o: &[Tick], t: &Tick| o.iter().any(|x| x.at.abs_diff(t.at) <= near);
    // (What a tick of the mix is: an edit's click, a click of another
    // part, or a stroke that is passed.)
    let what = |t: &Tick| -> (bool, &'static str) {
        // (The worst any deck says of it: an edit's click, then a join's,
        // then a stroke.)
        let mut of_deck: Option<Source> = None;
        for (deck, sources) in h.ticks.decks.iter().zip(&h.ticks.sources) {
            for (x, s) in deck.iter().zip(sources) {
                if x.at.abs_diff(t.at) > near {
                    continue;
                }
                let rank = |s: Source| match s {
                    Source::Edit => 4,
                    Source::Head => 3,
                    Source::Join => 2,
                    Source::Again => 1,
                    Source::Drum => 0,
                };
                if of_deck.is_none_or(|was| rank(*s) > rank(was)) {
                    of_deck = Some(*s);
                }
            }
        }
        match of_deck {
            Some(Source::Edit) => (true, "a break's edit"),
            Some(Source::Join) => (true, "a break's join"),
            Some(Source::Head) => (true, "the head of a stroke a break strikes again"),
            Some(Source::Drum | Source::Again) => (false, "a break's own stroke"),
            None if has(&h.ticks.kick, t) => (false, "the kick's stroke"),
            None if has(&h.ticks.sub, t) => (true, "the sub"),
            None if has(&h.ticks.rest, t) => (true, "another part"),
            None => (true, "no part alone (the master's doing, or a sum's)"),
        }
    };
    let mut passed: BTreeMap<&str, usize> = BTreeMap::new();
    let mut from: BTreeMap<&str, usize> = BTreeMap::new();
    let mut clicks: Vec<(&Tick, &'static str)> = Vec::new();
    for t in &all {
        let (click, of) = what(t);
        if click {
            *from.entry(of).or_default() += 1;
            clicks.push((t, of));
        } else {
            *passed.entry(of).or_default() += 1;
        }
    }
    r.say(format!(
        "  {} ticks in the mix; passed: {passed:?}; clicks: {from:?}",
        all.len()
    ));
    let (mut edits, mut joins, mut heads) = (0usize, 0usize, 0usize);
    for ((d, deck), sources) in (h.stems.iter().flat_map(|s| s.decks.iter()))
        .zip(&h.ticks.decks)
        .zip(&h.ticks.sources)
    {
        let count = |want: Source| sources.iter().filter(|s| **s == want).count();
        let heard = |want: Source| {
            (deck.iter().zip(sources))
                .filter(|(t, s)| **s == want && has(&all, t))
                .count()
        };
        r.say(format!(
            "  {} alone ticks {} times: {} a drum's own, {} a drum struck again, {} a join's \
             ({} of them ticks in the mix too), {} the head of a stroke struck again where \
             the take played straight does not tick ({} in the mix too), {} an edit's ({} in \
             the mix too){}{}",
            d.name,
            deck.len(),
            count(Source::Drum),
            count(Source::Again),
            count(Source::Join),
            heard(Source::Join),
            count(Source::Head),
            heard(Source::Head),
            count(Source::Edit),
            heard(Source::Edit),
            if d.plain.is_none() { "; no deck with its edits off to set it against" } else { "" },
            if d.straight.is_none() { "; no take played straight to set it against" } else { "" },
        ));
        edits += count(Source::Edit);
        joins += count(Source::Join);
        heads += count(Source::Head);
    }
    for note in h.stems.iter().flat_map(|s| s.notes.iter()) {
        r.say(format!("  {note}"));
    }
    if asks.rates {
        let read = rates(&mono, &all, &secs, rate);
        let mut smallest = [f64::NAN, f64::NAN];
        for (size, n) in &read {
            let [hard_read, hard_of, quiet_read, quiet_of] = *n;
            let (hard, quiet) = (share(hard_read, hard_of), share(quiet_read, quiet_of));
            r.say(format!(
                "  a jump of {size} planted is read as a tick: {hard:.0} % of {hard_of} \
                 places in the hard sections, {quiet:.0} % of {quiet_of} in the others"
            ));
            for (s, x) in smallest.iter_mut().zip([hard, quiet]) {
                if s.is_nan() && x >= 80.0 {
                    *s = f64::from(*size);
                }
            }
        }
        let [hard, quiet] = smallest;
        r.say(
            "  (judge a count of clicks only where a jump of the size that matters is read \
             4 times in 5; NaN: not even one of 0.5 is)"
                .into(),
        );
        r.mark(
            "smallest jump read 4 times in 5, hard sections",
            hard,
            "the jump",
            0.04,
        );
        r.mark(
            "smallest jump read 4 times in 5, quiet sections",
            quiet,
            "the jump",
            0.04,
        );
    }
    let edge_of = |t: &Tick| {
        score.moves().iter().find(|c| {
            [c.span.from(), c.span.to()]
                .iter()
                .any(|q| measure::frame(q.to_f64(), bpm, rate).abs_diff(t.at) <= 2 * near)
        })
    };
    let mut worst: Vec<&(&Tick, &'static str)> = clicks.iter().collect();
    worst.sort_by(|a, b| b.0.size.total_cmp(&a.0.size));
    for (t, of) in worst.iter().take(40) {
        let at_bar = t.at as f64 / bar;
        let sec = secs.iter().find(|s| (s.a..s.b).contains(&t.at));
        r.say(format!(
            "  bar {} + {:.2} sixteenths ({}): a jump of {:.3}, {:.0} dB over what is \
             around it, from {of}{}",
            at_bar.floor(),
            16.0 * at_bar.fract(),
            sec.map_or("past the end", |s| s.name),
            t.size,
            t.over,
            edge_of(t).map_or(String::new(), |c| format!(
                ", on the edge of a {}",
                teach::kind(c.what)
            )),
        ));
    }
    let minutes = |hard: bool| {
        let frames: usize = (secs.iter().filter(|s| s.hard == hard))
            .map(|s| s.b - s.a)
            .sum();
        frames as f64 / f64::from(rate) / 60.0
    };
    let in_class = |hard: bool| {
        (clicks.iter())
            .filter(|(t, _)| {
                (secs.iter().find(|s| (s.a..s.b).contains(&t.at))).is_some_and(|s| s.hard == hard)
            })
            .count() as f64
    };
    r.mark(
        "clicks, hard sections",
        in_class(true) / minutes(true).max(1e-9),
        "a minute",
        0.5,
    );
    r.mark(
        "clicks, quiet sections",
        in_class(false) / minutes(false).max(1e-9),
        "a minute",
        0.5,
    );
    r.mark(
        "clicks at a move's edge",
        clicks.iter().filter(|(t, _)| edge_of(t).is_some()).count() as f64
            / (seconds / 60.0).max(1e-9),
        "a minute",
        0.3,
    );
    if h.stems.is_some() {
        r.mark(
            "break decks' edits' ticks, each deck alone",
            edits as f64,
            "ticks",
            2.0,
        );
        r.mark(
            "break decks' struck strokes' heads' ticks, each deck alone",
            heads as f64,
            "ticks",
            2.0,
        );
        r.mark(
            "break decks' joins' ticks, each deck alone",
            joins as f64,
            "ticks",
            2.0,
        );
    }
    r.mark(
        "clicks that are a break's join",
        from.get("a break's join").copied().unwrap_or(0) as f64 / (seconds / 60.0).max(1e-9),
        "a minute",
        0.3,
    );
    r.mark(
        "clicks that are a break's edit",
        from.get("a break's edit").copied().unwrap_or(0) as f64 / (seconds / 60.0).max(1e-9),
        "a minute",
        0.3,
    );
    r
}

/// What each tick of each deck is, from the ticks already read.
fn name_sources<G: Group>(score: &Score<G>, stems: &Stems, ticks: &mut StemTicks, rate: f32) {
    ticks.sources = (stems.decks.iter())
        .zip(&ticks.decks)
        .zip(ticks.plain.iter().zip(&ticks.straight))
        .map(|((d, deck), (plain, straight))| {
            let tape = score.parts().iter().find_map(|(name, _, p)| match p {
                Part::Tape { tape, .. } if *name == d.name => Some(tape),
                _ => None,
            });
            match (tape, plain) {
                (Some(tape), Some(plain)) => teach::sources(
                    tape,
                    score.chart.bpm.get(),
                    rate,
                    deck,
                    plain,
                    straight.as_deref().unwrap_or(&[]),
                ),
                _ => vec![Source::Edit; deck.len()],
            }
        })
        .collect();
}

/// The ticks of each stem.
fn read_stems<G: Group>(score: &Score<G>, stems: Option<&Stems>, rate: f32) -> StemTicks {
    let Some(s) = stems else {
        return StemTicks::default();
    };
    let of = |x: &Option<Vec<f32>>| x.as_ref().map(|p| teach::ticks(p, rate));
    let mut ticks = StemTicks {
        kick: teach::ticks(&s.kick, rate),
        sub: teach::ticks(&s.sub, rate),
        rest: teach::ticks(&s.rest, rate),
        decks: (s.decks.iter())
            .map(|d| teach::ticks(&d.sound, rate))
            .collect(),
        plain: s.decks.iter().map(|d| of(&d.plain)).collect(),
        straight: s.decks.iter().map(|d| of(&d.straight)).collect(),
        sources: Vec::new(),
    };
    name_sources(score, s, &mut ticks, rate);
    ticks
}

/// A master that does nothing: no glue, no clip, no shelf.
fn plain_master(m: dsp::MasterSettings) -> dsp::MasterSettings {
    dsp::MasterSettings {
        shelf_db: 0.0,
        ratio: 1.0,
        makeup_db: 0.0,
        drive: 0.0,
        ceiling_db: -0.1,
        ..m
    }
}

/// The deck `name` of `score` alone with its moves' edits taken off its
/// plays (a reverse, a strike, a brake, a gate, a rest, a smear; its
/// pitches and its velocities are the performance's and stay): the same
/// tape, the same chop, the same strip, in a score of its own, through a
/// master that does nothing.
fn edits_off<G: Group>(score: &Score<G>, name: &str, reel: bool) -> Result<Vec<f32>, String> {
    let held = score.parts().iter().find(|p| p.0 == name);
    let Some((name, reads, Part::Tape { tape, out })) = held else {
        return Err(format!("{name}: no such tape"));
    };
    let Out::Strip(strip) = out else {
        return Err(format!("{name}: it has no strip of its own"));
    };
    let mut tape = (**tape).clone();
    for play in tape.phrases.iter_mut().flat_map(|c| c.plays.iter_mut()) {
        play.edits
            .retain(|e| matches!(e, Edit::Pitch(_) | Edit::Velocity(_)));
    }
    // (In reel order: each step its own slice of the take, round and
    // round, nothing held and nothing pitched.)
    if reel {
        // (And read on through each join, as a reel does: shut inside
        // its slices it would have joins of its own.)
        tape.inside = false;
        let slices = teach::slices(&tape);
        for c in &mut tape.phrases {
            c.plays.clear();
            for (k, g) in c.ground.iter_mut().enumerate() {
                *g = k % slices;
            }
        }
    }
    let mut chart = score.chart.clone();
    chart.desk.master = plain_master(chart.desk.master);
    let mut alone = Score::new(chart, score.chart_reads());
    let strip = Strip {
        pump: None,
        ..strip.clone()
    };
    alone
        .tape(name, reads, tape, Out::Strip(strip))
        .map_err(|e| e.to_string())?;
    let audio = measure::render(&alone, 2.0).map_err(|e| e.to_string())?;
    Ok(teach::mono(&audio))
}

/// The parts of `score` rendered alone through a master that does
/// nothing: the kick (with its barrages), the sub, and each break deck,
/// as the song plays it and with its edits taken off; none for a song
/// without those parts, or with a part that cannot be silenced.
fn stems<G: Group>(score: &Score<G>) -> Result<Option<Stems>, String> {
    let names: Vec<&'static str> = score.parts().iter().map(|p| p.0).collect();
    let fixed = (score.parts().iter())
        .any(|(_, _, p)| matches!(p, Part::Guitars(_) | Part::Kit(_) | Part::Wobble(_)));
    let has = |n: &str| names.contains(&n);
    if fixed || !has("kick") || !has("sub") {
        return Ok(None);
    }
    let only = |keep: &dyn Fn(&str) -> bool| -> Result<Vec<f32>, String> {
        let mut s = score.clone();
        for n in &names {
            if !keep(n) {
                s = s.silenced(n).map_err(|e| e.to_string())?;
            }
        }
        s.chart.desk.master = plain_master(s.chart.desk.master);
        let audio = measure::render(&s, 2.0).map_err(|e| e.to_string())?;
        Ok(teach::mono(&audio))
    };
    let kick = only(&|n| n == "kick" || n == "barrage")?;
    let sub = only(&|n| n == "sub")?;
    // (A deck with nothing written for it plays nothing.)
    let (mut decks, mut notes) = (Vec::new(), Vec::new());
    for (name, _, p) in score.parts() {
        if let Part::Tape { tape, .. } = p
            && name.ends_with("break")
            && !tape.phrases.is_empty()
        {
            let mut control = |reel: bool| match edits_off(score, name, reel) {
                Ok(p) => Some(p),
                Err(e) => {
                    notes.push(format!(
                        "{name} {} could not be rendered ({e}): its ticks are counted as \
                         clicks where that would have told",
                        if reel { "played straight" } else { "with its edits taken off" }
                    ));
                    None
                }
            };
            let (plain, straight) = (control(false), control(true));
            decks.push(Deck {
                name,
                grains: teach::in_grains(score, name),
                sound: only(&|n| n == *name)?,
                plain,
                straight,
            });
        }
    }
    let mut breaks = vec![0.0f32; kick.len()];
    for deck in &decks {
        for (b, d) in breaks.iter_mut().zip(&deck.sound) {
            *b += d;
        }
    }
    let rest = only(&|n| !(n == "kick" || n == "barrage" || n == "sub" || n.ends_with("break")))?;
    // (The sub again with the cure where it meets the kick turned off.)
    let sub_uncured = match score.met() {
        Some(m) if m.cure != dsp::lowend::Cure::Off => {
            let mut s = score.cured(dsp::lowend::Cure::Off, 0.0);
            for n in &names {
                if *n != "sub" {
                    s = s.silenced(n).map_err(|e| e.to_string())?;
                }
            }
            s.chart.desk.master = plain_master(s.chart.desk.master);
            let audio = measure::render(&s, 2.0).map_err(|e| e.to_string())?;
            Some(teach::mono(&audio))
        }
        _ => None,
    };
    Ok(Some(Stems {
        kick,
        sub,
        decks,
        breaks,
        rest,
        sub_uncured,
        notes,
    }))
}

/// `f` done to the mix (two samples a frame) and to each stem (one).
fn everywhere(h: &mut Heard, f: impl Fn(&mut Vec<f32>, usize)) {
    f(&mut h.mix, 2);
    if let Some(s) = &mut h.stems {
        for x in [&mut s.kick, &mut s.sub, &mut s.breaks, &mut s.rest] {
            f(x, 1);
        }
        if let Some(x) = &mut s.sub_uncured {
            f(x, 1);
        }
        for d in &mut s.decks {
            f(&mut d.sound, 1);
            for p in [&mut d.plain, &mut d.straight].into_iter().flatten() {
                f(p, 1);
            }
        }
    }
}

/// Frames `to` of `v` (`ch` samples a frame) mixed with frames `from` of
/// it, round and round: `part` of the copy, the rest what was there.
fn copy(v: &mut [f32], ch: usize, from: (usize, usize), to: (usize, usize), part: f32) {
    let src = teach::piece(v, ch * from.0, ch * from.1).to_vec();
    if src.is_empty() {
        return;
    }
    let len = ch * to.1.saturating_sub(to.0);
    for (x, s) in (v.iter_mut().skip(ch * to.0).take(len)).zip(src.iter().cycle()) {
        *x = (1.0 - part) * *x + part * *s;
    }
}

/// `clean` with `fault` planted in it at `size`, what was planted in
/// words, and the frames a jump was planted at.
fn plant<G: Group>(
    fault: &str,
    size: f64,
    score: &Score<G>,
    clean: &Heard,
) -> Result<(Heard, String, Vec<usize>), String> {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let at = |bar: f64| measure::frame(bar, bpm, rate);
    let mut h = clean.clone();
    let mut jumps = Vec::new();
    let secs = sections(score, h.mix.len() / 2);
    let part = size as f32;
    let said = match fault {
        "clicks" => {
            let end = score.chart.end.to_f64();
            let bars: Vec<f64> = (0..8)
                .map(|k| ((f64::from(k) + 0.5) * end / 8.0).floor() + 0.26)
                .collect();
            for b in &bars {
                jumps.push(at(*b));
                jump(&mut h.mix, 2, at(*b), part);
            }
            format!("a jump of {size} in the mix at bars {bars:?}")
        }
        "cancel" => {
            let Some(s) = &mut h.stems else {
                return Err("cancel: this song has no kick and sub to plant it in".into());
            };
            for (s, k) in s.sub.iter_mut().zip(&s.kick) {
                *s = (1.0 - part) * *s - part * k;
            }
            h.ticks.sub = teach::ticks(&s.sub, rate);
            // (And in the mix: the lows of every other beat of the hard
            // sections taken down as far, the beat's edges eased.)
            let beat = at(0.25).max(1);
            let ease = (0.005 * rate).max(1.0);
            for side in 0..2 {
                let x: Vec<f32> = h.mix.iter().skip(side).step_by(2).copied().collect();
                let low = teach::band(&x, rate, Some(30.0), Some(120.0));
                for sec in secs.iter().filter(|s| s.hard) {
                    let frames = (h.mix.iter_mut().skip(side).step_by(2))
                        .zip(&low)
                        .skip(sec.a)
                        .take(sec.b - sec.a);
                    for (i, (v, l)) in frames.enumerate() {
                        let within = i % beat;
                        if (i / beat).is_multiple_of(2) {
                            continue;
                        }
                        let open = (within.min(beat - within) as f32 / ease).min(1.0);
                        *v -= part * open * l;
                    }
                }
            }
            format!(
                "{size} of the sub stem the kick turned over (together {:.1} dB of what \
                 they were), and the mix's 30 to 120 Hz down as far on every other beat \
                 of the hard sections",
                20.0 * (1.0 - size).max(1e-6).log10()
            )
        }
        "harsh" => {
            let more = 10f32.powf(part / 20.0) - 1.0;
            for side in 0..2 {
                let x: Vec<f32> = h.mix.iter().skip(side).step_by(2).copied().collect();
                let top = teach::band(&x, rate, Some(3_000.0), Some(8_000.0));
                for (v, t) in h.mix.iter_mut().skip(side).step_by(2).zip(&top) {
                    *v += more * t;
                }
            }
            format!("3 to 8 kHz of the mix up {size} dB")
        }
        "same" => {
            let quiet = (secs.iter().find(|s| s.name == "breakdown"))
                .or_else(|| secs.iter().find(|s| !s.hard && s.bars >= 4.0));
            let loud = (secs.iter().find(|s| s.name == "drop"))
                .or_else(|| secs.iter().find(|s| s.hard));
            let (Some(q), Some(l)) = (quiet, loud) else {
                return Err("same: no quiet section and hard section to plant it in".into());
            };
            everywhere(&mut h, |v, ch| copy(v, ch, (l.a, l.b), (q.a, q.b), part));
            h.ticks = read_stems(score, h.stems.as_ref(), rate);
            format!("{} {size} a copy of {}", q.label, l.label)
        }
        "loud-flat" => {
            let power = |s: &Sec| teach::power(teach::piece(&clean.mix, 2 * s.a, 2 * s.b));
            let (mut sum, mut n) = (0.0, 0.0);
            for s in secs.iter().filter(|s| s.hard) {
                sum += power(s) * (s.b - s.a) as f64;
                n += (s.b - s.a) as f64;
            }
            let target = sum / f64::max(n, 1.0);
            for s in secs.iter().filter(|s| !s.hard) {
                let whole = (target / power(s).max(1e-9)).sqrt().min(100.0);
                let gain = whole.powf(size) as f32;
                for v in h.mix.iter_mut().skip(2 * s.a).take(2 * (s.b - s.a)) {
                    *v *= gain;
                }
            }
            format!(
                "every quiet section of the mix brought {size} of the way (in dB) up to \
                 the hard sections' level"
            )
        }
        "late" => {
            let late = if size < 0.0 {
                at(-1.0 / size)
            } else {
                (size / 1000.0 * f64::from(rate)).round() as usize
            };
            everywhere(&mut h, |v, ch| {
                let n = (ch * late).min(v.len());
                v.rotate_right(n);
                for x in v.iter_mut().take(n) {
                    *x = 0.0;
                }
            });
            // (The same sound later has the same ticks later.)
            let later = |ticks: &mut Vec<Tick>| {
                for t in ticks.iter_mut() {
                    t.at += late;
                }
            };
            later(&mut h.ticks.kick);
            later(&mut h.ticks.sub);
            later(&mut h.ticks.rest);
            h.ticks.decks.iter_mut().for_each(later);
            h.ticks.plain.iter_mut().flatten().for_each(later);
            h.ticks.straight.iter_mut().flatten().for_each(later);
            let mut ticks = std::mem::take(&mut h.ticks);
            if let Some(s) = &h.stems {
                name_sources(score, s, &mut ticks, rate);
            }
            h.ticks = ticks;
            format!(
                "the sound {late} frames late against the grid ({:.1} ms{})",
                1000.0 * late as f64 / f64::from(rate),
                if size < 0.0 {
                    format!(", a {:.0}th of a bar", -size)
                } else {
                    String::new()
                }
            )
        }
        "loop" => {
            let long = (secs.iter().filter(|s| s.hard && s.bars >= 2.0))
                .max_by(|a, b| a.bars.total_cmp(&b.bars));
            let Some(s) = long else {
                return Err("loop: no hard section of two bars to plant it in".into());
            };
            let one = ((s.b - s.a) as f64 / s.bars).round() as usize;
            everywhere(&mut h, |v, ch| {
                copy(v, ch, (s.a, s.a + one), (s.a, s.b), part);
            });
            h.ticks = read_stems(score, h.stems.as_ref(), rate);
            format!("{} {size} its first bar round and round", s.label)
        }
        other => {
            let names: Vec<&str> = FAULTS.iter().map(|f| f.name).collect();
            return Err(format!("{other}: no such fault; one of {names:?} or all"));
        }
    };
    Ok((h, said, jumps))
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

/// What is asked: the song, a file to write, a fault to plant, whether
/// every move is to be a line, whether the stems are to be written.
struct Asked<'a> {
    genre: &'a str,
    seed: u64,
    out: Option<&'a str>,
    plant: Option<&'a str>,
    moves: bool,
    stems: bool,
    lags: bool,
}

/// `sound` written to the new file `name` (`ch` samples a frame; one is
/// written on both sides).
fn write(name: &str, sound: &[f32], ch: usize) -> Result<(), String> {
    let path = Path::new(name);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut w = play::wav::Writer::create_new(path).map_err(said)?;
    if ch == 2 {
        w.push(sound).map_err(said)?;
    } else {
        let both: Vec<f32> = sound.iter().flat_map(|x| [*x, *x]).collect();
        w.push(&both).map_err(said)?;
    }
    w.finish().map_err(said)?;
    println!("wrote {}", path.display());
    Ok(())
}

/// Whether a mark moved from `was` to `now`.
fn moved(was: &Mark, now: f64) -> bool {
    match (was.value.is_finite(), now.is_finite()) {
        (true, true) => (now - was.value).abs() >= was.moved,
        (a, b) => a != b,
    }
}

fn lags<G: Group>(score: &Score<G>, h: &Heard) {
    let rate = RATE as f32;
    let bar = 240.0 / score.chart.bpm.get() * f64::from(rate);
    let mix = teach::mono(&h.mix);
    let secs = sections(score, mix.len());
    for (name, _, part) in score.parts() {
        if let Part::Tape { tape, .. } = part && name.ends_with("break") {
            for c in &tape.phrases {
                println!("chop {name} {} {:?} {:?} {:?}", c.at.to_f64(), tape.fit, c.ground, c.plays);
            }
        }
    }
    let read = |name: &str, x: &[f32]| {
        for s in secs.iter().filter(|s| s.hard && s.bars >= 4.0) {
            let part = teach::piece(x, s.a, s.b);
            if teach::power(part) < 1e-10 {
                continue;
            }
            let best = teach::sameness(part, bar).unwrap_or(f64::NAN);
            let [one, two, four, eight] = [1, 2, 4, 8]
                .map(|lag| teach::similarity_at(part, bar, lag).unwrap_or(f64::NAN));
            println!("lags {name} {best:.4} {one:.4} {two:.4} {four:.4} {eight:.4} {}", s.label);
        }
    };
    println!("stem correlations: best-of-two, 1, 2, 4, 8 bars; section");
    read("mix", &mix);
    read("low", &teach::band(&mix, rate, None, Some(200.0)));
    read("top", &teach::band(&mix, rate, Some(1_000.0), None));
    if let Some(stems) = &h.stems {
        let lows: Vec<_> = stems.kick.iter().zip(&stems.sub).map(|(a, b)| a + b).collect();
        read("kick+sub", &teach::band(&lows, rate, None, Some(200.0)));
        read("rest", &stems.rest);
        read("edited", &stems.breaks);
        if stems.decks.iter().all(|d| d.plain.is_some()) {
            let mut dry = vec![0.0; stems.breaks.len()];
            for deck in stems.decks.iter().filter_map(|d| d.plain.as_ref()) {
                for (sum, sample) in dry.iter_mut().zip(deck) {
                    *sum += sample;
                }
            }
            read("dry", &dry);
        }
    }
}

fn judge<G: Group>(
    asked: &Asked<'_>,
    score: Result<Score<G>, pattern::time::Refused>,
) -> Result<(), String> {
    let score = score.map_err(|e| e.to_string())?;
    let rate = f64::from(RATE);
    let began = Instant::now();
    let mix = measure::render(&score, 2.0).map_err(|e| e.to_string())?;
    let took = began.elapsed().as_secs_f64();
    let seconds = mix.len() as f64 / 2.0 / rate;
    let began = Instant::now();
    let stems = stems(&score)?;
    let stems_took = began.elapsed().as_secs_f64();
    let ticks = read_stems(&score, stems.as_ref(), RATE as f32);
    let clean = Heard { mix, stems, ticks };
    println!(
        "teacher: {} seed {}: {} bpm, {:.1} bars, {seconds:.1} s",
        asked.genre,
        asked.seed,
        score.chart.bpm.get(),
        score.chart.end.to_f64()
    );
    for (k, v) in score.drawn() {
        println!("  drew {k}: {v}");
    }
    for d in clean.stems.iter().flat_map(|s| s.decks.iter()) {
        let fit = if d.grains { "in grains" } else { "as a record" };
        println!("  deck {}: played {fit}", d.name);
    }
    let began = Instant::now();
    let asks = Asks {
        moves: asked.moves,
        rates: true,
    };
    if asked.lags {
        lags(&score, &clean);
    }
    let base = report(&score, &clean, asks);
    let read_took = began.elapsed().as_secs_f64();
    for line in &base.lines {
        println!("{line}");
    }
    println!("7 RENDER COST (good: under 1 s of render a second of sound, on one core)");
    println!(
        "  the song: {took:.1} s for {seconds:.1} s of sound; its stems another \
         {stems_took:.1} s; reading it {read_took:.1} s"
    );
    println!(
        "= render cost: {:.3} s a second of sound",
        took / seconds.max(1e-9)
    );
    if asked.stems
        && let Some(s) = &clean.stems
    {
        write("stem-kick.wav", &s.kick, 1)?;
        write("stem-sub.wav", &s.sub, 1)?;
        write("stem-other-parts.wav", &s.rest, 1)?;
        for d in &s.decks {
            let name = d.name.replace(' ', "-");
            write(&format!("stem-{name}.wav"), &d.sound, 1)?;
            if let Some(p) = &d.plain {
                write(&format!("stem-{name}-edits-off.wav"), p, 1)?;
            }
            if let Some(p) = &d.straight {
                write(&format!("stem-{name}-straight.wav"), p, 1)?;
            }
        }
    }
    let faults: Vec<&Fault> = match asked.plant {
        Some("all") => FAULTS.iter().collect(),
        Some(one) => match FAULTS.iter().find(|f| f.name == one) {
            Some(f) => vec![f],
            None => {
                let names: Vec<&str> = FAULTS.iter().map(|f| f.name).collect();
                return Err(format!("{one}: no such fault; one of {names:?} or all"));
            }
        },
        None => Vec::new(),
    };
    let quick = Asks {
        moves: false,
        rates: false,
    };
    let mut judged = clean.mix.clone();
    for fault in &faults {
        println!(
            "PLANTED {}: its marks at each size, smallest first",
            fault.name
        );
        let mut first: BTreeMap<&str, f64> = BTreeMap::new();
        let mut others = Vec::new();
        for size in fault.sizes {
            let (planted, said, jumps) = plant(fault.name, *size, &score, &clean)?;
            let read = report(&score, &planted, quick);
            println!("  size {size}: {said}");
            if !jumps.is_empty() {
                let ticks = teach::ticks(&teach::mono(&planted.mix), RATE as f32);
                let near = |j: &&usize| ticks.iter().any(|t| t.at.abs_diff(**j) <= 44);
                println!(
                    "    of the {} jumps planted, {} are read as ticks",
                    jumps.len(),
                    jumps.iter().filter(near).count()
                );
            }
            others.clear();
            for was in &base.marks {
                let Some(now) = read.marks.iter().find(|m| m.name == was.name) else {
                    continue;
                };
                let did = moved(was, now.value);
                if fault.marks.contains(&was.name.as_str()) {
                    println!(
                        "    {} {}: {:.2} -> {:.2} {}",
                        if did { "MOVED" } else { "     " },
                        was.name,
                        was.value,
                        now.value,
                        now.unit
                    );
                    if let (true, Some(name)) =
                        (did, fault.marks.iter().find(|m| **m == was.name))
                    {
                        first.entry(*name).or_insert(*size);
                    }
                } else if did {
                    others.push(format!(
                        "{} {:.2} -> {:.2}",
                        was.name, was.value, now.value
                    ));
                }
            }
            if faults.len() == 1 {
                judged = planted.mix;
            }
        }
        for name in fault.marks {
            match first.get(name) {
                Some(size) => println!("  smallest size that moved {name}: {size}"),
                None => println!("  no size moved {name}"),
            }
        }
        println!(
            "  at the largest size, moved besides ({}): {}",
            others.len(),
            others.join("; ")
        );
    }
    if let Some(out) = asked.out {
        write(out, &judged, 2)?;
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let usage =
        "usage: teacher GENRE[:STYLE] SEED [OUT.wav] [--plant FAULT] [--moves] [--stems] [--lags]";
    let mut plain = Vec::new();
    let mut fault = None;
    let (mut moves, mut stems) = (false, false);
    let mut lags = false;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        if a == "--plant" {
            fault = Some(rest.next().ok_or(usage)?.as_str());
        } else if a == "--moves" {
            moves = true;
        } else if a == "--lags" {
            lags = true;
        } else if a == "--stems" {
            stems = true;
        } else {
            plain.push(a.as_str());
        }
    }
    let (genre, seed, out) = match plain.as_slice() {
        [genre, seed] => (*genre, *seed, None),
        [genre, seed, out] => (*genre, *seed, Some(*out)),
        _ => return Err(usage.into()),
    };
    let seed: u64 = seed.parse().map_err(|_| format!("{seed}: not a seed"))?;
    let (name, style) = genre
        .split_once(':')
        .map_or((genre, None), |(n, s)| (n, Some(s)));
    let style = match style {
        Some("witch") => Some("witchhouse"),
        Some("gaze") => Some("blackgaze"),
        Some("war") => Some("warmetal"),
        other => other,
    };
    let asked = Asked {
        genre,
        seed,
        out,
        plant: fault,
        moves,
        stems,
        lags,
    };
    let takes = Takes::of(seed);
    match name {
        "breakcore" => judge(&asked, breakcore::breakcore(&takes, &settings(style)?)),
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
            eprintln!("teacher: {e}");
            ExitCode::FAILURE
        }
    }
}
