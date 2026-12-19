//! A teacher's report on one whole generated song: what `pattern::teach`
//! measures of it, a measure a line, each with its number and its unit,
//! section by section where that says more; the lines that begin `=` are
//! the song's marks, the numbers a change to the program is judged by.
//!
//! ```text
//! cargo run --release -p pattern --example teacher -- GENRE[:STYLE] SEED [OUT.wav] [--plant FAULT] [--moves]
//! cargo run --release -p pattern --example teacher -- breakcore 1 --plant all
//! ```
//!
//! With `--moves`, every published move is a line: its bar, the deck it
//! was read on, what was read of it.
//!
//! What it reads: 1 loudness and crest by section, and how far each hard
//! section stands over the quiet one before it; 2 whether the kick and the
//! sub fight (each rendered alone through a master that does nothing, and
//! their sum set against the two apart, 30 to 120 Hz), and how steady the
//! low end is beat to beat; 3 how much of the time the top is harsh; 4 how
//! far apart the sections are, and how alike the bars inside one are; 5
//! whether each move the editor publishes is heard where it is claimed (in
//! the break decks rendered alone; a cut in the mix); 6 the clicks, by
//! bar; 7 what the render cost against the song's length.
//!
//! `--plant FAULT` damages what was rendered, after rendering, and reads
//! it again: the proof that a measure catches what it is for. The faults:
//! `clicks` (eight jumps), `cancel` (the sub mostly the kick turned over),
//! `harsh` (3 to 8 kHz up 9 dB), `same` (the breakdown a copy of the
//! drop), `loud-flat` (the quiet sections brought up to the hard ones),
//! `late-cut` (the sound a 32nd of a bar late against the grid), `loop`
//! (the longest hard section its first bar round and round), or `all`
//! (each in turn, on one render). With an OUT.wav, what was judged is
//! written (the planted sound, where one fault is planted); it refuses to
//! write over a file that is there.

use pattern::draw::{Group, Takes};
use pattern::lower::RATE;
use pattern::measure;
use pattern::score::{Part, Score};
use pattern::settings::{Kind, Settings, Value};
use pattern::teach::{self, Tick};
use pattern::{breakcore, dubstep, thall, trap};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

/// The faults `--plant` knows.
const FAULTS: [&str; 7] = [
    "clicks",
    "cancel",
    "harsh",
    "same",
    "loud-flat",
    "late-cut",
    "loop",
];

/// The kinds of move that are checked, in the order they are marked.
const CHECKED: [&str; 9] = [
    "cut",
    "barrage",
    "stop",
    "gate",
    "stutter",
    "roll",
    "threes",
    "staircase",
    "loop",
];

/// The parts of a song rendered alone (mono), through a master that does
/// nothing.
#[derive(Clone)]
struct Stems {
    kick: Vec<f32>,
    sub: Vec<f32>,
    /// Each break deck that plays, by its part's name.
    decks: Vec<(&'static str, Vec<f32>)>,
    /// The decks' sum.
    breaks: Vec<f32>,
}

/// What is judged: the song as it comes out of the master, and its stems
/// where the song has the parts for them.
#[derive(Clone)]
struct Heard {
    mix: Vec<f32>,
    stems: Option<Stems>,
}

/// A mark: one number of the whole song.
struct Mark {
    name: String,
    value: f64,
    unit: &'static str,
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

    fn mark(&mut self, name: &str, value: f64, unit: &'static str, moved: f64) {
        self.lines.push(format!("= {name}: {value:.2} {unit}"));
        self.marks.push(Mark {
            name: name.to_string(),
            value,
            unit,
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

/// What the teacher reads of `h`, the song of `score`; with `every`, every
/// move it reads is a line.
fn report<G: Group>(score: &Score<G>, h: &Heard, every: bool) -> Report {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let bar = 240.0 / bpm * f64::from(rate);
    let mono = teach::mono(&h.mix);
    let secs = sections(score, mono.len());
    let seconds = mono.len() as f64 / f64::from(rate);
    let mut r = Report::default();

    // 1 Loudness.
    r.say(
        "1 LOUDNESS (good: a hard section 5 to 7 LU over the quiet one before it, as the \
         owner's exports, a build between them passed over; a hard section's crest 7 dB or \
         more)"
            .into(),
    );
    let whole = f64::from(dsp::measure::loudness(&h.mix, rate));
    let peak = 20.0 * f64::from(dsp::measure::true_peak(&h.mix).max(1e-9)).log10();
    let mut loud = Vec::new();
    let mut crests = Vec::new();
    for s in &secs {
        let stereo = teach::piece(&h.mix, 2 * s.a, 2 * s.b);
        let lufs = f64::from(dsp::measure::loudness(stereo, rate));
        let crest = teach::crest(stereo);
        r.say(format!(
            "  {}: {lufs:.1} LUFS, crest {crest:.1} dB",
            s.label
        ));
        loud.push((s.weight, lufs));
        if s.hard {
            crests.push(crest);
        }
    }
    let arrivals = teach::arrivals(&loud);
    for (k, j, by) in &arrivals {
        if let (Some(here), Some(before)) = (secs.get(*k), secs.get(*j)) {
            r.say(format!(
                "  arrival {}: {by:+.1} LU over {}",
                here.label, before.label
            ));
        }
    }
    let by: Vec<f64> = arrivals.iter().map(|a| a.2).collect();
    r.mark("loudness", whole, "LUFS", 1.0);
    r.mark("true peak", peak, "dBTP", 0.5);
    r.mark("crest", teach::crest(&h.mix), "dB", 1.0);
    r.mark("crest, hard sections (mean)", mean(&crests), "dB", 1.0);
    r.mark("arrival contrast (mean)", mean(&by), "LU", 1.5);
    r.mark("arrival contrast (least)", least(&by), "LU", 1.5);

    // 2 Kick against sub.
    r.say(
        "2 KICK AGAINST SUB (good: together at 0 dB or over, no window under -3 dB; the \
         low end steady beat to beat)"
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
                "  whole song: {} eighths both sound in; the stems' peaks: kick {:.1}, sub \
                 {:.1}, breaks {:.1} dBFS",
                f.windows,
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.kick))),
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.sub))),
                2.0 * teach::db(f64::from(dsp::measure::peak(&st.breaks))),
            ));
            r.mark("kick and sub together (median)", f.median, "dB", 1.0);
            r.mark("kick and sub together (worst tenth)", f.worst, "dB", 1.5);
            r.mark("kick and sub fighting", 100.0 * f.fights, "% of eighths", 5.0);
        }
        None => r.say("  not read: this song has no kick and sub to render alone".into()),
    }
    let low = teach::band(&mono, rate, Some(30.0), Some(120.0));
    let mut unsteady = Vec::new();
    for s in secs.iter().filter(|s| s.hard) {
        let u = teach::steadiness(teach::piece(&low, s.a, s.b), (bar / 4.0).round() as usize);
        r.say(format!(
            "  {}: low end {u:.1} dB unsteady beat to beat",
            s.label
        ));
        unsteady.push(u);
    }
    r.mark(
        "low end unsteady, hard sections (mean)",
        mean(&unsteady),
        "dB",
        1.0,
    );

    // 3 Harshness.
    r.say(format!(
        "3 HARSHNESS (good: less; a frame is harsh where 3 to 8 kHz holds over {:.1} % of \
         it, pink noise's share)",
        100.0 * teach::PINK_TOP
    ));
    for s in &secs {
        let x = teach::harsh(teach::piece(&mono, s.a, s.b), rate, teach::PINK_TOP);
        r.say(format!(
            "  {}: harsh {:.1} % of the time; top against whole {:.1} dB (median), {:.1} dB \
             (95th percentile)",
            s.label,
            100.0 * x.over,
            x.median,
            x.loud
        ));
    }
    let x = teach::harsh(&mono, rate, teach::PINK_TOP);
    r.mark("harsh", 100.0 * x.over, "% of the time", 2.0);
    r.mark("top against whole (median)", x.median, "dB", 2.0);
    r.mark("top against whole (95th percentile)", x.loud, "dB", 2.0);

    // 4 How different the sections are.
    r.say(
        "4 SECTIONS APART (good: further; spectrum in dB over 18 half-octave bands, \
         strokes as the share of a bar's sixteenths that differ, lows and tops; inside a \
         section, bars well under 1 alike)"
            .into(),
    );
    let thud = teach::band(&mono, rate, None, Some(200.0));
    let top = teach::band(&mono, rate, Some(1_000.0), None);
    let prints: Vec<(Vec<f64>, Vec<f64>)> = (secs.iter())
        .map(|s| {
            let mut strokes = teach::onsets(teach::piece(&thud, s.a, s.b), bar / 16.0).to_vec();
            strokes.extend(teach::onsets(teach::piece(&top, s.a, s.b), bar / 16.0));
            (teach::shape(teach::piece(&mono, s.a, s.b), rate), strokes)
        })
        .collect();
    let between = |i: usize, j: usize| -> Option<(f64, f64)> {
        let (p, q) = (prints.get(i)?, prints.get(j)?);
        Some((
            teach::apart(&p.0, &q.0),
            teach::pattern_apart(&p.1, &q.1),
        ))
    };
    let (mut next, mut named, mut returns) = (Vec::new(), Vec::new(), Vec::new());
    let mut turned = Vec::new();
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
                }
            }
        }
    }
    let firsts = |v: &[(f64, f64)]| -> Vec<f64> { v.iter().map(|d| d.0).collect() };
    let seconds_of = |v: &[(f64, f64)]| -> Vec<f64> { v.iter().map(|d| d.1).collect() };
    r.mark(
        "section from the one before, spectrum (mean)",
        mean(&firsts(&next)),
        "dB",
        0.5,
    );
    r.mark(
        "section from the one before, strokes (mean)",
        mean(&seconds_of(&next)),
        "of a bar",
        0.03,
    );
    r.mark(
        "nearest two sections of different names, spectrum",
        least(&firsts(&named)),
        "dB",
        0.5,
    );
    r.mark(
        "nearest two sections of different names, strokes",
        least(&seconds_of(&named)),
        "of a bar",
        0.03,
    );
    r.mark(
        "nearest hard section and quiet one, spectrum",
        least(&firsts(&turned)),
        "dB",
        0.5,
    );
    r.mark(
        "nearest hard section and quiet one, strokes",
        least(&seconds_of(&turned)),
        "of a bar",
        0.03,
    );
    r.mark(
        "a return from its first, spectrum (mean)",
        mean(&firsts(&returns)),
        "dB",
        0.5,
    );
    r.mark(
        "a return from its first, strokes (mean)",
        mean(&seconds_of(&returns)),
        "of a bar",
        0.03,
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
        "5 EDITS AGAINST THE GRID (good: every move found as claimed; each read on the \
         break deck that plays it, alone, where the song has them; a cut in the mix; a \
         reverse, a smear, a repitch, a crush and a swap are counted, not checked)"
            .into(),
    );
    let decks: Vec<(&'static str, &[f32])> = (h.stems.iter())
        .flat_map(|s| s.decks.iter().map(|d| (d.0, d.1.as_slice())))
        .collect();
    let claims = teach::claims(score, &mono, &decks, rate);
    if every {
        for c in &claims {
            r.say(format!(
                "  move at bar {:.3} for {:.3}: {} on {}: read {:?} (and {:?}), {} of {} \
                 strokes land: {}",
                c.bar,
                c.bars,
                c.what,
                c.deck.unwrap_or("no one deck"),
                c.reading,
                c.also,
                c.strokes.0,
                c.strokes.1,
                match c.found {
                    Some(true) => "as claimed",
                    Some(false) => "NOT as claimed",
                    None => "not checked",
                }
            ));
        }
    }
    let mut kinds: BTreeMap<&str, Vec<&teach::Claim>> = BTreeMap::new();
    for c in &claims {
        kinds.entry(c.what).or_default().push(c);
    }
    let (mut on, mut strokes) = (0usize, 0usize);
    for (what, of) in &kinds {
        let read: Vec<f64> = of.iter().filter_map(|c| c.reading).collect();
        let checked = of.iter().filter(|c| c.found.is_some()).count();
        let found = of.iter().filter(|c| c.found == Some(true)).count();
        on += of.iter().map(|c| c.strokes.0).sum::<usize>();
        strokes += of.iter().map(|c| c.strokes.1).sum::<usize>();
        if checked == 0 {
            r.say(format!("  {what}: {} published, not checked", of.len()));
            continue;
        }
        r.say(format!(
            "  {what}: {} published, {checked} checked, {found} found as claimed (read: \
             least {:.1}, median {:.1}, most {:.1})",
            of.len(),
            least(&read),
            teach::quantile(&read, 0.5),
            most(&read)
        ));
        let missed: Vec<String> = (of.iter())
            .filter(|c| c.found == Some(false))
            .map(|c| {
                format!(
                    "{:.3} {} ({:.1})",
                    c.bar,
                    c.deck.unwrap_or(""),
                    c.reading.unwrap_or(f64::NAN)
                )
            })
            .collect();
        if !missed.is_empty() {
            r.say(format!(
                "    not as claimed, at bar, on deck (read): {}",
                missed.join(", ")
            ));
        }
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
    let share = |found: usize, of: usize| {
        if of == 0 {
            f64::NAN
        } else {
            100.0 * found as f64 / of as f64
        }
    };
    let nothing: &[&teach::Claim] = &[];
    let cuts = kinds.get("cut").map_or(nothing, |v| v.as_slice());
    let inside: Vec<f64> = cuts.iter().filter_map(|c| c.reading).collect();
    let late: Vec<f64> = cuts.iter().filter_map(|c| c.also).collect();
    let middle = |v: &[f64]| {
        if v.is_empty() {
            f64::NAN
        } else {
            teach::quantile(v, 0.5)
        }
    };
    r.mark("level inside a cut (median)", middle(&inside), "dB", 6.0);
    r.mark("level inside a cut (loudest)", most(&inside), "dB", 6.0);
    r.mark(
        "level in a cut's second half (loudest)",
        most(&late),
        "dB",
        6.0,
    );
    for what in CHECKED {
        let of = kinds.get(what).map_or(nothing, |v| v.as_slice());
        let checked = of.iter().filter(|c| c.found.is_some()).count();
        let found = of.iter().filter(|c| c.found == Some(true)).count();
        r.mark(
            &format!("{what} found as claimed"),
            share(found, checked),
            "% of them",
            10.0,
        );
    }
    r.mark(
        "strokes landing on their grid",
        share(on, strokes),
        "% of them",
        10.0,
    );

    // 6 Clicks.
    r.say(
        "6 CLICKS (good: none; a jump in the mix that stands 12 dB over what bends within \
         40 ms of it, the kick's own strokes aside)"
            .into(),
    );
    let all = teach::ticks(&mono, rate);
    let near = (0.0015 * rate) as usize;
    let stem_ticks = |x: Option<&[f32]>| -> Vec<Tick> {
        x.map(|x| teach::ticks(x, rate)).unwrap_or_default()
    };
    let of_kick = stem_ticks(h.stems.as_ref().map(|s| s.kick.as_slice()));
    let of_sub = stem_ticks(h.stems.as_ref().map(|s| s.sub.as_slice()));
    let of_breaks = stem_ticks(h.stems.as_ref().map(|s| s.breaks.as_slice()));
    let clicks = teach::unmatched(&all, &of_kick, near);
    let from = |t: &Tick| -> &'static str {
        let has = |o: &[Tick]| o.iter().any(|x| x.at.abs_diff(t.at) <= near);
        match (has(&of_breaks), has(&of_sub)) {
            (true, _) => "the breaks",
            (false, true) => "the sub",
            (false, false) => "another part, or the mix",
        }
    };
    let mut by_part: BTreeMap<&str, usize> = BTreeMap::new();
    for t in &clicks {
        *by_part.entry(from(t)).or_default() += 1;
    }
    let sizes: Vec<f64> = of_kick.iter().map(|t| t.size).collect();
    r.say(format!(
        "  {} ticks in the mix, {} of them the kick's strokes; of the rest: {by_part:?}; \
         the kick alone ticks {} times, a jump of {:.3} (median)",
        all.len(),
        all.len() - clicks.len(),
        of_kick.len(),
        teach::quantile(&sizes, 0.5)
    ));
    let mut worst: Vec<&Tick> = clicks.iter().collect();
    worst.sort_by(|a, b| b.size.total_cmp(&a.size));
    for t in worst.iter().take(40) {
        let at_bar = t.at as f64 / bar;
        let sec = secs.iter().find(|s| (s.a..s.b).contains(&t.at));
        let edge = score.moves().iter().find(|c| {
            [c.span.from(), c.span.to()]
                .iter()
                .any(|q| measure::frame(q.to_f64(), bpm, rate).abs_diff(t.at) <= 2 * near)
        });
        r.say(format!(
            "  bar {} + {:.2} sixteenths ({}): a jump of {:.3}, {:.0} dB over what is \
             around it, from {}{}",
            at_bar.floor(),
            16.0 * at_bar.fract(),
            sec.map_or("past the end", |s| s.name),
            t.size,
            t.over,
            from(t),
            edge.map_or(String::new(), |c| format!(
                ", on the edge of a {}",
                teach::kind(c.what)
            )),
        ));
    }
    r.mark(
        "clicks",
        clicks.len() as f64 / (seconds / 60.0).max(1e-9),
        "a minute",
        0.5,
    );
    r
}

/// The parts of `score` rendered alone through a master that does nothing
/// (no glue, no clip, no shelf): the kick (with its barrages), the sub and
/// the break decks; none for a song without those parts, or with a part
/// that cannot be silenced.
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
        s.chart.desk.master = dsp::MasterSettings {
            shelf_db: 0.0,
            ratio: 1.0,
            makeup_db: 0.0,
            drive: 0.0,
            ceiling_db: -0.1,
            ..s.chart.desk.master
        };
        let audio = measure::render(&s, 2.0).map_err(|e| e.to_string())?;
        Ok(teach::mono(&audio))
    };
    let kick = only(&|n| n == "kick" || n == "barrage")?;
    let sub = only(&|n| n == "sub")?;
    // (A deck with nothing written for it plays nothing.)
    let mut decks = Vec::new();
    for (name, _, p) in score.parts() {
        if let Part::Tape { tape, .. } = p
            && name.ends_with("break")
            && !tape.phrases.is_empty()
        {
            decks.push((*name, only(&|n| n == *name)?));
        }
    }
    let mut breaks = vec![0.0f32; kick.len()];
    for (_, deck) in &decks {
        for (b, d) in breaks.iter_mut().zip(deck) {
            *b += d;
        }
    }
    Ok(Some(Stems {
        kick,
        sub,
        decks,
        breaks,
    }))
}

/// `f` done to the mix (two samples a frame) and to each stem (one).
fn everywhere(h: &mut Heard, f: impl Fn(&mut Vec<f32>, usize)) {
    f(&mut h.mix, 2);
    if let Some(s) = &mut h.stems {
        for x in [&mut s.kick, &mut s.sub, &mut s.breaks] {
            f(x, 1);
        }
        for (_, x) in &mut s.decks {
            f(x, 1);
        }
    }
}

/// Frames `to` of `v` (`ch` samples a frame) written over with frames
/// `from` of it, round and round.
fn copy(v: &mut [f32], ch: usize, from: (usize, usize), to: (usize, usize)) {
    let src = teach::piece(v, ch * from.0, ch * from.1).to_vec();
    if src.is_empty() {
        return;
    }
    let len = ch * to.1.saturating_sub(to.0);
    for (x, s) in (v.iter_mut().skip(ch * to.0).take(len)).zip(src.iter().cycle()) {
        *x = *s;
    }
}

/// `clean` with `fault` planted in it, what was planted in words, and the
/// frames a jump was planted at.
fn plant<G: Group>(
    fault: &str,
    score: &Score<G>,
    clean: &Heard,
) -> Result<(Heard, String, Vec<usize>), String> {
    let rate = RATE as f32;
    let bpm = score.chart.bpm.get();
    let at = |bar: f64| measure::frame(bar, bpm, rate);
    let mut h = clean.clone();
    let mut jumps = Vec::new();
    let secs = sections(score, h.mix.len() / 2);
    let said = match fault {
        "clicks" => {
            let end = score.chart.end.to_f64();
            let bars: Vec<f64> = (0..8)
                .map(|k| ((f64::from(k) + 0.5) * end / 8.0).floor() + 0.26)
                .collect();
            for b in &bars {
                jumps.push(at(*b));
                let frames = h.mix.as_chunks_mut::<2>().0;
                for (i, f) in frames.iter_mut().skip(at(*b)).take(220).enumerate() {
                    let step = 0.5 * (-(i as f32) / 44.0).exp();
                    for v in f {
                        *v += step;
                    }
                }
            }
            format!("a jump of 0.5 in the mix at bars {bars:?}")
        }
        "cancel" => {
            let Some(s) = &mut h.stems else {
                return Err("cancel: this song has no kick and sub to plant it in".into());
            };
            for (s, k) in s.sub.iter_mut().zip(&s.kick) {
                *s = 0.25 * *s - 0.75 * k;
            }
            "the sub stem a quarter of itself less three quarters of the kick: together a \
             quarter of what they were"
                .to_string()
        }
        "harsh" => {
            let more = 10f32.powf(9.0 / 20.0) - 1.0;
            for side in 0..2 {
                let x: Vec<f32> = h.mix.iter().skip(side).step_by(2).copied().collect();
                let top = teach::band(&x, rate, Some(3_000.0), Some(8_000.0));
                for (v, t) in h.mix.iter_mut().skip(side).step_by(2).zip(&top) {
                    *v += more * t;
                }
            }
            "3 to 8 kHz of the mix up 9 dB".to_string()
        }
        "same" => {
            let quiet = (secs.iter().find(|s| s.name == "breakdown"))
                .or_else(|| secs.iter().find(|s| !s.hard && s.bars >= 4.0));
            let loud = (secs.iter().find(|s| s.name == "drop"))
                .or_else(|| secs.iter().find(|s| s.hard));
            let (Some(q), Some(l)) = (quiet, loud) else {
                return Err("same: no quiet section and hard section to plant it in".into());
            };
            everywhere(&mut h, |v, ch| copy(v, ch, (l.a, l.b), (q.a, q.b)));
            format!("{} a copy of {}", q.label, l.label)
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
                let gain = (target / power(s).max(1e-9)).sqrt().min(100.0) as f32;
                for v in h.mix.iter_mut().skip(2 * s.a).take(2 * (s.b - s.a)) {
                    *v *= gain;
                }
            }
            "every quiet section of the mix brought up to the hard sections' level".to_string()
        }
        "late-cut" => {
            let late = at(1.0 / 32.0);
            everywhere(&mut h, |v, ch| {
                let n = (ch * late).min(v.len());
                v.rotate_right(n);
                for x in v.iter_mut().take(n) {
                    *x = 0.0;
                }
            });
            format!("the sound {late} frames (a 32nd of a bar) late against the grid")
        }
        "loop" => {
            let long = (secs.iter().filter(|s| s.hard && s.bars >= 2.0))
                .max_by(|a, b| a.bars.total_cmp(&b.bars));
            let Some(s) = long else {
                return Err("loop: no hard section of two bars to plant it in".into());
            };
            let one = ((s.b - s.a) as f64 / s.bars).round() as usize;
            everywhere(&mut h, |v, ch| copy(v, ch, (s.a, s.a + one), (s.a, s.b)));
            format!("{} its first bar round and round", s.label)
        }
        other => return Err(format!("{other}: no such fault; one of {FAULTS:?} or all")),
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

/// What is asked: the song, a file to write, a fault to plant, and
/// whether every move is to be a line.
struct Asked<'a> {
    genre: &'a str,
    seed: u64,
    out: Option<&'a str>,
    plant: Option<&'a str>,
    moves: bool,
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
    let clean = Heard { mix, stems };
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
    let began = Instant::now();
    let base = report(&score, &clean, asked.moves);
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
    let faults: Vec<&str> = match asked.plant {
        Some("all") => FAULTS.to_vec(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    let mut judged = clean.mix.clone();
    for fault in &faults {
        let (planted, said, jumps) = plant(fault, &score, &clean)?;
        let read = report(&score, &planted, false);
        println!("PLANTED {fault}: {said}");
        if !jumps.is_empty() {
            let ticks = teach::ticks(&teach::mono(&planted.mix), RATE as f32);
            let near = |j: &&usize| ticks.iter().any(|t| t.at.abs_diff(**j) <= 88);
            println!(
                "  of the {} jumps planted, {} are read as ticks",
                jumps.len(),
                jumps.iter().filter(near).count()
            );
        }
        for (was, now) in base.marks.iter().zip(&read.marks) {
            let moved = match (was.value.is_finite(), now.value.is_finite()) {
                (true, true) => (now.value - was.value).abs() >= was.moved,
                (a, b) => a != b,
            };
            println!(
                "  {} {}: {:.2} -> {:.2} {}",
                if moved { "MOVED" } else { "     " },
                was.name,
                was.value,
                now.value,
                was.unit
            );
        }
        if faults.len() == 1 {
            judged = planted.mix;
        }
    }
    if let Some(out) = asked.out {
        let path = Path::new(out);
        let mut w =
            play::wav::Writer::create_new(path).map_err(|e| format!("{}: {e}", path.display()))?;
        w.push(&judged)
            .and_then(|()| w.finish())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: teacher GENRE[:STYLE] SEED [OUT.wav] [--plant FAULT] [--moves]";
    let mut plain = Vec::new();
    let mut fault = None;
    let mut moves = false;
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        if a == "--plant" {
            fault = Some(rest.next().ok_or(usage)?.as_str());
        } else if a == "--moves" {
            moves = true;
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
