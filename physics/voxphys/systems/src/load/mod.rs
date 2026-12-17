//! What the matter carries (`docs/engine.md` §14): one scalar linear solve
//! per component of the still matter (and of the static bodies) the user
//! has stood (`Physics::stand`), over vertical stacks of cells joined by
//! links that bend; from its answer, by Marcus's analogy, the shear in
//! each link, the moment along the load's path and the axial force down
//! each stack, against the matter's strength at its temperature. What is
//! over gives: `Physics::give_way` cracks it, and what is no longer held
//! falls.

mod contact;
mod graph;
mod landing;
mod sag;
mod solve;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use glam::{IVec2, IVec3, Vec3};
use rayon::prelude::*;

use graph::{Graph, Reader, Rows};
use solve::{MOST_ITERATIONS, System};
use voxphys_matter::layer::unit;

use crate::{BodyId, Gave, How, Key, Owner, Physics, SystemWork};

pub use sag::Sag;

/// A static body tilted further than this from its frame's z up is not
/// solved (rad: 15°).
const MOST_TILT: f32 = 15.0 * std::f32::consts::PI / 180.0;
/// Failures within this share of a component's worst give together
/// (estimated).
const TOGETHER: f32 = 0.9;
/// Past this utilisation at a component's worst, the rest over 1 give in
/// proportion sooner (estimated).
const FAR_PAST: f32 = 2.0;
/// A cold utilisation over this is listed by `stand` (`Stand::over`).
const NEAR: f32 = 0.85;

/// What `Physics::stand` found: the components and stacks it solved; each
/// section or link utilised over 0.85 (its owner, a voxel of it, its
/// utilisation); the static bodies tilted too far to solve; the
/// components that did not converge in 400 iterations (their owner and
/// index); and the most utilised section or link of all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stand {
    pub components: usize,
    pub stacks: usize,
    pub over: Vec<(Owner, IVec3, f32)>,
    pub skipped: Vec<Owner>,
    pub unconverged: Vec<(Owner, u32)>,
    pub worst: Option<(Owner, IVec3, f32)>,
}

/// What a voxel's cell carries in the last solve: the force through its
/// bottom face (N, compression positive), its stack's moment (N·m, over a
/// strip a cell wide), the most shear in its stack's links (N), and its
/// utilisation (`Physics::strain`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carries {
    pub axial_n: f32,
    pub moment_nm: f32,
    pub shear_n: f32,
    pub utilisation: f32,
}

/// A temperature change in a brick (K, of its hottest voxel) that reads
/// its cells' capacities again (estimated: a twentieth of the solve's
/// 50 K band).
pub(crate) const REFRESH_K: f32 = 1.0;
/// The band of a brick's hottest voxel (K) whose crossing solves its
/// components again (§9.6: half a knot step of the tables).
const BAND_K: f32 = 50.0;
/// Components whose stiffness moved are solved again at most once in this
/// many heat swaps (1 s at the default rates; estimated: their capacities
/// are read again at every `REFRESH_K`, and the stiffness only shares the
/// load out).
const STIFF_TICKS: u64 = 10;

/// A failure found and not yet applied: whose, how, a voxel of it, its
/// utilisation and temperature, the faces it cracks, the gap it knocks
/// out of a stack (its cell column, cells `z0..=z1`), and the stacks of a
/// span it lets go (each one's cell column and cells), which part from
/// the weight-only matter they hang from or rest on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Failure {
    how: How,
    at: IVec3,
    u: f32,
    temperature_c: f32,
    faces: Vec<(IVec3, u8)>,
    gap: Option<(IVec2, i32, i32)>,
    span: Vec<(IVec2, i32, i32)>,
}

/// What found a failure: a component's check, or a grounded stack's alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    Comp(u32),
    Stack(u32),
}

/// The load's state: a graph per owner stood, with its failures found and
/// its components with nothing under them; the last heat swap seen; the
/// steps the contacts were read in; and the spans sagging.
#[derive(Debug, Default)]
pub(crate) struct LoadState {
    graphs: BTreeMap<Owner, Owned>,
    swaps: u64,
    steps: u64,
    /// The matter stages since the load's part last ran (`Rates::load_every`).
    pub(crate) waited: u32,
    sags: Vec<Sag>,
    /// The owners stood whose films changed since their weight was read.
    wet: BTreeSet<Owner>,
    /// The bodies landed this step, the speed each lost (m/s) and its
    /// voxels pressed; and the landings being read.
    landed: Vec<(BodyId, f32, BTreeSet<[i32; 3]>)>,
    /// The moving bodies told to bear their load.
    bearers: BTreeSet<Owner>,
    /// Each big body being stopped.
    stopping: BTreeMap<BodyId, landing::Stop>,
    landings: BTreeMap<Owner, landing::Landing>,
}

#[derive(Debug, Default)]
struct Owned {
    graph: Graph,
    failures: BTreeMap<Found, Vec<Failure>>,
    loose: BTreeSet<u32>,
    /// Components found with nothing under them whose walk met what holds
    /// (they hang by matter that is in no stack): walked again only once
    /// they or their links to the ground change. (What else changes about
    /// them is walked from where it changed.)
    hung: BTreeSet<u32>,
    /// Each hot brick's hottest voxel when its capacities were last read
    /// (°C), and its band when they were last solved.
    seen: BTreeMap<[i32; 3], (f32, i32)>,
    /// Each stack's contact load, as its floor answers it, held.
    holds: BTreeMap<u32, contact::Hold>,
    /// Each stack's films' weight, as last read (N).
    films: BTreeMap<u32, f64>,
}

impl Owned {
    fn found(&mut self, by: Found, found: Vec<Failure>) {
        if found.is_empty() {
            self.failures.remove(&by);
        } else {
            self.failures.insert(by, found);
        }
    }

    fn busy(&self) -> usize {
        let g = &self.graph;
        g.pending.len()
            + g.dirty.len()
            + g.recheck.len()
            + g.warmed.len()
            + g.stiffer.len()
            + g.lone.len()
            + self.failures.len()
            + self.loose.len()
            + self.holds.len()
    }
}

impl LoadState {
    /// The work waiting: columns to make again, components to solve or
    /// check again, failures to apply.
    pub(crate) fn busy(&self) -> usize {
        self.graphs.values().map(Owned::busy).sum::<usize>()
            + self.wet.len()
            + self.landed.len()
            + self.landings.len()
            + self.bearers.len()
    }

    /// `owner`'s films changed: their weight is read again (if it is stood).
    pub(crate) fn films_changed(&mut self, owner: Owner) {
        if self.graphs.contains_key(&owner) {
            self.wet.insert(owner);
        }
    }

    /// Whether a heat swap came since the last seen (`Physics::load_heated`).
    pub(crate) fn heated(&self, swaps: u64) -> bool {
        swaps != self.swaps && !self.graphs.is_empty()
    }
}

impl<K: Key> Physics<K> {
    /// Solves what the still matter and every static body carry, all at
    /// once (blocking: call it while loading), and keeps solving them as
    /// they change from now on. A static body tilted more than 15° from
    /// upright is skipped.
    pub fn stand(&mut self) -> Stand {
        let mut stand = Stand::default();
        let owners: Vec<Owner> = self
            .owners()
            .into_iter()
            .filter(|o| self.is_still(*o))
            .collect();
        for owner in owners {
            if !self.upright(owner) {
                stand.skipped.push(owner);
                continue;
            }
            let Some(s) = self.object(owner).map(|o| o.voxel_m()) else {
                continue;
            };
            let n = self.cell_voxels(s);
            let mut graph = Graph::new(n);
            if let Some(object) = self.object(owner) {
                graph.pending = graph.all_columns(object);
            }
            self.load.graphs.insert(
                owner,
                Owned {
                    graph,
                    ..Owned::default()
                },
            );
            self.load_rebuild(owner);
            // (The films lying on it weigh from the first solve.)
            let films = self.film_weights(owner);
            if let Some(o) = self.load.graphs.get_mut(&owner) {
                o.set_films(films);
            }
            self.load.wet.remove(&owner);
            self.load_solve(owner, None, &mut stand);
        }
        stand.over.sort_by_key(|a| (a.0, a.1.to_array()));
        self.load_sags();
        stand
    }

    /// The spans sagging in the last solve, in (owner, component) order.
    pub fn sags(&self) -> &[Sag] {
        &self.load.sags
    }

    /// The spans sagging, read again from the graphs.
    fn load_sags(&mut self) {
        let mut out = Vec::new();
        for (owner, o) in &self.load.graphs {
            for sag in o.graph.sags.values() {
                let stacks = sag
                    .span
                    .iter()
                    .filter_map(|i| o.graph.stacks.get(*i))
                    .filter_map(|s| s.cells.first().map(|c| c.at))
                    .collect();
                out.push(Sag {
                    owner: *owner,
                    stacks,
                    sag_m: (sag.length / 16.0) as f32,
                    pull_n: sag.pull as f32,
                });
            }
        }
        self.load.sags = out;
    }

    /// The utilisation of the cell holding `voxel` of `owner` in the last
    /// solve: the most of its axial force over what its weakest slice
    /// takes, and of the shear and moment of each link at it over what the
    /// link takes. None where nothing is solved.
    pub fn strain(&self, owner: Owner, voxel: IVec3) -> Option<f32> {
        self.carries(owner, voxel).map(|c| c.utilisation)
    }

    /// What the cell holding `voxel` of `owner` carries in the last solve.
    pub fn carries(&self, owner: Owner, voxel: IVec3) -> Option<Carries> {
        let g = &self.load.graphs.get(&owner)?.graph;
        let stack = g.stacks.get(g.stack_at(voxel)?)?;
        let cz = voxel.z.div_euclid(g.n);
        let cell = stack.cell(cz)?;
        let links = || stack.links.iter().filter_map(|l| g.links.get(*l));
        let shear = links().map(|l| l.v.abs()).fold(0.0, f64::max);
        let here = links()
            .filter(|l| l.z0 <= cz && cz <= l.z1)
            .map(|l| l.u)
            .fold(0.0, f32::max);
        Some(Carries {
            axial_n: cell.axial as f32,
            moment_nm: stack.moment as f32,
            shear_n: shear as f32,
            utilisation: cell.u.max(here),
        })
    }

    /// Voxels `changed` of `owner` changed: their cell columns are made
    /// again, if it is stood.
    pub(crate) fn load_touched(&mut self, owner: Owner, changed: &[IVec3]) {
        if let Some(o) = self.load.graphs.get_mut(&owner) {
            for v in changed {
                let cz = v.z.div_euclid(o.graph.n);
                o.graph.touch(o.graph.column_of(*v), (cz, cz));
            }
        }
    }

    /// Bricks `whole` (brick coordinates) of `owner` went: every cell
    /// column over them is made again.
    pub(crate) fn load_bricks(&mut self, owner: Owner, whole: &[IVec3]) {
        let b = voxphys_matter::BRICK;
        let Some(o) = self.load.graphs.get_mut(&owner) else {
            return;
        };
        let n = o.graph.n;
        for k in whole {
            let (lo, hi) = (*k * b, *k * b + IVec3::splat(b - 1));
            for cy in lo.y.div_euclid(n)..=hi.y.div_euclid(n) {
                for cx in lo.x.div_euclid(n)..=hi.x.div_euclid(n) {
                    o.graph
                        .touch([cx, cy], (lo.z.div_euclid(n), hi.z.div_euclid(n)));
                }
            }
        }
    }

    /// `owner` is gone: nothing of it is solved.
    pub(crate) fn load_forget(&mut self, owner: Owner) {
        self.load.graphs.remove(&owner);
        self.load.landings.remove(&owner);
        if let Owner::Body(id) = owner {
            self.load.stopping.remove(&id);
        }
    }

    /// The load's part of a step: the columns edits touched made again,
    /// then the components to solve, in index order, as far as
    /// `Rates::load_work` cell updates go; each one converged checked.
    pub(crate) fn load_step(&mut self, dt: f32) -> SystemWork {
        let started = Instant::now();
        let gone: Vec<Owner> = self
            .load
            .graphs
            .keys()
            .copied()
            .filter(|o| !self.load_read(*o))
            .collect();
        for owner in gone {
            self.load_forget(owner);
        }
        let owners: Vec<Owner> = self.load.graphs.keys().copied().collect();
        let mut work = SystemWork {
            calls: 1,
            ..SystemWork::default()
        };
        let mut budget = self.rates.load_work as usize;
        let mut stand = Stand::default();
        self.load.steps += 1;
        for owner in owners {
            let rebuilt = self.load_rebuild(owner);
            if rebuilt > 0
                && self
                    .object(owner)
                    .is_some_and(|o| !o.layers().films.is_empty())
            {
                self.load.wet.insert(owner);
            }
            work.items += rebuilt;
            work.items += self.load_contacts(owner, dt);
            work.items += self.load_solve(owner, Some(&mut budget), &mut stand);
        }
        self.load_gave(None);
        self.load_sags();
        work.time = started.elapsed();
        work
    }

    /// Whether `owner` was told to bear its load.
    pub(crate) fn bears_load(&self, owner: Owner) -> bool {
        self.load.bearers.contains(&owner)
    }

    /// Whether `owner`'s load is read: it stands still, or is landing.
    fn load_read(&self, owner: Owner) -> bool {
        self.is_still(owner) || self.load.landings.contains_key(&owner)
    }

    /// After heat swap `swaps`: each hot brick of an owner stood whose
    /// hottest voxel moved `REFRESH_K` since its capacities were last read
    /// has them read again (and its components checked again on their last
    /// answer); one that crossed a 50 K band since its last solve has its
    /// links' stiffness read again too, and its components solved again.
    pub(crate) fn load_heated(&mut self, swaps: u64) {
        self.load.swaps = swaps;
        let (ambient, g) = (self.air.ambient_c, f64::from(self.core.gravity().length()));
        let band = |t: f32| ((t - ambient) / BAND_K).floor() as i32;
        let owners: Vec<Owner> = self.load.graphs.keys().copied().collect();
        for owner in owners {
            let held = self.held(owner);
            let Some(object) = self.key(owner).and_then(|k| self.core.scene().object(k)) else {
                continue;
            };
            let Some(o) = self.load.graphs.get_mut(&owner) else {
                continue;
            };
            let now: BTreeMap<[i32; 3], f32> = object
                .layers()
                .heat
                .bricks()
                .map(|(k, b)| {
                    (
                        k.to_array(),
                        ambient + b.iter().map(|h| h.theta).fold(0.0, f32::max),
                    )
                })
                .collect();
            let keys: BTreeSet<[i32; 3]> = now.keys().chain(o.seen.keys()).copied().collect();
            let mut todo: Vec<([i32; 3], bool)> = Vec::new();
            for k in keys {
                let t = now.get(&k).copied().unwrap_or(ambient);
                let (was, solved) = o
                    .seen
                    .get(&k)
                    .copied()
                    .unwrap_or_else(|| (ambient, band(ambient)));
                let stiff = band(t) != solved;
                if (t - was).abs() < REFRESH_K && !stiff {
                    continue;
                }
                todo.push((k, stiff));
                if now.contains_key(&k) {
                    o.seen.insert(k, (t, if stiff { band(t) } else { solved }));
                } else {
                    o.seen.remove(&k);
                }
            }
            if swaps.is_multiple_of(STIFF_TICKS) {
                let stiffer = std::mem::take(&mut o.graph.stiffer);
                o.graph.dirty.extend(stiffer);
            }
            if todo.is_empty() {
                continue;
            }
            let rows = Rows::of(self.core.materials(), object.voxel_m(), g);
            let read = Reader {
                object,
                rows: &rows,
                ambient_c: ambient,
                held: &held,
            };
            let (n, b) = (o.graph.n, voxphys_matter::BRICK);
            for (k, stiff) in todo {
                let lo = IVec3::from_array(k) * b;
                let hi = lo + IVec3::splat(b - 1);
                let cells = (lo.z.div_euclid(n), hi.z.div_euclid(n));
                for cy in lo.y.div_euclid(n)..=hi.y.div_euclid(n) {
                    for cx in lo.x.div_euclid(n)..=hi.x.div_euclid(n) {
                        // (A column to be made again reads its cells, and its
                        // links over these, then.)
                        if o.graph.pending.contains_key(&[cx, cy]) {
                            o.graph.touch([cx, cy], cells);
                            continue;
                        }
                        let col = IVec2::new(cx, cy);
                        for i in o.graph.refresh(&read, (col, cells.0, cells.1), stiff) {
                            let Some(st) = o.graph.stacks.get(i) else {
                                continue;
                            };
                            if st.grounded {
                                o.graph.lone.insert(i);
                            } else if st.comp != graph::NONE && stiff {
                                o.graph.stiffer.insert(st.comp);
                            } else if st.comp != graph::NONE {
                                o.graph.warmed.insert(i);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Whether `owner` stands upright enough to solve.
    fn upright(&self, owner: Owner) -> bool {
        let down = self.core.gravity().normalize_or_zero();
        if down == Vec3::ZERO {
            return false;
        }
        let turn = match owner {
            Owner::Still => glam::Quat::IDENTITY,
            Owner::Body(_) => self
                .placed(owner)
                .map_or(glam::Quat::IDENTITY, |(_, p)| p.rot),
        };
        let up = turn.inverse() * -down;
        up.z.clamp(-1.0, 1.0).acos() <= MOST_TILT
    }

    /// Voxels a cell side for voxels `s` a side (`Rates::bear_cells`; 0:
    /// the fewest making at least 0.5 m).
    fn cell_voxels(&self, s: f32) -> i32 {
        match self.rates.bear_cells {
            0 if s > 0.0 => ((0.5 / s) - 1e-4).ceil().max(1.0) as i32,
            0 => 1,
            n => i32::from(n),
        }
    }

    /// `owner`'s pending columns made again. Gives the cells read.
    fn load_rebuild(&mut self, owner: Owner) -> usize {
        let held = self.held(owner);
        let weight = self.load.landings.get(&owner).map_or(1.0, |l| l.weight);
        let g = f64::from(self.core.gravity().length()) * weight;
        let ambient_c = self.air.ambient_c;
        let Some(key) = self.key(owner) else { return 0 };
        let Some(object) = self.core.scene().object(key) else {
            return 0;
        };
        let Some(o) = self.load.graphs.get_mut(&owner) else {
            return 0;
        };
        if o.graph.pending.is_empty() {
            return 0;
        }
        let rows = Rows::of(self.core.materials(), object.voxel_m(), g);
        let read = Reader {
            object,
            rows: &rows,
            ambient_c,
            held: &held,
        };
        let live: BTreeSet<u32> = o.graph.comps.keys().copied().collect();
        let cells = o.graph.rebuild(&read);
        // (What was found of a component or stack made again is gone with
        // it.)
        let gone: BTreeSet<u32> = std::mem::take(&mut o.graph.gone).into_iter().collect();
        let moved = std::mem::take(&mut o.graph.moved);
        o.hung
            .retain(|c| o.graph.comps.contains_key(c) && !moved.contains(c));
        o.failures.retain(|f, _| match f {
            Found::Comp(c) => o.graph.comps.contains_key(c) && live.contains(c),
            Found::Stack(i) => !gone.contains(i),
        });
        o.loose.retain(|c| o.graph.comps.contains_key(c));
        o.holds.retain(|i, _| !gone.contains(i));
        cells
    }

    /// `owner`'s components to solve, solved (as far as `budget` goes, if
    /// one is given; else each to the end), each one done carried and
    /// checked, what it finds put in `stand`. Gives the cell updates made.
    fn load_solve(&mut self, owner: Owner, budget: Option<&mut usize>, stand: &mut Stand) -> usize {
        let s = f64::from(self.object(owner).map_or(1.0, |o| o.voxel_m()));
        let gap_layers = i32::from(self.rates.gap_layers.max(1));
        let plates_share = self.rates.plates_share;
        let Some(o) = self.load.graphs.get_mut(&owner) else {
            return 0;
        };
        o.graph.plates_share = plates_share;
        let mut jobs: Vec<Job> = Vec::new();
        let dirty: Vec<u32> = o.graph.dirty.iter().copied().collect();
        for id in dirty {
            let Some(comp) = o.graph.comps.get(&id) else {
                continue;
            };
            if !comp.grounded {
                o.graph.dirty.remove(&id);
                o.loose.insert(id);
                continue;
            }
            let system = System::of(&o.graph, &comp.stacks);
            let left = MOST_ITERATIONS.saturating_sub(comp.iterations);
            let phi: Vec<f64> = comp
                .stacks
                .iter()
                .map(|i| o.graph.stacks.get(*i).map_or(0.0, |s| s.phi))
                .collect();
            jobs.push(Job {
                id,
                system,
                phi,
                left,
                took: 0,
                ok: false,
            });
        }
        let updates = solve_shared(&mut jobs, budget);
        let done: Vec<(u32, Vec<f64>, u32, bool)> = jobs
            .into_iter()
            .filter(|j| j.took > 0 || j.ok)
            .map(|j| (j.id, j.phi, j.took, j.ok))
            .collect();
        for (id, phi, k, ok) in done {
            let Some(comp) = o.graph.comps.get_mut(&id) else {
                continue;
            };
            comp.iterations += k;
            let (stacks, spent) = (comp.stacks.clone(), comp.iterations >= MOST_ITERATIONS);
            for (i, p) in stacks.iter().zip(phi) {
                if let Some(st) = o.graph.stacks.get_mut(*i) {
                    st.phi = p;
                }
            }
            if !ok && !spent {
                continue;
            }
            if !ok {
                stand.unconverged.push((owner, id));
            }
            let mut total = 0.0;
            for i in &stacks {
                if let Some(st) = o.graph.stacks.get_mut(*i) {
                    st.solved = st.load();
                    total += st.solved;
                }
            }
            if let Some(comp) = o.graph.comps.get_mut(&id) {
                (comp.iterations, comp.solved) = (0, total);
            }
            o.graph.dirty.remove(&id);
            o.graph.recheck.insert(id);
        }
        // (Each component solved, or whose capacities changed, checked on
        // its last answer; and each grounded stack made again, alone.)
        let sc = f64::from(o.graph.n) * s;
        o.graph.rescore_warmed(sc);
        for id in std::mem::take(&mut o.graph.recheck) {
            if o.graph.dirty.contains(&id) || !o.graph.comps.contains_key(&id) {
                continue;
            }
            let found = o.graph.judge(id, (s, sc), (owner, gap_layers), stand);
            o.found(Found::Comp(id), found);
        }
        let mut waiting = BTreeSet::new();
        for i in std::mem::take(&mut o.graph.lone) {
            let g = &o.graph;
            let Some(st) = g.stacks.get(i).filter(|st| st.grounded) else {
                continue;
            };
            // (One beside a component still solving waits for it.)
            let near = st
                .links
                .iter()
                .filter_map(|l| g.links.get(*l))
                .map(|k| k.other(i));
            if near
                .filter_map(|j| g.stacks.get(j))
                .any(|t| g.dirty.contains(&t.comp))
            {
                waiting.insert(i);
                continue;
            }
            o.graph.axial(i, sc);
            let (found, _) = check(&o.graph, Found::Stack(i), (owner, gap_layers), stand);
            o.found(Found::Stack(i), found);
        }
        o.graph.lone = waiting;
        stand.components += o.graph.comps.len();
        stand.stacks += o.graph.stacks.len();
        updates
    }

    /// Each failure waiting (of `only`, if given), told in `gave` (applied
    /// or not), each voxel once a way (a component's check and its grounded
    /// stack's alone may find the same).
    fn load_gave(&mut self, only: Option<Owner>) {
        let mut out = Vec::new();
        let mut told: BTreeSet<(Owner, [i32; 3], How)> = BTreeSet::new();
        for (owner, o) in self
            .load
            .graphs
            .iter()
            .filter(|(o, _)| only.is_none_or(|x| x == **o))
        {
            let placed = self.placed(*owner);
            for f in o.failures.values().flatten() {
                let gap = self.gap_voxels(*owner, o.graph.n, f.gap);
                let voxels = if gap.is_empty() { vec![f.at] } else { gap };
                for v in voxels {
                    if !told.insert((*owner, v.to_array(), f.how)) {
                        continue;
                    }
                    let at = placed.map_or(Vec3::ZERO, |(ob, p)| p.to_world(ob.centre_of(v)));
                    out.push(Gave {
                        owner: *owner,
                        voxel: v,
                        at,
                        how: f.how,
                        utilisation: f.u,
                        temperature_c: f.temperature_c,
                    });
                }
            }
        }
        self.gave.extend(out);
    }

    /// The structural voxels of `owner` in the gap `gap` (a cell column,
    /// cells `z0..=z1`, cells `n` voxels a side), in (z, y, x) order.
    fn gap_voxels(&self, owner: Owner, n: i32, gap: Option<(IVec2, i32, i32)>) -> Vec<IVec3> {
        let (Some((col, z0, z1)), Some(object)) = (gap, self.object(owner)) else {
            return Vec::new();
        };
        let structural = |v: voxphys_matter::Voxel| {
            self.core
                .materials()
                .get(v.material)
                .is_some_and(|m| m.shear_mpa > 0.0)
        };
        let mut out = Vec::new();
        for z in z0 * n..(z1 + 1) * n {
            for dy in 0..n {
                for dx in 0..n {
                    let p = IVec3::new(col.x * n + dx, col.y * n + dy, z);
                    if object.get(p).is_some_and(structural) {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    /// The faces where the stacks `span` (cell columns and cells, cells `n`
    /// voxels a side) of `owner` part from the weight-only matter (which
    /// carries no tension) they rest on, and where the weight-only matter
    /// riding on them parts from the structure that is not theirs: under
    /// each voxel column's lowest structural voxel of them, if weight-only
    /// matter is there; and round the run of weight-only matter on its
    /// highest, beside it and over it.
    fn parting(&self, owner: Owner, n: i32, span: &[(IVec2, i32, i32)]) -> Vec<(IVec3, u8)> {
        let Some(object) = self.object(owner) else {
            return Vec::new();
        };
        let structural = |p: IVec3| {
            object
                .get(p)
                .and_then(|v| self.core.materials().get(v.material))
                .map(|m| m.shear_mpa > 0.0 && m.flows.is_none())
        };
        let mut mine: BTreeMap<[i32; 2], Vec<(i32, i32)>> = BTreeMap::new();
        for (col, z0, z1) in span {
            mine.entry(col.to_array()).or_default().push((*z0, *z1));
        }
        let ours = |p: IVec3| {
            let (col, cz) = ([p.x.div_euclid(n), p.y.div_euclid(n)], p.z.div_euclid(n));
            mine.get(&col)
                .is_some_and(|r| r.iter().any(|(a, b)| *a <= cz && cz <= *b))
        };
        let mut out = Vec::new();
        for (col, z0, z1) in span {
            for dy in 0..n {
                for dx in 0..n {
                    let (x, y) = (col.x * n + dx, col.y * n + dy);
                    let run: Vec<i32> = (z0 * n..(z1 + 1) * n)
                        .filter(|z| structural(IVec3::new(x, y, *z)) == Some(true))
                        .collect();
                    let (Some(lo), Some(hi)) = (run.first(), run.last()) else {
                        continue;
                    };
                    if structural(IVec3::new(x, y, lo - 1)) == Some(false) {
                        out.push((IVec3::new(x, y, lo - 1), 2));
                    }
                    let mut z = hi + 1;
                    while structural(IVec3::new(x, y, z)) == Some(false) {
                        let q = IVec3::new(x, y, z);
                        for (axis, d) in [(0u8, IVec3::X), (1, IVec3::Y)] {
                            for r in [q + d, q - d] {
                                // (Weight-only matter holds no tension: what
                                // rides on them parts from what does not.)
                                let col = [r.x.div_euclid(n), r.y.div_euclid(n)];
                                let apart = match structural(r) {
                                    Some(true) => !ours(r),
                                    Some(false) => !mine.contains_key(&col),
                                    None => false,
                                };
                                if apart {
                                    out.push((if r == q + d { q } else { r }, axis));
                                }
                            }
                        }
                        z += 1;
                    }
                    if z > hi + 1 && structural(IVec3::new(x, y, z)) == Some(true) {
                        out.push((IVec3::new(x, y, z - 1), 2));
                    }
                }
            }
        }
        out
    }

    /// `give_way`'s part for the load, on the owners `of` takes: the
    /// faces of what failed cracked, and the gaps of what crushed or
    /// buckled knocked out; then each piece no longer held released
    /// (`release`), from both sides of every new crack, round every gap
    /// and from every component found with nothing under it. Gives the
    /// new bodies, in owner order.
    pub(crate) fn load_give_way(
        &mut self,
        of: &impl Fn(Owner) -> bool,
        fresh: &mut impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let owners: Vec<Owner> = self
            .load
            .graphs
            .keys()
            .copied()
            .filter(|o| of(*o))
            .collect();
        let mut made = Vec::new();
        for owner in owners {
            let Some(o) = self.load.graphs.get_mut(&owner) else {
                continue;
            };
            let mut failures: Vec<Failure> = std::mem::take(&mut o.failures)
                .into_values()
                .flatten()
                .collect();
            o.graph.tip_over(&mut failures);
            let walked: Vec<u32> = std::mem::take(&mut o.loose)
                .into_iter()
                .filter(|c| !o.hung.contains(c))
                .collect();
            o.hung.extend(&walked);
            // (At a voxel a cell a component's voxels are joined face to
            // face: each stack a run across uncracked faces, each link
            // bonded faces. So one walk from any of them finds its piece.
            // Larger cells may hold voxels apart: each stack walked from.)
            let n = o.graph.n;
            let mut from: Vec<IVec3> = walked
                .iter()
                .filter_map(|c| o.graph.comps.get(c))
                .flat_map(|c| {
                    c.stacks
                        .iter()
                        .take(if n == 1 { 1 } else { usize::MAX })
                        .filter_map(|i| o.graph.stacks.get(*i))
                        .map(|s| s.cells.first().map(|c| c.at))
                })
                .flatten()
                .collect();
            let let_go: Vec<Vec<(IVec2, i32, i32)>> = walked
                .iter()
                .filter_map(|c| o.graph.comps.get(c))
                .map(|c| {
                    let stacks = c.stacks.iter().filter_map(|i| o.graph.stacks.get(*i));
                    stacks.map(|s| (s.col, s.z0, s.z1())).collect()
                })
                .collect();
            let Some(key) = self.key(owner) else { continue };
            let gaps: BTreeSet<[i32; 3]> = failures
                .iter()
                .flat_map(|f| self.gap_voxels(owner, n, f.gap))
                .map(|p| p.to_array())
                .collect();
            let mut parting: Vec<(IVec3, u8)> = failures
                .iter()
                .flat_map(|f| self.parting(owner, n, &f.span))
                .collect();
            // (What the load lets go parts from what would hang it by matter
            // that carries nothing: the weight on it comes down with it.)
            for span in &let_go {
                parting.extend(self.parting(owner, n, span));
            }
            let mut cracked = Vec::new();
            if let Some(object) = self.core.object_mut(key) {
                let faces = failures.iter().flat_map(|f| f.faces.iter()).chain(&parting);
                for (p, axis) in faces {
                    if object.crack(*p, *axis) {
                        cracked.extend([*p, *p + unit(*axis)]);
                    }
                }
            }
            if !cracked.is_empty() {
                // (Only the cracked faces' columns changed; a component let
                // go is walked from, not edited.)
                self.core.edited(key);
                self.load_touched(owner, &cracked);
                from.extend(cracked);
            }
            let knocked: Vec<(IVec3, Option<voxphys_matter::Voxel>)> =
                gaps.iter().map(|p| (IVec3::from_array(*p), None)).collect();
            if !knocked.is_empty() {
                self.edit(owner, &knocked);
                from.extend(
                    knocked
                        .iter()
                        .flat_map(|(p, _)| voxphys_matter::FACES.map(|f| *p + f)),
                );
            }
            if from.is_empty() {
                continue;
            }
            made.extend(self.release(owner, &from, &mut *fresh));
        }
        made
    }
}

impl Graph {
    /// The last of what holds a structure up giving, `failures`: where its
    /// weight's middle lies outside them, it is not dropped on its stubs but
    /// goes over them: their gaps are cracks, so it stands on them as it
    /// leaves, and what is rigid tips about them on its own.
    fn tip_over(&self, failures: &mut [Failure]) {
        let gone: BTreeSet<u32> = failures
            .iter()
            .filter_map(|f| f.gap)
            .filter_map(|(col, _, z1)| self.stack_at(IVec3::new(col.x, col.y, z1) * self.n))
            .collect();
        let (mut kg, mut middle) = (0.0, glam::DVec2::ZERO);
        let mut seen: BTreeSet<u32> = BTreeSet::new();
        let mut todo: Vec<u32> = gone.iter().copied().collect();
        while let Some(i) = todo.pop() {
            let Some(stack) = self.stacks.get(i).filter(|_| seen.insert(i)) else {
                continue;
            };
            let w: f64 = stack.cells.iter().map(|c| c.weight).sum();
            kg += w;
            middle += (stack.col.as_dvec2() + 0.5) * w;
            for k in stack.links.iter().filter_map(|l| self.links.get(*l)) {
                let j = k.other(i);
                let holds = self.stacks.get(j).is_some_and(|s| s.grounded);
                if holds && !gone.contains(&j) {
                    return;
                }
                todo.push(j);
            }
        }
        if kg <= 0.0 || gone.is_empty() {
            return;
        }
        let middle = middle / kg;
        let cols = || {
            gone.iter()
                .filter_map(|i| self.stacks.get(*i))
                .map(|s| s.col.as_dvec2())
        };
        let lo = cols().fold(glam::DVec2::MAX, glam::DVec2::min);
        let hi = cols().fold(glam::DVec2::MIN, glam::DVec2::max) + 1.0;
        if middle.cmpge(lo).all() && middle.cmple(hi).all() {
            return;
        }
        for f in failures.iter_mut() {
            if let Some((col, z0, _)) = f.gap.take() {
                f.faces.extend(below_faces(self, col, z0));
            }
        }
    }

    /// The stacks whose capacities alone moved scored again (cells `sc` m
    /// a side), and their component checked whole only where one is now
    /// over, or the span it sags by may not hang as it did
    /// (`Graph::sag_holds`): what it carries is as it was.
    fn rescore_warmed(&mut self, sc: f64) {
        let mut sagging: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for i in std::mem::take(&mut self.warmed) {
            let Some(comp) = self.stacks.get(i).map(|st| st.comp) else {
                continue;
            };
            if comp == graph::NONE || self.dirty.contains(&comp) || self.recheck.contains(&comp) {
                continue;
            }
            let u = self.rescore(i, sc);
            if let Some(w) = self.comps.get_mut(&comp).and_then(|c| c.worst.as_mut()) {
                *w = w.max(u);
            }
            if u > 1.0 {
                self.recheck.insert(comp);
            } else if self.sags.contains_key(&comp) {
                sagging.entry(comp).or_default().push(i);
            }
        }
        // (A span sagging is judged whole only where its hinge may have
        // moved or its pull is no longer held: the judge of a storey's
        // floor is ~0.1 s, and it warms every heat tick.)
        for (comp, warmed) in sagging {
            if !self.recheck.contains(&comp) && !self.sag_holds(comp, &warmed) {
                self.recheck.insert(comp);
            }
        }
    }

    /// Component `id` judged on its last answer (voxels `s`, cells `sc` m a
    /// side): what it carries; the span sagging in it, if one does, and
    /// its supports pulled (unless its catenary gives: then it is let go,
    /// and pulls nothing); then what gives (`check`).
    fn judge(
        &mut self,
        id: u32,
        (s, sc): (f64, f64),
        at: (Owner, i32),
        stand: &mut Stand,
    ) -> Vec<Failure> {
        self.carry(id, s);
        let was = self.sags.remove(&id);
        let sag = self.sag(id, sc);
        let mut pulled: BTreeSet<u32> = BTreeSet::new();
        for sg in was.iter().chain(&sag) {
            pulled.extend(sg.supports.iter().map(|(_, j)| *j));
        }
        let gives = sag.as_ref().and_then(|sg| sag_failure(self, sg));
        if let Some(sg) = sag {
            self.sags.insert(
                id,
                sag::Sagging {
                    gives: gives.is_some(),
                    ..sg
                },
            );
        }
        for j in pulled {
            if self.stacks.get(j).is_some_and(|s| s.grounded) {
                self.lone.insert(j);
            } else {
                self.axial(j, sc);
            }
        }
        let (mut found, worst) = check(self, Found::Comp(id), at, stand);
        if let Some(comp) = self.comps.get_mut(&id) {
            comp.worst = Some(worst);
        }
        found.extend(gives);
        found
    }
}

/// What gives of what `by` found in `graph` (owner `owner`, gaps at least
/// `gap_layers` cells) in its last solve: of a component, its stacks and
/// their links (the grounded stacks they reach are checked alone, once a
/// step), of a grounded stack alone, its cells; those over
/// 1 and within 10 % of its worst. Of links on one path of the load, the
/// one furthest along it (an overloaded cantilever crumbles from its tip);
/// of a stack's cells in compression, its worst. A ductile link bent over
/// sags instead (it is not among them), and the span sagging gives when
/// its pull is over what holds it: the links it hangs from cracked. Its
/// utilisations over 0.85, and its worst, go in `stand`; with the worst
/// of those it judged (a ductile link bent over left out).
fn check(
    graph: &Graph,
    by: Found,
    (owner, gap_layers): (Owner, i32),
    stand: &mut Stand,
) -> (Vec<Failure>, f32) {
    let mut links: Vec<u32> = Vec::new();
    let mut stacks: Vec<u32> = Vec::new();
    match by {
        Found::Comp(id) => {
            let Some(comp) = graph.comps.get(&id) else {
                return (Vec::new(), 0.0);
            };
            stacks.extend(comp.stacks.iter().copied());
            for i in &comp.stacks {
                links.extend(
                    graph
                        .stacks
                        .get(*i)
                        .map(|s| s.links.as_slice())
                        .unwrap_or_default(),
                );
            }
            links.sort_unstable();
            links.dedup();
        }
        Found::Stack(i) => stacks.push(i),
    }
    let mut items: Vec<(f32, IVec3, Item)> = Vec::new();
    for l in &links {
        let Some(k) = graph.links.get(*l) else {
            continue;
        };
        let at = graph
            .stacks
            .get(k.a)
            .and_then(|s| s.cell(k.z0))
            .map_or(IVec3::ZERO, |c| c.at);
        items.push((k.u, at, Item::Link(*l)));
    }
    for i in &stacks {
        let Some(s) = graph.stacks.get(*i) else {
            continue;
        };
        for (k, c) in s.cells.iter().enumerate() {
            items.push((c.u, c.at, Item::Cell(*i, k)));
        }
    }
    for (u, at, _) in &items {
        if *u > NEAR {
            stand.over.push((owner, *at, *u));
        }
        if stand.worst.is_none_or(|w| *u > w.2) {
            stand.worst = Some((owner, *at, *u));
        }
    }
    // (A span sagging carries its load as before, and a support is a pin:
    // a ductile link bent over is not failing.)
    items.retain(|(_, _, it)| graph.blow || !matches!(it, Item::Link(l) if graph.bent_over(*l)));
    let mut out = Vec::new();
    let worst = items.iter().map(|(u, _, _)| *u).fold(0.0, f32::max);
    // (In a blow what is over goes at once: nothing has time to shed load.)
    // (Far past its strength nothing waits its turn: load shed takes time
    // only near it.)
    let together = if graph.blow {
        0.0
    } else {
        TOGETHER * (FAR_PAST / worst).min(1.0)
    };
    if worst <= 1.0 {
        return (out, worst);
    }
    let over: Vec<(f32, IVec3, Item)> = items
        .into_iter()
        .filter(|(u, _, _)| *u > 1.0 && *u >= together * worst)
        .collect();
    let failing: BTreeSet<u32> = over
        .iter()
        .filter_map(|(_, _, it)| {
            if let Item::Link(l) = it {
                Some(*l)
            } else {
                None
            }
        })
        .collect();
    // (A stack in compression gives once a check: at its worst cell.)
    let mut pressed: BTreeMap<u32, (f32, usize)> = BTreeMap::new();
    for (u, _, item) in &over {
        if let Item::Cell(i, k) = item
            && graph
                .stacks
                .get(*i)
                .and_then(|s| s.cells.get(*k))
                .is_some_and(|c| c.axial > 0.0)
            && pressed.get(i).is_none_or(|(w, _)| *u > *w)
        {
            pressed.insert(*i, (*u, *k));
        }
    }
    for (u, at, item) in over {
        let failure = match item {
            Item::Link(l) if !graph.blow && beyond(graph, l, &failing) => None,
            Item::Link(l) => graph
                .links
                .get(l)
                .and_then(|k| link_failure(graph, k, (at, u))),
            Item::Cell(i, k) => {
                let worst = pressed.get(&i).map(|(_, w)| *w);
                stack_failure(graph, (i, k), (at, u), (worst, gap_layers))
            }
        };
        out.extend(failure);
    }
    (out, worst)
}

/// How the span sagging `sg` gives, if its pull is over what its hinge
/// takes pulled (torn) or its supports' links take sheared: the links it
/// hangs from cracked, so it drops whole.
fn sag_failure(graph: &Graph, sg: &sag::Sagging) -> Option<Failure> {
    if sg.u <= 1.0 {
        return None;
    }
    let hinge = graph.links.get(sg.hinge)?;
    let at = graph
        .stacks
        .get(hinge.a)
        .and_then(|s| s.cell(hinge.z0))
        .map_or(IVec3::ZERO, |c| c.at);
    let hottest = sg
        .span
        .iter()
        .filter_map(|i| graph.stacks.get(*i))
        .flat_map(|s| s.cells.iter().map(|c| c.hottest))
        .fold(f32::MIN, f32::max);
    // (A flap's yield line cracks whole; a cable that tears parts at its
    // hinge; one whose anchors shear lets go of them.)
    let cut: Vec<u32> = if sg.drops {
        sg.supports.iter().map(|(l, _)| *l).collect()
    } else if sg.torn {
        vec![sg.hinge]
    } else {
        sg.anchors.clone()
    };
    let faces = cut
        .iter()
        .filter_map(|l| graph.links.get(*l))
        .flat_map(|k| link_faces(graph, k))
        .collect();
    Some(Failure {
        how: if sg.drops {
            How::Bent
        } else if sg.torn {
            How::Torn
        } else {
            How::Sheared
        },
        at,
        u: sg.u,
        temperature_c: hottest,
        faces,
        gap: None,
        // (Only a flap drops whole, parted from what rests on it round it.)
        span: if sg.drops {
            sg.span
                .iter()
                .filter_map(|i| graph.stacks.get(*i))
                .map(|s| (s.col, s.z0, s.z1()))
                .collect()
        } else {
            Vec::new()
        },
    })
}

/// How link `k` (a voxel of it `at`, utilisation `u`) gives: sheared, or
/// snapped bent if all brittle (a ductile span bent sags instead: none).
fn link_failure(graph: &Graph, k: &graph::Link, (at, u): (IVec3, f32)) -> Option<Failure> {
    let sheared = solve::utilisation(k.v.abs(), k.shear) >= solve::utilisation(k.m, k.bend);
    let how = if sheared {
        How::Sheared
    } else if k.brittle || graph.blow {
        How::Bent
    } else {
        return None;
    };
    let hottest = |i: u32| {
        graph.stacks.get(i).map_or(f32::MIN, |s| {
            s.cells.iter().map(|c| c.hottest).fold(f32::MIN, f32::max)
        })
    };
    Some(Failure {
        how,
        at,
        u,
        temperature_c: hottest(k.a).max(hottest(k.b)),
        faces: link_faces(graph, k),
        gap: None,
        span: Vec::new(),
    })
}

/// How cell `k` of stack `i` (a voxel of it `at`, utilisation `u`) gives:
/// pulled, its faces under it cracked; pressed, if it is its stack's worst
/// cell pressed (`worst`), crushed (a gap of `gap_layers` cells from it)
/// or, where buckling governs, buckled (the middle third of its segment).
fn stack_failure(
    graph: &Graph,
    (i, k): (u32, usize),
    (at, u): (IVec3, f32),
    (worst, gap_layers): (Option<usize>, i32),
) -> Option<Failure> {
    let s = graph.stacks.get(i)?;
    let c = s.cells.get(k)?;
    let cz = s.z0 + k as i32;
    if c.axial < 0.0 {
        let faces = below_faces(graph, s.col, cz);
        return Some(Failure {
            how: How::Torn,
            at,
            u,
            temperature_c: c.hottest,
            faces,
            gap: None,
            span: Vec::new(),
        });
    }
    if worst != Some(k) {
        return None;
    }
    let crushed = solve::utilisation(c.axial, c.squash);
    let (how, z0, z1) = match c.segment {
        Some((a, b)) if c.buckle > crushed => {
            // (The middle third of the segment, at least the gap's cells.)
            let len = b - a + 1;
            let gap = ((len + 1) / 3).max(gap_layers).min(len);
            let lo = a + (len - gap) / 2;
            (How::Buckled, lo, lo + gap - 1)
        }
        _ => (How::Crushed, cz, (cz + gap_layers - 1).min(s.z1())),
    };
    let hottest = (z0..=z1)
        .filter_map(|z| s.cell(z))
        .map(|c| c.hottest)
        .fold(f32::MIN, f32::max);
    Some(Failure {
        how,
        at,
        u,
        temperature_c: hottest,
        faces: Vec::new(),
        gap: Some((s.col, z0, z1)),
        span: Vec::new(),
    })
}

#[derive(Debug, Clone, Copy)]
enum Item {
    Link(u32),
    Cell(u32, usize),
}

/// Whether another link of `failing` lies further along the load's path
/// than link `l`: reached from `l`'s higher end by stacks of rising `φ`.
fn beyond(graph: &Graph, l: u32, failing: &BTreeSet<u32>) -> bool {
    let Some(link) = graph.links.get(l) else {
        return false;
    };
    let phi = |i: u32| {
        graph
            .stacks
            .get(i)
            .map_or(0.0, |s| if s.grounded { 0.0 } else { s.phi })
    };
    let top = if phi(link.a) >= phi(link.b) {
        link.a
    } else {
        link.b
    };
    let mut seen: BTreeSet<u32> = BTreeSet::from([top]);
    let mut todo = vec![top];
    while let Some(i) = todo.pop() {
        for k in graph
            .stacks
            .get(i)
            .map(|s| s.links.as_slice())
            .unwrap_or_default()
        {
            let Some(next) = graph.links.get(*k) else {
                continue;
            };
            let j = next.other(i);
            if *k != l && failing.contains(k) && phi(j) > phi(i) {
                return true;
            }
            if phi(j) > phi(i) && seen.insert(j) {
                todo.push(j);
            }
        }
    }
    false
}

/// The faces a link spans (each voxel on `a`'s side, along its axis).
fn link_faces(graph: &Graph, k: &graph::Link) -> Vec<(IVec3, u8)> {
    let (n, col) = (
        graph.n,
        graph.stacks.get(k.a).map_or(IVec2::ZERO, |s| s.col),
    );
    let mut out = Vec::new();
    for z in k.z0 * n..(k.z1 + 1) * n {
        for j in 0..n {
            let p = if k.axis == 0 {
                IVec3::new(col.x * n + n - 1, col.y * n + j, z)
            } else {
                IVec3::new(col.x * n + j, col.y * n + n - 1, z)
            };
            out.push((p, k.axis));
        }
    }
    out
}

/// The faces under cell `cz` of cell column `col` (each voxel below them,
/// up).
fn below_faces(graph: &Graph, col: IVec2, cz: i32) -> Vec<(IVec3, u8)> {
    let n = graph.n;
    let mut out = Vec::new();
    for dy in 0..n {
        for dx in 0..n {
            out.push((IVec3::new(col.x * n + dx, col.y * n + dy, cz * n - 1), 2));
        }
    }
    out
}

/// A component to solve: its id, system and `φ`, the iterations it has
/// left, those it took and whether it converged.
struct Job {
    id: u32,
    system: System,
    phi: Vec<f64>,
    left: u32,
    took: u32,
    ok: bool,
}

/// The `jobs` solved, each to the end, or with a `budget` (cell updates)
/// shared in rounds: each not converged the same iterations, as many as
/// the budget left buys them all, what one converging early leaves going
/// to the others in the next. If it does not buy them one each, one each
/// in order as far as it goes; a component bigger than all of it still
/// gets one, when it is the first. Gives the updates made.
fn solve_shared(jobs: &mut [Job], budget: Option<&mut usize>) -> usize {
    let run = |jobs: &mut [Job], most: &[u32]| -> usize {
        jobs.par_iter_mut()
            .zip(most)
            .map(|(j, m)| {
                if *m == 0 {
                    return 0;
                }
                let (k, done) = j.system.solve(&mut j.phi, *m);
                (j.left, j.took, j.ok) = (j.left - k.min(j.left), j.took + k, done);
                k as usize * j.system.cost()
            })
            .sum()
    };
    let Some(b) = budget else {
        let most: Vec<u32> = jobs.iter().map(|j| j.left).collect();
        return run(jobs, &most);
    };
    let mut updates = 0;
    loop {
        let live = |j: &Job| !j.ok && j.left > 0;
        let cost: usize = jobs
            .iter()
            .filter(|j| live(j))
            .map(|j| j.system.cost().max(1))
            .sum();
        if cost == 0 || *b == 0 {
            break;
        }
        let each = *b / cost;
        let mut fits = *b;
        let most: Vec<u32> = jobs
            .iter()
            .map(|j| {
                if !live(j) {
                    0
                } else if each > 0 {
                    each.min(j.left as usize) as u32
                } else if j.system.cost() <= fits || fits == *b {
                    fits = fits.saturating_sub(j.system.cost());
                    1
                } else {
                    fits = 0;
                    0
                }
            })
            .collect();
        let spent = run(jobs, &most);
        updates += spent;
        *b = b.saturating_sub(spent);
        if each == 0 || spent == 0 {
            break;
        }
    }
    updates
}
