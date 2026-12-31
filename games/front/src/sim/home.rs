//! The country behind the front: factories, barracks, weariness, collapse.

use super::cities::MIGHT;
use super::{AIR, BREAD, GREAT, Kind, NAMES, POWERS, Phase, SHELLS, Sim, TANKS, get};

/// Days for the factories to come half way round to a new dial.
pub const LEAD: f32 = 45.0;

impl Sim {
    pub(crate) fn homefront(&mut self) {
        let land = self.land.clone();
        let mut made = [0.0f32; POWERS];
        for c in &land.cities {
            let i = usize::from(c.cell);
            let p = self.owner.at(i);
            // An occupied city works at a third, a besieged one not at all.
            let rate = if self.cut.at(i) { 0.0 } else if self.title.at(i) == p { 1.0 } else { 0.33 };
            if let Some(m) = made.get_mut(usize::from(p)) {
                *m += c.points * rate;
            }
        }
        let (gift, make) = (self.rules.gift, self.rules.make);
        let (arms, year) = (self.rules.arms, self.day as f32 / 365.0);
        let mut men = [0.0f32; POWERS];
        let mut tanks = [0.0f32; POWERS];
        let mut armies = [0.0f32; POWERS];
        for i in 0..land.len() {
            if let Some(a) = armies.get_mut(usize::from(self.owner.at(i))) {
                *a += self.mass.at(i);
            }
        }
        for p in 0..POWERS {
            let wars = self.enemies(p as u8).count();
            let rolling = self.ops.iter().filter(|o| usize::from(o.power) == p && o.phase == Phase::Rolling).count();
            let Some(w) = self.powers.get_mut(p) else { continue };
            let output = get(&made, p) * (1.0 - w.tired / 250.0);
            for (work, dial) in w.works.iter_mut().zip(w.dials) {
                *work += (dial * output - *work) * 0.69 / LEAD;
            }
            w.shells = (w.shells + make * get(&w.works, SHELLS)).min(w.born * 8.0);
            w.fuel = (w.fuel + 0.06 * get(&w.works, TANKS)).min(w.born * 4.0);
            let part = get(&made, p) / 29.0;
            let bread = get(&w.works, BREAD) / w.born.max(1.0);
            // The barracks fill an army up to its size and little more.
            let full = (1.6 - get(&armies, p) / w.army.max(1.0)).clamp(0.0, 1.0);
            let calls = self.rules.recruits * part * (1.0 - w.tired / 130.0) * full * (0.8 + bread) * get(&MIGHT, p);
            if let (Some(m), Some(t)) = (men.get_mut(p), tanks.get_mut(p)) {
                *m = if w.fallen { 0.0 } else { calls * if wars > 0 { 1.0 } else { 0.6 } };
                *t = 0.010 * get(&w.works, TANKS) * (1.0 + arms * year);
            }
            // (Grief is booked as the dead are: see `mourn`.)
            let load = if wars > 0 { 0.012 + 0.006 * rolling as f32 } else { -0.05 };
            w.tired = (w.tired + load - 0.09 * bread).clamp(0.0, 100.0);
            w.lately *= 0.9965;
            w.hours = (w.hours + 0.5).min(30.0);
        }
        if gift > 0.0
            && let Some(m) = men.get_mut(0)
        {
            *m += gift;
        }
        for c in &land.cities {
            let i = usize::from(c.cell);
            let p = usize::from(self.owner.at(i));
            if self.cut.at(i) || self.title.at(i) != self.owner.at(i) {
                continue;
            }
            let part = c.points / get(&made, p).max(1.0);
            self.mass.add(i, get(&men, p) * part);
            self.armour.add(i, get(&tanks, p) * part);
        }
        for row in &mut self.tide {
            for t in row {
                *t *= 0.98;
            }
        }
        self.mourn();
        for p in 0..GREAT as u8 {
            self.watch_collapse(p);
        }
    }

    /// Weariness follows the losses, a little every day.
    fn mourn(&mut self) {
        let grief = self.rules.grief;
        for w in &mut self.powers {
            let due = grief * w.lost / w.army.max(1.0);
            let paid = w.mourned;
            let now = (due - paid) * 0.05;
            w.mourned += now;
            w.tired = (w.tired + now).min(100.0);
        }
    }

    fn watch_collapse(&mut self, p: u8) {
        let Some(w) = self.power(p) else { return };
        if w.fallen {
            return;
        }
        let share = self.held(p) / w.born.max(1.0);
        let capital = self.owner.at(usize::from(get(&self.land.capitals, p))) == p;
        if share < 0.3 || (!capital && share < 0.5) || (w.tired >= 99.0 && !capital) {
            self.collapse(p);
        }
    }

    /// A power goes out of the war: what others hold of it is theirs, and it
    /// keeps the rest at peace, a small country among small countries.
    fn collapse(&mut self, p: u8) {
        let to = self.enemies(p).max_by(|a, b| self.held(*a).total_cmp(&self.held(*b))).unwrap_or(p);
        for i in 0..self.land.len() {
            let q = self.owner.at(i);
            if self.title.at(i) == p && q != p {
                self.title.set(i, q);
            }
            if q == p && self.title.at(i) != p {
                let back = self.title.at(i);
                self.owner.set(i, back);
            }
            if self.owner.at(i) == p {
                self.mass.change(i, |m| m * 0.25);
                self.armour.set(i, 0.0);
            }
        }
        if let Some(w) = self.power_mut(p) {
            w.fallen = true;
        }
        self.ops.retain(|o| o.power != p);
        self.marks.retain(|m| m.power != p);
        self.trains.retain(|t| t.power != p);
        self.offers.retain(|o| o.from != p && o.to != p);
        for q in 0..POWERS as u8 {
            if self.at_war(p, q) {
                self.set_war(p, q, false);
                self.keep_truce(p, q);
            }
        }
        let at = usize::from(get(&self.land.capitals, p));
        self.tell(Kind::Fallen, p, to, at, 30.0, format!("{} lays down its arms", get(&NAMES, p)));
        self.supply_lines();
    }

    /// A neutral whose capital falls gives up; a great power fights on.
    pub(crate) fn capital_falls(&mut self, at: usize, winner: u8, loser: u8) {
        if usize::from(loser) >= GREAT && self.land.capitals.get(usize::from(loser)).is_some_and(|c| usize::from(*c) == at) {
            for i in 0..self.land.len() {
                if self.owner.at(i) == loser {
                    self.owner.set(i, winner);
                    self.mass.set(i, 0.0);
                    self.armour.set(i, 0.0);
                    self.hold.set(i, 0.5);
                }
                if self.title.at(i) == loser && self.owner.at(i) == winner {
                    self.title.set(i, winner);
                }
            }
            let won: f32 = self.land.cities.iter().filter(|c| c.owner == loser && usize::from(c.cell) != at).map(|c| c.points).sum();
            if let Some(w) = self.power_mut(winner) {
                w.lately += won;
            }
            if let Some(w) = self.power_mut(loser) {
                w.fallen = true;
            }
            self.trains.retain(|t| t.power != loser);
            self.ops.retain(|o| o.power != loser);
            for q in 0..POWERS as u8 {
                if self.at_war(loser, q) {
                    self.set_war(loser, q, false);
                }
            }
            self.tell(Kind::Fallen, loser, winner, at, 10.0, format!("{} is overrun", get(&NAMES, loser)));
        }
    }

    pub fn air(&self, p: u8) -> f32 {
        self.power(p).map_or(0.0, |w| get(&w.works, AIR))
    }

    /// Starts offensives whose day has come and ends those that are spent.
    pub(crate) fn launches(&mut self) {
        let day = self.day;
        for k in 0..self.ops.len() {
            let Some(op) = self.ops.get(k) else { continue };
            let (p, id, last) = (op.power, op.id, op.path.len().saturating_sub(1));
            match op.phase {
                Phase::Gathering if day >= op.start => {
                    let target = op.path.get(op.cross).map_or(0, |c| usize::from(*c));
                    let q = self.owner.at(target);
                    if q != p && !self.at_war(p, q) {
                        if self.truce_until(p, q) > day || !self.declare(p, q) {
                            self.finish(k, false, "called off: there is a truce");
                            continue;
                        }
                        self.fronts();
                    }
                    if let Some(op) = self.ops.get_mut(k) {
                        op.phase = Phase::Rolling;
                    }
                    let place = self.place(target);
                    self.tell(Kind::Launch, p, q, target, 1.0, format!("{} attacks towards {place}", get(&NAMES, p)));
                }
                Phase::Rolling => {
                    let front: Vec<(usize, u16)> = op
                        .lane
                        .iter()
                        .map(|(i, a)| (usize::from(*i), *a))
                        .filter(|(i, _)| self.owner.at(*i) == p && self.front.at(*i) == 0)
                        .collect();
                    let men: f32 = front.iter().map(|(i, _)| self.mass.at(*i)).sum();
                    let ready: f32 = front.iter().map(|(i, _)| self.mass.at(*i) * self.ready.at(*i)).sum::<f32>() / men.max(0.01);
                    let arrived = usize::from(op.tip) >= last;
                    let age = day - op.start;
                    let bled = usize::from(op.tip) <= op.cross && op.cost > 0.3 * op.need && op.cost > 2.0 * op.toll;
                    if arrived {
                        self.finish(k, true, "has arrived");
                    } else if age > 6 && (ready < 0.3 || bled) {
                        self.finish(k, false, "is spent");
                    } else if age > 120 || (age > 6 && front.is_empty()) {
                        self.finish(k, false, "has nowhere to go");
                    }
                }
                Phase::Done { on, .. } if day > on + 30 => {
                    self.ops.retain(|o| o.id != id);
                    return;
                }
                _ => {}
            }
        }
    }

    pub(crate) fn finish(&mut self, k: usize, arrived: bool, how: &str) {
        let day = self.day;
        let Some(op) = self.ops.get_mut(k) else { return };
        op.phase = Phase::Done { arrived, on: day };
        let (p, cost, toll) = (op.power, op.cost, op.toll);
        let at = op.path.get(usize::from(op.tip).max(op.cross)).map_or(0, |c| usize::from(*c));
        let place = self.place(at);
        self.tell(Kind::Spent, p, p, at, toll - cost, format!("{}'s offensive near {place} {how}", get(&NAMES, p)));
    }
}
