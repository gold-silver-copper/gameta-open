use compose::pattern::{
    self,
    lane::{Cue, Gesture},
    score::{Chart, CutKick, Edit, Held, Part, Rigged, Role, Score, Tape, Voice, Voiced},
    time::Q,
};
use synth::instruments::node::{self, Drum};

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
    // (Added for a tape copied onto a tape, which the frozen judge had not
    // met: what is struck on it, as a kit's strokes are read above.)
    if let Some(struck) = copied(any) {
        return Ok(struck
            .into_iter()
            .map(|(at, d)| Hit::new(at, Q::sixteenths(1), drum(d), id))
            .collect());
    }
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

trait Capture {
    fn add(&mut self, s: &Score, label: String) -> Result<()>;
}
impl Capture for Sample {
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
trait Observe {
    fn observe(&mut self, n: usize, s: &Score, t: &Trace) -> bool;
}
impl Observe for Quality {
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
}
