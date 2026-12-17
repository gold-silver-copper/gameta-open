//! The solve of a component (§9.3): `Σ_j c_ij (φ_i − φ_j) = W_i` with
//! `φ = 0` on grounded stacks, by conjugate gradients with a Jacobi
//! preconditioner, warm started; then what it carries, read from `φ`: the
//! shear in each link, the moment along the load's path, the axial force
//! down each stack, and each one's utilisation.

use super::graph::{Graph, Link};

/// The solve stops at a residual under this share of the component's load
/// (estimated: demands within 1 %).
pub(crate) const TOLERANCE: f64 = 1e-3;
/// The most iterations a component is given in all: the last answer then
/// stands.
pub(crate) const MOST_ITERATIONS: u32 = 400;

/// Stacks whose links are within this of each other's stiffness read as one
/// plate; past it, what lies along the stiffer is read its share of its
/// moment, not all of it (estimated: a beam in a slab against a girder).
const ONE_PLATE: f64 = 10.0;

/// A component's system: its stacks' loads, the diagonal, and each row's
/// neighbours within it (local index, conductance), flattened.
pub(crate) struct System {
    load: Vec<f64>,
    diag: Vec<f64>,
    start: Vec<usize>,
    next: Vec<(usize, f64)>,
}

impl System {
    pub(crate) fn of(graph: &Graph, stacks: &[u32]) -> Self {
        let mut s = System {
            load: Vec::new(),
            diag: Vec::new(),
            start: vec![0],
            next: Vec::new(),
        };
        for id in stacks {
            let Some(stack) = graph.stacks.get(*id) else {
                s.push(0.0, 0.0);
                continue;
            };
            let mut diag = 0.0;
            for l in &stack.links {
                let Some(link) = graph.links.get(*l) else {
                    continue;
                };
                diag += link.c;
                let other = link.other(*id);
                if let Ok(j) = stacks.binary_search(&other) {
                    s.next.push((j, link.c));
                }
            }
            s.push(stack.load(), diag);
        }
        s
    }

    fn push(&mut self, load: f64, diag: f64) {
        self.load.push(load);
        self.diag.push(diag);
        self.start.push(self.next.len());
    }

    /// The work an iteration is (cell updates).
    pub(crate) fn cost(&self) -> usize {
        self.load.len() + self.next.len()
    }

    fn times(&self, x: &[f64], out: &mut [f64]) {
        let rows = self.start.windows(2).zip(&self.diag).zip(x);
        for (o, ((ends, d), xi)) in out.iter_mut().zip(rows) {
            let (a, b) = (
                ends.first().copied().unwrap_or(0),
                ends.last().copied().unwrap_or(0),
            );
            let near: f64 = self
                .next
                .get(a..b)
                .unwrap_or_default()
                .iter()
                .map(|(j, c)| c * x.get(*j).copied().unwrap_or(0.0))
                .sum();
            *o = d * xi - near;
        }
    }

    /// `x` (warm) improved by at most `most` iterations; gives how many it
    /// took and whether it converged. A step that makes a NaN leaves the
    /// last answer.
    pub(crate) fn solve(&self, x: &mut [f64], most: u32) -> (u32, bool) {
        let len = self.load.len();
        let tol = TOLERANCE * self.load.iter().map(|w| w.abs()).sum::<f64>();
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
        let inv: Vec<f64> = self
            .diag
            .iter()
            .map(|d| if *d > 0.0 { 1.0 / d } else { 0.0 })
            .collect();
        let mut r = vec![0.0; len];
        self.times(x, &mut r);
        for (r, b) in r.iter_mut().zip(&self.load) {
            *r = b - *r;
        }
        let mut p: Vec<f64> = r.iter().zip(&inv).map(|(r, m)| r * m).collect();
        let mut rz = dot(&r, &p);
        let mut rr = dot(&r, &r);
        let mut ap = vec![0.0; len];
        for k in 0..most {
            if rr.sqrt() <= tol {
                return (k, true);
            }
            self.times(&p, &mut ap);
            let alpha = rz / dot(&p, &ap);
            if !alpha.is_finite() || x.iter().zip(&p).any(|(x, p)| !(x + alpha * p).is_finite()) {
                return (k, false);
            }
            for (x, p) in x.iter_mut().zip(&p) {
                *x += alpha * p;
            }
            let (was, mut now) = (rz, 0.0);
            rr = 0.0;
            for ((r, a), m) in r.iter_mut().zip(&ap).zip(&inv) {
                *r -= alpha * a;
                rr += *r * *r;
                now += *r * *r * m;
            }
            rz = now;
            let beta = if was > 0.0 { rz / was } else { 0.0 };
            for ((p, r), m) in p.iter_mut().zip(&r).zip(&inv) {
                *p = r * m + beta * *p;
            }
        }
        (most, rr.sqrt() <= tol)
    }
}

impl Graph {
    /// What component `id` carries, read from its `φ`: the moment of each of
    /// its stacks along the load's path (stacks taken in rising `φ`), the
    /// shear and moment of each link, the axial force down each of its
    /// stacks, and every utilisation; the grounded ones beside them are
    /// left to be checked alone (`Graph::lone`).
    pub(crate) fn carry(&mut self, id: u32, s: f64) {
        let Some(stacks) = self.comps.get(&id).map(|c| c.stacks.clone()) else {
            return;
        };
        let sc = f64::from(self.n) * s;
        let phi = |g: &Graph, i: u32| {
            g.stacks
                .get(i)
                .map_or(0.0, |s| if s.grounded { 0.0 } else { s.phi })
        };
        let mut order = stacks.clone();
        order.sort_by(|a, b| phi(self, *a).total_cmp(&phi(self, *b)).then(a.cmp(b)));
        for i in order {
            let Some(stack) = self.stacks.get(i) else {
                continue;
            };
            let (pi, mut out, mut sum) = (stack.phi, 0.0, 0.0);
            for l in &stack.links {
                let Some(link) = self.links.get(*l) else {
                    continue;
                };
                let j = link.other(i);
                let pj = phi(self, j);
                if pj < pi {
                    let v = link.c * (pi - pj);
                    let mj = self
                        .stacks
                        .get(j)
                        .map_or(0.0, |s| if s.grounded { 0.0 } else { s.moment });
                    out += v;
                    sum += v * (mj * self.shared(link, j) + v * sc);
                }
            }
            if let Some(stack) = self.stacks.get_mut(i) {
                stack.moment = if out > 0.0 { sum / out } else { 0.0 };
            }
        }
        let mut near: Vec<u32> = stacks.clone();
        for i in &stacks {
            let links = self
                .stacks
                .get(*i)
                .map(|s| s.links.clone())
                .unwrap_or_default();
            for l in links {
                let Some(link) = self.links.get(l).copied() else {
                    continue;
                };
                let (pa, pb) = (phi(self, link.a), phi(self, link.b));
                let moment = |g: &Graph, k: u32| {
                    g.stacks
                        .get(k)
                        .map_or(0.0, |s| if s.grounded { 0.0 } else { s.moment })
                };
                let m = 0.5 * (moment(self, link.a) + moment(self, link.b));
                let v = link.c * (pa - pb);
                let u = utilisation(v.abs(), link.shear).max(utilisation(m, link.bend));
                if let Some(k) = self.links.get_mut(l) {
                    (k.v, k.m, k.u) = (v, m, u);
                }
                near.push(link.other(*i));
            }
        }
        near.sort_unstable();
        near.dedup();
        // (A grounded stack beside it carries every component it meets:
        // its axial is read once a step, alone, after them all.)
        for i in near {
            if self.stacks.get(i).is_some_and(|s| s.grounded) {
                self.lone.insert(i);
            } else {
                self.axial(i, sc);
            }
        }
    }

    /// The share of stack `j`'s moment `link` is read: what bends beside a
    /// beam shares its curvature, not its moment, so a plate along a girder
    /// takes the girder's moment only as far as it is as stiff; in line,
    /// statics hands the moment on whatever the section. Beside means at
    /// the plate's own height: a tall stack's other storeys, stiff and cold,
    /// are no girder to a hot floor.
    fn shared(&self, link: &Link, j: u32) -> f64 {
        if !self.plates_share {
            return 1.0;
        }
        let links = self.stacks.get(j).map_or(&[][..], |s| s.links.as_slice());
        let level = links
            .iter()
            .filter_map(|l| self.links.get(*l))
            .filter(|k| k.z0 <= link.z1 && link.z0 <= k.z1);
        let (c, axis) = level.fold(
            (0.0, link.axis),
            |m, k| if k.c > m.0 { (k.c, k.axis) } else { m },
        );
        if axis == link.axis {
            1.0
        } else {
            (ONE_PLATE * link.c / c.max(1e-30)).min(1.0)
        }
    }

    /// The axial force down stack `i` (cells `sc` m a side), from its top:
    /// what other owners press on it, its cells' weight, and what each link
    /// brings in (`c (φ_j − φ_i)`, shared over the cells the link spans);
    /// each cell's utilisation, crushed or pulled, and in buckling over its
    /// segment, with the moment of any span sagging from it (§9.7).
    pub(crate) fn axial(&mut self, i: u32, sc: f64) {
        let phi = |g: &Graph, k: u32| {
            g.stacks
                .get(k)
                .map_or(0.0, |s| if s.grounded { 0.0 } else { s.phi })
        };
        let Some(stack) = self.stacks.get(i) else {
            return;
        };
        let pi = phi(self, i);
        let mut inflow = vec![0.0; stack.cells.len()];
        for l in &stack.links {
            let Some(link) = self.links.get(*l) else {
                continue;
            };
            let q = link.c * (phi(self, link.other(i)) - pi);
            let cells = (link.z1 - link.z0 + 1).max(1) as f64;
            for cz in link.z0..=link.z1 {
                if let Some(f) = usize::try_from(cz - stack.z0)
                    .ok()
                    .and_then(|k| inflow.get_mut(k))
                {
                    *f += q / cells;
                }
            }
        }
        let mut restrained = vec![false; stack.cells.len()];
        for k in stack
            .links
            .iter()
            .filter_map(|l| self.links.get(*l))
            .filter(|k| k.c > 0.0)
        {
            for cz in k.z0.max(stack.z0)..=k.z1.min(stack.z1()) {
                if let Some(r) = usize::try_from(cz - stack.z0)
                    .ok()
                    .and_then(|i| restrained.get_mut(i))
                {
                    *r = true;
                }
            }
        }
        let pulls = self.pulls_on(i);
        let Some(stack) = self.stacks.get_mut(i) else {
            return;
        };
        let mut n = stack.contact + stack.film;
        for (cell, q) in stack.cells.iter_mut().zip(inflow).rev() {
            n += cell.weight + q;
            cell.inflow = q;
            cell.axial = n;
            cell.u = if n >= 0.0 {
                utilisation(n, cell.squash)
            } else {
                utilisation(-n, cell.pull)
            };
        }
        buckling(stack, &restrained, sc);
        for pull in pulls {
            interaction(stack, pull, sc);
        }
    }

    /// Stack `i`'s utilisations read again on its last answer (its cells'
    /// and its links' capacities changed, not what they carry). Gives the
    /// most of them.
    pub(crate) fn rescore(&mut self, i: u32, sc: f64) -> f32 {
        self.axial(i, sc);
        let Some(stack) = self.stacks.get(i) else {
            return 0.0;
        };
        let mut worst = stack.cells.iter().map(|c| c.u).fold(0.0, f32::max);
        for l in stack.links.clone() {
            if let Some(k) = self.links.get_mut(l) {
                k.u = utilisation(k.v.abs(), k.shear).max(utilisation(k.m, k.bend));
            }
            // (A ductile link bent over is a pin or a sag, not failing.)
            if !self.bent_over(l) {
                worst = worst.max(self.links.get(l).map_or(0.0, |k| k.u));
            }
        }
        worst
    }

    /// The pulls of the spans sagging from stack `i`: each link's cells
    /// `z0..=z1`, its axis, and the pull (N).
    fn pulls_on(&self, i: u32) -> Vec<(i32, i32, u8, f64)> {
        let mut out = Vec::new();
        for sag in self.sags.values().filter(|s| !s.gives) {
            for (l, j) in &sag.supports {
                if *j == i
                    && let Some(k) = self.links.get(*l)
                {
                    out.push((k.z0, k.z1, k.axis, sag.pull));
                }
            }
        }
        out
    }
}

/// The pin below segment `a..=b` of `stack` and the one above (in cells):
/// the stack's foot or top face, or a restraint's middle.
fn pins(stack: &super::graph::Stack, (a, b): (i32, i32)) -> (f64, f64) {
    let (z0, z1) = (stack.z0, stack.z1());
    let lower = if a == z0 {
        f64::from(z0)
    } else {
        f64::from(a) - 0.5
    };
    let upper = if b == z1 {
        f64::from(z1 + 1)
    } else {
        f64::from(b) + 1.5
    };
    (lower, upper)
}

/// A span sagging from `stack` at cells `z0..=z1` pulls it along `axis`
/// with `h` (N): each segment beside them takes `M = h ℓ/4` (a point load
/// at mid-height of its length `ℓ` between pins), and its cells' buckling
/// utilisation becomes `N/N_b + M/M_p` (EN 1993-1-1 §6.3.3, linear) where
/// that is more.
fn interaction(stack: &mut super::graph::Stack, (z0, z1, axis, h): (i32, i32, u8, f64), sc: f64) {
    let axis = usize::from(axis.min(1));
    for z in [z0 - 1, z1 + 1] {
        let Some((a, b)) = stack.cell(z).and_then(|c| c.segment) else {
            continue;
        };
        let (lower, upper) = pins(stack, (a, b));
        let m = h * (upper - lower) * sc / 4.0;
        let mp = (a..=b)
            .filter_map(|z| stack.cell(z))
            .filter_map(|c| c.mp.get(axis).copied())
            .filter(|m| *m > 0.0)
            .fold(f64::MAX, f64::min);
        let bent = utilisation(m, if mp == f64::MAX { 0.0 } else { mp });
        for z in a..=b {
            if let Some(c) = stack.cell_mut(z) {
                let pressed = if c.axial > 0.0 {
                    utilisation(c.axial, c.nb)
                } else {
                    0.0
                };
                c.buckle = c.buckle.max(pressed + bent);
                c.u = c.u.max(c.buckle);
            }
        }
    }
}

/// Each segment of `stack` between restraints (`restrained`, by cell: a
/// link with `c > 0` holds it sideways; the stack's ends are pins too),
/// checked in buckling (EN 1993-1-2 §4.2.3.2): its cells' buckling
/// utilisation, and their segment.
fn buckling(stack: &mut super::graph::Stack, restrained: &[bool], sc: f64) {
    let (z0, z1) = (stack.z0, stack.z1());
    let mut cz = z0;
    while cz <= z1 {
        let at = |z: i32| restrained.get((z - z0) as usize).copied().unwrap_or(true);
        if at(cz) {
            if let Some(c) = stack.cell_mut(cz) {
                (c.buckle, c.segment, c.nb) = (0.0, None, 0.0);
            }
            cz += 1;
            continue;
        }
        let a = cz;
        while cz < z1 && !at(cz + 1) {
            cz += 1;
        }
        let b = cz;
        cz += 1;
        let (lower, upper) = pins(stack, (a, b));
        let cells = || (a..=b).filter_map(|z| stack.cell(z));
        let Some(weakest) = cells()
            .filter(|c| c.squash > 0.0)
            .min_by(|p, q| p.squash.total_cmp(&q.squash))
        else {
            continue;
        };
        let ei = cells()
            .map(|c| c.ei)
            .filter(|e| *e > 0.0)
            .fold(f64::MAX, f64::min);
        let chi = reduction(
            (
                weakest.squash,
                if ei == f64::MAX { 0.0 } else { ei },
                (upper - lower) * sc,
            ),
            (weakest.yield_pa, weakest.brittle),
        );
        let nb = chi * weakest.squash;
        for z in a..=b {
            if let Some(c) = stack.cell_mut(z) {
                c.buckle = if c.axial > 0.0 {
                    utilisation(c.axial, nb)
                } else {
                    0.0
                };
                (c.segment, c.nb) = (Some((a, b)), nb);
                c.u = c.u.max(c.buckle);
            }
        }
    }
}

/// The buckling reduction `χ` of a segment that takes `n_pl` (N) squashed,
/// of flexural stiffness `ei` (N·m²) and length `l` (m) between pins, cold
/// yield `yield_pa` (Pa), brittle or not (EN 1993-1-2 §4.2.3.2):
/// `λ̄_θ = √(N_pl,θ / N_cr,θ)`, which is `λ̄ √(k_y/k_E)` for one row;
/// `φ = ½(1 + α λ̄ + λ̄²)`, `χ = 1/(φ + √(φ² − λ̄²))`, with `α = 0.65
/// √(235/f_y)` (0.49 brittle: curve c, estimated). Stocky (`λ̄_θ ≤ 0.2`):
/// 1, buckling ignored (EN 1993-1-1 §6.3.1.2(4)).
pub(crate) fn reduction((n_pl, ei, l): (f64, f64, f64), (yield_pa, brittle): (f64, bool)) -> f64 {
    if n_pl <= 0.0 || l <= 0.0 {
        return 1.0;
    }
    if ei <= 0.0 {
        return 0.0;
    }
    let n_cr = std::f64::consts::PI.powi(2) * ei / (l * l);
    let lambda = (n_pl / n_cr).sqrt();
    if !lambda.is_finite() || lambda <= 0.2 {
        return 1.0;
    }
    let alpha = if brittle || yield_pa <= 0.0 {
        0.49
    } else {
        0.65 * (235e6 / yield_pa).sqrt()
    };
    let phi = 0.5 * (1.0 + alpha * lambda + lambda * lambda);
    let chi = 1.0 / (phi + (phi * phi - lambda * lambda).max(0.0).sqrt());
    if chi.is_finite() {
        chi.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Demand over capacity: nought where nothing is asked, or nothing is
/// stated of the capacity (none, 0, is not checked).
pub(crate) fn utilisation(demand: f64, capacity: f64) -> f32 {
    if demand <= 0.0 || capacity <= 0.0 || capacity == f64::MAX {
        0.0
    } else {
        (demand / capacity) as f32
    }
}
