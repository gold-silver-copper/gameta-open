//! What a player can do, and a bot: one list for both, and one function that
//! says why an order is refused.

use super::staff::STAGE;
use super::{DIALS, GREAT, Mark, NAMES, Op, Phase, Sim, get};
use super::intel::OFFICERS;
use serde::{Deserialize, Serialize};

/// Points of a stroke as (latitude, longitude).
pub type Stroke = Vec<(f32, f32)>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    /// The tail says where troops come from, the middle where they break in,
    /// the head how far they go. `width` is in cells, `wait` in days.
    Attack { path: Stroke, width: u8, wait: u16 },
    Halt { op: u32 },
    Hold { path: Stroke },
    Yield { path: Stroke },
    /// Takes back holding and yielding near a stroke.
    Rub { path: Stroke },
    Dials([f32; DIALS]),
    /// The border one would sign; an empty stroke is the front as it runs.
    Propose { to: u8, border: Stroke },
    Answer { from: u8, yes: bool },
    War { on: u8 },
    /// Pays an officer for a forecast.
    Ask { officer: u8 },
}

/// Staff-hours: for a forecast, and for planning an offensive.
pub const ASKING: f32 = 5.0;
pub const PLANNING: f32 = 3.0;

/// An arrow as the staff reads it, before it is ordered.
#[derive(Clone, Debug)]
pub struct Plan {
    pub path: Vec<u16>,
    pub cross: usize,
    pub lane: Vec<(u16, u16)>,
    pub tail: Vec<u16>,
    pub target: u8,
    /// Divisions wanted at the start line, and to be had from the tail.
    pub need: f32,
    pub spare: f32,
    /// Days until most of them are there.
    pub days: u32,
    /// Divisions a cell believed to face it at the crossing.
    pub faced: f32,
}

impl Sim {
    /// Reads a stroke as an offensive; the player's preview and the order
    /// itself are this one function.
    pub fn plan(&self, p: u8, stroke: &[(f32, f32)], width: u8) -> Result<Plan, String> {
        let land = &self.land;
        let mut path = land.stroke(stroke);
        let cross = path.iter().position(|i| {
            let q = self.owner.at(usize::from(*i));
            q != p
        });
        let Some(cross) = cross else { return Err("The arrow never reaches foreign ground.".into()) };
        if cross == 0 {
            // It was begun just across the line: start it from our side.
            let first = path.first().map_or(0, |i| usize::from(*i));
            let near = land.near(first).map(|(_, j)| j).find(|j| self.owner.at(*j) == p);
            let Some(near) = near else { return Err("Start the arrow on your own ground: its tail is where the troops come from.".into()) };
            path.insert(0, near as u16);
        }
        let cross = cross.max(1);
        let target = self.owner.at(path.get(cross).map_or(0, |i| usize::from(*i)));
        let start = path.get(cross - 1).map_or(0, |i| usize::from(*i));
        let goal = path.get(cross).map_or(0, |i| usize::from(*i));
        if !land.near(start).any(|(_, j)| j == goal) {
            return Err("There is open water in the way.".into());
        }
        if target != p && self.truce_until(p, target) > self.day {
            return Err(format!("There is a truce with {} until {}.", get(&NAMES, target), super::date(self.truce_until(p, target))));
        }
        path.truncate(cross + 40);
        let width = width.clamp(2, 12);
        let half = f32::from(width) * 0.5;
        let mut lane: Vec<(u16, u16)> = Vec::new();
        for i in 0..land.len() {
            let mut best: Option<(f32, usize)> = None;
            for (k, c) in path.iter().enumerate().skip(cross.saturating_sub(STAGE)) {
                let d = land.far(i, usize::from(*c));
                if d <= half && best.is_none_or(|(w, _)| d < w) {
                    best = Some((d, k));
                }
            }
            if let Some((_, k)) = best {
                lane.push((i as u16, k as u16));
            }
        }
        let tail_at = path.first().map_or(0, |i| usize::from(*i));
        let local = land.far(tail_at, start) < 4.0;
        let (hub, wide) = if local { (start, 6.5 + half) } else { (tail_at, 5.5) };
        let tail: Vec<u16> = (0..land.len())
            .filter(|i| self.owner.at(*i) == p && land.far(*i, hub) <= wide)
            .filter(|i| lane.binary_search_by_key(&(*i as u16), |l| l.0).is_err())
            .map(|i| i as u16)
            .collect();
        let need = f32::from(width) * self.rules.gathers(p) * 1.8;
        let there: f32 = lane.iter().filter(|(i, a)| self.owner.at(usize::from(*i)) == p && usize::from(*a) <= cross).map(|(i, _)| self.mass.at(usize::from(*i))).sum();
        let spare: f32 = there + tail.iter().map(|i| (self.mass.at(usize::from(*i)) - 0.4 * self.want.at(usize::from(*i)).min(1.0)).max(0.0)).sum::<f32>();
        let rail = self.power(p).map_or(0.0, |w| get(&w.works, super::RAIL) / w.born.max(1.0));
        let daily = self.army(p) * self.rules.trains * (0.55 + 3.0 * rail);
        let lack = (need.min(spare) - there).max(0.0);
        let days = 2 + self.journey(hub, start) + (lack / daily.max(0.1)) as u32;
        let faced = lane
            .iter()
            .filter(|(i, a)| self.owner.at(usize::from(*i)) == target && usize::from(*a) <= cross + 1)
            .map(|(i, _)| self.facing(p, usize::from(*i)))
            .fold(0.0f32, f32::max);
        Ok(Plan { path, cross, lane, tail, target, need, spare, days, faced })
    }

    /// Offensives a power has under way.
    pub fn running(&self, p: u8) -> usize {
        self.ops.iter().filter(|o| o.power == p && !matches!(o.phase, Phase::Done { .. })).count()
    }

    pub fn order(&mut self, p: u8, order: &Order) -> Result<(), String> {
        if self.over.is_some() || self.fallen(p) {
            return Err("The war is over for you.".into());
        }
        match order {
            Order::Attack { path, width, wait } => {
                if self.running(p) >= self.rules.staff as usize {
                    return Err(format!("The staff can run {} offensives at once. Halt one first.", self.rules.staff as usize));
                }
                self.spend(p, PLANNING)?;
                let plan = match self.plan(p, path, *width) {
                    Ok(plan) => plan,
                    Err(why) => {
                        let _ = self.spend(p, -PLANNING);
                        return Err(why);
                    }
                };
                let id = self.next_op;
                self.next_op += 1;
                self.ops.push(Op {
                    id,
                    power: p,
                    width: (*width).clamp(2, 12),
                    tip: plan.cross.saturating_sub(1) as u16,
                    path: plan.path,
                    cross: plan.cross,
                    lane: plan.lane,
                    tail: plan.tail,
                    drawn: self.day,
                    start: self.day + u32::from((*wait).clamp(1, 120)),
                    need: plan.need,
                    phase: Phase::Gathering,
                    cost: 0.0,
                    toll: 0.0,
                });
            }
            Order::Halt { op } => {
                let k = self.ops.iter().position(|o| o.id == *op && o.power == p).ok_or("There is no such offensive.")?;
                self.finish(k, false, "is halted");
            }
            Order::Hold { path } | Order::Yield { path } => {
                let hold = matches!(order, Order::Hold { .. });
                let cells = self.swept(p, path, if hold { 1.05 } else { 2.3 });
                if cells.is_empty() {
                    return Err("That line does not touch your ground.".into());
                }
                for m in self.marks.iter_mut().filter(|m| m.power == p) {
                    m.cells.retain(|c| cells.binary_search(c).is_err());
                }
                self.marks.push(Mark { power: p, hold, cells });
                self.marks.retain(|m| !m.cells.is_empty());
            }
            Order::Rub { path } => {
                let near = self.swept(p, path, 2.3);
                for m in self.marks.iter_mut().filter(|m| m.power == p) {
                    m.cells.retain(|c| near.binary_search(c).is_err());
                }
                self.marks.retain(|m| !m.cells.is_empty());
            }
            Order::Dials(dials) => {
                let clean = dials.map(|d| if d.is_finite() { d.max(0.0) } else { 0.0 });
                let sum: f32 = clean.iter().sum();
                if sum <= 0.0 {
                    return Err("The factories must make something.".into());
                }
                if let Some(w) = self.power_mut(p) {
                    w.dials = clean.map(|d| d / sum);
                }
            }
            Order::Propose { to, border } => {
                if !self.at_war(p, *to) {
                    return Err(format!("You are at peace with {}.", get(&NAMES, *to)));
                }
                self.propose(p, *to, border);
            }
            Order::Answer { from, yes } => {
                let k = self.offers.iter().position(|o| o.from == *from && o.to == p).ok_or("There is no such offer.")?;
                let offer = self.offers.remove(k);
                if *yes {
                    self.sign(&offer);
                } else {
                    self.refuse(&offer);
                }
            }
            Order::War { on } => {
                if *on == p || self.at_war(p, *on) || self.fallen(*on) {
                    return Err("There is nobody there to declare war on.".into());
                }
                if self.truce_until(p, *on) > self.day {
                    return Err("There is a truce.".into());
                }
                self.declare(p, *on);
            }
            Order::Ask { officer } => {
                if usize::from(*officer) >= OFFICERS.len() || usize::from(p) >= GREAT {
                    return Err("There is no such officer.".into());
                }
                self.spend(p, ASKING)?;
            }
        }
        Ok(())
    }

    fn spend(&mut self, p: u8, hours: f32) -> Result<(), String> {
        let Some(w) = self.power_mut(p) else { return Err("No such power.".into()) };
        if w.hours < hours {
            return Err(format!("The staff is tired out: that takes {hours:.0} hours, and {:.0} are left.", w.hours.floor()));
        }
        w.hours -= hours;
        Ok(())
    }

    /// A power's cells within `wide` steps of a stroke, in order.
    pub fn swept(&self, p: u8, path: &[(f32, f32)], wide: f32) -> Vec<u16> {
        let line = self.land.stroke(path);
        (0..self.land.len())
            .filter(|i| self.owner.at(*i) == p && line.iter().any(|c| self.land.far(*i, usize::from(*c)) <= wide))
            .map(|i| i as u16)
            .collect()
    }
}
