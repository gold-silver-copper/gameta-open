//! What the design claims, measured: many centuries played by bots, without a window.
//!
//! Every comparison is paired: both sides meet the same seeds, and a probe's options meet the
//! same futures. Rules were tuned on seeds below 1000; the report starts at 1000.

use crate::sim::bots::{self, Bot, Style};
use crate::sim::{Event, Order, Rules, Score, Seat, Seats, World};
use seed::Rng;
use std::collections::BTreeMap;
use std::fmt::Write;
use work::{Budget, par_map};

/// What to measure and on how much.
#[derive(Clone, Debug)]
pub struct Plan {
    pub first: u64,
    pub seeds: u64,
    pub rules: Rules,
    /// Which parts, by number: 0 (how palaces fall), 1, 2, 3, 4, 6. Empty is all.
    pub parts: Vec<u32>,
}

/// A mean and half the width of its 95% interval.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mean {
    pub mean: f32,
    pub half: f32,
}

impl std::fmt::Display for Mean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:5.1} ±{:4.1}", self.mean, self.half)
    }
}

pub fn mean(values: impl IntoIterator<Item = f32>) -> Mean {
    let values: Vec<f32> = values.into_iter().collect();
    let n = values.len() as f32;
    if n < 1.0 {
        return Mean::default();
    }
    let mean = values.iter().sum::<f32>() / n;
    let spread = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / (n - 1.0).max(1.0);
    Mean {
        mean,
        half: 1.96 * (spread / n).sqrt(),
    }
}

/// The courts of an ordinary campaign: every style at least once, in seats that change with the
/// seed.
pub fn company(seed: u64) -> Seats<Bot> {
    let mut rng = Rng::stream(seed, 0xc0, 0);
    let mut styles: Vec<Style> = Style::ALL
        .into_iter()
        .chain([
            Style::Weaver,
            Style::Hoarder,
            Style::Builder,
            Style::Shepherd,
        ])
        .collect();
    rng.shuffle(&mut styles);
    Seats::from_fn(|s| Bot::Style(styles.get(s.index()).copied().unwrap_or(Style::Weaver)))
}

/// Plays a century out; `each` sees the world at the start of every year.
pub fn play(mut w: World, bots: &Seats<Bot>, mut each: impl FnMut(&World)) -> World {
    while !w.done() {
        each(&w);
        bots::year(&mut w, bots, None);
    }
    w
}

fn all<T: Sync, U: Send>(jobs: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    par_map(jobs, &Budget::process(), f)
        .into_iter()
        .flatten()
        .collect()
}

fn percent(part: usize, of: usize) -> f32 {
    100.0 * part as f32 / of.max(1) as f32
}

pub fn report(plan: &Plan) -> String {
    let mut out = String::new();
    let wanted = |k: u32| plan.parts.is_empty() || plan.parts.contains(&k);
    let _ = writeln!(
        out,
        "COLLAPSE evidence. Seeds {}..{}. Legacy = sqrt(lived x remembered), each 0-100.",
        plan.first,
        plan.first + plan.seeds
    );
    type Part = fn(&Plan, &mut String);
    let parts: [(u32, Part); 6] = [
        (0, causes),
        (1, skill),
        (2, matrix),
        (3, ablation),
        (4, early),
        (6, probe),
    ];
    for (k, part) in parts {
        if wanted(k) {
            part(plan, &mut out);
        }
    }
    out
}

struct Life {
    score: Score,
    fell: Option<u16>,
    rank: usize,
}

fn life(w: &World, seat: Seat) -> Life {
    let score = w.score(seat);
    let rank = 1 + Seat::ALL
        .iter()
        .filter(|s| w.score(**s).legacy() > score.legacy())
        .count();
    Life {
        score,
        fell: w.palaces[seat].fate.map(|(y, _)| y),
        rank,
    }
}

fn skill(plan: &Plan, out: &mut String) {
    let bots: Vec<Bot> = [Bot::Idle, Bot::Random]
        .into_iter()
        .chain(Style::ALL.map(Bot::Style))
        .chain([Bot::Planner])
        .collect();
    let _ = writeln!(
        out,
        "\nE1  Skill: one court of ten (each seat in turn) is played by the bot, the rest by the usual company."
    );
    let _ = writeln!(
        out,
        "  {:9} {:>12} {:>12} {:>12} {:>6} {:>6} {:>7}",
        "bot", "legacy", "lived", "remembered", "fell", "first", "top 3"
    );
    let mut base: Vec<f32> = Vec::new();
    for bot in bots {
        let seeds: Vec<u64> = (plan.first..plan.first + plan.seeds).collect();
        let lives = all(&seeds, |seed| {
            let seat = Seat::ALL
                .into_iter()
                .cycle()
                .nth((*seed % 10) as usize)
                .unwrap_or(Seat::Ugarit);
            let mut company = company(*seed);
            company[seat] = bot;
            life(
                &play(World::new(*seed, plan.rules.clone()), &company, |_| {}),
                seat,
            )
        });
        let n = lives.len();
        let count = |f: &dyn Fn(&Life) -> bool| percent(lives.iter().filter(|l| f(l)).count(), n);
        let legacy: Vec<f32> = lives.iter().map(|l| l.score.legacy()).collect();
        let _ = write!(
            out,
            "  {:9} {:>12} {:>12} {:>12} {:5.0}% {:5.0}% {:6.0}%",
            bot.name(),
            mean(legacy.iter().copied()).to_string(),
            mean(lives.iter().map(|l| l.score.lived)).to_string(),
            mean(lives.iter().map(|l| l.score.remembered)).to_string(),
            count(&|l| l.fell.is_some()),
            count(&|l| l.rank == 1),
            count(&|l| l.rank <= 3),
        );
        if bot == Bot::Idle {
            base = legacy;
            let _ = writeln!(out);
        } else {
            let gain = mean(legacy.iter().zip(&base).map(|(a, b)| a - b));
            let _ = writeln!(out, "   over idle, same seeds: {gain}");
        }
    }
}

/// Both styles sit in the same century, then change seats in the same century again. The winner
/// is the one with more legacy over the two.
fn duel(seed: u64, rules: &Rules, a: Style, b: Style) -> f32 {
    let mut rng = Rng::stream(seed, 0xd0e1, 0);
    let mut seats = Seat::ALL;
    rng.shuffle(&mut seats);
    let [one, two, ..] = seats;
    let game = |x: Style, y: Style| {
        let mut company = company(seed);
        (company[one], company[two]) = (Bot::Style(x), Bot::Style(y));
        let w = play(World::new(seed, rules.clone()), &company, |_| {});
        (w.score(one).legacy(), w.score(two).legacy())
    };
    let ((a1, b1), (b2, a2)) = (game(a, b), game(b, a));
    (a1 + a2) - (b1 + b2)
}

/// Share of duels each style wins against each other, in percent.
pub fn wins(plan: &Plan) -> Vec<Vec<Option<f32>>> {
    let mut jobs = Vec::new();
    for (i, a) in Style::ALL.into_iter().enumerate() {
        for (j, b) in Style::ALL.into_iter().enumerate().skip(i + 1) {
            jobs.extend((plan.first..plan.first + plan.seeds).map(|seed| (i, j, a, b, seed)));
        }
    }
    let won = all(&jobs, |(i, j, a, b, seed)| {
        (*i, *j, duel(*seed, &plan.rules, *a, *b))
    });
    let share = |i: usize, j: usize| {
        let of: Vec<f32> = won
            .iter()
            .filter(|(a, b, _)| (*a, *b) == (i, j))
            .map(|(_, _, d)| *d)
            .collect();
        let score: f32 = of
            .iter()
            .map(|d| {
                if *d > 0.0 {
                    1.0
                } else if *d < 0.0 {
                    0.0
                } else {
                    0.5
                }
            })
            .sum();
        100.0 * score / (of.len() as f32).max(1.0)
    };
    let n = Style::ALL.len();
    (0..n)
        .map(|i| {
            (0..n)
                .map(|j| match i.cmp(&j) {
                    std::cmp::Ordering::Less => Some(share(i, j)),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(100.0 - share(j, i)),
                })
                .collect()
        })
        .collect()
}

fn matrix(plan: &Plan, out: &mut String) {
    let half = 98.0 / (plan.seeds.max(1) as f32).sqrt();
    let _ = writeln!(
        out,
        "\nE2  Percent of duels the row wins against the column (±{half:.0} at 95%; {} duels each, two games a duel).",
        plan.seeds
    );
    let _ = write!(out, "  {:9}", "");
    for s in Style::ALL {
        let _ = write!(out, "{:>9}", s.name());
    }
    let _ = writeln!(out, "{:>9}{:>9}", "worst", "mean");
    for (style, row) in Style::ALL.into_iter().zip(wins(plan)) {
        let _ = write!(out, "  {:9}", style.name());
        for cell in &row {
            let _ = match cell {
                Some(v) => write!(out, "{v:9.0}"),
                None => write!(out, "{:>9}", "-"),
            };
        }
        let known: Vec<f32> = row.into_iter().flatten().collect();
        let worst = known.iter().copied().fold(100.0, f32::min);
        let _ = writeln!(out, "{worst:9.0}{:9.0}", mean(known).mean);
    }
    let _ = writeln!(out, "  (A best plan would have a worst of more than 65.)");
}

/// One century of the usual company, in numbers.
struct Century {
    falls: Vec<u16>,
    by_style: Vec<(Style, f32)>,
    lived: f32,
    remembered: f32,
    fired: usize,
    sealed: usize,
    settled: usize,
}

fn century(seed: u64, rules: &Rules) -> Century {
    let company = company(seed);
    let w = play(World::new(seed, rules.clone()), &company, |_| {});
    let count = |f: fn(&Event) -> bool| w.log.iter().filter(|(_, e)| f(e)).count();
    let scores = Seats::from_fn(|s| w.score(s));
    Century {
        falls: w
            .palaces
            .iter()
            .filter_map(|(_, p)| p.fate.map(|(y, _)| y))
            .collect(),
        by_style: company
            .iter()
            .filter_map(|(s, b)| {
                if let Bot::Style(style) = b {
                    Some((*style, scores[s].legacy()))
                } else {
                    None
                }
            })
            .collect(),
        lived: mean(scores.iter().map(|(_, s)| s.lived)).mean,
        remembered: mean(scores.iter().map(|(_, s)| s.remembered)).mean,
        fired: count(|e| matches!(e, Event::Fired(..))),
        sealed: count(|e| matches!(e, Event::Sealed(..))),
        settled: count(|e| matches!(e, Event::Admitted(..) | Event::Settled(..))),
    }
}

fn ablation(plan: &Plan, out: &mut String) {
    let _ = writeln!(
        out,
        "\nE3  The same seeds with a mechanic taken out. Falls are palaces lost of ten."
    );
    let _ = write!(
        out,
        "  {:22}{:>12}{:>8}{:>12}{:>12}{:>8}{:>8}{:>8}  ",
        "", "falls", "years", "lived", "remembered", "sealed", "fired", "taken in"
    );
    for s in Style::ALL {
        let _ = write!(out, "{:>9}", s.name());
    }
    let _ = writeln!(out);
    let mut cases = vec![("as designed", plan.rules.clone())];
    for (name, rule) in [
        ("no interdependence", "interdependence"),
        ("no kiln", "firing"),
        ("no reliance", "rely"),
    ] {
        let mut rules = plan.rules.clone();
        if rule == "rely" {
            (rules.rely_gain, rules.rely_loss) = (0.0, 0.0);
        } else {
            rules.set(rule, 0.0);
        }
        cases.push((name, rules));
    }
    let seeds: Vec<u64> = (plan.first..plan.first + plan.seeds).collect();
    for (name, rules) in cases {
        let runs = all(&seeds, |seed| century(*seed, &rules));
        let num = |f: fn(&Century) -> f32| mean(runs.iter().map(f));
        let years: Vec<f32> = runs
            .iter()
            .flat_map(|c| c.falls.iter().map(|y| f32::from(*y)))
            .collect();
        let spread = mean(years.iter().copied());
        let sd = (years
            .iter()
            .map(|y| (y - spread.mean) * (y - spread.mean))
            .sum::<f32>()
            / (years.len() as f32).max(1.0))
        .sqrt();
        let _ = write!(
            out,
            "  {name:22}{:>12}{:>8}{:>12}{:>12}{:8.1}{:8.1}{:8.1}  ",
            num(|c| c.falls.len() as f32).to_string(),
            format!("{:.0}±{sd:.0}", spread.mean),
            num(|c| c.lived).to_string(),
            num(|c| c.remembered).to_string(),
            num(|c| c.sealed as f32).mean,
            num(|c| c.fired as f32).mean,
            num(|c| c.settled as f32).mean,
        );
        for style in Style::ALL {
            let of = runs
                .iter()
                .flat_map(|c| &c.by_style)
                .filter(|(s, _)| *s == style)
                .map(|(_, v)| *v);
            let _ = write!(out, "{:9.1}", mean(of).mean);
        }
        let _ = writeln!(out);
    }
}

fn early(plan: &Plan, out: &mut String) {
    let seeds: Vec<u64> = (plan.first..plan.first + plan.seeds).collect();
    let marks = [0.1, 0.25, 0.5, 0.75, 0.9].map(|k| (k * plan.rules.years) as u16);
    let games = all(&seeds, |seed| {
        let mut at: Vec<Seats<f32>> = Vec::new();
        let end = play(
            World::new(*seed, plan.rules.clone()),
            &company(*seed),
            |w| {
                if marks.contains(&w.year) {
                    at.push(Seats::from_fn(|s| w.score(s).legacy()));
                }
            },
        );
        (
            at,
            Seats::from_fn(|s| end.score(s).legacy()),
            Seats::from_fn(|s| end.palaces[s].standing()),
        )
    });
    let first = |s: &Seats<f32>| {
        s.iter()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(seat, _)| seat)
    };
    let place = |s: &Seats<f32>, seat: Seat| s.iter().filter(|(_, v)| **v > s[seat]).count() as f32;
    let _ = writeln!(out, "\nE4  Does the leader win? (Of ten; by chance 10%.)");
    let _ = writeln!(
        out,
        "  {:>6} {:>13} {:>16} {:>22} {:>20}",
        "year",
        "leader wins",
        "leader ends top 3",
        "rank agreement (-1..1)",
        "leader's palace fell"
    );
    for (k, mark) in marks.iter().enumerate() {
        let seen: Vec<_> = games
            .iter()
            .filter_map(|(at, end, up)| Some((at.get(k)?, end, up)))
            .collect();
        let wins = seen
            .iter()
            .filter(|(at, end, _)| first(at) == first(end))
            .count();
        let top = seen
            .iter()
            .filter(|(at, end, _)| first(at).is_some_and(|s| place(end, s) < 3.0))
            .count();
        let fell = seen
            .iter()
            .filter(|(at, _, up)| first(at).is_some_and(|s| !up[s]))
            .count();
        let agree = mean(seen.iter().map(|(at, end, _)| {
            let d: f32 = Seat::ALL
                .iter()
                .map(|s| (place(at, *s) - place(end, *s)) * (place(at, *s) - place(end, *s)))
                .sum();
            1.0 - 6.0 * d / 990.0
        }));
        let _ = writeln!(
            out,
            "  {mark:>6} {:12.0}% {:15.0}% {:>22.2} {:19.0}%",
            percent(wins, seen.len()),
            percent(top, seen.len()),
            agree.mean,
            percent(fell, seen.len())
        );
    }
}

/// Futures each option is tried in. The best is chosen on half of them and judged on the rest,
/// so that luck in choosing is not counted as worth.
const FUTURES: u64 = 48;

/// What one decision was worth.
struct Choice {
    /// Kind of each option, and its gain over the court's usual answers and no paid order, in the half that judges.
    options: Vec<(&'static str, f32)>,
    /// The option the other half picks.
    best: usize,
    /// The largest difference any future showed between the planted "nothing" and no order.
    nothing: Option<f32>,
}

/// Forces each kind of order this court could give at one moment, once, in the same futures.
fn choice(seed: u64, rules: &Rules) -> Option<Choice> {
    let mut rng = Rng::stream(seed, 0xe6, 0);
    let company = company(seed);
    let seat = rng.pick(&Seat::ALL).copied()?;
    let year = 4 + rng.below(rules.last_year().saturating_sub(12).into()) as u16;
    let mut w = World::new(seed, rules.clone());
    while w.year < year {
        bots::year(&mut w, &company, None);
    }
    // Half of the moments are ordinary; for the other half trouble is waited for.
    let troubled = |w: &World| {
        w.forecast(seat).hunger > 0.05 || w.bands.iter().any(|b| b.to == seat && b.people() > 0.5)
    };
    if seed.is_multiple_of(2) {
        while w.year < year + 25 && !w.done() && !troubled(&w) {
            bots::year(&mut w, &company, None);
        }
    }
    if !w.palaces[seat].standing() {
        return None;
    }
    let seen = w.seen_by(seat, seed);
    let usual = company[seat].orders(&seen, seat, seed);
    let free: Vec<Order> = usual
        .iter()
        .copied()
        .filter(|o| seen.cost(o) == 0)
        .collect();
    let mut options: Vec<Order> = Vec::new();
    // One of each kind: the one this court had in mind, or any.
    let mut menu = bots::menu(&seen, seat);
    rng.shuffle(&mut menu);
    for order in usual.iter().chain(&menu) {
        let same = |o: &Order| o.kind() == order.kind();
        let heavy = matches!(
            order,
            Order::Planted(_)
                | Order::Answer { .. }
                | Order::Withhold { .. }
                | Order::Ration(_)
                | Order::Break { .. }
        );
        if (seen.cost(order) > 0 || heavy) && !options.iter().any(same) {
            options.push(*order);
        }
    }
    let end = |extra: Option<Order>, future: u64| {
        let mut w = w.with_future(future);
        // A forced answer takes the place of the usual one to the same question.
        let other = |o: &Order| match (o, extra) {
            (Order::Answer { band: a, .. }, Some(Order::Answer { band: b, .. })) => *a != b,
            (Order::Ration(_), Some(Order::Ration(_))) => false,
            _ => true,
        };
        let orders = free.iter().copied().filter(other).chain(extra).collect();
        bots::year(&mut w, &company, Some((seat, orders)));
        play(w, &company, |_| {}).score(seat).legacy()
    };
    let base: Vec<f32> = (0..FUTURES).map(|f| end(None, f)).collect();
    let half = (FUTURES / 2) as usize;
    let mut picked = (0, 0.0);
    let mut judged = vec![("wait", 0.0)];
    let mut nothing = None;
    for order in options {
        let gains: Vec<f32> = (0..FUTURES)
            .zip(&base)
            .map(|(f, b)| end(Some(order), f) - b)
            .collect();
        if order == Order::Planted(crate::sim::Fault::Nothing) {
            nothing = Some(gains.iter().fold(0.0, |m: f32, g| m.max(g.abs())));
            continue;
        }
        let first = mean(gains.iter().take(half).copied()).mean;
        if first > picked.1 {
            picked = (judged.len(), first);
        }
        judged.push((order.kind(), mean(gains.iter().skip(half).copied()).mean));
    }
    Some(Choice {
        options: judged,
        best: picked.0,
        nothing,
    })
}

/// What a probe over many decisions found.
#[derive(Debug, Default)]
pub struct Probe {
    pub decisions: usize,
    /// How often each kind was on offer, was best, and what it gained on average.
    pub kinds: BTreeMap<&'static str, (usize, usize, f32)>,
    /// The gain of the best option over waiting, and over the middle one.
    pub over_waiting: Mean,
    pub over_middle: Mean,
    /// The most often best kind, and in what share of the decisions that offered it.
    pub favourite: (&'static str, f32),
    /// True when an order that should do nothing did nothing, in every future.
    pub nothing_is_nothing: Option<bool>,
}

pub fn probe_with(first: u64, decisions: u64, rules: &Rules) -> Probe {
    let seeds: Vec<u64> = (first..first + decisions).collect();
    let choices: Vec<Choice> = all(&seeds, |seed| choice(*seed, rules))
        .into_iter()
        .flatten()
        .collect();
    let mut p = Probe {
        decisions: choices.len(),
        ..Probe::default()
    };
    let (mut waiting, mut middle) = (Vec::new(), Vec::new());
    for c in &choices {
        for (k, (kind, gain)) in c.options.iter().enumerate() {
            let (seen, best, sum) = p.kinds.entry(kind).or_default();
            *seen += 1;
            *best += usize::from(k == c.best);
            *sum += gain;
        }
        let mut gains: Vec<f32> = c.options.iter().map(|(_, g)| *g).collect();
        let best = gains.get(c.best).copied().unwrap_or(0.0);
        gains.sort_by(f32::total_cmp);
        waiting.push(best);
        middle.push(best - gains.get(gains.len() / 2).copied().unwrap_or(0.0));
    }
    (p.over_waiting, p.over_middle) = (mean(waiting), mean(middle));
    p.favourite = p
        .kinds
        .iter()
        .filter(|(_, (seen, _, _))| *seen * 10 >= choices.len())
        .map(|(kind, (seen, best, _))| (*kind, percent(*best, *seen)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_default();
    let nothings: Vec<f32> = choices.iter().filter_map(|c| c.nothing).collect();
    p.nothing_is_nothing = (!nothings.is_empty()).then(|| nothings.iter().all(|d| *d == 0.0));
    p
}

fn probe(plan: &Plan, out: &mut String) {
    let decisions = plan.seeds;
    let _ = writeln!(
        out,
        "\nE6  {decisions} moments; one order of each kind forced once, in {FUTURES} shared futures; best chosen on half, judged on the other half."
    );
    let mut planted = plan.rules.clone();
    planted.planted = 1.0;
    let test = probe_with(plan.first, decisions.div_ceil(2), &planted);
    let real = probe_with(plan.first, decisions, &plan.rules);
    let caught =
        test.favourite.0.starts_with("PLANTED free") && test.favourite.1 > real.favourite.1;
    let _ = writeln!(
        out,
        "  Planted faults: always-good order is the favourite: {} ({:.0}% best); do-nothing order changes nothing: {:?}. {}",
        test.favourite.0,
        test.favourite.1,
        test.nothing_is_nothing,
        if caught && test.nothing_is_nothing == Some(true) {
            "Both caught."
        } else {
            "NOT CAUGHT: the numbers below mean little."
        },
    );
    let _ = writeln!(
        out,
        "  The real orders, over {} moments (gain in legacy points at the century's end):",
        real.decisions
    );
    let _ = writeln!(
        out,
        "  {:18}{:>9}{:>12}{:>12}",
        "order", "offered", "best when", "mean gain"
    );
    for (kind, (seen, best, sum)) in &real.kinds {
        let _ = writeln!(
            out,
            "  {kind:18}{seen:9}{:11.0}%{:12.2}",
            percent(*best, *seen),
            sum / *seen as f32
        );
    }
    let _ = writeln!(
        out,
        "  Most often best: {} ({:.0}% of the times it was possible).",
        real.favourite.0, real.favourite.1
    );
    let _ = writeln!(
        out,
        "  The best choice is worth {} over waiting and {} over the middle option.",
        real.over_waiting, real.over_middle
    );
}

/// How palaces fall, and what happens in each fifth of a century.
fn causes(plan: &Plan, out: &mut String) {
    let seeds: Vec<u64> = (plan.first..plan.first + plan.seeds).collect();
    let games = all(&seeds, |seed| {
        play(
            World::new(*seed, plan.rules.clone()),
            &company(*seed),
            |_| {},
        )
        .log
    });
    type Is = fn(&Event) -> bool;
    let kinds: [(&str, Is); 14] = [
        ("palace burned", |e| matches!(e, Event::Burned(..))),
        ("palace abandoned", |e| matches!(e, Event::Abandoned(_))),
        ("plundered", |e| matches!(e, Event::Plundered(..))),
        ("attack held off", |e| matches!(e, Event::Repelled(..))),
        ("people taken in", |e| matches!(e, Event::Admitted(..))),
        ("people fed", |e| matches!(e, Event::Fed(..))),
        ("gates shut on them", |e| matches!(e, Event::TurnedAway(..))),
        ("hunger", |e| matches!(e, Event::Hunger(..))),
        ("province rose", |e| matches!(e, Event::Rising(..))),
        ("quake", |e| matches!(e, Event::Quake(_))),
        ("plague", |e| matches!(e, Event::Plague(_))),
        ("delivery missed", |e| matches!(e, Event::Missed(..))),
        ("oath broken", |e| {
            matches!(e, Event::Ended(_, _, crate::sim::End::Broken(_)))
        }),
        ("skimmer caught", |e| matches!(e, Event::SkimFound(..))),
    ];
    let _ = writeln!(
        out,
        "\nE0  What happens, a century of the usual company, by its fifths."
    );
    for (name, is) in kinds {
        let mut fifths = [0.0_f32; 5];
        for (year, _) in games.iter().flatten().filter(|(_, e)| is(e)) {
            let k = usize::from(*year) * 5 / usize::from(plan.rules.last_year());
            if let Some(n) = fifths.get_mut(k) {
                *n += 1.0 / games.len().max(1) as f32;
            }
        }
        let _ = write!(out, "  {name:20}");
        for n in fifths {
            let _ = write!(out, "{n:8.1}");
        }
        let _ = writeln!(out, "{:10.1}", fifths.iter().sum::<f32>());
    }
}

/// One century told year by year, for reading.
pub fn story(seed: u64, rules: &Rules) -> String {
    let company = company(seed);
    let mut out = String::new();
    let w = play(World::new(seed, rules.clone()), &company, |w| {
        if w.year.is_multiple_of(5) {
            let _ = write!(out, "      {}: ", w.year_bc());
            for (seat, p) in w.palaces.iter() {
                let mark = if p.standing() { "" } else { "+" };
                let _ = write!(
                    out,
                    "{}{mark} {:.0}p {:.0}g {:.1}b  ",
                    seat.name(),
                    p.people(),
                    p.store[crate::sim::Good::Grain],
                    p.bronze
                );
            }
            let _ = writeln!(out);
        }
    });
    for (seat, bot) in company.iter() {
        let s = w.score(seat);
        let _ = writeln!(
            out,
            "{:12} {:9} lived {:3.0} remembered {:3.0} legacy {:3.0}",
            seat.name(),
            bot.name(),
            s.lived,
            s.remembered,
            s.legacy()
        );
    }
    for (year, e) in w.log.iter().filter(|(_, e)| {
        !matches!(
            e,
            Event::Offered(..) | Event::Sealed(..) | Event::Fired(..) | Event::Missed(..)
        )
    }) {
        let _ = writeln!(
            out,
            "{} {}",
            crate::words::bc(*year),
            crate::words::event(e, Seat::Ugarit)
        );
    }
    out
}
