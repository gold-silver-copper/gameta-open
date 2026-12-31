//! What is measured about the game, headless: E1 to E4 and E6 of the brief.
//! Tuned on seeds below 1000; the printed report plays seeds from 1000 up.

use super::atlas::{By, Power, atlas};
use super::bots::Style;
use super::desk::Desk;
use super::game::Game;
use super::orders::{Channel, Order, Page};
use super::rules::{DAY, Fault, Resolve, Rules, SEASON, SEASONS};
use super::world::Reveal;
use seed::Rng;
use std::fmt::Write as _;
use work::{Budget, par_map};

fn play(seed: u64, styles: By<Style>, rules: Rules) -> Reveal {
    let mut g = Game::with(seed, By::from_fn(|p| Some(styles[p])), rules, false);
    g.finish();
    g.world.autopsy()
}

fn many<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    par_map(items, &Budget::process(), f)
        .into_iter()
        .filter_map(Result::ok)
        .collect()
}

/// A share with its 95 percent interval (Wilson).
fn share(won: usize, of: usize) -> (f64, f64, f64) {
    if of == 0 {
        return (0.0, 0.0, 1.0);
    }
    let (n, p, z) = (of as f64, won as f64 / of as f64, 1.96);
    let mid = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / (1.0 + z * z / n);
    (p, mid - half, mid + half)
}

/// Two seats each, every split of the four powers in turn.
fn seats(i: usize, a: Style, b: Style) -> By<Style> {
    let mine = [[0, 1], [2, 3], [0, 2], [1, 3], [0, 3], [1, 2]]
        .get(i % 6)
        .copied()
        .unwrap_or([0, 1]);
    By::from_fn(|p| if mine.contains(&(p as usize)) { a } else { b })
}

/// Wins of `a` against `b` over `games` campaigns.
fn duel(first: u64, games: usize, a: Style, b: Style, rules: Rules) -> (usize, usize) {
    let index: Vec<usize> = (0..games).collect();
    let won = many(&index, |i| {
        // Each seed is played from both sides.
        let s = seats(*i, a, b);
        s[play(first + *i as u64 / 2, s, rules).winner()] == a
    });
    (won.iter().filter(|w| **w).count(), won.len())
}

/// Four different planners in a seeded order of seats.
fn mixed(seed: u64) -> By<Style> {
    let mut v = Style::PLANNERS.to_vec();
    Rng::stream(seed, 0x5EA7, 0).shuffle(&mut v);
    By::from_fn(|p| v.get(p as usize).copied().unwrap_or(Style::Mahan))
}

/// One decision tried every way: what each option brought, in tenths.
struct Probe {
    values: Vec<i32>,
}

struct Reading {
    points: usize,
    /// How often each option was (one of) the best.
    best: Vec<usize>,
    /// Points where the choice changed nothing.
    flat: usize,
    /// Best minus worst, and best minus the best fixed habit, on average.
    worth: f64,
    context: f64,
    /// The most alike pair of options: share of points with equal results.
    twins: f64,
}

fn read(probes: &[Probe]) -> Reading {
    let options = probes.iter().map(|p| p.values.len()).max().unwrap_or(0);
    let mut r = Reading {
        points: probes.len(),
        best: vec![0; options],
        flat: 0,
        worth: 0.0,
        context: 0.0,
        twins: 0.0,
    };
    let mut habit = vec![0.0; options];
    let mut top = 0.0;
    for p in probes {
        let (hi, lo) = (
            p.values.iter().max().copied().unwrap_or(0),
            p.values.iter().min().copied().unwrap_or(0),
        );
        if hi == lo {
            r.flat += 1;
        }
        r.worth += f64::from(hi - lo) / 10.0;
        top += f64::from(hi) / 10.0;
        for ((v, b), h) in p.values.iter().zip(&mut r.best).zip(&mut habit) {
            if *v == hi && hi != lo {
                *b += 1;
            }
            *h += f64::from(*v) / 10.0;
        }
    }
    let n = probes.len().max(1) as f64;
    r.worth /= n;
    r.context = (top - habit.iter().copied().fold(f64::MIN, f64::max)) / n;
    for a in 0..options {
        for b in 0..a {
            let same = probes
                .iter()
                .filter(|p| p.values.get(a) == p.values.get(b))
                .count();
            r.twins = r.twins.max(same as f64 / n);
        }
    }
    r
}

fn ships(g: &Game, p: Power) -> i32 {
    g.world.desk(p).fleets.iter().map(|f| f.strength).sum()
}

/// Play on until the season ends and say what `p` gained, in tenths.
fn aftermath(mut g: Game, p: Power, luck: u64, before: i32) -> i32 {
    g.world.reseed(luck);
    let season = g.world.season();
    while g.world.season() == season && !g.world.over() {
        g.tick();
    }
    let r = g.world.autopsy();
    let mean: i32 = p.rivals().map(|q| r.standing[q]).sum::<i32>() * 10 / 3;
    r.standing[p] * 10 - mean / 2 + 10 * (ships(&g, p) - before)
}

const LUCKS: u64 = 4;

/// The last word to a commander, given all four ways at the same moment.
fn words(seed: u64, rules: Rules) -> Vec<Probe> {
    let styles = mixed(seed);
    let mut g = Game::with(seed, By::from_fn(|p| Some(styles[p])), rules, false);
    let me = Power::ALL
        .get(seed as usize % 4)
        .copied()
        .unwrap_or(Power::Britain);
    let mut done: Vec<(u32, u8)> = Vec::new();
    let mut out = Vec::new();
    while !g.world.over() {
        g.tick();
        let desk = g.world.desk(me);
        let due = desk.open_cases().find_map(|c| {
            let there: Vec<_> = desk
                .fleets
                .iter()
                .filter(|f| f.bound() == Desk::case_place(c) && f.strength > 0)
                .map(|f| f.fleet)
                .collect();
            let slack = there.iter().map(|f| desk.slack(*f, c.deadline)).min()?;
            ((1..6).contains(&slack) && !done.contains(&(desk.season, c.quarrel)))
                .then_some((c.quarrel, there))
        });
        let Some((quarrel, there)) = due else {
            continue;
        };
        let season = g.world.season();
        done.push((season, quarrel));
        let before = ships(&g, me);
        let values = Resolve::ALL
            .iter()
            .map(|resolve| {
                let mut fork = g.clone();
                for f in &there {
                    let page = fork
                        .world
                        .desk(me)
                        .own(*f)
                        .map_or(Page::default(), |o| o.last_page());
                    fork.world.order(
                        me,
                        Order::Instruct {
                            fleet: *f,
                            page: Page {
                                resolve: *resolve,
                                ..page
                            },
                            channel: Channel::Fastest,
                        },
                    );
                    if let Some(b) = &mut fork.bots[me] {
                        b.last.push((season, quarrel, *f));
                    }
                }
                (0..LUCKS)
                    .map(|k| aftermath(fork.clone(), me, k + 1, before))
                    .sum::<i32>()
                    / LUCKS as i32
            })
            .collect();
        out.push(Probe { values });
    }
    out
}

/// Where a free squadron goes: each open quarrel, or nowhere.
fn errands(seed: u64) -> Vec<Probe> {
    let styles = mixed(seed);
    let rules = Rules::default();
    let mut g = Game::with(seed, By::from_fn(|p| Some(styles[p])), rules, false);
    let me = Power::ALL
        .get(seed as usize % 4)
        .copied()
        .unwrap_or(Power::Britain);
    let mut out = Vec::new();
    let mut rng = Rng::stream(seed, 0xE44A, 0);
    let mut next = 0;
    while !g.world.over() {
        g.tick();
        if g.world.now() < next {
            continue;
        }
        let desk = g.world.desk(me);
        let places: Vec<_> = desk.open_cases().map(Desk::case_place).collect();
        let free: Vec<_> = desk
            .fleets
            .iter()
            .filter(|f| f.strength > 0 && f.pending.is_none() && !places.contains(&f.bound()))
            .map(|f| f.fleet)
            .collect();
        if places.len() < 2 {
            continue;
        }
        let Some(f) = rng.pick(&free).copied() else {
            continue;
        };
        next = g.world.now() + 20 * DAY;
        let before = ships(&g, me);
        let mut values: Vec<i32> = places
            .iter()
            .map(Some)
            .chain([None])
            .map(|to| {
                let mut fork = g.clone();
                if let Some(to) = to {
                    fork.world.order(
                        me,
                        Order::Sail {
                            fleet: f,
                            to: *to,
                            quiet: false,
                            page: Page::default(),
                            channel: Channel::Fastest,
                        },
                    );
                }
                (0..LUCKS)
                    .map(|k| aftermath(fork.clone(), me, k + 1, before))
                    .sum::<i32>()
                    / LUCKS as i32
            })
            .collect();
        // "Stay" comes first, so that columns mean the same in every probe.
        values.rotate_right(1);
        values.truncate(3);
        out.push(Probe { values });
    }
    out
}

fn pages(title: &str, names: &[&str], r: &Reading, out: &mut String) {
    let _ = writeln!(
        out,
        "{title}: {} points, {} where nothing changed; best minus worst {:.1} standing, best minus best habit {:.1}, most alike pair equal in {:.0}%",
        r.points,
        r.flat,
        r.worth,
        r.context,
        100.0 * r.twins
    );
    let live = (r.points - r.flat).max(1);
    for (name, b) in names.iter().zip(&r.best) {
        let _ = writeln!(
            out,
            "    {name:<14} among the best in {:>3.0}%",
            100.0 * *b as f64 / live as f64
        );
    }
}

fn dominated(r: &Reading) -> bool {
    let live = (r.points - r.flat).max(1) as f64;
    r.best.iter().any(|b| *b as f64 / live > 0.85)
}

/// TUNING: only the matrix and the mixed tables.
pub fn quick(first: u64, games: usize) -> String {
    let mut out = String::new();
    matrix("E2", first, games, Rules::default(), &mut out);
    differences(first, games * 4, &mut out);
    prophets(first, games * 6, &mut out);
    let seeds: Vec<u64> = (0..games as u64 / 2).map(|i| first + i).collect();
    let v: Vec<Probe> = many(&seeds, |s| words(*s, Rules::default()))
        .into_iter()
        .flatten()
        .collect();
    pages(
        "words",
        &["Stand", "Seen", "Told", "Give way"],
        &read(&v),
        &mut out,
    );
    out
}

/// The whole report. `games` is the number for each pair of styles.
pub fn report(first: u64, games: usize) -> String {
    let mut out = String::new();
    let rules = Rules::default();
    let games = games.next_multiple_of(12);
    let _ = writeln!(
        out,
        "LAG evidence: seeds from {first}, {games} campaigns a pair, two seats a side\n"
    );

    let _ = writeln!(
        out,
        "E1 skill: share of campaigns won, two seats against two"
    );
    for (a, b) in [
        (Style::Mahan, Style::Random),
        (Style::Wire, Style::Random),
        (Style::Fox, Style::Random),
        (Style::Nelson, Style::Random),
        (Style::Sceptic, Style::Random),
        (Style::Raider, Style::Random),
        (Style::Mahan, Style::Idle),
        (Style::Sceptic, Style::Idle),
        (Style::Random, Style::Idle),
    ] {
        let (w, n) = duel(first, games, a, b, rules);
        let (p, lo, hi) = share(w, n);
        let _ = writeln!(
            out,
            "    {:<8} beats {:<7} {:>4.0}%  [{:.0}, {:.0}]",
            a.name(),
            b.name(),
            100.0 * p,
            100.0 * lo,
            100.0 * hi
        );
    }

    for (title, rules) in [
        ("E2 win matrix: row beats column, percent", rules),
        (
            "E3a the same with instant news",
            Rules {
                instant: true,
                ..rules
            },
        ),
        (
            "E3b the same with independent papers",
            Rules {
                independent: true,
                ..rules
            },
        ),
    ] {
        matrix(title, first, games, rules, &mut out);
    }

    differences(first, games * 4, &mut out);
    prophets(first, games * 6, &mut out);

    let seeds: Vec<u64> = (0..(games as u64 / 2).max(12)).map(|i| first + i).collect();
    let _ = writeln!(
        out,
        "\nE6 decisions: every option from the same moment, {LUCKS} futures each"
    );
    let names = ["Stand", "Unless seen", "Unless told", "Give way"];
    let gather = |fault: Fault| {
        let rules = Rules { fault, ..rules };
        let v: Vec<Probe> = many(&seeds, |s| words(*s, rules))
            .into_iter()
            .flatten()
            .collect();
        read(&v)
    };
    let gift = gather(Fault::Gift);
    pages(
        "  planted fault, a free best option",
        &names,
        &gift,
        &mut out,
    );
    let _ = writeln!(out, "    caught: {}", dominated(&gift));
    let dead = gather(Fault::Dead);
    pages(
        "  planted fault, an option that does nothing new",
        &names,
        &dead,
        &mut out,
    );
    let _ = writeln!(out, "    caught: {}", dead.twins > 0.995);
    let real = gather(Fault::None);
    pages("  the last word to a commander", &names, &real, &mut out);
    let _ = writeln!(
        out,
        "    dominated: {}   dead option: {}",
        dominated(&real),
        real.twins > 0.995
    );
    let v: Vec<Probe> = many(&seeds, |s| errands(*s))
        .into_iter()
        .flatten()
        .collect();
    let e = read(&v);
    pages(
        "  where a free squadron goes",
        &["Stay", "First quarrel", "Second quarrel"],
        &e,
        &mut out,
    );
    let _ = writeln!(out, "    dominated: {}", dominated(&e));
    out
}

fn matrix(title: &str, first: u64, games: usize, rules: Rules, out: &mut String) {
    let _ = writeln!(out, "\n{title}");
    let _ = write!(out, "    {:<9}", "");
    for b in Style::PLANNERS {
        let _ = write!(out, "{:>9}", b.name());
    }
    let _ = writeln!(out, "{:>9}", "worst");
    let mut wins = Vec::new();
    for (i, a) in Style::PLANNERS.iter().enumerate() {
        for b in Style::PLANNERS.iter().skip(i + 1) {
            let (w, n) = duel(first, games, *a, *b, rules);
            wins.push((*a, *b, share(w, n).0));
        }
    }
    for a in Style::PLANNERS {
        let _ = write!(out, "    {:<9}", a.name());
        let mut worst: f64 = 1.0;
        for b in Style::PLANNERS {
            let p = wins.iter().find_map(|(x, y, p)| {
                if (*x, *y) == (a, b) {
                    Some(*p)
                } else if (*x, *y) == (b, a) {
                    Some(1.0 - p)
                } else {
                    None
                }
            });
            if let Some(p) = p {
                worst = worst.min(p);
                let _ = write!(out, "{:>9.0}", 100.0 * p);
            } else {
                let _ = write!(out, "{:>9}", "-");
            }
        }
        let _ = writeln!(out, "{:>9.0}", 100.0 * worst);
    }
    let (_, lo, hi) = share(games / 2, games);
    let _ = writeln!(
        out,
        "    (a share of 50 is known to within {:.0} to {:.0})",
        100.0 * lo,
        100.0 * hi
    );
}

/// The same seeds and seats with and without delay, and with honest papers.
fn differences(first: u64, games: usize, out: &mut String) {
    let seeds: Vec<u64> = (0..games as u64).map(|i| first + i).collect();
    let run = |rules: Rules| many(&seeds, |s| play(*s, mixed(*s), rules));
    let base = run(Rules::default());
    let _ = writeln!(
        out,
        "\nE3c mixed tables of four planners, {games} seeds, same seeds in each row"
    );
    let _ = writeln!(
        out,
        "    {:<20}{:>9}{:>9}{:>9}{:>9}{:>11}{:>11}{:>11}{:>11}",
        "", "battles", "wars", "taken", "misread", "wrong by", "cost", "same first", "settled =="
    );
    for (name, rules) in [
        ("as it is", Rules::default()),
        (
            "instant news",
            Rules {
                instant: true,
                ..Rules::default()
            },
        ),
        (
            "independent papers",
            Rules {
                independent: true,
                ..Rules::default()
            },
        ),
    ] {
        let r = run(rules);
        let n = r.len().max(1) as f64;
        let m: Vec<_> = r
            .iter()
            .flat_map(|r| &r.moments)
            .filter(|m| m.stayed.is_none())
            .collect();
        let k = m.len().max(1) as f64;
        let wrong = m
            .iter()
            .filter(|m| m.believed.abs_diff(m.real) >= 2)
            .count() as f64;
        let off: u32 = m.iter().map(|m| m.believed.abs_diff(m.real)).sum();
        let cost: i32 = m.iter().map(|m| m.cost).sum();
        let same = r
            .iter()
            .zip(&base)
            .filter(|(a, b)| a.winner() == b.winner())
            .count() as f64;
        let settled = |r: &Reveal| {
            let mut v: Vec<_> = r
                .moments
                .iter()
                .map(|m| (m.season, m.quarrel, m.outcome))
                .collect();
            v.dedup();
            v
        };
        let (mut alike, mut all) = (0, 0);
        for (a, b) in r.iter().zip(&base) {
            let b = settled(b);
            for s in settled(a) {
                if let Some(o) = b.iter().find(|o| (o.0, o.1) == (s.0, s.1)) {
                    all += 1;
                    alike += usize::from(o.2 == s.2);
                }
            }
        }
        let sum = |f: fn(&Reveal) -> u32| f64::from(r.iter().map(f).sum::<u32>()) / n;
        let _ = writeln!(
            out,
            "    {name:<20}{:>9.1}{:>9.2}{:>9.2}{:>8.0}%{:>11.2}{:>11.2}{:>10.0}%{:>10.0}%",
            sum(|r| r.battles),
            sum(|r| r.wars),
            sum(|r| r.taken),
            100.0 * wrong / k,
            f64::from(off) / k,
            f64::from(cost) / 10.0 / k,
            100.0 * same / n,
            100.0 * f64::from(alike as u32) / f64::from(all.max(1) as u32),
        );
        let mut won = Vec::new();
        for s in Style::PLANNERS {
            let sat = seeds
                .iter()
                .filter(|x| Power::ALL.iter().any(|p| mixed(**x)[*p] == s))
                .count();
            let w = seeds
                .iter()
                .zip(&r)
                .filter(|(x, r)| mixed(**x)[r.winner()] == s)
                .count();
            won.push(format!("{} {:.0}%", s.name(), 100.0 * share(w, sat).0));
        }
        let _ = writeln!(out, "        first when seated: {}", won.join(", "));
        let by: Vec<String> = Power::ALL
            .iter()
            .map(|p| {
                let w = r.iter().filter(|r| r.winner() == *p).count();
                let end: i32 = r.iter().map(|r| r.standing[*p]).sum();
                format!(
                    "{} {:.0}% (ends at {:.0})",
                    p.name(),
                    100.0 * w as f64 / n,
                    f64::from(end) / n
                )
            })
            .collect();
        let _ = writeln!(out, "        first by power: {}", by.join(", "));
    }
    let _ = atlas();
}

/// How well the leader on a day foretells the winner.
fn prophets(first: u64, games: usize, out: &mut String) {
    let seeds: Vec<u64> = (0..games as u64).map(|i| first + i).collect();
    let runs = many(&seeds, |s| play(*s, mixed(*s), Rules::default()));
    let _ = writeln!(
        out,
        "\nE4 does the leader win? {games} mixed campaigns, chance is 25%"
    );
    for part in [25, 50, 75, 90] {
        let tick = SEASON * SEASONS * part / 100;
        let hit = runs
            .iter()
            .filter(|r| {
                let Some(d) = r.days.iter().find(|d| d.tick >= tick) else {
                    return true;
                };
                Power::ALL.into_iter().max_by_key(|p| d.standing[*p]) == Some(r.winner())
            })
            .count();
        let (p, lo, hi) = share(hit, runs.len());
        let _ = writeln!(
            out,
            "    leader at {part}%: wins {:.0}%  [{:.0}, {:.0}]",
            100.0 * p,
            100.0 * lo,
            100.0 * hi
        );
    }
}
