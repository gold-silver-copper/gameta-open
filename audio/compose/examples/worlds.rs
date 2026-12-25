//! Read-only, leave-one-song-out diagnostics. `worlds calibration` reads only
//! pattern scores. The decision boundary is `features`: no names, presets,
//! tempo, labels or seed. A sixteenth is an analysis bin, not an audio model.
#[path = "worlds/old.rs"]
mod old;
use compose::pattern::score::Stretch;
include!("worlds/measure.rs");
fn copied(any: &dyn std::any::Any) -> Option<Vec<(Q, Drum)>> {
    let d = any.downcast_ref::<compose::pattern::score::Dubbed>()?;
    Some(d.struck.iter().map(|s| (s.0, s.1)).collect())
}
use compose::vau::{
    self,
    read::{Form, Node, page, read},
};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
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
/// The first of the sixty songs: 500, or as asked (`from N`), for both.
pub(crate) fn first() -> u64 {
    let mut args = std::env::args().skip_while(|a| a != "from").skip(1);
    args.next().and_then(|n| n.parse().ok()).unwrap_or(500)
}

fn main() -> Result<()> {
    let a = old::run()?;
    check_masks()?;
    a.report("breakcore-a");
    if std::env::args().nth(1).as_deref() == Some("calibration") {
        return Ok(());
    }
    check_example()?;
    let mut b = Sample::default();
    let mut tests = Trials::default();
    for n in first()..first() + 60 {
        let piece = vau::piece("breakcore", n)?;
        let world = vau::style("breakcore", n).ok_or("no style on page")?;
        b.add(&piece.score, world.clone())?;
        if let Some(x) = said(&piece.score)? {
            println!("DIAG {n} {world}: {x}");
        }
        if whole(&extract(piece.score.parts())?, false).is_none() {
            let meter = piece.page.lines().find(|l| l.contains("(meter "));
            println!("DIAG-WHOLE {n} {world}: {}", meter.unwrap_or("four").trim());
        }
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

/// What each section's drums, bass and top do a bar (kick, snare, all drums,
/// low, high), to see why a mark is missed. Measures nothing.
fn said(s: &Score) -> Result<Option<String>> {
    let trace = extract(s.parts())?;
    let mut out = String::new();
    for r in &s.chart.sections {
        let (a, b) = (tick(r.span.from()), tick(r.span.to()));
        let w = window(&trace.hits, a, b);
        let bars = f64::from(b - a) / 16.;
        let n = |f: &dyn Fn(i32) -> bool| w.iter().filter(|h| f(h.p)).count() as f64 / bars;
        out += &format!(
            "{:?}@{:.0}s:{:.0}/{:.0}/{:.0}/{:.0}/{:.0} ",
            r.role,
            f64::from(a) * 15. / s.chart.bpm.get(),
            n(&|p| p == KICK),
            n(&|p| p == SNARE),
            n(&|p| p < 0),
            n(&|p| (0..LOW).contains(&p)),
            n(&|p| p >= LOW)
        );
    }
    Ok(Some(out))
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
