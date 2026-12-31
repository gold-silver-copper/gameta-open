//! Supply runs from the cities at home down the easiest ways, and every way
//! carries only so much: what feeds an army is the width of the worst place
//! behind it.

use super::{FAR, Field, NONE, POWERS, Sim};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

impl Sim {
    /// Units a day that can pass a cell.
    pub fn capacity(&self, i: usize) -> f32 {
        let (r, c) = (&self.rules, self.land.cell(i));
        let road = r.road_cap + (r.hill_cap - r.road_cap) * c.rough;
        let p = self.owner.at(i);
        let work = self.power(p).map_or(0.0, |w| w.works.get(super::RAIL).copied().unwrap_or(0.0) / w.born.max(1.0));
        let rail = if c.rail { r.rail_cap * self.track.at(i) * (1.0 - 0.6 * c.rough) * (0.8 + 1.4 * work) } else { 0.0 };
        road.max(rail)
    }

    /// Bodies, ways, loads, and what arrives.
    pub(crate) fn supply_lines(&mut self) {
        let land = self.land.clone();
        let n = land.len();
        self.bodies();
        self.fronts();
        let mut heap = BinaryHeap::new();
        self.haul.fill(f32::MAX);
        self.parent.fill(NONE);
        for c in &land.cities {
            let i = usize::from(c.cell);
            if self.owner.at(i) == self.title.at(i) {
                self.haul.set(i, 0.0);
                self.parent.set(i, c.cell);
                heap.push(Reverse((0u32, c.cell)));
            }
        }
        let key = |d: f32| (d * 256.0) as u32;
        let cost: Vec<f32> = (0..n)
            .map(|i| {
                let c = land.cell(i);
                let crowded = self.load.at(i) / self.capacity(i).max(0.1);
                let way = if c.rail { 1.0 + 3.5 * (1.0 - self.track.at(i)) } else { 4.5 };
                (way + 6.0 * c.rough * if c.rail { 0.3 } else { 1.0 }) * (1.0 + crowded * crowded.min(3.0))
            })
            .collect();
        let mut order: Vec<u16> = Vec::with_capacity(n);
        while let Some(Reverse((k, i))) = heap.pop() {
            let at = usize::from(i);
            let here = self.haul.at(at);
            if k > key(here) {
                continue;
            }
            order.push(i);
            let p = self.owner.at(at);
            for (d, j) in land.near(at) {
                if self.owner.at(j) != p {
                    continue;
                }
                let there = here + super::get(&cost, j) + if d == 6 { 6.0 } else { 0.0 };
                if there < self.haul.at(j) {
                    self.haul.set(j, there);
                    self.parent.set(j, i);
                    heap.push(Reverse((key(there), j as u16)));
                }
            }
        }
        order.dedup();
        // Needs run up the tree from its leaves, and are half remembered, so
        // that a choked way sheds its load to the next best and not back.
        let mut flow = Field::new(n, 0.0f32);
        for i in order.iter().rev() {
            let i = usize::from(*i);
            let need = self.mass.at(i) + 2.0 * self.armour.at(i);
            flow.add(i, need);
            let up = usize::from(self.parent.at(i));
            if up != i {
                let sum = flow.at(i);
                flow.add(up, sum);
            }
        }
        for i in 0..n {
            self.load.change(i, |v| 0.5 * v + 0.5 * flow.at(i));
        }
        // What arrives runs back down.
        let mut share = Field::new(n, 0.0f32);
        for i in &order {
            let i = usize::from(*i);
            let up = usize::from(self.parent.at(i));
            let pass = (self.capacity(i) / self.load.at(i).max(0.01)).min(1.0);
            let got = if up == i {
                if self.cut.at(i) {
                    // A city alone feeds a garrison, not an army.
                    let points = land.cities.get(usize::from(land.cell(i).city)).map_or(0.0, |c| c.points);
                    (points / self.load.at(i).max(0.01)).min(1.0)
                } else {
                    1.0
                }
            } else {
                share.at(up).min(pass)
            };
            share.set(i, got);
        }
        for i in 0..n {
            let haul = self.haul.at(i);
            let reach = (1.35 - haul / 110.0).clamp(0.0, 1.0);
            self.supply.set(i, if haul == f32::MAX { 0.0 } else { share.at(i) * reach });
        }
    }

    /// Finds what hangs together, and which bodies have lost touch with home.
    fn bodies(&mut self) {
        let land = self.land.clone();
        let n = land.len();
        self.body.fill(NONE);
        let mut found: Vec<(u8, f32, u32)> = Vec::new();
        let mut queue = Vec::new();
        for start in 0..n {
            if self.body.at(start) != NONE {
                continue;
            }
            let (id, p) = (found.len() as u16, self.owner.at(start));
            let (mut worth, mut size) = (0.0, 0);
            self.body.set(start, id);
            queue.push(start);
            while let Some(i) = queue.pop() {
                size += 1;
                let c = land.cell(i);
                if c.city != u8::MAX && self.title.at(i) == p {
                    worth += land.cities.get(usize::from(c.city)).map_or(0.0, |c| c.points);
                }
                for (_, j) in land.near(i) {
                    if self.body.at(j) == NONE && self.owner.at(j) == p {
                        self.body.set(j, id);
                        queue.push(j);
                    }
                }
            }
            found.push((p, worth, size));
        }
        let mut home = [(NONE, -1.0f32); POWERS];
        for (id, (p, worth, size)) in found.iter().enumerate() {
            let worth = worth + *size as f32 * 1e-4;
            if let Some(best) = home.get_mut(usize::from(*p))
                && worth > best.1
            {
                *best = (id as u16, worth);
            }
        }
        for i in 0..n {
            let main = home.get(usize::from(self.owner.at(i))).map_or(NONE, |h| h.0);
            self.cut.set(i, self.body.at(i) != main);
        }
    }

    /// Steps to the enemy, for every cell.
    pub(crate) fn fronts(&mut self) {
        let land = self.land.clone();
        self.front.fill(FAR);
        let mut ring: Vec<usize> = (0..land.len())
            .filter(|i| {
                let p = self.owner.at(*i);
                land.near(*i).any(|(_, j)| self.at_war(p, self.owner.at(j)))
            })
            .collect();
        for i in &ring {
            self.front.set(*i, 0);
        }
        for step in 1..FAR {
            let mut next = Vec::new();
            for i in ring {
                for (_, j) in land.near(i) {
                    if self.front.at(j) > step && self.owner.at(j) == self.owner.at(i) {
                        self.front.set(j, step);
                        next.push(j);
                    }
                }
            }
            ring = next;
        }
    }
}
