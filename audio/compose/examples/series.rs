//! Read-only, leave-one-song-out diagnostics. `worlds calibration` reads only
//! pattern scores. The decision boundary is `features`: no names, presets,
//! tempo, labels or seed. A sixteenth is an analysis bin, not an audio model.
use compose::pattern::{
    self, Genre,
    lane::{Cue, Gesture},
    score::{
        Bpm, Chart, CutKick, Edit, Held, Part, Rigged, Role, Score, Stretch, Tape, Voice, Voiced,
    },
    time::Q,
};
use compose::vau::{
    self,
    read::{Form, Node, page, read},
};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use synth::instruments::node::{self, Drum};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const KICK: i32 = -1;
const SNARE: i32 = -2;
const OTHER: i32 = -3;
const LOW: i32 = 48;
fn drum(d: Drum) -> i32 {
    match d {
        Drum::Kick => KICK,
        Drum::Snare | Drum::Clap => SNARE,
        _ => OTHER,
    }
}
fn tick(q: Q) -> i32 {
    (16. * q.to_f64()).round() as i32
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    at: i32,
    len: i32,
    p: i32,
    line: usize,
}
impl Hit {
    fn new(at: Q, len: Q, p: i32, line: usize) -> Self {
        Self {
            at: if p < 0 {
                (at.to_f64() * 16. + 0.0001).floor() as i32
            } else {
                tick(at)
            },
            len: tick(len).max(1),
            p,
            line,
        }
    }
}
// The concrete hit type is needed to read the pitch erased by Voice::placed.
// Never keep recipe, velocity, take count or player identity as a feature.
fn notes(v: &dyn Voice, id: usize) -> Result<Vec<Hit>> {
    let any = v.any();
    if let Some(c) = any.downcast_ref::<pattern::tower::cello::PerformedCello>() {
        return Ok(c
            .placed()
            .into_iter()
            .zip(c.asks())
            .map(|((at, len, _), ask)| Hit::new(at, len, ask.pitch.round() as i32, id))
            .collect());
    }
    if let Some(g) = any.downcast_ref::<Rigged>() {
        return Ok(g
            .notes
            .iter()
            .map(|n| Hit::new(n.at, n.len, n.v.pitch.get(), id))
            .collect());
    }
    if let Some(k) = any.downcast_ref::<Voiced<node::Kit>>() {
        return Ok(k
            .notes
            .iter()
            .map(|n| Hit::new(n.at, n.len, drum(n.v.hit.drum), id))
            .collect());
    }
    if any.is::<CutKick>() || any.is::<Voiced<node::Gabber>>() {
        return Ok(v
            .placed()
            .into_iter()
            .map(|(at, len, _)| Hit::new(at, len, KICK, id))
            .collect());
    }
    if any.is::<Voiced<node::Riser>>() {
        return Ok(Vec::new());
    }
    macro_rules! tones {
        ($($k:ident),*) => {$(
            if let Some(t) = any.downcast_ref::<Voiced<node::$k>>() {
                return Ok(t.notes.iter().map(|n| {
                    Hit::new(n.at,n.len,n.v.hit.pitch.round() as i32,id)
                }).collect());
            }
        )*};
    }
    tones!(
        Band, Supersaws, Strings, Bars, PipePads, PipePedal, Pipes, Brass, Woodwind, FmSynth,
        WaveSynth, AcidSynth, Chip, Grand, Lutes, Hands, Tonewheels, Modelled, Choirs, Wobble, Pad
    );
    Err("pitch-erased voice not handled".into())
}
#[derive(Default)]
struct Trace {
    hits: Vec<Hit>,
    recorded: Set<usize>,
    straight: Set<i32>,
    // A reel's actual path through its source, one grid slot at a time.
    reels: Vec<(i32, Vec<(i32, i32)>)>,
}
fn tape(trace: &mut Trace, t: &Tape, line: &mut usize) -> Result<()> {
    let mut src = Vec::new();
    for v in &t.take.players {
        trace.recorded.insert(*line);
        src.extend(notes(v.as_ref(), *line)?);
        *line += 1;
    }
    src.sort();
    let mut path = Vec::new();
    for c in &t.phrases {
        for (i, &slice) in c.ground.iter().enumerate() {
            let at = tick(c.at) + (i as f64 * 16. * c.step.to_f64()).round() as i32;
            let play = c
                .plays
                .iter()
                .find(|p| (p.step..p.step + p.steps).contains(&(i as u32)));
            let edits = play.map_or(&[][..], |p| p.edits.as_slice());
            if edits
                .iter()
                .any(|e| matches!(e, Edit::Rest) || matches!(e,Edit::Velocity(x) if *x<=0.))
            {
                continue;
            }
            let mut from = (slice as f64 * t.grid.to_f64() * 16.).round() as i32;
            let mut width = tick(t.grid).max(1);
            if let Some(r) = play.and_then(|p| p.reads) {
                from = tick(r.from);
                width = (tick(r.to) - from).max(1)
            }
            let plain = edits.iter().all(|e| matches!(e, Edit::Velocity(_)))
                && play.is_none_or(|p| p.reads.is_none());
            if plain {
                path.push((at, from))
            }
            if let Some(pl) = play {
                let offset = i.saturating_sub(pl.step as usize);
                if edits.iter().any(|e| match e {
                    Edit::Gate { cells, mask } => {
                        let cell = offset * usize::from(*cells) / pl.steps.max(1) as usize;
                        mask & (1u32 << cell.min(31)) == 0
                    }
                    _ => false,
                }) {
                    continue;
                }
                if edits.contains(&Edit::Reverse) && pl.reads.is_none() {
                    let k = (pl.step + pl.steps - 1) as usize - offset;
                    from = c.ground.get(k).copied().unwrap_or(slice) as i32 * width;
                }
            }
            let begin = src.partition_point(|h| h.at < from);
            for h in src.iter().skip(begin).take_while(|h| h.at < from + width) {
                let mut hit = *h;
                hit.at = at + (h.at - from) * tick(c.step).max(1) / width;
                if !plain {
                    hit.len = hit.len.min(tick(c.step).max(1));
                }
                trace.hits.push(hit);
            }
        }
    }
    if src.iter().any(|h| h.p < 0) {
        for w in path.windows(6) {
            if let Some(&(at, from)) = w.first()
                && w.iter()
                    .zip(0..)
                    .all(|(&pair, i)| pair == (at + i, from + i))
            {
                trace.straight.insert(at + 1);
            }
        }
    }
    if src.iter().any(|h| h.p >= 0) && !path.is_empty() {
        trace.reels.push((tick(t.take.length), path))
    }
    Ok(())
}
fn extract(parts: &[Held]) -> Result<Trace> {
    let mut trace = Trace::default();
    let mut id = 0;
    for (_, p) in parts {
        match p {
            Part::Voiced { voice, .. } => trace.hits.extend(notes(voice.as_ref(), id)?),
            Part::Kit(k) => trace.hits.extend(
                k.notes
                    .iter()
                    .map(|n| Hit::new(n.at, n.len, drum(n.v.drum), id)),
            ),
            Part::Guitars(g) => trace.hits.extend(
                g.notes
                    .iter()
                    .map(|n| Hit::new(n.at, n.len, n.v.pitch.get(), id)),
            ),
            Part::Pads(g) => trace.hits.extend(
                g.notes
                    .iter()
                    .map(|n| Hit::new(n.at, n.len, n.v.pitch.get(), id)),
            ),
            Part::Wobble(g) => trace.hits.extend(
                g.notes
                    .iter()
                    .map(|n| Hit::new(n.at, n.len, n.v.pitch.get(), id)),
            ),
            Part::Tape { tape: t, .. } => tape(&mut trace, t, &mut id)?,
        }
        id += 1;
    }
    trace.hits.sort();
    Ok(trace)
}
fn ratio(n: usize, d: usize) -> f64 {
    n as f64 / d.max(1) as f64
}
fn share<T>(a: &[T], f: impl Fn(&T) -> bool) -> f64 {
    ratio(a.iter().filter(|x| f(x)).count(), a.len())
}
fn lines(hits: &[Hit]) -> Map<usize, Vec<Hit>> {
    let mut lines = Map::<_, Vec<_>>::new();
    for h in hits.iter().filter(|h| h.p >= 0) {
        lines.entry(h.line).or_default().push(*h)
    }
    lines
}
fn kind(g: Gesture) -> u8 {
    use Gesture::*;
    match g {
        Stutter { .. } => 0,
        Roll { .. } => 1,
        Reverse => 2,
        Stop => 3,
        Gate { .. } => 4,
        Cut => 5,
        Threes => 6,
        Loop => 7,
        Staircase => 8,
        Repitch { .. } => 9,
        Smear => 10,
        Crush => 11,
        Swap => 12,
        Barrage => 13,
    }
}
fn group(p: i32) -> i32 {
    if p < 0 { p } else { i32::from(p >= LOW) }
}
fn features(chart: &Chart, cues: &[Cue], hits: &[Hit]) -> Vec<f64> {
    let mut f = Vec::new();
    let bars = chart.end.to_f64();
    for class in [KICK, SNARE, OTHER, 0, 1] {
        let events: Vec<_> = hits.iter().filter(|h| group(h.p) == class).collect();
        f.push(events.len() as f64 / bars);
        f.extend([1, 2, 3].map(|i| share(&events, |h| h.at % 4 == i)));
        f.push(share(&events, |h| h.at % 16 == 8));
        f.push(share(&events, |h| h.len >= 4));
        let steps: Vec<_> = events
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some(b.at - a.at),
                _ => None,
            })
            .collect();
        f.extend([0, 1, 2, 4].map(|i| share(&steps, |s| *s == i)));
    }
    let pitched: Vec<_> = hits.iter().filter(|h| h.p >= 0).collect();
    f.extend((0..12).map(|i| share(&pitched, |h| (h.p - chart.key).rem_euclid(12) == i)));
    f.extend([36, 60, 72, 84].map(|i| share(&pitched, |h| h.p < i)));
    let mut intervals = Vec::new();
    for line in lines(hits).values() {
        for w in line.windows(2) {
            if let [a, b] = w
                && a.at != b.at
                && b.at - a.at <= 16
            {
                intervals.push(b.p - a.p);
            }
        }
    }
    f.extend([
        share(&intervals, |d| *d == 0),
        share(&intervals, |d| *d > 0),
        share(&intervals, |d| d.abs() <= 2),
        share(&intervals, |d| d.abs() > 7),
    ]);
    let mut simultaneous = Vec::new();
    let mut roles = Vec::new();
    for bin in hits.chunk_by(|a, b| a.at == b.at) {
        let classes: Set<_> = bin.iter().map(|h| group(h.p)).collect();
        roles.push(classes);
        let pitches: Set<_> = bin
            .iter()
            .filter_map(|h| (h.p >= 0).then_some(h.p))
            .collect();
        for p in &pitches {
            for q in pitches.range((p + 1)..) {
                simultaneous.push(q - p)
            }
        }
    }
    f.extend([
        share(&simultaneous, |d| matches!(d % 12, 3 | 4)),
        share(&simultaneous, |d| d % 12 == 7),
        share(&simultaneous, |d| *d >= 12),
    ]);
    for (a, b) in [(KICK, 0), (SNARE, 1), (0, 1), (KICK, SNARE)] {
        f.push(share(&roles, |r| r.contains(&a) && r.contains(&b)));
    }
    f.push(cues.len() as f64 / bars);
    f.extend((0..14).map(|k| share(cues, |c| kind(c.what) == k)));
    f.extend((0..4).map(|k| share(cues, |c| tick(c.span.from()) % 16 / 4 == k)));
    for r in [
        Role::Open,
        Role::Quiet,
        Role::Lift,
        Role::Hard,
        Role::Gap,
        Role::Close,
    ] {
        let here = |at: Q| {
            chart
                .sections
                .iter()
                .any(|s| s.role == r && s.span.holds(at))
        };
        let span: f64 = chart
            .sections
            .iter()
            .filter(|s| s.role == r)
            .map(|s| s.span.to().to_f64() - s.span.from().to_f64())
            .sum();
        f.push(span / bars);
        f.push(share(cues, |c| here(c.span.from())));
        f.push(share(&chart.sections, |s| s.role == r));
        f.push(share(&chart.sections, |s| {
            s.role == r && s.span.from().to_f64() < bars / 2.
        }));
        let mut drum = 0;
        let mut melody = 0;
        for s in chart.sections.iter().filter(|s| s.role == r) {
            for h in window(hits, tick(s.span.from()), tick(s.span.to())) {
                if h.p < 0 { drum += 1 } else { melody += 1 }
            }
        }
        f.extend([drum as f64 / span.max(1.), melody as f64 / span.max(1.)]);
    }
    f
}
fn window(hits: &[Hit], start: i32, end: i32) -> &[Hit] {
    let at = |t| hits.partition_point(|h| h.at < t);
    hits.get(at(start)..at(end)).unwrap_or_default()
}

// Distance weights and centroids are re-estimated inside *each* training fold.
// More reliable between-world variation gets more weight. The held-out row
// contributes neither to the scale nor to the set of possible answers.
fn guess<'a>(x: &[Vec<f64>], labels: &[&'a str], held: usize) -> Option<&'a str> {
    let query = x.get(held)?;
    let blank = || vec![0.; query.len()];
    let mut sums = Map::new();
    let mut total = blank();
    let mut squares = blank();
    for (i, (row, name)) in x.iter().zip(labels).enumerate() {
        if i == held {
            continue;
        }
        let (n, sum) = sums.entry(*name).or_insert_with(|| (0., blank()));
        *n += 1.;
        for (((s, t), q), v) in sum.iter_mut().zip(&mut total).zip(&mut squares).zip(row) {
            *s += v;
            *t += v;
            *q += v * v;
        }
    }
    let mut within = squares.clone();
    for (n, sum) in sums.values() {
        for (w, s) in within.iter_mut().zip(sum) {
            *w -= s * s / n
        }
    }
    let weights: Vec<_> = total
        .iter()
        .zip(squares)
        .zip(within)
        .map(|((t, q), w)| {
            let v = q - t * t / (x.len() - 1) as f64;
            if v < 1e-9 {
                0.
            } else {
                (1. - w / v).clamp(0., 1.) / (w.max(0.) + 0.25 * v)
            }
        })
        .collect();
    let mut best = f64::INFINITY;
    let mut winner = None;
    for (name, (n, sum)) in sums {
        let d = sum
            .iter()
            .zip(query)
            .zip(&weights)
            .map(|((s, v), w)| w * (s / n - v).powi(2))
            .sum::<f64>();
        if d < best - 1e-10 {
            best = d;
            winner = Some(name)
        } else if (d - best).abs() < 1e-10 {
            winner = None
        }
    }
    winner
}
fn recall(x: &[Vec<f64>], labels: &[&str], verbose: bool) -> f64 {
    let mut table = Map::<_, Map<_, usize>>::new();
    for (i, &name) in labels.iter().enumerate() {
        let got = guess(x, labels, i).unwrap_or("tie");
        *table.entry(name).or_default().entry(got).or_default() += 1;
    }
    let mut sum = 0.;
    let mut correct = 0;
    let mut passing = 0;
    for (name, row) in &table {
        let right = row.get(name).copied().unwrap_or(0);
        let n = row.values().sum();
        let r = ratio(right, n);
        sum += r;
        correct += right;
        passing += usize::from(r >= 0.40);
        if verbose {
            println!("{name:14} {right}/{n} {r:.2} -> {row:?}");
        }
    }
    let mean = sum / table.len() as f64;
    if verbose {
        println!(
            "macro {mean:.3}; {correct}/{}; recall >=40% in {passing}/{}",
            labels.len(),
            table.len()
        )
    }
    mean
}
fn shuffle<T>(a: &mut [T], mut key: u64) {
    for i in (1..a.len()).rev() {
        key = seed::mix(key, i as u64);
        a.swap(i, key as usize % (i + 1));
    }
}
#[derive(Default)]
struct Sample {
    labels: Vec<String>,
    x: Vec<Vec<f64>>,
    quality: Quality,
    singing: Map<String, (usize, usize)>,
}
impl Sample {
    fn add(&mut self, s: &Score, label: String) -> Result<()> {
        let trace = extract(s.parts())?;
        let singable = self.quality.observe(500 + self.x.len(), s, &trace);
        let (n, pass) = self.singing.entry(label.clone()).or_default();
        *n += 1;
        *pass += usize::from(singable);
        self.x.push(features(&s.chart, s.moves(), &trace.hits));
        self.labels.push(label);
        Ok(())
    }
    fn report(&self, title: &str) {
        let mut y: Vec<_> = self.labels.iter().map(String::as_str).collect();
        println!("{title} singable candidates (aggregate floor 25/60):");
        for (label, (total, pass)) in &self.singing {
            match label.as_str() {
                "war" | "war metal" => println!("{label}: n/a (no tune by design; n={total})"),
                "metal" => println!("{label}: n/a (riff; n={total})"),
                _ => println!("{label}: {pass}/{total}"),
            }
        }
        println!("{title} (truth -> predictions)");
        if y.iter().collect::<Set<_>>().len() < 2 {
            println!("one label only: no discrimination test");
            return;
        }
        let actual = recall(&self.x, &y, true);
        let mut null: Vec<_> = (1..100)
            .map(|key| {
                shuffle(&mut y, key);
                recall(&self.x, &y, false)
            })
            .collect();
        null.sort_by(f64::total_cmp);
        println!(
            "shuffled mean {:.3} p95 {:.3}, permutation p {:.2}",
            null.iter().sum::<f64>() / 99.,
            null.get(94).copied().unwrap_or_default(),
            ratio(1 + null.iter().filter(|r| **r >= actual).count(), 100)
        );
    }
}
// One composition repeated under every label. Change actual kit recipes and
// chart tempo, never the notes. No score leaves the measuring program.
fn impostors(s: &Score) -> Result<()> {
    let mut x = Vec::new();
    let labels: Vec<_> = (0..60).map(|i| format!("mask{}", i % 10)).collect();
    for i in 0..10 {
        let mut chart = s.chart.clone();
        chart.bpm = Bpm::whole(100 + 12 * i)?;
        let mut parts = s.parts().to_vec();
        let mut changed = 0;
        for (_, p) in &mut parts {
            if let Part::Tape { tape, .. } = p {
                for v in &mut tape.take.players {
                    if let Some(kit) = v.any().downcast_ref::<Voiced<node::Kit>>() {
                        let mut k = kit.clone();
                        k.recipe = node::Kit::new(if i % 2 == 0 {
                            node::kit::TR808
                        } else {
                            node::kit::TIGHT
                        });
                        *v = Box::new(k);
                        changed += 1;
                    }
                }
            }
        }
        if changed == 0 {
            return Err("no kit in control".into());
        }
        x.push(features(&chart, s.moves(), &extract(&parts)?.hits));
    }
    if x.windows(2).any(|w| matches!(w,[a,b] if a!=b)) {
        return Err("metadata leaked into classifier".into());
    }
    let all: Vec<_> = x.iter().cycle().take(60).cloned().collect();
    println!(
        "tempo/kit-only: all features identical; macro {:.3} (ties abstain; random tie expectation .10)",
        recall(
            &all,
            &labels.iter().map(String::as_str).collect::<Vec<_>>(),
            false
        )
    );
    Ok(())
}
fn main() -> Result<()> {
    check_masks()?;
    let mut a = Sample::default();
    for n in 500..560 {
        let s = pattern::write(Genre::Breakcore, n)?;
        if a.x.is_empty() {
            impostors(&s)?;
        }
        let name = s
            .drawn()
            .iter()
            .find(|(key, _)| *key == "world")
            .ok_or("no world label")?
            .1
            .clone();
        a.add(&s, name)?;
    }
    a.report("breakcore-a");
    if std::env::args().nth(1).as_deref() == Some("calibration") {
        return Ok(());
    }
    check_example()?;
    let mut b = Sample::default();
    let mut tests = Trials::default();
    for n in 500..560 {
        let piece = vau::piece("breakcore", n)?;
        let world = vau::style("breakcore", n).ok_or("no style on page")?;
        b.add(&piece.score, world)?;
        probe(n, &piece.page, &piece.score, &mut tests)?;
    }
    b.report("vau");
    a.quality.compare(&b.quality);
    println!(
        "vau only: plain interior beat in {}/60; unused-phrase changes 0/{}",
        tests.eligible, tests.eligible
    );
    println!(
        "built-in bass hush (unchanged before player, changed on stop): {} songs",
        tests.hush
    );
    println!(
        "page response on the edited beat (no player-only changes): {:?}",
        tests.pairs
    );
    println!("Exact-mask probe cannot certify shared development on different clocks.");
    Ok(())
}

// Quality probes are not inputs to the classifier. Each returns a witness
// position where possible; the counterexample changes the measured material.
fn jobs(mut hard: Vec<(i32, [f64; 4])>, collapse: bool) -> Option<i32> {
    let (_, first) = hard.first().copied()?;
    if collapse {
        for (_, x) in &mut hard {
            *x = first;
        }
    }
    for (i, (at, a)) in hard.iter().enumerate() {
        for (_, b) in hard.iter().take(i) {
            if a.iter()
                .zip(b)
                .filter(|(x, y)| x.max(**y) >= 1.75 * x.min(**y) + 1.)
                .count()
                >= 2
            {
                return Some(*at);
            }
        }
    }
    None
}
// Variation of local responses explained by edit kind, not causality. Only
// live players count; a chopped snare is not a reply to its own edit.
fn association(what: &[u8], responses: &[[f64; 3]]) -> f64 {
    let mut means = Map::new();
    for (k, r) in what.iter().zip(responses) {
        let (n, sum) = means.entry(*k).or_insert((0., [0.; 3]));
        *n += 1.;
        for (s, v) in sum.iter_mut().zip(r) {
            *s += v;
        }
    }
    means
        .values()
        .map(|(n, s)| s.iter().map(|x| x * x / n).sum::<f64>())
        .sum()
}
fn associated(cues: &[Cue], hits: &[Hit], plant: bool) -> bool {
    let mut keys: Vec<_> = cues.iter().map(|c| kind(c.what)).collect();
    if keys.len() < 12 || keys.iter().collect::<Set<_>>().len() < 2 {
        return false;
    }
    let responses: Vec<_> = cues
        .iter()
        .map(|c| {
            let at = tick(c.span.from());
            let near = window(hits, at, at + 4);
            [KICK, 0, 1].map(|r| near.iter().filter(|h| group(h.p) == r).count().min(4) as f64)
        })
        .collect();
    if plant {
        shuffle(&mut keys, 99)
    }
    let observed = association(&keys, &responses);
    (1..40)
        .filter(|n| {
            shuffle(&mut keys, *n);
            association(&keys, &responses) >= observed - 1e-8
        })
        .count()
        <= 1
}
// A repeated two-bar signature in three registers, then the same nontrivial
// operation on all three. Simultaneous arbitrary new material does not pass.
fn developed(hits: &[Hit], end: i32, plant: bool) -> Option<i32> {
    let cells = (0..=end - 32).step_by(32).map(|at| {
        let mut masks = [0u32; 3];
        for h in window(hits, at, at + 32) {
            let [beat, bass, top] = &mut masks;
            let slot = if h.p < 0 {
                beat
            } else if h.p < LOW {
                bass
            } else {
                top
            };
            *slot |= 1 << (h.at - at);
        }
        if plant {
            let [_, b, _] = &mut masks;
            *b = b.rotate_left(seed::mix(42, at as u64) as u32 % 32)
        }
        masks
    });
    shared(cells)
}
fn check_masks() -> Result<()> {
    // Arbitrary bit strings, not a score. Hold the number of set bits fixed.
    let sample = [1, 2, 3].map(|k| seed::mix(0, k) as u32);
    let turned = sample.map(u32::reverse_bits);
    let mut broken = turned;
    let [_, middle, _] = &mut broken;
    *middle = middle.rotate_left(1);
    if shared([sample, sample, turned]).is_none() || shared([sample, sample, broken]).is_some() {
        return Err("mask control failed".into());
    }
    Ok(())
}
fn shared(cells: impl IntoIterator<Item = [u32; 3]>) -> Option<i32> {
    let mut history = Map::<[u32; 3], u32>::new();
    for (masks, at) in cells.into_iter().zip((0..).step_by(32)) {
        if masks.iter().any(|m| m.count_ones() < 3) {
            continue;
        }
        for before in history.iter().filter_map(|(m, n)| (*n >= 2).then_some(m)) {
            for after in [
                before.map(u32::reverse_bits),
                before.map(|v| v.rotate_left(16)),
                before.map(|v| (v & 65535) * 65537),
            ] {
                if after == masks && after.iter().zip(before).all(|(a, b)| a != b) {
                    return Some(at);
                }
            }
        }
        *history.entry(masks).or_default() += 1;
    }
    None
}
fn whole(trace: &Trace, truncate: bool) -> Option<i32> {
    trace.reels.iter().find_map(|(len, path)| {
        if *len < 32 {
            return None;
        }
        let first = path.first()?.0;
        let mut run = 0;
        let mut prev = None;
        for &(at, from) in path {
            if truncate && from == len - 1 {
                continue;
            }
            if from == 0 {
                run = 1
            } else if from == run && prev == Some(at - 1) {
                run += 1
            } else {
                run = 0
            }
            if run == *len && at + 1 - len >= first + 16 {
                return Some(at + 1 - len);
            }
            prev = Some(at);
        }
        None
    })
}
fn tight(s: &Score, hits: &[Hit], reverse: bool) -> Option<i32> {
    let sections = &s.chart.sections;
    for (i, b) in sections
        .iter()
        .enumerate()
        .filter(|(_, s)| s.role == Role::Lift)
    {
        if !sections
            .iter()
            .skip(i + 1)
            .find(|s| s.role != Role::Gap)
            .is_some_and(|s| s.role == Role::Hard)
        {
            continue;
        }
        let start = tick(b.span.from());
        let end = tick(b.span.to());
        let mut counts = [0.; 4];
        for (j, value) in counts.iter_mut().enumerate() {
            let edge = |k| start + k * (end - start) / 4;
            let a = edge(j as i32);
            let z = edge(j as i32 + 1);
            *value = window(hits, a, z).iter().filter(|h| h.p < 0).count() as f64;
            for c in s
                .moves()
                .iter()
                .filter(|c| (a..z).contains(&tick(c.span.from())))
            {
                *value += match c.what {
                    Gesture::Roll { strokes } | Gesture::Stutter { strokes } => f64::from(strokes),
                    _ => 4. / f64::from((tick(c.span.to()) - tick(c.span.from())).max(1)),
                };
            }
        }
        if reverse {
            counts.reverse()
        }
        let [a, b, c, d] = counts;
        if d >= 1.5 * a + 2. && [a < b, b < c, c < d].into_iter().filter(|x| *x).count() >= 2 {
            return Some(start);
        }
    }
    None
}
fn singable(line: &[Hit], flat: bool) -> Option<i32> {
    for first in line.iter().filter(|h| h.p >= LOW) {
        let a = window(line, first.at, first.at + 128);
        if a.len() < 8 || !a.iter().any(|h| h.len >= 4) {
            continue;
        }
        let pitch = |h: &Hit| if flat { first.p } else { h.p };
        let peak = a.iter().map(pitch).max()?;
        if a.iter().filter(|h| pitch(h) == peak).count() != 1 {
            continue;
        }
        let mut contour = Vec::new();
        for w in a.windows(2) {
            if let [l, r] = w {
                contour.push((pitch(r) - pitch(l), r.at - l.at))
            }
        }
        if contour.iter().any(|(_, d)| *d == 0)
            || share(&contour, |(d, _)| d.abs() == 1 || d.abs() == 2) < 0.5
            || share(&contour, |(d, _)| d.abs() > 7) > 0.1
        {
            continue;
        }
        if contour
            .windows(3)
            .enumerate()
            .any(|(i, m)| contour.windows(3).skip(i + 4).any(|n| n == m))
        {
            return Some(first.at);
        }
    }
    None
}

fn texture(hits: &[Hit]) -> &'static str {
    let drums = hits.iter().any(|h| h.p < 0);
    let low = hits.iter().any(|h| (0..LOW).contains(&h.p));
    let top = hits.iter().any(|h| h.p >= LOW);
    match (drums, low, top) {
        (false, false, false) => "space",
        (true, false, false) => "drums",
        (false, true, false) => "low",
        (false, false, true) => "high",
        (true, true, false) => "rhythm",
        (false, true, true) => "pitched",
        (true, false, true) => "no-low",
        (true, true, true) => "full",
    }
}
fn contrast(s: &Score, hits: &[Hit]) -> Option<i32> {
    let mut peak = 0.;
    for section in &s.chart.sections {
        let a = tick(section.span.from());
        let b = tick(section.span.to());
        let rate = window(hits, a, b).iter().filter(|h| h.p < 0).count() as f64
            / f64::from((b - a).max(1));
        if section.role == Role::Hard {
            peak = rate
        } else if peak > 0. && b - a >= 64 && rate < peak * 0.5 {
            return Some(a);
        }
    }
    None
}
#[derive(Default, Clone, Copy)]
struct Count {
    pass: usize,
    planted: usize,
    witness: Option<(usize, i32)>,
}
#[derive(Default)]
struct Quality {
    counts: Map<&'static str, Count>,
    edges: Map<&'static str, Map<&'static str, usize>>,
    seconds: Vec<f64>,
}
impl Quality {
    fn observe(&mut self, n: usize, s: &Score, t: &Trace) -> bool {
        let hits = &t.hits;
        let end = tick(s.chart.end);
        let live: Vec<_> = hits
            .iter()
            .filter(|h| !t.recorded.contains(&h.line))
            .copied()
            .collect();
        let by_line = lines(hits);
        let tune = by_line.values().find_map(|x| singable(x, false));
        let hard: Vec<_> = s
            .chart
            .sections
            .iter()
            .filter(|r| r.role == Role::Hard)
            .map(|r| {
                let a = tick(r.span.from());
                let b = tick(r.span.to());
                let notes = window(hits, a, b);
                (
                    a,
                    [KICK, SNARE, 0, 1].map(|k| {
                        16. * notes.iter().filter(|h| group(h.p) == k).count() as f64
                            / f64::from((b - a).max(1))
                    }),
                )
            })
            .collect();
        for (name, region) in [
            ("opening", window(hits, 0, 16)),
            ("ending", window(hits, end - 16, end)),
        ] {
            *self
                .edges
                .entry(name)
                .or_default()
                .entry(texture(region))
                .or_default() += 1;
        }
        let delay = |at: i32| f64::from(at) * 15. / s.chart.bpm.get();
        if let Some(at) = contrast(s, hits) {
            self.seconds.push(delay(at))
        }
        for plant in [false, true] {
            let mut mark = |name, at: Option<i32>| {
                let count = self.counts.entry(name).or_default();
                if let Some(pos) = at {
                    if plant {
                        count.planted += 1
                    } else {
                        count.pass += 1;
                        if pos >= 0 {
                            count.witness.get_or_insert((n, 1 + pos / 16));
                        }
                    }
                }
            };
            mark("hard jobs", jobs(hard.clone(), plant));
            mark(
                "edit association",
                associated(s.moves(), &live, plant).then_some(-1),
            );
            mark("shared development", developed(hits, end, plant));
            mark("whole tonal return", whole(t, plant));
            mark("tightening lift (weak)", tight(s, hits, plant));
            mark(
                "contrast by 80s",
                contrast(s, if plant { &[] } else { hits }).filter(|a| delay(*a) <= 80.),
            );
            mark(
                "singable candidate",
                if plant {
                    by_line.values().find_map(|x| singable(x, true))
                } else {
                    tune
                },
            );
        }
        tune.is_some()
    }
    fn compare(&self, other: &Self) {
        println!(
            "songs | actual / planted failure, example number:bar (4/4 equivalent) | breakcore-a | vau"
        );
        for key in self.counts.keys() {
            let field = |q: &Self| {
                let Count {
                    pass: ok,
                    planted: bad,
                    witness: case,
                } = q.counts.get(key).copied().unwrap_or_default();
                let seen = case.map_or_else(String::new, |(n, b)| format!(" {n}:{b}"));
                format!("{ok}/{bad}{seen}")
            };
            println!("{key:21} {:15} {}", field(self), field(other));
        }
        for (writer, q) in [("breakcore-a", self), ("vau", other)] {
            for (edge, counts) in &q.edges {
                println!(
                    "{writer} {edge}: {} textures (repeat-one control: {}): {counts:?}",
                    counts.len(),
                    counts.keys().take(1).count()
                )
            }
            let mut secs = q.seconds.clone();
            secs.sort_by(f64::total_cmp);
            println!(
                "{writer} first relief after a hard section: n={} median={:?} s (conditional on relief)",
                secs.len(),
                secs.get(secs.len() / 2)
            );
        }
    }
}

// Names are used *only* here to follow the target of a page intervention,
// not as classification features. No change to imported operators.
fn rescore(text: &str) -> Result<Score> {
    Ok(vau::score("page", text, vau::shelf)?.0)
}
// Several decks or seats (e.g. `break 2`, `break 3`) can belong to one
// player. A new order of decks alone does not count as an intervention.
fn named(s: &Score) -> Result<Map<&'static str, Set<Hit>>> {
    let mut players = Map::<_, Set<_>>::new();
    for part in s.parts() {
        let who = part.0.split_whitespace().next().unwrap_or(part.0);
        let set = players.entry(who).or_default();
        for hit in extract(std::slice::from_ref(part))?.hits {
            set.insert(Hit { line: 0, ..hit });
        }
    }
    Ok(players)
}
fn changes(a: &Score, b: &Score) -> Result<Map<&'static str, Vec<Hit>>> {
    let mut changed = Map::new();
    let a = named(a)?;
    let b = named(b)?;
    let empty = Set::new();
    for &k in a.keys().chain(b.keys()).collect::<Set<_>>() {
        let before = a.get(k).unwrap_or(&empty);
        let after = b.get(k).unwrap_or(&empty);
        let delta: Vec<_> = before.symmetric_difference(after).copied().collect();
        if !delta.is_empty() {
            changed.insert(k, delta);
        }
    }
    Ok(changed)
}
fn check_example() -> Result<()> {
    let a = rescore(include_str!("../songs/hand/razor-psalm.vau"))?;
    let b = rescore(include_str!("../songs/edits/razor-psalm.vau"))?;
    let change = changes(&a, &b)?;
    let who: Vec<_> = change.keys().copied().collect();
    println!("vau intervention positive control: razor-psalm changed {who:?}");
    if who != ["break", "sub"] {
        return Err("intervention missed the known response".into());
    }
    Ok(())
}
// Find an uninterrupted beat with a plain slice on both sides. A page bar
// may lose its last sixteenths in metering; `on` addresses the uncut page.
fn target(xs: &[Node], s: &Score) -> Result<Option<(vau::read::At, i32, i32)>> {
    let lines = xs
        .iter()
        .find(|n| n.head() == Some("song"))
        .and_then(Node::list)
        .ok_or("no song")?;
    let meter = lines
        .iter()
        .find(|n| n.head() == Some("meter"))
        .and_then(Node::list)
        .and_then(|l| l.get(1))
        .and_then(|n| match n.form {
            Form::Num(q, _) => Some(tick(q)),
            _ => None,
        })
        .unwrap_or(16);
    let mut options = Vec::new();
    for (section, span) in lines
        .iter()
        .filter(|n| n.head() == Some("section"))
        .zip(&s.chart.sections)
    {
        let Some(line) = section.list().and_then(|l| {
            l.iter()
                .find(|n| matches!(n.head(), Some("drums" | "break")))
        }) else {
            continue;
        };
        let Some([who, body]) = line.list() else {
            continue;
        };
        let start = tick(span.span.from());
        let end = tick(span.span.to());
        for part in s
            .parts()
            .iter()
            .filter(|(k, _)| k.split_whitespace().next() == who.word())
        {
            let trace = extract(std::slice::from_ref(part))?;
            for at in trace.straight.range(start..end).copied() {
                let pos = at - start;
                if pos < 4 || at + 8 > end || pos % meter + 4 > meter {
                    continue;
                }
                let before = pos / meter * 16 + pos % meter;
                let rank = (
                    span.role != Role::Hard,
                    before % 16 != 0,
                    before % 4 != 0,
                    at,
                );
                options.push((rank, body.at.clone(), at, before));
            }
        }
    }
    Ok(options
        .into_iter()
        .min_by_key(|x| x.0)
        .map(|(_, site, at, before)| (site, at, before)))
}
fn wrap(nodes: &mut [Node], site: &vau::read::At, from: i32, how: &str) -> Result<bool> {
    for node in nodes {
        if node.at == *site {
            let mut new = read(
                "probe",
                &format!("(on {from}/16 {}/16 {how} {node})", from + 4),
            )?;
            *node = new.pop().ok_or("missing target")?;
            return Ok(true);
        }
        if let Form::List(l) = &mut node.form
            && wrap(std::rc::Rc::make_mut(l), site, from, how)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}
#[derive(Default)]
struct Trials {
    eligible: usize,
    hush: usize,
    pairs: Map<&'static str, Map<&'static str, usize>>,
}
// Exclude provenance: inserting one token can move all later source sites.
// Read replies on the page before automatic bass hush in play::score.
fn live<'a>(song: &'a vau::play::Song, who: &str, at: i32) -> Vec<(Q, Q, &'a vau::music::What)> {
    song.music
        .events
        .iter()
        .filter(|e| {
            e.part.as_deref() == Some(who)
                && !matches!(e.what, vau::music::What::Read(_))
                && tick(e.at) < at + 4
                && tick(e.at) + tick(e.len).max(1) > at
        })
        .map(|e| (e.at, e.len, &e.what))
        .collect()
}
// Compare the actual plays, not the reported moves. A long straight read may
// split at either edge, so canonicalise to individual slots. Retain the
// enclosing window for effects: splitting a brake is not a neutral rewrite.
#[derive(PartialEq, Debug)]
struct Slot<'a> {
    deck: &'a str,
    at: Q,
    end: Q,
    slice: usize,
    edits: &'a [Edit],
    read: Option<Stretch>,
    window: Option<(Q, Q)>,
}
fn slots(s: &Score) -> Result<Vec<Slot<'_>>> {
    let mut out = Vec::new();
    for (name, part) in s.parts() {
        if !matches!(name.split_whitespace().next(), Some("break" | "drums")) {
            continue;
        }
        let Part::Tape { tape, .. } = part else {
            continue;
        };
        for c in &tape.phrases {
            let time = |i| c.at.plus(c.step.times(i)?);
            for (i, &slice) in c.ground.iter().enumerate() {
                let play = c
                    .plays
                    .iter()
                    .find(|p| (p.step..p.step + p.steps).contains(&(i as u32)));
                let (edits, read, window) = match play {
                    Some(p) if p.edits.contains(&Edit::Rest) => continue,
                    Some(p) if !p.edits.is_empty() || p.reads.is_some() => (
                        p.edits.as_slice(),
                        p.reads,
                        Some((time(i64::from(p.step))?, time(i64::from(p.step + p.steps))?)),
                    ),
                    _ => (&[][..], None, None),
                };
                let at = time(i as i64)?;
                out.push(Slot {
                    deck: name,
                    at,
                    end: at.plus(c.step)?,
                    slice,
                    edits,
                    read,
                    window,
                });
            }
        }
    }
    out.sort_by_key(|p| (p.at, p.deck));
    Ok(out)
}
fn confirmed(original: &[Slot<'_>], version: &Score, at: i32, gesture: Gesture) -> Result<bool> {
    let now = slots(version)?;
    let start = Q::sixteenths(i64::from(at));
    let end = Q::sixteenths(i64::from(at + 4));
    let outside = |p: &&Slot<'_>| p.end <= start || p.at >= end;
    if original
        .iter()
        .filter(outside)
        .ne(now.iter().filter(outside))
    {
        return Ok(false);
    }
    let mut next = start;
    for slot in now.iter().filter(|p| !outside(p)) {
        let found = slot.edits.iter().any(|e| match (gesture, e) {
            (Gesture::Stop, Edit::Brake(_)) | (Gesture::Reverse, Edit::Reverse) => true,
            (
                Gesture::Roll { strokes },
                Edit::Strike {
                    n, ratio: Some(_), ..
                },
            ) => strokes == *n,
            _ => false,
        });
        if !found || next != slot.at {
            return Ok(false);
        }
        next = slot.end;
    }
    Ok(next == end)
}
fn probe(n: u64, text: &str, original: &Score, trials: &mut Trials) -> Result<()> {
    let xs = read("page", text)?;
    let Some((site, at, before)) = target(&xs, original)? else {
        return Ok(());
    };
    trials.eligible += 1;
    let unused = |how: &str| {
        rescore(&format!(
            "(phrase uncalled-control ({how} uncalled-source))\n{text}"
        ))
    };
    if !changes(&unused("brake")?, &unused("backwards")?)?.is_empty() {
        return Err("unused phrase changed the score".into());
    }
    let variant = |how: &str| -> Result<_> {
        let mut nodes = xs.clone();
        if !wrap(&mut nodes, &site, before, how)? {
            return Err("missing drum line".into());
        }
        let song = vau::song("page", &page(&nodes), vau::shelf).map_err(|e| e.to_string())?;
        let score = vau::play::score(&song)?.0;
        Ok((song, score))
    };
    let before_edit = slots(original)?;
    let (back, reverse) = variant("backwards")?;
    let reversed = confirmed(&before_edit, &reverse, at, Gesture::Reverse)?;
    for (how, gesture) in [
        ("brake", Gesture::Stop),
        ("(roll 7 0.86 1.3)", Gesture::Roll { strokes: 7 }),
    ] {
        let counts = trials.pairs.entry(how).or_default();
        let Ok((song, score)) = variant(how) else {
            *counts.entry("refused").or_default() += 1;
            continue;
        };
        if !reversed || !confirmed(&before_edit, &score, at, gesture)? {
            if !counts.contains_key("span not confirmed") {
                let version = if reversed { &score } else { &reverse };
                let now = slots(version)?;
                let first = before_edit.iter().zip(&now).find(|(a, b)| a != b);
                let inside: Vec<_> = now
                    .iter()
                    .filter(|x| tick(x.at) >= at && tick(x.at) < at + 4)
                    .take(6)
                    .collect();
                println!(
                    "{n} {how} unconfirmed tape span {at}, reverse verified={reversed}, first difference {first:?}, inside {inside:?}"
                );
            }
            *counts.entry("span not confirmed").or_default() += 1;
            continue;
        }
        let mut hush = false;
        let mut reply = false;
        let delta = changes(&score, &reverse)?;
        for p in &song.players {
            let who = &*p.name;
            if matches!(who, "break" | "drums") {
                continue;
            }
            let on_span = delta
                .get(who)
                .is_some_and(|changes| changes.iter().any(|h| h.at < at + 4 && h.at + h.len > at));
            let changed = live(&song, who, at) != live(&back, who, at);
            if on_span
                && !changed
                && gesture == Gesture::Stop
                && p.chair == synth::instruments::Kind::Bass
            {
                if trials.hush == 0 {
                    println!("player hush witness: {n} {who}, sixteenth {}", at + 1);
                }
                hush = true;
            }
            if on_span && changed {
                reply = true;
                let count =
                    |s: &Score| -> Result<usize> { Ok(named(s)?.get(who).map_or(0, Set::len)) };
                println!(
                    "vau {n} {who}: sixteenth {}, attacks original/{how}/reverse {}/{}/{}",
                    at + 1,
                    count(original)?,
                    count(&score)?,
                    count(&reverse)?
                );
            }
        }
        trials.hush += usize::from(hush);
        *counts
            .entry(if reply { "reply" } else { "no confirmed reply" })
            .or_default() += 1;
    }
    Ok(())
}

// Scratch input adapter only. Everything above this point is byte-for-byte
// 2e16d3d:audio/compose/examples/worlds.rs. Without a key, original numbers.
mod compose {
    fn input(slot: u64) -> u64 {
        match std::env::args().nth(1) {
            None => slot,
            Some(raw) => match raw.parse::<u64>() {
                Ok(key) => (1 << 51) + seed::mix(key, slot) % (1 << 51),
                Err(_) => std::process::exit(2),
            },
        }
    }
    pub mod pattern {
        pub use ::compose::pattern::{Genre, lane, score, time, tower};
        pub fn write(g: Genre, slot: u64) -> Result<score::Score, time::Refused> {
            ::compose::pattern::write(g, super::input(slot))
        }
    }
    pub mod vau {
        pub use ::compose::vau::{music, play, read, score, shelf, song};
        pub fn style(g: &str, slot: u64) -> Option<String> {
            ::compose::vau::style(g, super::input(slot))
        }
        pub fn piece(g: &str, slot: u64) -> Result<::compose::vau::Piece, String> {
            let number = super::input(slot);
            let p = ::compose::vau::piece(g, number).map_err(|e| e.replace(&number.to_string(), "[blind]"))?;
            let label = style(g, slot).ok_or("no style")?;
            println!("slot {slot} style {label}");
            if slot == number {
                std::fs::write(format!("dev-{slot}.vau"), &p.page).map_err(|e|e.to_string())?;
            }
            Ok(p)
        }
    }
}
