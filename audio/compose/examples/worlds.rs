//! Read-only, leave-one-song-out diagnostics. `worlds calibration` reads only
//! pattern scores. The decision boundary is `features`: no names, presets,
//! tempo, labels or seed. A sixteenth is an analysis bin, not an audio model.
use compose::pattern::{
    self, Genre,
    lane::{Cue, Gesture},
    score::{Bpm, Chart, CutKick, Edit, Held, Part, Rigged, Role, Score, Tape, Voice, Voiced},
    time::Q,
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
    macro_rules! tones { ($($k:ident),*)=>{$(if let Some(t)=any.downcast_ref::<Voiced<node::$k>>(){return Ok(t.notes.iter().map(|n|Hit::new(n.at,n.len,n.v.hit.pitch.round() as i32,id)).collect())})*}; }
    tones!(
        Band, Supersaws, Strings, Bars, PipePads, PipePedal, Pipes, Brass, Woodwind, FmSynth,
        WaveSynth, AcidSynth, Chip, Grand, Lutes, Hands, Tonewheels, Modelled, Choirs, Wobble, Pad
    );
    Err("pitch-erased voice not handled".into())
}
#[derive(Default)]
struct Trace {
    hits: Vec<Hit>,
    // A reel's actual path through its source, one grid slot at a time.
    reels: Vec<(i32, Vec<(i32, i32)>)>,
}
fn tape(trace: &mut Trace, t: &Tape, line: &mut usize) -> Result<()> {
    let mut src = Vec::new();
    for v in &t.take.players {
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
                if edits.iter().any(|e|matches!(e,Edit::Gate{cells,mask} if mask & (1u32 << ((offset*usize::from(*cells)/pl.steps.max(1) as usize).min(31)))==0)){continue}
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
}
impl Sample {
    fn add(&mut self, s: &Score, label: String) -> Result<()> {
        let trace = extract(s.parts())?;
        self.x.push(features(&s.chart, s.moves(), &trace.hits));
        self.labels.push(label);
        Ok(())
    }
    fn report(&self, title: &str) {
        let mut y: Vec<_> = self.labels.iter().map(String::as_str).collect();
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
    Ok(())
}
