//! What other owners press on what is stood (§9.2, §9.6 of the design):
//! each contact's push along gravity, shared over its points, onto the
//! stack under each one, as the stack's floor answers it (an oscillator of
//! a floor's period, so a blow of impulse `I` loads it `I ω`, not `I / dt`,
//! and a load put on at once twice its weight at first), held at its peak
//! for half a second (so that a blow lasting two steps is not missed by a
//! solve taking twenty). A
//! component whose load so changes by over 5 % (or one of its stacks' by
//! over 25 %) is checked at once on its last answer scaled to the new
//! load, which is exact when the blow is spread like the dead load, and is
//! solved again; a grounded stack is checked again alone.

use std::collections::{BTreeMap, BTreeSet};

use glam::IVec3;

use super::Found;
use crate::{Key, Owner, Physics};

/// How long a contact's push is held at its peak (s, estimated).
const HOLD_S: f32 = 0.5;
/// The period a floor answers a push on it with (s: a floor's first mode,
/// 5 Hz, estimated) ...
const FLOOR_PERIOD_S: f64 = 0.2;
/// ... and its damping ratio (steel framing, estimated).
const FLOOR_DAMPING: f64 = 0.05;
/// A stack's answer still swinging by under this is at rest (N: nothing,
/// for a stack).
const AT_REST_N: f64 = 1.0;

/// A stack's contact load: what its floor answers (`x`, N; `w`, its rate
/// over `ω`, N) and the peak of that held (N) to the step it is held to.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Hold {
    x: f64,
    w: f64,
    peak: f64,
    until: u64,
}

impl Hold {
    /// The floor's answer after a step `θ = ω dt` under the push `f`,
    /// integrated exactly for `f` held over the step.
    fn answer(&mut self, f: f64, theta: f64) {
        let (sin, cos) = theta.sin_cos();
        let fade = (-FLOOR_DAMPING * theta).exp();
        let y = self.x - f;
        self.x = f + fade * (y * cos + self.w * sin);
        self.w = fade * (self.w * cos - y * sin);
    }
}
/// A component's load changed by this share is checked and solved again
/// (estimated) ...
const COMP_SHARE: f64 = 0.05;
/// ... and so is one whose stack's load changed by this share.
const STACK_SHARE: f64 = 0.25;

impl<K: Key> Physics<K> {
    /// The owners stood that other owners press on this step.
    pub(crate) fn load_pressed(&self) -> usize {
        self.load
            .graphs
            .keys()
            .filter(|o| self.reports_of(**o).next().is_some())
            .count()
    }

    /// The contacts pressing on `owner` this step put on its stacks, held,
    /// and what that changed checked. Gives the stacks pressed.
    pub(crate) fn load_contacts(&mut self, owner: Owner, dt: f32) -> usize {
        let down = self.core.gravity().normalize_or_zero();
        let mut now: BTreeMap<u32, f64> = BTreeMap::new();
        if let (Some((object, pose)), Some(o)) = (self.placed(owner), self.load.graphs.get(&owner))
        {
            for r in self.reports_of(owner) {
                let on = if r.a == owner { r.normal } else { -r.normal };
                let push = f64::from(on.dot(down) * r.force);
                if push <= 0.0 || r.a == r.b || r.points.is_empty() {
                    continue;
                }
                let share = push / r.points.len() as f64;
                // (Each point's matter: half a voxel on along the push.)
                let into = on * (0.5 * object.voxel_m());
                for p in &r.points {
                    let v = object.voxel_at(pose.to_local(*p + into));
                    if let Some(i) = o.graph.stack_bearing(object, v) {
                        *now.entry(i).or_insert(0.0) += share;
                    }
                }
            }
        }
        let step = self.load.steps;
        let films = self.films_due(owner);
        let hold = (HOLD_S / dt.max(1e-6)).ceil() as u64;
        let theta = std::f64::consts::TAU / FLOOR_PERIOD_S * f64::from(dt.max(0.0));
        let s = f64::from(self.object(owner).map_or(1.0, |o| o.voxel_m()));
        let gap_layers = i32::from(self.rates.gap_layers.max(1));
        let Some(o) = self.load.graphs.get_mut(&owner) else {
            return 0;
        };
        let pressed = now.len();
        let keys: BTreeSet<u32> = now.keys().chain(o.holds.keys()).copied().collect();
        // (What moves slowly and spread, the films' weight and the cells
        // reweighed, moves its component's load; a blow, a stack's too.)
        let mut slow: BTreeSet<u32> = std::mem::take(&mut o.graph.reweighed).into_iter().collect();
        if let Some(films) = films {
            slow.extend(o.set_films(films));
        }
        let mut changed: Vec<u32> = slow.iter().copied().collect();
        for i in keys {
            let f = now.get(&i).copied().unwrap_or(0.0);
            let mut h = o.holds.get(&i).copied().unwrap_or_default();
            h.answer(f, theta);
            let x = h.x.max(0.0);
            if x >= h.peak || step >= h.until {
                (h.peak, h.until) = (x, step + hold);
            }
            let held = h.peak;
            if held > 0.0 || (h.x - f).hypot(h.w) > AT_REST_N {
                o.holds.insert(i, h);
            } else {
                o.holds.remove(&i);
            }
            if let Some(st) = o.graph.stacks.get_mut(i)
                && st.contact != held
            {
                st.contact = held;
                changed.push(i);
                slow.remove(&i);
            }
        }
        changed.sort_unstable();
        changed.dedup();
        // (What changed by enough: checked at once, scaled, and solved
        // again; a grounded stack checked alone.)
        let mut struck: BTreeSet<u32> = BTreeSet::new();
        let mut moved: BTreeSet<u32> = BTreeSet::new();
        let mut pressed_on: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for i in changed {
            let Some(st) = o.graph.stacks.get(i) else {
                continue;
            };
            let load = st.load();
            let over = (load - st.solved).abs() > STACK_SHARE * st.solved.abs();
            if st.grounded {
                if over {
                    o.graph.lone.insert(i);
                    if let Some(st) = o.graph.stacks.get_mut(i) {
                        st.solved = load;
                    }
                }
            } else if st.comp != super::graph::NONE {
                pressed_on.entry(st.comp).or_default().push(i);
                if over && !slow.contains(&i) {
                    struck.insert(st.comp);
                } else {
                    moved.insert(st.comp);
                }
            }
        }
        struck.extend(o.graph.moved_by_enough(moved.difference(&struck)));
        for c in struck {
            o.strike(
                c,
                pressed_on.get(&c).map_or(&[][..], Vec::as_slice),
                (s, owner, gap_layers),
            );
        }
        pressed
    }
}

impl<K: Key> Physics<K> {
    /// `owner`'s films' weight on its stacks, read again at most each heat
    /// tick while they change: none if not due.
    fn films_due(&mut self, owner: Owner) -> Option<BTreeMap<u32, f64>> {
        let every = u64::from(self.rates.heat_every.max(1));
        (self.load.steps.is_multiple_of(every) && self.load.wet.remove(&owner))
            .then(|| self.film_weights(owner))
    }

    /// The weight of `owner`'s films on each of its stacks (N): each film
    /// cell's on the stack under its floor voxel.
    pub(crate) fn film_weights(&self, owner: Owner) -> BTreeMap<u32, f64> {
        let g = f64::from(self.core.gravity().length());
        let mut out = BTreeMap::new();
        let (Some(object), Some(o)) = (self.object(owner), self.load.graphs.get(&owner)) else {
            return out;
        };
        for (key, b) in object.layers().films.bricks() {
            for (i, f) in b.iter().enumerate() {
                let kg = self.film_kg(f);
                if kg <= 0.0 {
                    continue;
                }
                let i = i as i32;
                let p = IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z);
                if let Some(s) = o.graph.stack_bearing(object, p) {
                    *out.entry(s).or_insert(0.0) += kg * g;
                }
            }
        }
        out
    }
}

impl super::Owned {
    /// Component `c` struck (its stacks `pressed`; voxels `s` on a side, of
    /// `owner`, gaps `gap_layers` cells): checked at once on its last
    /// answer scaled to its load now, and solved again.
    fn strike(&mut self, c: u32, pressed: &[u32], (s, owner, gap_layers): (f64, Owner, i32)) {
        let sc = f64::from(self.graph.n) * s;
        let mut stand = super::Stand::default();
        let Some(comp) = self.graph.comps.get(&c) else {
            return;
        };
        let stacks = comp.stacks.clone();
        let solved = comp.solved;
        let total: f64 = stacks
            .iter()
            .filter_map(|j| self.graph.stacks.get(*j))
            .map(|s| s.load())
            .sum();
        if solved > 0.0 && total.is_finite() {
            let scale = total / solved;
            for j in &stacks {
                if let Some(s) = self.graph.stacks.get_mut(*j) {
                    s.phi *= scale;
                    s.solved = s.load();
                }
            }
        }
        let mut most = 1.0;
        let settled = self
            .graph
            .comps
            .get(&c)
            .is_some_and(|comp| comp.iterations == 0);
        if let Some(comp) = self.graph.comps.get_mut(&c) {
            most = if solved > 0.0 { total / solved } else { 1.0 };
            comp.solved = total;
        }
        self.graph.dirty.insert(c);
        // (Scaled by k ≥ 1, what a stack not pressed carries, and each
        // link, is at most k times what it was: weights stay, what
        // links bring scales. So a component whose worst so scaled is
        // under 1 can give only at the stacks pressed: those checked
        // alone. Its span sagging scales too: every link's moment k
        // times, so the same hinge (the most bent over), the same span
        // (supports are by stiffness), the same length (the descent
        // follows φ's order), and a pull k times; and no link not bent
        // over is now (each under 1 scaled), so no other span sags. So a
        // sag whose utilisation so scaled is under 1 still holds: its
        // pull scaled, and the pressed stacks checked with it. A solve
        // half made is judged whole.)
        let worst = self.graph.comps.get(&c).and_then(|comp| comp.worst);
        let k = most.max(1.0);
        let bound = worst.map(|w| f64::from(w) * k);
        let sag = self
            .graph
            .sags
            .get(&c)
            .map(|sg| (sg.gives, f64::from(sg.u) * k));
        let sag_holds = sag.is_none_or(|(gives, u)| !gives && u <= 1.0);
        if settled && sag_holds && bound.is_some_and(|b| b <= 1.0) {
            if let Some(comp) = self.graph.comps.get_mut(&c) {
                comp.worst = bound.map(|b| b as f32);
            }
            if let Some(sg) = self.graph.sags.get_mut(&c) {
                sg.pull *= k;
                sg.u = (f64::from(sg.u) * k) as f32;
                sg.bent = (f64::from(sg.bent) * k) as f32;
            }
            for i in pressed {
                self.graph.axial(*i, sc);
                let (found, _) = super::check(
                    &self.graph,
                    Found::Stack(*i),
                    (owner, gap_layers),
                    &mut stand,
                );
                self.found(Found::Stack(*i), found);
            }
            return;
        }
        let found = self
            .graph
            .judge(c, (s, sc), (owner, gap_layers), &mut stand);
        self.found(Found::Comp(c), found);
    }
}

impl super::Owned {
    /// The films' weight on each stack (N) set: the stacks it changed.
    pub(super) fn set_films(&mut self, films: BTreeMap<u32, f64>) -> Vec<u32> {
        let all: BTreeSet<u32> = films.keys().chain(self.films.keys()).copied().collect();
        let mut changed = Vec::new();
        for i in all {
            let w = films.get(&i).copied().unwrap_or(0.0);
            if let Some(st) = self.graph.stacks.get_mut(i)
                && st.film != w
            {
                st.film = w;
                changed.push(i);
            }
        }
        self.films = films;
        changed
    }
}

impl super::graph::Graph {
    /// Of components `moved` (their stacks' loads moved), those whose
    /// whole load moved past `COMP_SHARE` of their last solve's.
    fn moved_by_enough<'a>(&self, moved: impl Iterator<Item = &'a u32>) -> Vec<u32> {
        let mut out = Vec::new();
        for c in moved {
            let Some(comp) = self.comps.get(c) else {
                continue;
            };
            let total: f64 = comp
                .stacks
                .iter()
                .filter_map(|j| self.stacks.get(*j))
                .map(|s| s.load())
                .sum();
            if (total - comp.solved).abs() > COMP_SHARE * comp.solved.abs() {
                out.push(*c);
            }
        }
        out
    }

    /// The stack that bears what presses on voxel `p` of `object`: the
    /// stack holding its cell, or, through the matter under it (weight
    /// only: contents, glass, a wall), the first stack it rests on. None
    /// if no matter is there or the matter under it ends over air (it
    /// rests on nothing stood: a push there loads no floor).
    pub(crate) fn stack_bearing(
        &self,
        object: &voxphys_matter::Object,
        mut p: IVec3,
    ) -> Option<u32> {
        let ids = self.columns.get(&self.column_of(p))?;
        let bottom = ids
            .first()
            .and_then(|i| self.stacks.get(*i))
            .map(|s| s.z0)?;
        while object.get(p).is_some() {
            let cz = p.z.div_euclid(self.n);
            if cz < bottom {
                return None;
            }
            let holding = ids.iter().copied().find(|i| {
                self.stacks
                    .get(*i)
                    .is_some_and(|s| s.z0 <= cz && cz <= s.z1())
            });
            if holding.is_some() {
                return holding;
            }
            p -= IVec3::Z;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{FLOOR_PERIOD_S, Hold};

    /// A floor answers a blow by its impulse times `ω` (less its damping
    /// over a quarter period, ~8 %), not by the push over the step; and a
    /// load put on at once by up to twice it, settling to it.
    #[test]
    fn a_floor_answers_a_blow_by_its_impulse_and_a_load_by_up_to_twice_it() {
        let dt = 1.0 / 120.0;
        let omega = std::f64::consts::TAU / FLOOR_PERIOD_S;
        let theta = omega * dt;
        let peak = |push: &dyn Fn(usize) -> f64, steps: usize| {
            let mut h = Hold::default();
            let mut most = 0.0_f64;
            for k in 0..steps {
                h.answer(push(k), theta);
                most = most.max(h.x);
            }
            (most, h.x)
        };
        let impulse = 1.0e6;
        let (most, _) = peak(&|k| if k == 0 { impulse / dt } else { 0.0 }, 120);
        assert!((most / (impulse * omega) - 1.0).abs() < 0.1, "{most}");
        let (most, last) = peak(&|_| 1.0e6, 120 * 20);
        assert!(
            (most / 2.0e6 - 1.0).abs() < 0.1 && (last / 1.0e6 - 1.0).abs() < 0.01,
            "{most} {last}"
        );
    }
}
