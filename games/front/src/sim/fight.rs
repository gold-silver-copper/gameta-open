//! Battle: strength against strength along every edge an arrow points across.
//! What is broken is time on the ground, so a front moves by fractions of a
//! cell; what is lost follows the square law, so gathering pays, and crowding,
//! tiredness and empty wagons are what stops it.

use super::{AIR, Field, Kind, NAMES, Phase, SHELLS, SHORT, Sim, get};

/// One cell's blow at another.
struct Blow {
    from: usize,
    to: usize,
    side: usize,
    power: f32,
    op: usize,
}

const NO_OP: usize = usize::MAX;

impl Sim {
    /// Strength of what stands on a cell, before trenches and ground.
    pub fn strength(&self, i: usize) -> f32 {
        let r = &self.rules;
        let fuel = self.power(self.owner.at(i)).is_some_and(|p| p.fuel > 0.0);
        let tank = if fuel { r.tank * (1.0 - 0.7 * self.land.cell(i).rough) } else { 0.6 };
        let sum = self.mass.at(i) + tank * self.armour.at(i);
        let felt = if sum > r.crowd { r.crowd + 0.5 * (sum - r.crowd) } else { sum };
        felt * (0.35 + 0.65 * self.ready.at(i)) * (0.3 + 0.7 * self.stock.at(i))
    }

    /// The same, dug in on its ground.
    pub fn defence(&self, i: usize) -> f32 {
        let r = &self.rules;
        let last = if self.cut.at(i) { 1.25 } else { 1.0 };
        self.strength(i) * (1.0 + r.trench * self.dig.at(i)) * (1.0 + r.hills * self.land.cell(i).rough) * last
    }

    /// The share of the sky a power has against another.
    pub fn sky(&self, p: u8, q: u8) -> f32 {
        let of = |p: u8| self.power(p).map_or(0.0, |w| get(&w.works, AIR));
        of(p) / (of(p) + of(q) + 0.5)
    }

    fn chance(&self, salt: u64, a: usize) -> f32 {
        1.0 + self.rules.luck * (2.0 * seed::unit(seed::cell(self.luck, salt, i64::from(self.day / 7), a as i64)) - 1.0)
    }

    pub(crate) fn fight(&mut self) {
        let land = self.land.clone();
        let n = land.len();
        let mut blows: Vec<Blow> = Vec::new();
        let mut busy = Field::new(n, false);
        let mut lane = Field::new(n, u16::MAX);
        for k in 0..self.ops.len() {
            let Some(op) = self.ops.get(k) else { continue };
            if op.phase != Phase::Rolling {
                continue;
            }
            for (i, a) in &op.lane {
                lane.set(usize::from(*i), *a);
            }
            let p = op.power;
            // Guns make an attack: with no shells left it is men against wire.
            let guns = self.power(p).map_or(0.0, |w| if w.shells > 0.0 { 0.75 + get(&w.works, SHELLS) / w.born.max(1.0) } else { 0.5 });
            let fortune = self.chance(u64::from(op.id), 0);
            for (i, along) in &op.lane {
                let i = usize::from(*i);
                if self.owner.at(i) != p || busy.at(i) || self.mass.at(i) < 0.05 || self.ready.at(i) < 0.2 {
                    continue;
                }
                let aims: Vec<(usize, usize)> = land
                    .near(i)
                    .filter(|(_, j)| lane.at(*j) != u16::MAX && lane.at(*j) + 1 >= *along && self.at_war(p, self.owner.at(*j)))
                    .collect();
                if aims.is_empty() {
                    continue;
                }
                busy.set(i, true);
                let each = self.strength(i) * fortune * guns / aims.len() as f32;
                for (side, to) in aims {
                    blows.push(Blow { from: i, to, side, power: each, op: k });
                }
            }
            for (i, _) in &op.lane {
                lane.set(usize::from(*i), u16::MAX);
            }
        }
        // Elsewhere troops walk into what lies all but empty before them.
        for i in 0..n {
            if self.front.at(i) != 0 || busy.at(i) || self.mass.at(i) < 0.15 || self.ready.at(i) < 0.35 {
                continue;
            }
            let p = self.owner.at(i);
            let own = self.strength(i);
            let weakest = land
                .near(i)
                .filter(|(_, j)| self.at_war(p, self.owner.at(*j)))
                .map(|(d, j)| (d, j, self.defence(j)))
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((side, to, against)) = weakest
                && own > 2.6 * against
            {
                blows.push(Blow { from: i, to, side, power: own * 0.6, op: NO_OP });
            }
        }
        // Ground, water, weather and the sky are the attacker's trouble.
        let mut felt = Field::new(n, 0.0f32);
        for b in &mut blows {
            let (p, q) = (self.owner.at(b.from), self.owner.at(b.to));
            if land.cell(b.from).river & (1 << b.side) != 0 {
                b.power /= 1.0 + self.rules.river * if b.side == 6 { 2.0 } else { 1.0 };
            }
            let cold = self.season().0;
            b.power *= self.going(b.to) * (1.0 + 0.4 * (self.sky(p, q) - 0.5) * (1.0 - 0.5 * cold));
            felt.add(b.to, b.power);
        }
        let (blood, fire) = (self.rules.blood, self.rules.fire);
        let mut hit: Vec<usize> = blows.iter().map(|b| b.to).collect();
        hit.sort_unstable();
        hit.dedup();
        // Losses, first of the attackers, then of the attacked.
        for b in &blows {
            let guard = self.defence(b.to) * self.chance(77, b.to);
            let share = b.power / felt.at(b.to).max(0.001);
            let men = self.mass.at(b.from);
            let loss = (blood * guard * share).min(men * 0.12);
            self.bleed(b.from, loss, b.op, true);
            let push = (guard / felt.at(b.to).max(0.05)).min(2.0);
            self.ready.add(b.from, -self.rules.strain * (0.5 + 0.7 * push) * share.min(1.0));
            self.dig.set(b.from, 0.0);
            let tanks = self.armour.at(b.from) * share.min(1.0);
            if let Some(w) = self.power_mut(self.owner.at(b.from)) {
                w.shells = (w.shells - fire * b.power).max(0.0);
                w.fuel = (w.fuel - 0.02 * tanks).max(0.0);
            }
        }
        let mut fell: Vec<usize> = Vec::new();
        for to in hit {
            let force = felt.at(to);
            let guard = self.defence(to) * self.chance(77, to);
            let cell = land.cell(to);
            let men = self.mass.at(to);
            self.fire.change(to, |f| f.max((0.25 + 0.2 * force).min(0.8)));
            let op = blows.iter().find(|b| b.to == to).map_or(NO_OP, |b| b.op);
            // Trenches and hills save lives as well as ground.
            let cover = 1.0 + 0.5 * self.dig.at(to) + 0.5 * cell.rough;
            self.bleed(to, (blood * force / cover).min(men * 0.12), op, false);
            self.ready.add(to, -self.rules.strain * (force / guard.max(0.05)).min(2.5) * 0.7);
            self.dig.change(to, |d| (d - 0.02 * (force / guard.max(0.05)).min(3.0)).max(0.0));
            if force <= guard {
                continue;
            }
            // (Tanks open the pace: their share of the strongest blow.)
            let lead = blows.iter().filter(|b| b.to == to).max_by(|a, b| a.power.total_cmp(&b.power)).map_or(to, |b| b.from);
            let tanks = 3.0 * self.armour.at(lead) / (self.mass.at(lead) + 3.0 * self.armour.at(lead)).max(0.01);
            let fuelled = self.power(self.owner.at(lead)).is_some_and(|w| w.fuel > 0.0);
            let pace = self.rules.march + (self.rules.drive - self.rules.march) * if fuelled { (1.6 * tanks).min(1.0) } else { 0.0 } * (1.0 - cell.rough);
            let win = (force - guard) / (force + 0.6 * guard).max(0.01);
            self.hold.add(to, -pace * win * self.going(to) * (1.0 - 0.6 * cell.rough));
            if self.hold.at(to) <= 0.0 {
                fell.push(to);
            }
        }
        for to in fell {
            self.falls(to, &blows);
        }
        self.recover();
    }

    fn bleed(&mut self, i: usize, loss: f32, op: usize, attacking: bool) {
        let men = self.mass.at(i);
        if loss <= 0.0 || men <= 0.0 {
            return;
        }
        let part = (loss / men).min(1.0);
        self.mass.set(i, men * (1.0 - part));
        self.armour.change(i, |a| a * (1.0 - 0.8 * part));
        if let Some(w) = self.power_mut(self.owner.at(i)) {
            w.lost += loss;
        }
        if let Some(op) = self.ops.get_mut(op) {
            if attacking {
                op.cost += loss;
            } else {
                op.toll += loss;
            }
        }
    }

    /// A cell changes hands: its garrison falls back or is taken, and part of
    /// the attackers moves in.
    fn falls(&mut self, at: usize, blows: &[Blow]) {
        let land = self.land.clone();
        let loser = self.owner.at(at);
        let ours: Vec<&Blow> = blows.iter().filter(|b| b.to == at && self.owner.at(b.from) != loser).collect();
        let Some(best) = ours.iter().max_by(|a, b| a.power.total_cmp(&b.power)) else {
            self.hold.set(at, 0.1);
            return;
        };
        let (winner, op) = (self.owner.at(best.from), best.op);
        let (men, tanks) = (self.mass.at(at), self.armour.at(at));
        let back: Vec<usize> = land
            .near(at)
            .filter(|(d, j)| *d < 6 && self.owner.at(*j) == loser && self.body.at(*j) == self.body.at(at))
            .map(|(_, j)| j)
            .collect();
        let saved = if back.is_empty() { 0.0 } else { 0.86 };
        for j in &back {
            let part = saved / back.len() as f32;
            let was = self.mass.at(*j);
            let shaken = self.ready.at(at) * 0.75;
            self.ready.change(*j, |r| (r * was + shaken * men * part) / (was + men * part).max(0.001));
            self.mass.add(*j, men * part);
            self.armour.add(*j, tanks * part);
        }
        let gone = men * (1.0 - saved);
        if let Some(w) = self.power_mut(loser) {
            w.lost += gone;
        }
        if let Some(o) = self.ops.get_mut(op) {
            o.toll += gone;
            if let Ok(k) = o.lane.binary_search_by_key(&(at as u16), |l| l.0) {
                o.tip = o.tip.max(o.lane.get(k).map_or(0, |l| l.1));
            }
        }
        self.mass.set(at, 0.0);
        self.armour.set(at, 0.0);
        self.owner.set(at, winner);
        let mut ready = (0.0, 0.0);
        for b in ours.iter().filter(|b| self.owner.at(b.from) == winner) {
            let (m, a) = (self.mass.at(b.from) * 0.45, self.armour.at(b.from) * 0.7);
            self.mass.add(b.from, -m);
            self.armour.add(b.from, -a);
            self.mass.add(at, m);
            self.armour.add(at, a);
            ready = (ready.0 + m * self.ready.at(b.from), ready.1 + m);
        }
        self.ready.set(at, if ready.1 > 0.0 { ready.0 / ready.1 } else { 0.5 });
        self.stock.set(at, self.stock.at(best.from) * 0.9);
        self.hold.set(at, 0.25);
        self.dig.set(at, 0.0);
        self.track.set(at, 0.15);
        self.front.set(at, 0);
        self.body.set(at, self.body.at(best.from));
        self.cut.set(at, false);
        for (_, j) in land.near(at) {
            if self.at_war(winner, self.owner.at(j)) || self.owner.at(j) == winner {
                let front = land.near(j).any(|(_, k)| self.at_war(self.owner.at(j), self.owner.at(k)));
                self.front.change(j, |f| if front { 0 } else { f.clamp(1, 8) });
            }
        }
        self.want.set(at, self.want.at(best.from));
        if let Some(t) = self.tide.get_mut(usize::from(winner)).and_then(|r| r.get_mut(usize::from(loser))) {
            *t += 1.0;
        }
        self.city_falls(at, winner, loser);
    }

    fn city_falls(&mut self, at: usize, winner: u8, loser: u8) {
        let Some(city) = self.land.cities.get(usize::from(self.land.cell(at).city)).copied() else { return };
        let (own, back) = (self.title.at(at) == loser, self.title.at(at) == winner);
        if let Some(w) = self.power_mut(loser) {
            w.tired = (w.tired + if own { city.points * 0.8 } else { 0.3 }).min(100.0);
            w.lately = (w.lately - city.points).max(0.0);
        }
        if let Some(w) = self.power_mut(winner) {
            w.tired = (w.tired - city.points * 0.3).max(0.0);
            if !back {
                w.lately += city.points;
            }
        }
        let (us, name) = (get(&SHORT, winner), city.name);
        let text = if back { format!("{us} retakes {name}") } else { format!("{name} falls to {us}") };
        self.tell(Kind::City, winner, loser, at, city.points, text);
        if city.capital {
            self.capital_falls(at, winner, loser);
        }
    }

    /// Rest, bread, digging, and starvation where the bread has stopped.
    fn recover(&mut self) {
        let rest = self.rules.rest;
        let mut taken: Vec<(u16, u8, usize, f32)> = Vec::new();
        for i in 0..self.land.len() {
            let supply = self.supply.at(i);
            self.stock.change(i, |s| s + (supply - s) * if supply < s { 0.055 } else { 0.12 });
            let (stock, p) = (self.stock.at(i), self.owner.at(i));
            let tired = self.power(p).map_or(0.0, |w| w.tired);
            let gain = rest * (1.0 - tired / 150.0) * (stock - 0.25) / 0.75;
            let rail = self.power(p).map_or(0.0, |w| get(&w.works, super::RAIL) / w.born.max(1.0));
            self.ready.change(i, |r| (r + gain).clamp(0.05, 1.0));
            self.hold.change(i, |h| (h + 0.12).min(1.0));
            self.fire.change(i, |f| f * 0.8);
            self.track.change(i, |t| (t + 0.006 + 0.03 * rail).min(1.0));
            let most = if self.dig.at(i) > 1.0 || self.front.at(i) > 1 { 1.0 } else { 1.0 + 0.5 * f32::from(u8::from(self.holds_fast(i))) };
            self.dig.change(i, |d| (d + self.rules.spade).min(most));
            if self.cut.at(i) && self.mass.at(i) > 0.02 && stock < 0.3 && self.front.at(i) <= 3 {
                // No bread and no way home: a few every day, then all.
                let part = if self.ready.at(i) < 0.12 { 0.35 } else { 0.035 };
                self.ready.change(i, |r| (r - 0.02).max(0.05));
                let gone = self.mass.at(i) * part;
                self.mass.add(i, -gone);
                self.armour.change(i, |a| a * (1.0 - part));
                if let Some(w) = self.power_mut(p) {
                    w.lost += gone;
                }
                let body = self.body.at(i);
                match taken.iter_mut().find(|t| t.0 == body) {
                    Some(t) => t.3 += gone,
                    None => taken.push((body, p, i, gone)),
                }
            }
        }
        for (_, p, at, gone) in taken {
            // One pocket is one piece of news, which grows.
            let region = self.land.cell(at).region;
            let (day, land) = (self.day, self.land.clone());
            let old = self.news.iter_mut().rev().take_while(|n| n.day + 60 > day).find(|n| {
                n.kind == Kind::Pocket && n.who == p && land.cell(usize::from(n.at)).region == region
            });
            if let Some(n) = old {
                n.size += gone;
            } else if gone > 0.25 {
                let place = self.place(at);
                self.tell(Kind::Pocket, p, p, at, gone, format!("{} is cut off near {place}", get(&NAMES, p)));
            }
        }
    }

    fn holds_fast(&self, i: usize) -> bool {
        self.front.at(i) == 0 && !self.marks.is_empty() && self.holds(i)
    }
}
