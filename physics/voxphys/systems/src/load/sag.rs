//! A ductile span bent past its plastic moment sags (§9.7 of the design):
//! it hangs from its supports as a cable of sag `δ = L/16` (estimated:
//! NIST NCSTAR 1 reports about 1 m over 18 m), carrying its load as before
//! with a pull `T = M/δ` (`2wL` for a uniform strip), which pulls each
//! support inward and which its hinge and its supports' connections must
//! take, or the span is let go.

use std::collections::BTreeSet;

use glam::IVec3;

use super::graph::Graph;
use super::solve::utilisation;

/// The sag of a hanging span over its length (estimated, NIST NCSTAR 1).
const SAG: f64 = 1.0 / 16.0;
/// A stack whose links are this much stiffer than the hinge's carries the
/// span (a beam under a slab): it is a support.
const STIFFER: f64 = 4.0;

/// A span sagging, as `Physics::sags` tells it: whose, a voxel of each of
/// its stacks, its sag (m) and its pull on each support (N, over a strip a
/// cell wide).
#[derive(Debug, Clone, PartialEq)]
pub struct Sag {
    pub owner: crate::Owner,
    pub stacks: Vec<IVec3>,
    pub sag_m: f32,
    pub pull_n: f32,
}

/// A component's span sagging: its hinge (the link bent most over its
/// plastic moment), its stacks, the links it hangs from with the support
/// at each one's far end, its length along the load's path (m), its pull
/// (N), and that pull over the least of what its hinge takes pulled and
/// its supports' links take sheared.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sagging {
    pub(crate) hinge: u32,
    pub(crate) span: Vec<u32>,
    pub(crate) supports: Vec<(u32, u32)>,
    pub(crate) length: f64,
    pub(crate) pull: f64,
    pub(crate) u: f32,
    /// How far over its plastic moment its hinge is bent (`M / M_p`).
    pub(crate) bent: f32,
    /// Its hinge's pull governs (else its supports' shear).
    pub(crate) torn: bool,
    /// One side of its hinge no support holds: that side drops, its
    /// yield line (`supports`) bent through.
    pub(crate) drops: bool,
    /// It is let go (its pull is over what holds it): it pulls nothing.
    pub(crate) gives: bool,
    /// The links its hinge's strip hangs from: where each side of the
    /// hinge's path down the load reaches a support (a flap's: none).
    pub(crate) anchors: Vec<u32>,
}

impl Graph {
    /// Whether link `l` is ductile and bent past its plastic moment, more
    /// than it is sheared: it does not break (it sags, or at a grounded
    /// stack it is the pin the solve takes it for).
    pub(crate) fn bent_over(&self, l: u32) -> bool {
        self.links.get(l).is_some_and(|k| {
            let bent = utilisation(k.m, k.bend);
            !k.brittle && bent > 1.0 && bent >= utilisation(k.v.abs(), k.shear)
        })
    }

    /// Whether link `l` is bent over between two stacks not grounded: a
    /// span sags there.
    fn sagging(&self, l: u32) -> bool {
        let grounded = |i: u32| self.stacks.get(i).is_none_or(|s| s.grounded);
        self.bent_over(l)
            && self
                .links
                .get(l)
                .is_some_and(|k| !grounded(k.a) && !grounded(k.b))
    }

    /// The span of component `id` sagging in its last answer (cells `sc` m
    /// a side), if one does: the stacks reached from its hinge without
    /// passing a support (a grounded stack, or one whose links are on the
    /// mean 4× stiffer than the link it is reached by), and the links into
    /// those supports.
    pub(crate) fn sag(&self, id: u32, sc: f64) -> Option<Sagging> {
        let comp = self.comps.get(&id)?;
        // (A link met twice, from both its stacks, is the same candidate:
        // the most bent, least id among equals, needs no sorted list.)
        let links = comp.stacks.iter().flat_map(|i| {
            self.stacks
                .get(*i)
                .map(|s| s.links.as_slice())
                .unwrap_or_default()
        });
        let bent = |l: &u32| self.links.get(*l).map_or(0.0, |k| utilisation(k.m, k.bend));
        let hinge = links
            .copied()
            .filter(|l| self.sagging(*l))
            .max_by(|a, b| bent(a).total_cmp(&bent(b)).then(b.cmp(a)))?;
        let k = *self.links.get(hinge)?;
        // (Whether stack `j`, reached by a link of conductance `c`, holds
        // the span up.)
        let support = |j: u32, c: f64| {
            self.stacks.get(j).is_none_or(|s| {
                let (sum, n) = s
                    .links
                    .iter()
                    .filter_map(|l| self.links.get(*l))
                    .fold((0.0, 0usize), |(sum, n), l| (sum + l.c, n + 1));
                s.grounded || sum / n.max(1) as f64 >= STIFFER * c
            })
        };
        // (Marks by stack id, not ordered sets: a span may be most of a
        // tower's floors, walked at every judge.)
        let mut within = Marks::new(self.stacks.slots());
        within.set(k.a);
        within.set(k.b);
        let mut span: Vec<u32> = vec![k.a, k.b];
        let mut supports: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut todo: Vec<u32> = vec![k.a, k.b];
        while let Some(i) = todo.pop() {
            for l in self
                .stacks
                .get(i)
                .map(|s| s.links.as_slice())
                .unwrap_or_default()
            {
                let Some(by) = self.links.get(*l) else {
                    continue;
                };
                let j = by.other(i);
                if within.has(j) {
                    continue;
                }
                if support(j, by.c) {
                    supports.insert((*l, j));
                } else if within.set(j) {
                    span.push(j);
                    todo.push(j);
                }
            }
        }
        span.sort_unstable();
        span.dedup();
        if let Some(free) = self.flap(&k, (&span, &within), &supports)? {
            // (A part no two supports hold turns down about its yield
            // line: a cantilever bent past its plastic moment at its root
            // does not hang, it drops, from the links bent over round it.)
            let line: Vec<(u32, u32)> = free
                .iter()
                .flat_map(|i| {
                    let s = self
                        .stacks
                        .get(*i)
                        .map(|s| s.links.as_slice())
                        .unwrap_or_default();
                    s.iter().map(move |l| (*l, *i))
                })
                .filter_map(|(l, i)| self.links.get(l).map(|by| (l, by.other(i))))
                .filter(|(_, j)| !free.contains(j))
                .collect();
            let bent = bent(&hinge);
            return Some(Sagging {
                hinge,
                span: free.into_iter().collect(),
                supports: line,
                length: sc,
                pull: 0.0,
                u: bent,
                bent,
                torn: false,
                drops: true,
                gives: false,
                anchors: Vec::new(),
            });
        }
        let ((na, ea), (nb, eb)) = (
            self.descent(k.a, hinge, &support),
            self.descent(k.b, hinge, &support),
        );
        let length = (na + nb + 1) as f64 * sc;
        let anchors: Vec<u32> = ea.into_iter().chain(eb).collect();
        let moment = |j: u32| {
            self.stacks
                .get(j)
                .map_or(0.0, |s| if s.grounded { 0.0 } else { s.moment })
        };
        let m = moment(k.a).max(moment(k.b)).max(k.m);
        if length <= 0.0 {
            return None;
        }
        let pull = m / (SAG * length);
        let torn = utilisation(pull, k.pull);
        let sheared = anchors
            .iter()
            .filter_map(|l| self.links.get(*l))
            .map(|l| utilisation(pull, l.shear))
            .fold(0.0, f32::max);
        Some(Sagging {
            hinge,
            span,
            supports: supports.into_iter().collect(),
            length,
            pull,
            u: torn.max(sheared),
            bent: bent(&hinge),
            torn: torn >= sheared,
            drops: false,
            gives: false,
            anchors,
        })
    }

    /// What hinge `k` does to its `span` (held by `supports`), cut into
    /// parts by the links bent past their plastic moment: nothing, if its
    /// two sides are one part (a slab bent over at one place and whole
    /// round it carries by bending round the hinge, as a plate does:
    /// yield-line theory, no mechanism); else, if a side of it is in a
    /// group of parts no support holds that meets at most one part a
    /// support holds, that group (a flap: it turns down about its yield
    /// line); else nothing more (it hangs between its supports).
    #[allow(clippy::option_option)]
    fn flap(
        &self,
        k: &super::graph::Link,
        (span, within): (&[u32], &Marks),
        supports: &BTreeSet<(u32, u32)>,
    ) -> Option<Option<BTreeSet<u32>>> {
        let near = |i: u32| {
            let s = self
                .stacks
                .get(i)
                .map(|s| s.links.as_slice())
                .unwrap_or_default();
            s.iter()
                .filter_map(move |l| self.links.get(*l).map(|by| (*l, by.other(i))))
        };
        // (Each stack's part: the stacks joined to it across links not
        // bent over.)
        let mut part = Parts::new(self.stacks.slots());
        let mut parts: Vec<Vec<u32>> = Vec::new();
        for start in span {
            if part.get(*start).is_some() {
                continue;
            }
            let id = parts.len();
            part.set(*start, id);
            let (mut todo, mut these) = (vec![*start], vec![*start]);
            while let Some(i) = todo.pop() {
                for (l, j) in near(i) {
                    if within.has(j) && part.get(j).is_none() && !self.bent_over(l) {
                        part.set(j, id);
                        todo.push(j);
                        these.push(j);
                    }
                }
            }
            parts.push(these);
        }
        let (a, b) = (part.get(k.a)?, part.get(k.b)?);
        if a == b {
            return None;
        }
        let held: BTreeSet<usize> = supports
            .iter()
            .filter_map(|(l, j)| self.links.get(*l).map(|by| by.other(*j)))
            .filter_map(|i| part.get(i))
            .collect();
        for from in [a, b] {
            if held.contains(&from) {
                continue;
            }
            // (The group of parts no support holds round it, and the held
            // parts it meets.)
            let (mut group, mut meets) = (BTreeSet::from([from]), BTreeSet::new());
            let mut todo = vec![from];
            while let Some(p) = todo.pop() {
                for i in parts.get(p).map(Vec::as_slice).unwrap_or_default() {
                    for (_, j) in near(*i) {
                        let Some(q) = part.get(j) else { continue };
                        if held.contains(&q) {
                            meets.insert(q);
                        } else if group.insert(q) {
                            todo.push(q);
                        }
                    }
                }
            }
            if meets.len() <= 1 {
                let stacks = group
                    .iter()
                    .filter_map(|p| parts.get(*p))
                    .flatten()
                    .copied();
                return Some(Some(stacks.collect()));
            }
        }
        Some(None)
    }

    /// Whether the span sagging in component `comp` hangs as it did after
    /// only the capacities of its stacks `warmed` moved (what it carries has
    /// not): its hinge still sagging and bent over at least as much as it
    /// was (the links not warmed were bent less), none of the warmed links
    /// now bent over between stacks not grounded as much as it, so its
    /// hinge, span, length and pull are as they were; and that pull still
    /// held by the hinge and its supports' links as they are now. Then its
    /// utilisation is written over, and it need not be judged whole.
    pub(crate) fn sag_holds(&mut self, comp: u32, warmed: &[u32]) -> bool {
        let Some(sg) = self.sags.get(&comp).filter(|sg| !sg.gives) else {
            return false;
        };
        let bent = |l: u32| self.links.get(l).map_or(0.0, |k| utilisation(k.m, k.bend));
        let most = bent(sg.hinge);
        if most < sg.bent || !self.sagging(sg.hinge) {
            return false;
        }
        for i in warmed {
            for l in self
                .stacks
                .get(*i)
                .map(|s| s.links.as_slice())
                .unwrap_or_default()
            {
                if *l != sg.hinge && self.sagging(*l) && bent(*l) >= most {
                    return false;
                }
            }
        }
        let Some(k) = self.links.get(sg.hinge) else {
            return false;
        };
        let torn = utilisation(sg.pull, k.pull);
        let sheared = sg
            .anchors
            .iter()
            .filter_map(|l| self.links.get(*l))
            .map(|l| utilisation(sg.pull, l.shear))
            .fold(0.0, f32::max);
        if torn.max(sheared) > 1.0 {
            return false;
        }
        if let Some(sg) = self.sags.get_mut(&comp) {
            (sg.u, sg.bent, sg.torn) = (torn.max(sheared), most, torn >= sheared);
        }
        true
    }

    /// The links from stack `from` down the load's path (each step to the
    /// neighbour of least `φ` below it, not by link `hinge`) to a support,
    /// or to where none is lower; and the link into that support, if one
    /// is reached.
    fn descent(
        &self,
        from: u32,
        hinge: u32,
        support: &dyn Fn(u32, f64) -> bool,
    ) -> (usize, Option<u32>) {
        let phi = |i: u32| {
            self.stacks
                .get(i)
                .map_or(0.0, |s| if s.grounded { 0.0 } else { s.phi })
        };
        let (mut at, mut steps) = (from, 0);
        while steps <= self.stacks.len() {
            let here = phi(at);
            let next = self
                .stacks
                .get(at)
                .map(|s| s.links.as_slice())
                .unwrap_or_default()
                .iter()
                .filter(|l| **l != hinge)
                .filter_map(|l| self.links.get(*l).map(|k| (k.other(at), k.c, *l)))
                .filter(|(j, _, _)| phi(*j) < here)
                .min_by(|a, b| phi(a.0).total_cmp(&phi(b.0)).then(a.0.cmp(&b.0)));
            let Some((j, c, l)) = next else { break };
            steps += 1;
            if support(j, c) {
                return (steps, Some(l));
            }
            at = j;
        }
        (steps, None)
    }
}

/// Stacks marked, by id (a slot of `Graph::stacks`).
struct Marks(Vec<bool>);

impl Marks {
    fn new(slots: usize) -> Self {
        Self(vec![false; slots])
    }

    fn has(&self, i: u32) -> bool {
        self.0.get(i as usize).copied().unwrap_or(false)
    }

    /// Marks `i`: whether it was not marked.
    fn set(&mut self, i: u32) -> bool {
        self.0
            .get_mut(i as usize)
            .is_some_and(|m| !std::mem::replace(m, true))
    }
}

/// Each stack's part, by id.
struct Parts(Vec<usize>);

impl Parts {
    fn new(slots: usize) -> Self {
        Self(vec![usize::MAX; slots])
    }

    fn get(&self, i: u32) -> Option<usize> {
        self.0.get(i as usize).copied().filter(|p| *p != usize::MAX)
    }

    fn set(&mut self, i: u32, part: usize) {
        if let Some(p) = self.0.get_mut(i as usize) {
            *p = part;
        }
    }
}
