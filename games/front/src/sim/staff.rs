//! What the staff does unasked: spreads the army against the threats it sees,
//! gathers what an arrow needs from where its tail lies, and runs the trains.

use super::{FAR, Field, GREAT, Mark, POWERS, Phase, RAIL, Sim, Train, get};
use super::land::{BH, BLOCK, BW};

/// Gathering ground: so many steps behind the crossing.
pub const STAGE: usize = 3;

impl Sim {
    /// Fills `want`: how many divisions the staff would have at every cell.
    pub(crate) fn wants(&mut self) {
        let land = self.land.clone();
        let n = land.len();
        let answer = self.rules.answer;
        let mut base = Field::new(n, 0.0f32);
        for i in 0..n {
            let p = self.owner.at(i);
            let c = land.cell(i);
            let front = self.front.at(i);
            let (mut hot, mut cool) = (0.0f32, 0.0f32);
            let mut border = false;
            for (_, j) in land.near(i) {
                let q = self.owner.at(j);
                if q == p {
                    continue;
                }
                if self.at_war(p, q) {
                    hot = hot.max(self.facing(p, j));
                } else {
                    border = true;
                    cool = cool.max(self.facing(p, j));
                }
            }
            let ease = 1.0 - 0.35 * c.rough;
            let mut w = match front {
                0 => (0.4 + answer * hot.min(5.0)) * ease,
                1 => 0.35,
                2 => 0.15,
                _ => 0.004,
            };
            if border {
                w = w.max((0.1 + 0.2 * answer * cool.min(4.0)) * ease);
            }
            if c.city != u8::MAX {
                w += if land.capitals.contains(&(i as u16)) { 0.8 } else { 0.15 };
            }
            base.set(i, w);
        }
        for Mark { power, hold, cells } in &self.marks {
            for i in cells.iter().map(|i| usize::from(*i)).filter(|i| self.owner.at(*i) == *power) {
                base.change(i, |w| if *hold { w * 1.4 + 0.8 } else { w * 0.06 });
            }
        }
        let mut asked = Field::new(n, 0.0f32);
        let mut taken = [0.0f32; POWERS];
        for op in &self.ops {
            if matches!(op.phase, Phase::Done { .. }) {
                continue;
            }
            for i in op.tail.iter().map(|i| usize::from(*i)).filter(|i| self.owner.at(*i) == op.power) {
                base.change(i, |w| w * 0.45);
            }
            let rolling = op.phase == Phase::Rolling;
            let gather = self.rules.gathers(op.power);
            for (i, along) in &op.lane {
                let (i, along) = (usize::from(*i), usize::from(*along));
                if self.owner.at(i) != op.power {
                    continue;
                }
                let head = usize::from(op.tip).max(op.cross);
                let w = if !rolling && along + STAGE >= op.cross {
                    gather
                } else if rolling && along + STAGE > head {
                    if self.front.at(i) == 0 { gather } else { gather * 0.8 }
                } else if rolling && self.front.at(i) <= 1 {
                    1.0
                } else {
                    continue;
                };
                if w > asked.at(i) {
                    if let Some(t) = taken.get_mut(usize::from(op.power)) {
                        *t += w - asked.at(i);
                    }
                    asked.set(i, w);
                }
            }
        }
        let (mut have, mut sum) = ([0.0f32; POWERS], [0.0f32; POWERS]);
        for i in 0..n {
            let p = usize::from(self.owner.at(i));
            if let (Some(h), Some(s)) = (have.get_mut(p), sum.get_mut(p)) {
                *h += self.mass.at(i);
                if asked.at(i) == 0.0 {
                    *s += base.at(i);
                }
            }
        }
        if self.day == 0 {
            for (h, p) in have.iter_mut().zip(&self.powers) {
                *h = p.army;
            }
        }
        for i in 0..n {
            let p = usize::from(self.owner.at(i));
            let (have, taken) = (get(&have, p), get(&taken, p));
            // Offensives get what they ask up to seven tenths of the army.
            let cut = (0.7 * have / taken.max(0.01)).min(1.0);
            let scale = (have - taken * cut).max(0.0) / get(&sum, p).max(0.01);
            let w = if asked.at(i) > 0.0 { (asked.at(i) * cut).max(base.at(i) * scale) } else { base.at(i) * scale };
            self.want.set(i, w);
        }
    }

    pub(crate) fn staff(&mut self) {
        self.wants();
        let land = self.land.clone();
        let n = land.len();
        let mut coming = Field::new(n, 0.0f32);
        for t in &self.trains {
            coming.add(usize::from(t.to), t.mass);
        }
        let mut room = [0.0f32; POWERS];
        for p in 0..POWERS as u8 {
            let rail = self.power(p).map_or(0.0, |w| get(&w.works, RAIL) / w.born.max(1.0));
            if let Some(r) = room.get_mut(usize::from(p)) {
                *r = self.army(p) * self.rules.trains * 3.0 * (0.55 + 3.0 * rail);
            }
        }
        // Offensives first: from the tail to the emptiest gathering ground.
        for k in 0..self.ops.len() {
            let Some(op) = self.ops.get(k) else { continue };
            if matches!(op.phase, Phase::Done { .. }) {
                continue;
            }
            let p = op.power;
            let head = usize::from(op.tip).max(op.cross);
            let stage: Vec<usize> = op
                .lane
                .iter()
                .filter(|(i, a)| self.owner.at(usize::from(*i)) == p && usize::from(*a) + STAGE >= head && usize::from(*a) <= head)
                .map(|(i, _)| usize::from(*i))
                .collect();
            let lane = op.lane.clone();
            let mut tail: Vec<usize> = op
                .tail
                .iter()
                .map(|i| usize::from(*i))
                .filter(|i| self.owner.at(*i) == p && lane.binary_search_by_key(&(*i as u16), |l| l.0).is_err())
                .collect();
            tail.sort_by(|a, b| self.mass.at(*b).total_cmp(&self.mass.at(*a)));
            for from in tail.into_iter().take(16) {
                let Some(to) = stage
                    .iter()
                    .copied()
                    .filter(|j| self.body.at(*j) == self.body.at(from))
                    .max_by(|a, b| (self.want.at(*a) - self.mass.at(*a) - coming.at(*a)).total_cmp(&(self.want.at(*b) - self.mass.at(*b) - coming.at(*b))))
                else {
                    break;
                };
                let lack = self.want.at(to) - self.mass.at(to) - coming.at(to);
                let spare = self.mass.at(from) - self.want.at(from).min(0.5);
                let left = room.get(usize::from(p)).copied().unwrap_or(0.0);
                let load = lack.min(spare).min(left).min(2.0);
                if lack < 0.1 || left < 0.1 {
                    break;
                }
                if load > 0.05 {
                    self.entrain(p, from, to, load, 1.0);
                    coming.add(to, load);
                    if let Some(r) = room.get_mut(usize::from(p)) {
                        *r -= load;
                    }
                }
            }
        }
        // Then the rest: from where there is most to spare to where most lacks.
        let blocks = BW * BH;
        let mut over = vec![0.0f32; POWERS * blocks];
        for i in 0..n {
            let at = usize::from(self.owner.at(i)) * blocks + land.block(i);
            if let Some(o) = over.get_mut(at) {
                *o += self.mass.at(i) + coming.at(i) - self.want.at(i);
            }
        }
        for (p, over) in over.chunks_mut(blocks).enumerate() {
            let tries = if p < GREAT { 10 } else { 3 };
            for _ in 0..tries {
                let left = get(&room, p);
                let Some((to, lack)) = over.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map(|(k, v)| (k, -*v)) else { break };
                if lack < 0.5 || left < 0.3 {
                    break;
                }
                let away = |a: usize, b: usize| ((a % BW).abs_diff(b % BW) + (a / BW).abs_diff(b / BW)) as f32;
                let Some((from, spare)) = over
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v > 0.3)
                    .max_by(|a, b| (a.1 / (3.0 + away(a.0, to))).total_cmp(&(b.1 / (3.0 + away(b.0, to)))))
                    .map(|(k, v)| (k, *v))
                else {
                    break;
                };
                let load = lack.min(spare).min(left).min(3.0);
                let edge = |i: usize| self.mass.at(i) + coming.at(i) - self.want.at(i);
                let a = self.pick(p as u8, from, None, &|i| edge(i).min(self.mass.at(i)));
                let b = a.and_then(|a| self.pick(p as u8, to, Some(self.body.at(a)), &|i| -edge(i)));
                if let (Some(a), Some(b)) = (a, b) {
                    let load = load.min(self.mass.at(a) * 0.9);
                    self.entrain(p as u8, a, b, load, 0.6);
                    coming.add(b, load);
                    if let Some(r) = room.get_mut(p) {
                        *r -= load;
                    }
                    if let Some(o) = over.get_mut(from) {
                        *o -= load.max(0.3);
                    }
                    if let Some(o) = over.get_mut(to) {
                        *o += load.max(0.3);
                    }
                } else if let Some(o) = over.get_mut(if a.is_none() { from } else { to }) {
                    *o = 0.0;
                }
            }
        }
    }

    /// The cell of a block that scores best for a power.
    fn pick(&self, p: u8, block: usize, body: Option<u16>, score: &dyn Fn(usize) -> f32) -> Option<usize> {
        let (bx, by) = (block % BW * BLOCK, block / BW * BLOCK);
        let mut best: Option<(f32, usize)> = None;
        for y in by..by + BLOCK {
            for x in bx..bx + BLOCK {
                let i = usize::from(self.land.grid.get(y * super::land::W + x).copied().unwrap_or(super::NONE));
                if i >= self.land.len() || self.owner.at(i) != p || body.is_some_and(|b| self.body.at(i) != b) {
                    continue;
                }
                let s = score(i);
                if best.is_none_or(|(w, _)| s > w) {
                    best = Some((s, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    /// Days a move by rail takes, drawn up and unloaded.
    pub fn journey(&self, from: usize, to: usize) -> u32 {
        3 + (self.land.far(from, to) / 4.5) as u32
    }

    /// Puts divisions on a train; `tanks` is the share of that place's tanks,
    /// per division leaving, that goes with them.
    fn entrain(&mut self, p: u8, from: usize, to: usize, load: f32, tanks: f32) {
        let here = self.mass.at(from);
        let load = load.min(here);
        if load <= 0.0 {
            return;
        }
        let armour = (self.armour.at(from) * (load / here.max(0.01)) * tanks).min(self.armour.at(from));
        self.mass.add(from, -load);
        self.armour.add(from, -armour);
        let due = self.day + self.journey(from, to);
        let ready = self.ready.at(from);
        self.trains.push(Train { power: p, mass: load, armour, ready, from: from as u16, to: to as u16, left: self.day, due });
    }

    /// Sets down troops at a cell, or at the nearest still held to it.
    pub(crate) fn detrain(&mut self, p: u8, at: usize, mass: f32, armour: f32, ready: f32) {
        let mut to = at;
        if self.owner.at(at) != p {
            let near = (0..self.land.len())
                .filter(|i| self.owner.at(*i) == p && !self.cut.at(*i))
                .min_by(|a, b| self.land.far(*a, at).total_cmp(&self.land.far(*b, at)));
            let Some(found) = near else {
                if let Some(w) = self.power_mut(p) {
                    w.lost += mass;
                }
                return;
            };
            to = found;
        }
        let was = self.mass.at(to);
        self.ready.change(to, |r| (r * was + ready * mass) / (was + mass).max(0.001));
        self.mass.add(to, mass);
        self.armour.add(to, armour);
    }

    pub(crate) fn arrivals(&mut self) {
        let day = self.day;
        let (here, still): (Vec<Train>, Vec<Train>) = std::mem::take(&mut self.trains).into_iter().partition(|t| t.due <= day);
        self.trains = still;
        for t in here {
            self.detrain(t.power, usize::from(t.to), t.mass, t.armour, t.ready);
        }
    }

    /// Troops near the front walk to even out what the staff wants; troops a
    /// choked road can no longer feed walk home along it.
    pub(crate) fn flow(&mut self) {
        let land = self.land.clone();
        let n = land.len();
        let mut change = Field::new(n, 0.0f32);
        let mut tanks = Field::new(n, 0.0f32);
        for i in 0..n {
            if self.front.at(i) >= FAR - 2 && self.want.at(i) < 1.0 {
                continue;
            }
            let p = self.owner.at(i);
            let (wi, mi) = (self.want.at(i).max(0.02), self.mass.at(i));
            for (_, j) in land.near(i) {
                if j <= i || self.owner.at(j) != p {
                    continue;
                }
                let (wj, mj) = (self.want.at(j).max(0.02), self.mass.at(j));
                let slow = 1.0 - 0.6 * land.cell(i).rough.max(land.cell(j).rough);
                let ease = 0.14 * slow * (wi * wj) / (wi + wj) * 2.0;
                let go = (ease * (mi / wi - mj / wj)).clamp(-0.14 * mj, 0.14 * mi);
                change.add(i, -go);
                change.add(j, go);
                let (ai, aj) = (self.armour.at(i), self.armour.at(j));
                // Tanks look for the arrows more than the foot do.
                let (ti, tj) = (wi * wi + 0.02, wj * wj + 0.02);
                let roll = (0.14 * slow * (ti * tj) / (ti + tj) * 2.0 * (ai / ti - aj / tj)).clamp(-0.14 * aj, 0.14 * ai);
                tanks.add(i, -roll);
                tanks.add(j, roll);
            }
        }
        for i in 0..n {
            let (m, a) = (change.at(i), tanks.at(i));
            if m != 0.0 {
                self.mass.change(i, |v| (v + m).max(0.0));
            }
            if a != 0.0 {
                self.armour.change(i, |v| (v + a).max(0.0));
            }
        }
        for i in 0..n {
            let up = usize::from(self.parent.at(i));
            let starved = self.front.at(i) <= 4 && self.stock.at(i) < 0.35 && self.supply.at(i) < 0.35;
            if starved && !self.cut.at(i) && up != i && up < n && !self.holds(i) {
                let (m, a) = (self.mass.at(i) * 0.3, self.armour.at(i) * 0.3);
                self.mass.add(i, -m);
                self.armour.add(i, -a);
                self.mass.add(up, m);
                self.armour.add(up, a);
                self.ready.change(up, |r| r * 0.98);
            }
        }
    }

    /// Whether its owner drew a line to hold there.
    pub fn holds(&self, i: usize) -> bool {
        let p = self.owner.at(i);
        self.marks.iter().any(|m| m.hold && m.power == p && m.cells.binary_search(&(i as u16)).is_ok())
    }
}
