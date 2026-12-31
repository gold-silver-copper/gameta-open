//! Measured, not claimed: many campaigns without a window, and what they say
//! about whether this is a game. See the README for how to read it.

use crate::bots::{Idea, STYLES, Style, Table, ideas, worth};
use crate::ground;
use crate::sim::{BREAD, GREAT, NAMES, Order, POWERS, Phase, Rules, Sim, get};
use seed::Rng;
use std::sync::Arc;
use std::time::Instant;
use work::{Budget, par_map};

#[derive(Clone, Debug)]
pub struct Ask {
    pub rules: Rules,
    pub from: u64,
    pub seeds: u64,
    pub only: Option<String>,
    /// Of E3's cases, the first so many.
    pub cases: usize,
}

/// One finished campaign, cut down to what is counted.
#[derive(Clone, Debug)]
struct Run {
    styles: [Style; GREAT],
    winner: usize,
    standing: [f32; GREAT],
    /// Standings every 20 days.
    course: Vec<[f32; GREAT]>,
    days: u32,
    /// Cells that changed hands, offensives that began and that arrived.
    moved: f32,
    begun: usize,
    arrived: usize,
    fell: usize,
    peaces: usize,
}

fn standings(sim: &Sim) -> [f32; GREAT] {
    std::array::from_fn(|p| sim.standing(p as u8))
}

fn campaign(rules: &Arc<Rules>, seed: u64, styles: [Style; GREAT]) -> Result<Run, String> {
    let mut table = Table::new(Sim::new(ground::land()?, rules.clone(), seed), styles.map(Some));
    let mut course = Vec::new();
    let mut moved = 0.0;
    while table.sim.over.is_none() {
        let before = table.sim.owner.clone();
        table.day();
        moved += before.0.iter().zip(&table.sim.owner.0).filter(|(a, b)| a != b).count() as f32;
        if table.sim.day.is_multiple_of(20) {
            course.push(standings(&table.sim));
        }
    }
    let sim = table.sim;
    use crate::sim::Kind;
    let count = |k: Kind| sim.news.iter().filter(|n| n.kind == k).count();
    Ok(Run {
        styles,
        winner: usize::from(Table::winner(&sim)),
        standing: standings(&sim),
        course,
        days: sim.day,
        moved,
        begun: count(Kind::Launch),
        arrived: sim.news.iter().filter(|n| n.kind == Kind::Spent && n.text.ends_with("arrived")).count(),
        fell: count(Kind::Fallen),
        peaces: count(Kind::Peace),
    })
}

/// The same, with the one Planner's arrows gathering nobody.
fn blunted(rules: &Rules, jobs: &[(u64, [Style; GREAT])]) -> Vec<Run> {
    par_map(jobs, &Budget::process(), |(seed, styles)| {
        let seat = styles.iter().position(|s| *s == Style::Planner).unwrap_or(0);
        campaign(&Arc::new(Rules { blunt: seat as f32 + 1.0, ..rules.clone() }), *seed, *styles)
    })
    .into_iter()
    .flatten()
    .flatten()
    .collect()
}

fn all(rules: &Rules, jobs: &[(u64, [Style; GREAT])]) -> Vec<Run> {
    let rules = Arc::new(rules.clone());
    par_map(jobs, &Budget::process(), |(seed, styles)| campaign(&rules, *seed, *styles)).into_iter().flatten().flatten().collect()
}

/// A share and its 95 % interval (Wilson), as percent.
fn share(hits: usize, n: usize) -> String {
    let (h, n) = (hits as f64, (n as f64).max(1.0));
    let (p, z) = (h / n, 1.96);
    let mid = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / (1.0 + z * z / n);
    format!("{:3.0}% [{:.0}-{:.0}]", 100.0 * p, 100.0 * (mid - half), 100.0 * (mid + half))
}

fn mean(of: impl Iterator<Item = f32>) -> (f32, f32) {
    let v: Vec<f32> = of.collect();
    let n = (v.len() as f32).max(1.0);
    let m = v.iter().sum::<f32>() / n;
    let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / (n - 1.0).max(1.0);
    (m, (var / n).sqrt() * 1.96)
}

pub fn run(ask: &Ask) -> Result<(), String> {
    let land = ground::land()?;
    println!("FRONT evidence: seeds {}..{}, {} cells of land, {} cities", ask.from, ask.from + ask.seeds, land.len(), land.cities.len());
    let on = |name: &str| ask.only.as_deref().is_none_or(|o| o.split(',').any(|x| x == name));
    if on("speed") {
        speed(ask)?;
    }
    if on("e1") {
        e1(ask);
    }
    if on("e2") || on("e4") {
        e2(ask);
    }
    if on("e3") {
        e3(ask);
    }
    if on("e6") {
        e6(ask)?;
    }
    Ok(())
}

fn speed(ask: &Ask) -> Result<(), String> {
    let mut table = Table::new(
        Sim::new(ground::land()?, Arc::new(ask.rules.clone()), ask.from),
        [Some(Style::Hammer), Some(Style::Spear), Some(Style::Jackal), Some(Style::Wall)],
    );
    let begun = Instant::now();
    for _ in 0..300 {
        table.day();
    }
    let whole = begun.elapsed();
    let begun = Instant::now();
    for _ in 0..100 {
        std::hint::black_box(table.sim.clone());
    }
    println!("\nspeed: {:.2} ms a day with four bots, {:.3} ms to copy the war", whole.as_secs_f64() * 1e3 / 300.0, begun.elapsed().as_secs_f64() * 10.0);
    Ok(())
}

/// Every seat in turn for the one watched, the same three others against all.
fn seats(seeds: std::ops::Range<u64>, who: Style) -> Vec<(u64, [Style; GREAT])> {
    let mut jobs = Vec::new();
    for s in seeds {
        for seat in 0..GREAT {
            let mut others = [Style::Hammer, Style::Spear, Style::Jackal].into_iter().cycle().skip(s as usize % 3);
            jobs.push((s, std::array::from_fn(|p| if p == seat { who } else { others.next().unwrap_or(Style::Hammer) })));
        }
    }
    jobs
}

fn watched(run: &Run, who: Style) -> usize {
    run.styles.iter().position(|s| *s == who).unwrap_or(0)
}

fn e1(ask: &Ask) {
    println!("\nE1 skill: one seat plays as named, the other three are Hammer, Spear, Jackal (chance: 25%)");
    println!("  {:<9} {:>16} {:>20}", "seat", "wins", "standing at the end");
    let many = (ask.seeds / 2).max(2);
    for who in [Style::Planner, Style::Wall, Style::Random, Style::Nothing] {
        let runs = all(&ask.rules, &seats(ask.from..ask.from + many, who));
        let wins = runs.iter().filter(|r| r.winner == watched(r, who)).count();
        let (m, ci) = mean(runs.iter().map(|r| get(&r.standing, watched(r, who))));
        println!("  {:<9} {:>16} {:>13.1} ±{:.1}  (n={})", who.name(), share(wins, runs.len()), m, ci, runs.len());
    }
}

fn e2(ask: &Ask) {
    println!("\nE2 two seats each, every seating; share of campaigns won by the row's side (chance: 50%)");
    let mut jobs = Vec::new();
    for (a, x) in STYLES.iter().enumerate() {
        for y in STYLES.iter().skip(a + 1) {
            for s in ask.from..ask.from + ask.seeds {
                // Six ways to seat two and two, a different one each seed.
                for k in [s % 6, (s + 3) % 6] {
                    let mask = get(&[0b0011u8, 0b0101, 0b1001, 0b1100, 0b1010, 0b0110], k as usize);
                    jobs.push((s, std::array::from_fn(|p| if mask & (1 << p) != 0 { *x } else { *y })));
                }
            }
        }
    }
    let runs = all(&ask.rules, &jobs);
    print!("  {:<9}", "");
    for y in STYLES {
        print!("{:>16}", y.name());
    }
    println!("{:>10}", "worst");
    let mut best_floor: f64 = 0.0;
    for x in STYLES {
        print!("  {:<9}", x.name());
        let mut floor = f64::MAX;
        for y in STYLES {
            if x == y {
                print!("{:>16}", "-");
                continue;
            }
            let of: Vec<&Run> = runs.iter().filter(|r| r.styles.contains(&x) && r.styles.contains(&y)).collect();
            let wins = of.iter().filter(|r| r.styles.get(r.winner) == Some(&x)).count();
            floor = floor.min(wins as f64 / of.len().max(1) as f64);
            print!("{:>16}", share(wins, of.len()));
        }
        best_floor = best_floor.max(floor);
        println!("{:>9.0}%", floor * 100.0);
    }
    println!("  no plan may beat all others above 65%: the best plan's worst match is {:.0}%", best_floor * 100.0);
    for p in 0..GREAT {
        let wins = runs.iter().filter(|r| r.winner == p).count();
        let (m, ci) = mean(runs.iter().map(|r| get(&r.standing, p)));
        println!("  seat {:<20} wins {:>14}  standing {m:.0} ±{ci:.0}", get(&NAMES, p), share(wins, runs.len()));
    }
    let n = runs.len().max(1) as f32;
    println!(
        "  a campaign: {:.0} days, {:.0} cells change hands, {:.1} offensives ({:.0}% arrive), {:.1} treaties, {:.2} powers fall",
        runs.iter().map(|r| r.days as f32).sum::<f32>() / n,
        runs.iter().map(|r| r.moved).sum::<f32>() / n,
        runs.iter().map(|r| r.begun as f32).sum::<f32>() / n,
        100.0 * runs.iter().map(|r| r.arrived as f32).sum::<f32>() / runs.iter().map(|r| r.begun as f32).sum::<f32>().max(1.0),
        runs.iter().map(|r| r.peaces as f32).sum::<f32>() / n,
        runs.iter().map(|r| r.fell as f32).sum::<f32>() / n,
    );
    println!("\nE4 how often the leader so far is the winner (chance: 25%), over the {} campaigns above", runs.len());
    for (name, at) in [("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("90%", 0.9)] {
        let mut hits = 0;
        let mut lead = Vec::new();
        for r in &runs {
            let k = ((r.course.len() as f32 * at) as usize).min(r.course.len().saturating_sub(1));
            let row = r.course.get(k).copied().unwrap_or_default();
            let mut order: Vec<(usize, f32)> = row.into_iter().enumerate().collect();
            order.sort_by(|a, b| b.1.total_cmp(&a.1));
            hits += usize::from(order.first().is_some_and(|f| f.0 == r.winner));
            if let [a, b, ..] = order.as_slice() {
                lead.push(a.1 - b.1);
            }
        }
        println!("  at {name}: {}   lead over the second {:.1}", share(hits, runs.len()), mean(lead.into_iter()).0);
    }
}

fn e3(ask: &Ask) {
    println!("\nE3 what each mechanic is for: the Planner's seat against Hammer, Spear, Jackal, and the shape of the war");
    println!("  {:<34} {:>14} {:>10} {:>9} {:>9} {:>9} {:>7}", "rule changed", "planner wins", "standing", "cells", "attacks", "arrive", "falls");
    let many = (ask.seeds / 2).max(2);
    let cases: [(&str, &[&str]); 8] = [
        ("none", &[]),
        ("only its own arrows gather nobody", &[]),
        ("no one's arrows gather anybody", &["gather=1"]),
        ("the staff sees no threats", &["answer=0"]),
        ("intelligence is perfect", &["fog=0"]),
        ("supply passes anywhere", &["road_cap=200", "hill_cap=200", "rail_cap=200"]),
        ("nobody fears the leader", &["fear=99"]),
        ("trains are slow to load", &["trains=0.004"]),
    ];
    for (name, changes) in cases.into_iter().take(ask.cases) {
        let mut rules = ask.rules.clone();
        for c in changes {
            match rules.with(c) {
                Ok(r) => rules = r,
                Err(e) => println!("  {name}: {e}"),
            }
        }
        let jobs = seats(ask.from..ask.from + many, Style::Planner);
        let runs = if name.starts_with("only") { blunted(&rules, &jobs) } else { all(&rules, &jobs) };
        let n = runs.len().max(1) as f32;
        let wins = runs.iter().filter(|r| r.winner == watched(r, Style::Planner)).count();
        let (m, ci) = mean(runs.iter().map(|r| get(&r.standing, watched(r, Style::Planner))));
        let begun = runs.iter().map(|r| r.begun as f32).sum::<f32>();
        println!(
            "  {name:<34} {:>14} {:>5.0} ±{:<3.0} {:>9.0} {:>9.1} {:>8.0}% {:>7.2}",
            share(wins, runs.len()),
            m,
            ci,
            runs.iter().map(|r| r.moved).sum::<f32>() / n,
            begun / n,
            100.0 * runs.iter().map(|r| r.arrived as f32).sum::<f32>() / begun.max(1.0),
            runs.iter().map(|r| r.fell as f32).sum::<f32>() / n
        );
    }
}

/// One thing a power could do at a decision point.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    Sit,
    Wide,
    Deep,
    Quick,
    Bread,
    Sue,
    /// Planted: a division a day from nowhere.
    Gift,
    /// Planted: an order that changes nothing.
    Idle,
}

const REAL: [Choice; 6] = [Choice::Sit, Choice::Wide, Choice::Deep, Choice::Quick, Choice::Bread, Choice::Sue];

fn orders(sim: &Sim, p: u8, what: Choice) -> Option<Vec<Order>> {
    let pick = |all: Vec<Idea>, score: &dyn Fn(&Idea) -> f32| {
        all.into_iter().filter(|i| i.manned > 0.3).max_by(|a, b| score(a).total_cmp(&score(b))).map(|i| vec![i.order()])
    };
    match what {
        Choice::Sit | Choice::Gift => Some(Vec::new()),
        Choice::Idle => sim.power(p).map(|w| vec![Order::Dials(w.dials)]),
        Choice::Wide => pick(ideas(sim, p, 5, 10.0, false), &|i| i.points * i.odds.min(2.5) / (5.0 + i.depth)),
        Choice::Deep => pick(ideas(sim, p, 2, 16.0, false), &|i| i.depth * i.odds.min(4.0) * (1.1 - i.rough)),
        Choice::Quick => pick(ideas(sim, p, 3, 8.0, false), &|i| i.odds / (2.0 + i.depth)),
        Choice::Bread => {
            let mut dials = [0.1; 5];
            if let Some(d) = dials.get_mut(BREAD) {
                *d = 0.6;
            }
            Some(vec![Order::Dials(dials)])
        }
        Choice::Sue => sim.enemies(p).next().map(|to| vec![Order::Propose { to, border: Vec::new() }]),
    }
}

/// By point, then by choice: its mean outcome and every run's; `None` where the
/// choice was not open.
type Found = Vec<Vec<Option<(f32, Vec<f32>)>>>;

/// Mean outcome of each choice over the same streams of luck, by point.
fn probe(points: &[(Table, u8)], choices: &[Choice], streams: u64) -> Found {
    let jobs: Vec<(usize, usize, u64)> = (0..points.len())
        .flat_map(|a| (0..choices.len()).flat_map(move |b| (0..streams).map(move |s| (a, b, s))))
        .collect();
    let made = par_map(&jobs, &Budget::process(), |(a, b, s)| {
        let (table, p) = points.get(*a)?;
        let what = *choices.get(*b)?;
        let orders = orders(&table.sim, *p, what)?;
        let mut table = table.clone();
        table.sim.luck = seed::mix(table.sim.seed, 900 + s);
        // The power watched does this one thing and otherwise holds, so that
        // the choice and not its sequel is measured.
        if let Some(b) = table.bots.get_mut(usize::from(*p)) {
            *b = None;
        }
        for o in &orders {
            table.sim.order(*p, o).ok()?;
        }
        for _ in 0..120 {
            if what == Choice::Gift {
                let home = usize::from(get(&table.sim.land.capitals, *p));
                table.sim.mass.add(home, 1.0);
            }
            table.day();
        }
        Some(worth(&table.sim, *p))
    });
    let mut out: Found = vec![vec![None; choices.len()]; points.len()];
    for ((a, b, _), got) in jobs.iter().zip(made) {
        let Some(slot) = out.get_mut(*a).and_then(|r| r.get_mut(*b)) else { continue };
        if let Ok(Some(v)) = got {
            slot.get_or_insert_with(|| (0.0, Vec::new())).1.push(v);
        }
    }
    for cell in out.iter_mut().flatten().flatten() {
        cell.0 = cell.1.iter().sum::<f32>() / cell.1.len().max(1) as f32;
    }
    out
}

/// Prints what a probe found; gives back whether one choice rules and which
/// choices do nothing at all.
fn report(name: &str, choices: &[Choice], found: &Found) -> (Option<Choice>, Vec<Choice>) {
    let mut best = vec![0usize; choices.len()];
    let mut open = vec![0usize; choices.len()];
    let mut same = vec![0usize; choices.len()];
    let (mut worth, mut noise, mut clear) = (Vec::new(), Vec::new(), 0usize);
    for row in found {
        let mut have: Vec<(usize, f32, &Vec<f32>)> = row.iter().enumerate().filter_map(|(k, c)| c.as_ref().map(|c| (k, c.0, &c.1))).collect();
        for (k, _, _) in &have {
            if let Some(o) = open.get_mut(*k) {
                *o += 1;
            }
        }
        let sit = row.first().and_then(|c| c.as_ref()).map(|c| c.1.clone()).unwrap_or_default();
        for (k, _, runs) in have.iter().filter(|h| h.0 != 0) {
            if runs.iter().zip(&sit).all(|(a, b)| (a - b).abs() < 1e-3)
                && let Some(s) = same.get_mut(*k)
            {
                *s += 1;
            }
        }
        have.sort_by(|a, b| b.1.total_cmp(&a.1));
        if let [a, b, ..] = have.as_slice() {
            if let Some(n) = best.get_mut(a.0) {
                *n += 1;
            }
            let middle = have.get(have.len() / 2).map_or(0.0, |m| m.1);
            worth.push(a.1 - middle);
            // Is the best better than the next beyond luck, stream by stream?
            let (d, ci) = mean(a.2.iter().zip(b.2).map(|(x, y)| x - y));
            noise.push(ci);
            clear += usize::from(d > ci);
        }
    }
    let n = found.len().max(1);
    println!("  {name}: {} decision points, 120 days each", found.len());
    for (k, c) in choices.iter().enumerate() {
        let open = get(&open, k).max(1);
        println!("    {:<6} best {}   does nothing at {:.0}%", format!("{c:?}"), share(get(&best, k), open), 100.0 * get(&same, k) as f32 / open as f32);
    }
    println!(
        "    choosing the best rather than the middling one is worth {:.1} points; it beats the next beyond luck at {:.0}% of points",
        mean(worth.into_iter()).0,
        100.0 * clear as f32 / n as f32
    );
    let ruler = choices.iter().enumerate().filter(|(k, _)| get(&best, *k) as f32 / get(&open, *k).max(1) as f32 > 0.6).map(|(_, c)| *c).next();
    let idle = choices.iter().enumerate().filter(|(k, _)| *k != 0 && get(&same, *k) as f32 >= 0.95 * get(&open, *k).max(1) as f32).map(|(_, c)| *c).collect();
    println!("    verdict: one choice rules: {ruler:?}; choices that do nothing: {idle:?}");
    (ruler, idle)
}

fn e6(ask: &Ask) -> Result<(), String> {
    println!("\nE6 each choice forced at the same moment on the same luck; the power then only holds");
    let rules = Arc::new(ask.rules.clone());
    let land = ground::land()?;
    let seeds: Vec<u64> = (ask.from..ask.from + ask.seeds.max(4)).collect();
    let points: Vec<(Table, u8)> = par_map(&seeds, &Budget::process(), |s| {
        let mut rng = Rng::stream(*s, 0xe6, 0);
        let mut styles = [Style::Hammer, Style::Spear, Style::Jackal, Style::Planner];
        rng.shuffle(&mut styles);
        let mut table = Table::new(Sim::new(land.clone(), rules.clone(), *s), styles.map(Some));
        let until = 40 + rng.below(560) as u32;
        let p = rng.below(GREAT) as u8;
        while table.sim.over.is_none() && (table.sim.day < until || table.sim.enemies(p).next().is_none()) {
            table.day();
        }
        // The point is a free hand: what it had under way is called off.
        table.sim.ops.retain(|o| o.power != p || matches!(o.phase, Phase::Done { .. }));
        let open = table.sim.over.is_none() && !table.sim.fallen(p) && f32::from(table.sim.day as u16) < table.sim.rules.days - 130.0;
        open.then_some((table, p))
    })
    .into_iter()
    .flatten()
    .flatten()
    .collect();
    let few: Vec<(Table, u8)> = points.iter().take(16).cloned().collect();
    let mut planted = REAL.to_vec();
    planted.extend([Choice::Gift, Choice::Idle]);
    let (ruler, idle) = report("planted faults", &planted, &probe(&few, &planted, 3));
    let caught = ruler == Some(Choice::Gift) && idle.contains(&Choice::Idle);
    println!("    the probe {} the free gift and the empty order", if caught { "caught both" } else { "MISSED" });
    report("the game", &REAL, &probe(&points, &REAL, 5));
    Ok(())
}

/// One campaign told as a list of its news, with a map in letters.
pub fn story(rules: &Rules, seed: u64, styles: [Style; GREAT], every: u32) -> Result<(), String> {
    let mut table = Table::new(Sim::new(ground::land()?, Arc::new(rules.clone()), seed), styles.map(Some));
    letters(&table.sim);
    let mut told = 0;
    while table.sim.over.is_none() {
        table.day();
        for n in table.sim.news.iter().skip(told) {
            println!("{:>4} {}", n.day, n.text);
        }
        told = table.sim.news.len();
        if table.sim.day.is_multiple_of(every) {
            let s = &table.sim;
            for p in 0..POWERS as u8 {
                if let Some(w) = s.power(p).filter(|w| !w.fallen) {
                    println!(
                        "     {:<20} held {:>4.0} standing {:>4.0} army {:>4.0} tanks {:>3.0} tired {:>3.0} shells {:>4.0} fuel {:>3.0} lost {:>4.0} fear {:.2} ops {} trains {:.0}",
                        get(&NAMES, p),
                        s.held(p),
                        s.standing(p),
                        s.army(p),
                        s.tanks(p),
                        w.tired,
                        w.shells,
                        w.fuel,
                        w.lost,
                        s.fear(p),
                        s.running(p),
                        s.trains.iter().filter(|t| t.power == p).map(|t| t.mass).sum::<f32>()
                    );
                }
            }
            letters(s);
        }
    }
    println!("{:?}", table.sim.over);
    Ok(())
}

/// The map in letters: who holds what, and a digit where the front is.
fn letters(sim: &Sim) {
    use crate::sim::land::{H, W};
    for y in (0..H).step_by(2) {
        let mut row = String::new();
        for x in 0..W {
            let i = sim.land.grid.get(y * W + x).map_or(usize::MAX, |i| usize::from(*i));
            row.push(if i >= sim.land.len() {
                ' '
            } else if sim.front.at(i) == 0 {
                char::from_digit(sim.mass.at(i).round().min(9.0) as u32, 10).unwrap_or('9')
            } else {
                get(&['a', 'h', 'd', 'e', 'i', 'b', 'n', 't'], sim.owner.at(i))
            });
        }
        println!("{}", row.trim_end());
    }
}

