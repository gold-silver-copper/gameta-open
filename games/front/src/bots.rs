//! Commanders that play by the same orders and the same intelligence as a
//! person. Each has a way of war of its own.

use crate::sim::intel::{Bias, OFFICERS};
use crate::sim::land::{BH, BLOCK, BW, W};
use crate::sim::{Field, GREAT, NONE, Order, POWERS, Phase, Sim, Stroke, get};
use seed::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// Wide blows with every gun at the nearest great city; wears them down.
    Hammer,
    /// Narrow and deep with tanks, in pairs that close behind the enemy.
    Spear,
    /// Sits, digs and feeds its people; hits back at those who have spent themselves.
    Wall,
    /// Falls on whoever is looking the other way, takes a little and signs.
    Jackal,
    /// Tries its ideas in the staff's own simulation and takes the best.
    Planner,
    Random,
    Nothing,
}

pub const STYLES: [Style; 5] = [Style::Hammer, Style::Spear, Style::Wall, Style::Jackal, Style::Planner];

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Hammer => "Hammer",
            Style::Spear => "Spear",
            Style::Wall => "Wall",
            Style::Jackal => "Jackal",
            Style::Planner => "Planner",
            Style::Random => "Random",
            Style::Nothing => "Nothing",
        }
    }

    /// Shells, tanks, rail, air, bread.
    fn dials(self) -> [f32; 5] {
        match self {
            Style::Hammer => [0.45, 0.10, 0.12, 0.13, 0.20],
            Style::Spear => [0.22, 0.40, 0.13, 0.15, 0.10],
            Style::Wall => [0.22, 0.08, 0.20, 0.10, 0.40],
            Style::Jackal => [0.25, 0.22, 0.25, 0.18, 0.10],
            _ => [0.28, 0.25, 0.17, 0.12, 0.18],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bot {
    pub style: Style,
    rng: Rng,
    set: bool,
}

/// An offensive worth thinking about.
#[derive(Clone, Debug)]
pub struct Idea {
    pub stroke: Stroke,
    pub width: u8,
    pub wait: u16,
    pub target: u8,
    pub city: usize,
    pub points: f32,
    /// Divisions a cell it would bring, over what is believed to face it.
    pub odds: f32,
    pub depth: f32,
    pub rough: f32,
    /// How much of what it needs the tail has.
    pub manned: f32,
}

impl Idea {
    pub fn order(&self) -> Order {
        Order::Attack { path: self.stroke.clone(), width: self.width, wait: self.wait }
    }
}

/// The best places to break in towards each foreign city in reach. `fresh`
/// also looks at powers now at peace.
pub fn ideas(sim: &Sim, p: u8, width: u8, reach: f32, fresh: bool) -> Vec<Idea> {
    let land = &sim.land;
    let mut edge: Vec<(usize, u8)> = Vec::new();
    for i in (0..land.len()).filter(|i| sim.owner.at(*i) == p && !sim.cut.at(*i)) {
        let mut seen = [false; POWERS];
        for (_, j) in land.near(i) {
            let q = sim.owner.at(j);
            if q != p
                && let Some(s) = seen.get_mut(usize::from(q))
                && !std::mem::replace(s, true)
            {
                edge.push((i, q));
            }
        }
    }
    let mut made = Vec::new();
    for (k, c) in land.cities.iter().enumerate() {
        let (at, q) = (usize::from(c.cell), sim.owner.at(usize::from(c.cell)));
        if q == p || sim.fallen(q) || sim.truce_until(p, q) > sim.day || (!sim.at_war(p, q) && !fresh) {
            continue;
        }
        let taken = sim.ops.iter().any(|o| {
            o.power == p && !matches!(o.phase, Phase::Done { .. }) && o.path.last().is_some_and(|l| land.far(usize::from(*l), at) < 3.0)
        });
        // Of the ways in, the one with least ground, hills and men before it.
        let best = edge
            .iter()
            .filter(|e| e.1 == q)
            .map(|(i, _)| (*i, land.far(*i, at)))
            .filter(|(_, d)| *d <= reach)
            .map(|(i, d)| {
                let (rough, faced) = way(sim, p, i, at);
                (i, d, rough, faced, d + 14.0 * rough + 2.5 * faced)
            })
            .min_by(|a, b| a.4.total_cmp(&b.4));
        let Some((from, depth, rough, faced, _)) = best else { continue };
        if taken {
            continue;
        }
        let Some(tail) = tail(sim, p, from) else { continue };
        let mut stroke = way_home(sim, p, tail, from);
        stroke.push(land.latlon(at));
        let bring = sim.rules.gathers(p) * 1.1;
        let Ok(plan) = sim.plan(p, &stroke, width) else { continue };
        made.push(Idea {
            stroke,
            width,
            wait: (plan.days + 2).min(40) as u16,
            target: q,
            city: k,
            points: c.points,
            odds: bring * (plan.spare / plan.need).min(1.0) / (faced * (1.4 + rough)).max(0.3),
            depth,
            rough,
            manned: (plan.spare / plan.need).min(1.5),
        });
    }
    made
}

/// Mean roughness of the straight way, and what is believed to stand at its start.
fn way(sim: &Sim, p: u8, from: usize, to: usize) -> (f32, f32) {
    let (a, b) = (sim.land.latlon(from), sim.land.latlon(to));
    let (mut rough, mut faced, mut n) = (0.0, 0.0f32, 0.0);
    for k in 1..=6 {
        let t = k as f32 / 6.0;
        if let Some(i) = sim.land.at(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) {
            rough += sim.land.cell(i).rough;
            if k <= 2 && sim.owner.at(i) != p {
                faced = faced.max(sim.facing(p, i));
            }
            n += 1.0;
        } else {
            rough += 1.5;
            n += 1.0;
        }
    }
    (rough / n, faced)
}

/// Where troops can best be spared for a blow at `from`: near it, or on a
/// front that is thickly held against little.
fn tail(sim: &Sim, p: u8, from: usize) -> Option<usize> {
    let land = &sim.land;
    let mut best: Option<(f32, usize)> = None;
    for block in 0..BW * BH {
        let own = sim.believed(p, p, block);
        if own < 2.0 {
            continue;
        }
        let against: f32 = sim.enemies(p).map(|q| sim.believed(p, q, block)).sum();
        let (x, y) = (block % BW * BLOCK + BLOCK / 2, block / BW * BLOCK + BLOCK / 2);
        let near = [(0, 0), (1, 0), (0, 1), (2, 1), (1, 2)].iter().find_map(|(dx, dy)| {
            let i = usize::from(land.grid.get((y + dy) * W + x + dx - 1).copied().unwrap_or(NONE));
            (i < land.len() && sim.owner.at(i) == p && sim.body.at(i) == sim.body.at(from)).then_some(i)
        });
        let Some(i) = near else { continue };
        let far = land.far(i, from);
        let score = (own - 0.7 * against) / (12.0 + far);
        if best.is_none_or(|(w, _)| score > w) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i).or(Some(from))
}

/// A stroke that stays on a power's own ground.
fn way_home(sim: &Sim, p: u8, from: usize, to: usize) -> Stroke {
    let (_, back) = sim.land.reach(&[(to, 0.0)], 90.0, &|_, _, _| 1.0);
    let straight = sim.land.stroke(&[sim.land.latlon(from), sim.land.latlon(to)]);
    if straight.iter().all(|i| sim.owner.at(usize::from(*i)) == p) && back.at(from) != NONE {
        return vec![sim.land.latlon(from), sim.land.latlon(to)];
    }
    let owned: Field<bool> = Field(sim.owner.0.iter().map(|o| *o == p).collect());
    let index = |c: &crate::sim::land::Cell| sim.land.grid.get(usize::from(c.y) * W + usize::from(c.x)).map_or(0, |i| usize::from(*i));
    let (_, back) = sim.land.reach(&[(to, 0.0)], 1e6, &|_, _, c| if owned.at(index(c)) { 1.0 } else { 1e7 });
    let mut made = vec![sim.land.latlon(from)];
    let mut at = from;
    for k in 0..300 {
        let next = back.at(at);
        if next == NONE || usize::from(next) == at {
            break;
        }
        at = usize::from(next);
        if k % 2 == 1 || at == to {
            made.push(sim.land.latlon(at));
        }
    }
    if at == to { made } else { vec![sim.land.latlon(to)] }
}

/// What `q` would most likely do to `p` next: the staff officer who plays the
/// enemy draws this.
pub fn counterblow(sim: &Sim, q: u8, p: u8) -> Option<Order> {
    ideas(sim, q, 3, 12.0, false)
        .into_iter()
        .filter(|i| i.target == p)
        .max_by(|a, b| (a.odds.min(3.0) * a.points / (4.0 + a.depth)).total_cmp(&(b.odds.min(3.0) * b.points / (4.0 + b.depth))))
        .map(|i| i.order())
}

/// How a run of the war looks to a power: standing, ground, and armies.
pub fn worth(sim: &Sim, p: u8) -> f32 {
    let mut ground = 0.0;
    for i in 0..sim.land.len() {
        if sim.owner.at(i) == p {
            ground += 1.0 - (1.0 - sim.hold.at(i)) * 0.5;
        }
    }
    let foes: f32 = sim.enemies(p).map(|q| sim.army(q)).sum();
    sim.standing(p) + 0.04 * ground + 0.12 * (sim.army(p) - 0.5 * foes)
}

impl Bot {
    pub fn new(style: Style, seed: u64, p: usize) -> Bot {
        Bot { style, rng: Rng::stream(seed, 0xb07, p as u64), set: false }
    }

    /// What it orders today; it thinks every fifth day.
    pub fn decide(&mut self, sim: &Sim, p: u8) -> Vec<Order> {
        if sim.fallen(p) || !(sim.day + u32::from(p)).is_multiple_of(5) || self.style == Style::Nothing {
            return Vec::new();
        }
        let mut out = Vec::new();
        if !self.set {
            self.set = true;
            let mut dials = self.style.dials();
            if self.style == Style::Random {
                dials = dials.map(|_| self.rng.unit());
            }
            out.push(Order::Dials(dials));
        }
        self.court(sim, p, &mut out);
        self.war(sim, p, &mut out);
        out
    }

    fn court(&mut self, sim: &Sim, p: u8, out: &mut Vec<Order>) {
        // How many points better than its own judgement a deal must be.
        let pride = match self.style {
            Style::Hammer => 1.5,
            Style::Spear => 1.0,
            Style::Wall => -0.5,
            Style::Jackal => -2.0,
            _ => 0.0,
        };
        for o in sim.offers.iter().filter(|o| o.to == p) {
            let yes = if self.style == Style::Random { self.rng.chance(0.3) } else { sim.verdict(p, o.from, &o.deal).total >= pride };
            // It thinks an offer over for a while before it says no.
            if yes || o.until < sim.day + 10 {
                out.push(Order::Answer { from: o.from, yes });
            }
        }
        for q in sim.enemies(p) {
            let asked = sim.offers.iter().any(|o| o.from == p && o.to == q);
            if !asked && self.rng.chance(0.2) && sim.verdict(p, q, &Default::default()).total >= pride {
                out.push(Order::Propose { to: q, border: Vec::new() });
            }
        }
        for q in 0..GREAT as u8 {
            if self.style != Style::Random && sim.alarmed(p, q) && self.rng.chance(0.25) {
                out.push(Order::War { on: q });
            }
        }
    }

    fn war(&mut self, sim: &Sim, p: u8, out: &mut Vec<Order>) {
        let Some(own) = sim.power(p) else { return };
        let running = sim.running(p);
        let wars = sim.enemies(p).count();
        let (cold, mud) = sim.season();
        let rested = own.tired < 35.0 && own.shells > 40.0;
        let bold = match self.style {
            Style::Hammer => 0.10,
            Style::Spear => 0.12,
            Style::Wall => 0.0,
            Style::Jackal => 0.30,
            Style::Planner => 0.15,
            _ => 0.05,
        };
        let fresh = wars == 0 && rested && cold + mud < 0.8 && self.rng.chance(bold);
        if wars == 0 && !fresh {
            return;
        }
        // Halting what bleeds for nothing.
        for o in sim.ops.iter().filter(|o| o.power == p && o.phase == Phase::Rolling && self.style != Style::Random) {
            let age = sim.day - o.start;
            if age > if self.style == Style::Hammer { 45 } else { 25 } && o.cost > 1.5 * o.toll + 1.0 && usize::from(o.tip) <= o.cross + 1 {
                out.push(Order::Halt { op: o.id });
            }
        }
        match self.style {
            Style::Random => {
                if running < 2 && self.rng.chance(0.3) {
                    let width = 2 + self.rng.below(5) as u8;
                    let all = ideas(sim, p, width, 14.0, wars == 0);
                    if let Some(i) = self.rng.pick(&all) {
                        out.push(i.order());
                    }
                }
            }
            Style::Hammer => {
                if running < 2 && own.shells > 25.0 && cold < 0.8 {
                    self.best(ideas(sim, p, 4, 10.0, fresh), 1, 1.1, &|i| i.points * i.odds.min(2.5) / (5.0 + i.depth), out);
                }
            }
            Style::Spear => {
                if running == 0 && own.fuel > 8.0 && cold + mud < 0.9 {
                    let all = ideas(sim, p, 2, 16.0, fresh);
                    let score = |i: &Idea| (2.0 + i.points) * i.odds.min(4.0) * (1.1 - i.rough);
                    self.best(all, 2, 1.15, &score, out);
                }
            }
            Style::Wall => {
                let spent = |q: u8| {
                    sim.ops.iter().any(|o| o.power == q && matches!(o.phase, Phase::Done { .. })) || sim.power(q).is_some_and(|w| w.tired > 45.0)
                };
                if running == 0 {
                    let all: Vec<Idea> = ideas(sim, p, 3, 8.0, false).into_iter().filter(|i| spent(i.target)).collect();
                    self.best(all, 1, 1.6, &|i| i.points * i.odds.min(3.0) / (3.0 + i.depth), out);
                }
            }
            Style::Jackal => {
                if running < 2 {
                    let busy = |q: u8| 1.0 + 0.6 * (sim.enemies(q).filter(|r| *r != p).count() as f32);
                    let all = ideas(sim, p, 3, 10.0, fresh);
                    self.best(all, 1, 1.4, &|i| busy(i.target) * (1.0 + i.points) * i.odds.min(4.0) / (3.0 + i.depth), out);
                }
            }
            Style::Planner => {
                if running < 2 && self.rng.chance(0.3) {
                    self.rehearse(sim, p, fresh, out);
                }
            }
            Style::Nothing => {}
        }
    }

    /// Orders the best few of those with odds worth taking.
    fn best(&mut self, mut all: Vec<Idea>, count: usize, odds: f32, score: &dyn Fn(&Idea) -> f32, out: &mut Vec<Order>) {
        all.retain(|i| i.odds >= odds && i.manned > 0.45);
        all.sort_by(|a, b| score(b).total_cmp(&score(a)));
        let first = all.first().map(|i| i.target);
        out.extend(all.iter().filter(|i| Some(i.target) == first).take(count).map(Idea::order));
    }

    /// Runs its ideas forward in forks of the war as it believes it to be.
    fn rehearse(&mut self, sim: &Sim, p: u8, fresh: bool, out: &mut Vec<Order>) {
        let mut all = Vec::new();
        for (width, reach) in [(2, 13.0), (4, 11.0)] {
            let mut some = ideas(sim, p, width, reach, fresh);
            some.retain(|i| i.odds > 0.8 && i.manned > 0.4);
            some.sort_by(|a, b| {
                let s = |i: &Idea| (1.0 + i.points) * i.odds.min(3.0) / (4.0 + i.depth);
                s(b).total_cmp(&s(a))
            });
            all.extend(some.into_iter().take(2));
        }
        if all.is_empty() {
            return;
        }
        let plain = OFFICERS.get(2).copied().unwrap_or(Bias { name: "", about: "", enemy: 1.0, struck: false });
        let luck = self.rng.next_u64();
        let run = |orders: &[Order]| {
            let mut fork = sim.imagined(p, plain, luck);
            for o in orders {
                if fork.order(p, o).is_err() {
                    return f32::MIN;
                }
            }
            for _ in 0..40 {
                fork.tick();
            }
            worth(&fork, p)
        };
        let still = run(&[]);
        let best = all.iter().map(|i| (run(&[i.order()]), i)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((value, idea)) = best
            && value > still + 0.4
        {
            out.push(idea.order());
        }
    }
}

/// A war with a commander in every great power.
#[derive(Clone)]
pub struct Table {
    pub sim: Sim,
    pub bots: Vec<Option<Bot>>,
}

impl Table {
    pub fn new(sim: Sim, styles: [Option<Style>; GREAT]) -> Table {
        let seed = sim.seed;
        let bots = styles.iter().enumerate().map(|(p, s)| s.map(|s| Bot::new(s, seed, p))).collect();
        Table { sim, bots }
    }

    /// One day: every commander orders, then the day happens. Gives back the
    /// orders that were taken.
    pub fn day(&mut self) -> Vec<(u8, Order)> {
        let mut taken = Vec::new();
        for (p, bot) in self.bots.iter_mut().enumerate() {
            let Some(bot) = bot else { continue };
            for order in bot.decide(&self.sim, p as u8) {
                if self.sim.order(p as u8, &order).is_ok() {
                    taken.push((p as u8, order));
                }
            }
        }
        self.sim.tick();
        taken
    }

    pub fn finish(mut self) -> Sim {
        while self.sim.over.is_none() {
            self.day();
        }
        self.sim
    }

    pub fn winner(sim: &Sim) -> u8 {
        sim.over.as_ref().and_then(|e| e.order.first()).map_or(0, |w| w.0)
    }
}

/// The dial shares a style asks for, for the game's advice.
pub fn dial(style: Style, k: usize) -> f32 {
    get(&style.dials(), k)
}
