//! `worlds genres [dubstep|trap|thall|black-metal|dungeon-synth|baroque]`.
//! Reuse the frozen breakcore feature extractor and training folds. The
//! genre-specific checks below never enter those feature vectors.
use super::*;
use compose::pattern::score::Glide;

// A nylon guitar can play a pitch or a knock on its body. This hit type is
// absent from the original breakcore study. Keep it out of that reader.
fn trace(parts: &[Held]) -> Result<Trace> {
    let mut out = Trace::default();
    for part in parts {
        let offset = out.hits.iter().map(|h| h.line + 1).max().unwrap_or(0);
        if let Part::Voiced { voice, .. } = &part.1
            && let Some(g) = voice.any().downcast_ref::<Voiced<node::Nylon>>()
        {
            out.hits.extend(g.notes.iter().map(|n| {
                let p = match n.v.hit {
                    node::Fingered::Note { pitch, .. } => pitch.round() as i32,
                    node::Fingered::Golpe => OTHER,
                };
                Hit::new(n.at, n.len, p, offset)
            }));
        } else {
            let t = extract(std::slice::from_ref(part))?;
            out.hits.extend(t.hits.into_iter().map(|h| Hit {
                line: h.line + offset,
                ..h
            }));
            out.reels.extend(t.reels);
            out.recorded
                .extend(t.recorded.into_iter().map(|i| i + offset));
        }
    }
    out.hits.sort();
    Ok(out)
}

fn invariant(s: &Score, expected: &[f64]) -> Result<()> {
    let mut chart = s.chart.clone();
    chart.bpm = Bpm::whole(if chart.bpm.get() > 110. { 80 } else { 180 })?;
    let mut parts = s.parts().to_vec();
    let other = |k| {
        if k == node::kit::STAGE {
            node::kit::TR909
        } else {
            node::kit::STAGE
        }
    };
    for (_, p) in &mut parts {
        match p {
            Part::Kit(k) => k.preset = other(k.preset),
            Part::Voiced { voice, .. } => {
                if let Some(k) = voice.any().downcast_ref::<Voiced<node::Kit>>() {
                    let mut changed = k.clone();
                    changed.recipe.preset = other(k.recipe.preset);
                    *voice = Box::new(changed);
                }
            }
            _ => {}
        }
    }
    if features(&chart, s.moves(), &trace(&parts)?.hits) != expected {
        return Err("tempo or kit leaked".into());
    }
    Ok(())
}

fn hard(s: &Score) -> impl Iterator<Item = (i32, i32)> + '_ {
    s.chart
        .sections
        .iter()
        .filter(|section| section.role == Role::Hard)
        .map(|r| (tick(r.span.from()), tick(r.span.to())))
}
// Count through-notes too. A rest on a printed drum line doesn't guarantee
// that there is any space. Ignore audio tails; the input is a Score.
fn gap(s: &Score, hits: &[Hit], plant: bool) -> Option<i32> {
    hard(s).find_map(|(at, _)| {
        let before = window(hits, at - 32, at - 4);
        let after = window(hits, at, at + 8);
        let mut held = hits
            .iter()
            .filter(|h| h.p >= 0 && h.at < at)
            .map(|h| h.at + h.len)
            .max()
            .unwrap_or(0);
        if plant && before.iter().any(|h| h.p >= 0) {
            held = held.max(at)
        }
        (at >= 16
            && before.iter().any(|h| h.p >= 0)
            && before.iter().any(|h| h.p < 0)
            && held <= at - 4
            && window(hits, at - 4, at).is_empty()
            && after.iter().any(|h| h.p == KICK)
            && after.iter().any(|h| (0..LOW).contains(&h.p)))
        .then_some(at)
    })
}

// The pitch motion, not necessarily the note, must start in the opening.
fn slides(s: &Score) -> Result<Vec<(i32, i32)>> {
    let mut out = Vec::new();
    let mut push = |at: Q, len: Q, p: i32, g: Option<Glide>| -> Result<()> {
        if let Some(g) = g
            && p < LOW
            && (g.to() - g.from()).abs() >= 1.
        {
            let a = tick(at.plus(len.scale(g.start())?)?);
            let b = tick(at.plus(len.scale(g.end())?)?);
            out.push((a, b.max(a + 1)));
        }
        Ok(())
    };
    for (_, p) in s.parts() {
        match p {
            Part::Voiced { voice, .. } => {
                macro_rules! slide {
       ($($k:ident),*) => {$(
         if let Some(t)=voice.any().downcast_ref::<Voiced<node::$k>>(){
            for n in &t.notes{push(n.at,n.len,n.v.hit.pitch.round() as i32,n.v.glide)?;}
         }
       )*};
     }
                slide!(Band, AcidSynth, Wobble, WaveSynth, Strings);
            }
            Part::Guitars(g) => {
                for n in &g.notes {
                    push(n.at, n.len, n.v.pitch.get(), n.v.glide)?
                }
            }
            Part::Wobble(g) => {
                for n in &g.notes {
                    push(n.at, n.len, n.v.pitch.get(), n.v.glide)?
                }
            }
            _ => {}
        }
    }
    Ok(out)
}
#[derive(Default)]
struct Replies {
    eligible: usize,
    real: Vec<f64>,
    shifted: Vec<f64>,
}
fn trap(s: &Score, hits: &[Hit], plant: bool, stats: &mut Replies) -> Result<Option<i32>> {
    let parts = lines(hits);
    let hook = parts
        .values()
        .filter(|l| {
            l.len() >= 8
                && share(l, |h| h.p >= 55) > 0.8
                && l.windows(2).all(|w| matches!(w,[a,b] if a.at!=b.at))
        })
        .max_by_key(|l| l.len());
    let Some(hook) = hook else { return Ok(None) };
    let moves = slides(s)?;
    let mut eligible = 0;
    let mut answered = Vec::new();
    for (start, end) in hard(s) {
        let phrase = window(hook, start, end);
        if phrase.len() < 4 {
            continue;
        }
        for &(a, b) in moves.iter().filter(|(a, b)| *a >= start && *b <= end) {
            eligible += 1;
            let t = if plant {
                start + (a - start + 8) % (end - start)
            } else {
                a
            };
            if t + b - a <= end
                && phrase.iter().any(|h| (0..=8).contains(&(t - h.at - h.len)))
                && !hook.iter().any(|h| h.at < t + b - a && h.at + h.len > t)
            {
                answered.push(t)
            }
        }
    }
    if eligible < 3 {
        return Ok(None);
    }
    let fraction = ratio(answered.len(), eligible);
    if plant {
        stats.shifted.push(fraction)
    } else {
        stats.eligible += 1;
        stats.real.push(fraction)
    }
    Ok(answered
        .first()
        .copied()
        .filter(|_| answered.len() >= 3 && fraction >= 0.5))
}

// Two distinct scored voices, staggered entrances, no unison/octave or
// generic repeated note. Compare directions and relative pitch, not key.
fn answer(a: &[Hit], b: &[Hit]) -> bool {
    let (Some(x), Some(y)) = (a.first(), b.first()) else {
        return false;
    };
    let transpose = y.p - x.p;
    transpose % 12 != 0
        && (4..=256).contains(&(y.at - x.at))
        && a.iter()
            .zip(b)
            .all(|(l, r)| l.at - x.at == r.at - y.at && (r.p - l.p - transpose).abs() <= 1)
        && a.windows(2).zip(b.windows(2)).all(|(l, r)| match (l, r) {
            ([u, v], [w, z]) => {
                let d = v.p - u.p;
                let e = z.p - w.p;
                d.signum() == e.signum() && (d - e).abs() <= 1
            }
            _ => false,
        })
}
fn subject(s: &Score, hits: &[Hit], plant: bool) -> Option<i32> {
    let mut parts = lines(hits);
    if plant {
        for (k, line) in &mut parts {
            let mut pitches: Vec<_> = line.iter().map(|h| h.p).collect();
            shuffle(&mut pitches, seed::mix(172, *k as u64));
            for (h, p) in line.iter_mut().zip(pitches) {
                h.p = p
            }
        }
    }
    let cells: Vec<_> = parts
        .values()
        .flat_map(|l| l.windows(5))
        .filter(|a| {
            let Some(h) = a.first() else { return false };
            a.iter().map(|x| x.p).collect::<Set<_>>().len() >= 3
                && a.windows(2)
                    .all(|w| matches!(w,[l,r] if (1..=8).contains(&(r.at-l.at))))
                && a.last().is_some_and(|x| x.at - h.at >= 6)
        })
        .collect();
    for a in &cells {
        let h = a.first()?;
        if h.at > tick(s.chart.end) / 3 {
            continue;
        }
        for b in &cells {
            let reply = b.first()?;
            if reply.line != h.line && answer(a, b) {
                return Some(reply.at);
            }
        }
    }
    None
}

fn lock(s: &Score, hits: &[Hit], plant: bool) -> Option<i32> {
    for (a, b) in hard(s) {
        let section = window(hits, a, b);
        let kicks: Set<_> = section
            .iter()
            .filter(|h| h.p == KICK)
            .map(|h| a + (h.at - a + i32::from(plant)) % (b - a))
            .collect();
        if kicks.len() < 8 {
            continue;
        }
        for part in lines(section).values() {
            let on: Set<_> = part.iter().filter(|h| h.p < LOW).map(|h| h.at).collect();
            let gaps: Set<_> = on
                .iter()
                .zip(on.iter().skip(1))
                .map(|(x, y)| y - x)
                .collect();
            if gaps.len() > 1
                && ratio(2 * kicks.intersection(&on).count(), kicks.len() + on.len()) >= 0.7
            {
                return Some(a);
            }
        }
    }
    None
}
fn storm(s: &Score, hits: &[Hit], plant: bool) -> Option<i32> {
    for (a, b) in hard(s) {
        let section = window(hits, a, b);
        let mut drums: Vec<_> = section
            .iter()
            .filter(|h| matches!(h.p, KICK | SNARE))
            .map(|h| h.p)
            .collect();
        if plant {
            shuffle(&mut drums, seed::mix(31, a as u64))
        }
        if drums.len() < 12 || share_pairs(&drums) < 0.75 {
            continue;
        }
        for part in lines(section).values() {
            for at in (a..=b - 32).step_by(16) {
                let dense = |t| {
                    window(part, t, t + 16)
                        .iter()
                        .map(|h| h.at)
                        .collect::<Set<_>>()
                        .len()
                        >= 12
                };
                let pitches = |t| {
                    window(part, t, t + 16)
                        .iter()
                        .map(|h| h.p)
                        .collect::<Set<_>>()
                };
                if dense(at) && dense(at + 16) && pitches(at) != pitches(at + 16) {
                    return Some(at);
                }
            }
        }
    }
    None
}
fn share_pairs(seq: &[i32]) -> f64 {
    ratio(
        seq.windows(2).filter(|w| matches!(w,[a,b] if a!=b)).count(),
        seq.len().saturating_sub(1),
    )
}
fn drone(hits: &[Hit], plant: bool) -> Option<i32> {
    for h in hits.iter().filter(|h| h.p >= 0) {
        let len = if plant { h.len.min(4) } else { h.len };
        if len < 12 {
            continue;
        }
        let sounding = window(hits, h.at + 1, h.at + len);
        if sounding.iter().filter(|x| x.p < 0).count() > 3 {
            continue;
        }
        if lines(sounding).iter().any(|(k, part)| {
            *k != h.line
                && part.iter().map(|x| x.at).collect::<Set<_>>().len() >= 3
                && part.iter().map(|x| x.p).collect::<Set<_>>().len() >= 3
        }) {
            return Some(h.at);
        }
    }
    None
}

#[derive(Default)]
struct Station {
    sample: Sample,
    replies: Replies,
    cases: Map<String, [usize; 3]>,
}
impl Station {
    fn add(&mut self, g: Genre, n: usize, s: &Score, label: String) -> Result<()> {
        let t = trace(s.parts())?;
        let x = features(&s.chart, s.moves(), &t.hits);
        invariant(s, &x)?;
        self.sample.x.push(x);
        self.sample.labels.push(label.clone());
        let q = &mut self.sample.quality;
        q.observe(n, s, &t);
        let [total, actual, fault] = self.cases.entry(label).or_default();
        *total += 1;
        for plant in [false, true] {
            let (name, at) = match g {
                Genre::Dubstep => ("gap before drop", gap(s, &t.hits, plant)),
                Genre::Trap => (
                    "glides in rests",
                    trap(s, &t.hits, plant, &mut self.replies)?,
                ),
                Genre::Thall => ("kick and riff", lock(s, &t.hits, plant)),
                Genre::BlackMetal => ("alternating storm", storm(s, &t.hits, plant)),
                Genre::DungeonSynth => ("line over sustain", drone(&t.hits, plant)),
                Genre::Baroque => ("subject re-entry", subject(s, &t.hits, plant)),
                Genre::Breakcore => return Err("use worlds with no arguments for breakcore".into()),
            };
            let count = q.counts.entry(name).or_default();
            if let Some(at) = at {
                if plant {
                    count.planted += 1;
                    *fault += 1
                } else {
                    count.pass += 1;
                    *actual += 1;
                    count.witness.get_or_insert((n, 1 + at / 16));
                }
            }
        }
        Ok(())
    }
    fn report(&self, writer: &str) {
        let mut labels: Vec<_> = self.sample.labels.iter().map(String::as_str).collect();
        let k = self.cases.len();
        println!(
            "{writer} | {k} styles | special probe [songs, matches, planted]: {:?}",
            self.cases
        );
        if self.replies.eligible > 0 {
            let avg = |a: &[f64]| a.iter().sum::<f64>() / a.len() as f64;
            println!(
                "eligible slides: {}/60 songs, mean share real {:.3} shifted {:.3}",
                self.replies.eligible,
                avg(&self.replies.real),
                avg(&self.replies.shifted)
            );
        }
        if k < 2 {
            println!("one label only: no discrimination test");
            return;
        }
        let actual = recall(&self.sample.x, &labels, true);
        let mut null: Vec<_> = (1..200)
            .map(|key| {
                shuffle(&mut labels, key);
                recall(&self.sample.x, &labels, false)
            })
            .collect();
        null.sort_by(f64::total_cmp);
        let chance = 1. / k as f64;
        let mean = null.iter().sum::<f64>() / 199.;
        let p95 = null.get(189).copied().unwrap_or_default();
        let p = ratio(1 + null.iter().filter(|v| **v >= actual).count(), 200);
        let separates = actual >= 0.4f64.max(2. * chance)
            && actual > p95
            && p <= 0.05 / 6.
            && mean <= chance + 0.05;
        println!(
            "{writer} macro={actual:.3} chance={chance:.3} shuffled mean={mean:.3} p95={p95:.3} p={p:.3} structural recognition={separates}"
        );
    }
}

pub(super) fn run(choice: Option<String>) -> Result<()> {
    let stations = match choice {
        None => Genre::ALL
            .iter()
            .copied()
            .filter(|g| *g != Genre::Breakcore)
            .collect(),
        Some(name) => vec![Genre::named(&name).ok_or_else(|| format!("unknown genre {name}"))?],
    };
    for g in stations {
        let genre = g.name();
        println!("\n=== {genre} ===");
        let mut a = Station::default();
        let mut b = Station::default();
        for n in 500..560 {
            let s = pattern::write(g, n)?;
            let label = s
                .drawn()
                .iter()
                .find(|(key, _)| *key == "style")
                .ok_or("missing style")?
                .1
                .clone();
            a.add(g, n as usize, &s, label)?;
        }
        a.report("breakcore-a");
        if let Some(entry) = pattern::tower::styles::genre_entry(genre) {
            for lens in entry
                .styles
                .iter()
                .filter(|l| !l.by_name && !a.cases.contains_key(l.name))
            {
                println!("no examples in these numbers: {}", lens.name);
            }
        }
        if vau::GENRES.contains(&genre) {
            for n in 500..560 {
                let piece = vau::piece(genre, n)?;
                let label = vau::style(genre, n).unwrap_or_else(|| "unlabelled".to_owned());
                b.add(g, n as usize, &piece.score, label)?;
            }
            b.report("vau");
            a.sample.quality.compare(&b.sample.quality);
        } else {
            println!("vau: no {genre} book; reference counts only: ");
            for (name, c) in a.sample.quality.counts {
                println!("{name} {}/{} witness {:?}", c.pass, c.planted, c.witness);
            }
        }
        println!("tempo and kit control: all vectors unchanged");
    }
    Ok(())
}
