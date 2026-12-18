//! Destruction inside the contacts (`docs/engine.md` §7): what a
//! contact's samples hold as the two close (each sample's column of both
//! objects' voxels along its normal, the weaker giving first, a voxel at a
//! time, each until it has taken its knock), what the contacts that gave did
//! to the voxels that gave (`Physics::yields`), and knocking voxels out, the
//! pieces cut free becoming bodies.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Quat, Vec3};
use rayon::prelude::*;
use voxphys_matter::{FACES, MaterialId, Object, Voxel};

use crate::contact::{Patch, Touch};
use crate::sheet::{self, Goes, Sheets};
use crate::solver::{self, Constraint, Point, Sample, Stretch};
use crate::{BodyId, Hooks, Key, Owner, Physics, Whose};

/// What a contact that gave did to a voxel of the weaker matter where it
/// met (`docs/engine.md` §7): whose voxel, which, of what, the work
/// it took (J), whether it was crushed through its depth (gone: what the
/// work took is spent), whether it folds (a ductile sheet's of a body,
/// `sheet::folds`: crushed through, its matter folds on, `fold_to`, and is
/// not knocked out; still matter cannot carry a fold), the way it was
/// pushed (a unit
/// vector, its object's frame), and how fast what crushed it went there
/// (m/s, the world): what it flies on with when it is knocked out.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Yield {
    pub owner: Owner,
    pub voxel: IVec3,
    pub material: MaterialId,
    pub work: f32,
    pub through: bool,
    pub folds: bool,
    pub into: Vec3,
    pub going: Vec3,
}

/// What `Physics::knock_yields` takes out of one owner: the voxels knocked
/// out, and a sheet's folded (each with its way).
type Gone = (Vec<IVec3>, Vec<(IVec3, Vec3)>);

/// Who gives in a stretch of a column: whose voxel, which, of what, and
/// whether it holds through its depth (none: what is hollow there).
pub(crate) type Giver = Option<(Owner, IVec3, MaterialId, bool)>;

/// Where the matter of voxel `v` of `object`, a sheet's crushed through
/// its depth pushed along `into` (its frame), goes (`Yield::folds`): a
/// crushed sheet folds and keeps its matter, the fold stacking up behind
/// the way it is crushed (a tube crushed progressively folds into lobes
/// out of and into its wall, about a voxel deep in a sheet a voxel thick:
/// Wierzbicki & Abramowicz 1983; a panel pushed square on dents deeper):
/// the voxel next along the push, else one beside that across the push,
/// if one is empty. Where none is, and the next along the push is other
/// matter (a panel pressed flat onto what is behind it), it stays where
/// it is, `v`: what is behind it bears it, or gives under it. None where
/// its own sheet runs on along the push and its fold has no room (the
/// stack is closed up: the caller knocks it out).
pub fn fold_to(object: &Object, v: IVec3, into: Vec3) -> Option<IVec3> {
    let u = into.normalize_or_zero();
    if u == Vec3::ZERO {
        return None;
    }
    let next = object.voxel_at(object.centre_of(v) + u * object.voxel_m());
    let a = u.abs().max_position();
    let across = IVec3::AXES
        .into_iter()
        .enumerate()
        .filter(|(i, _)| *i != a)
        .map(|(_, e)| e);
    let room = std::iter::once(next)
        .chain(across.flat_map(|e| [next + e, next - e]))
        .find(|p| *p != v && object.get(*p).is_none());
    let own = object.get(v).map(|x| x.material);
    let backed = next != v && object.get(next).is_some_and(|x| Some(x.material) != own);
    room.or_else(|| backed.then_some(v))
}

/// One side of a sample's column: whose matter, in its object, from the
/// middle of the voxel it starts at, going into it (its frame), and the
/// radius (m) of the patch the two meet over.
struct Column<'a> {
    owner: Owner,
    object: &'a Object,
    start: Vec3,
    into: Vec3,
    patch: f32,
}

impl<'a> Column<'a> {
    /// `owner`'s (its object, turned `rot`) from voxel `v`, going into it
    /// along `way` (the world), met over a patch `patch` (m) in radius.
    fn new(
        (owner, object, rot): (Owner, &'a Object, Quat),
        v: IVec3,
        (way, patch): (Vec3, f32),
    ) -> Self {
        Self {
            owner,
            object,
            start: object.centre_of(v),
            into: rot.inverse() * way,
            patch,
        }
    }

    /// Its `k`th voxel `step` (m) apart, and what is there.
    fn at(&self, k: u32, step: f32) -> (IVec3, Option<Voxel>) {
        let v = self
            .object
            .voxel_at(self.start + self.into * (k as f32 * step));
        (v, self.object.get(v))
    }

    /// The stress (Pa) its voxel `v` (`x`) gives way at, pushed along it,
    /// and how it goes (`sheet::gives`: a sheet or plate carries the patch
    /// as a whole plate, broken round it or folding; else crushed, gone
    /// once its knock is taken), at its temperature (`hot_factor`);
    /// nothing gives where there is nothing.
    fn gives<K: Key>(
        &self,
        (physics, sheets): (&Physics<K>, &mut Sheets<'_>),
        (v, x): (IVec3, Option<Voxel>),
    ) -> (f32, Goes) {
        let Some(x) = x else {
            return (0.0, Goes::Knocked);
        };
        if !physics.rates().bodies_crush && matches!(self.owner, Owner::Body(_)) {
            return (f32::INFINITY, Goes::Knocked);
        }
        let row = physics.materials.get(x.material);
        let on = (self.object, self.owner, physics.is_still(self.owner));
        let sheet = |r| sheet::gives(on, v, ((x.material, r), sheets), (self.into, self.patch));
        let (stress, goes) = row
            .and_then(sheet)
            .unwrap_or_else(|| (physics.strength(x.material), Goes::Knocked));
        (stress * physics.hot_factor(self.owner, v, x.material), goes)
    }
}

/// Whether the voxels of `from` (those beside what changed in `object`)
/// that are matter and join (`joins`) are all joined face to face to each
/// other within a voxel of them, cracks honoured: then they are all of one
/// piece, and nothing came loose (of a body: what a piece cut free must
/// hold one of).
pub(crate) fn joined_near(object: &Object, from: &[IVec3], joins: &impl Fn(Voxel) -> bool) -> bool {
    let beside: Vec<IVec3> = from
        .iter()
        .copied()
        .filter(|p| object.get(*p).is_some_and(joins))
        .collect();
    let Some(first) = beside.first().copied() else {
        return true;
    };
    let lo = from.iter().fold(first, |a, g| a.min(*g)) - IVec3::splat(1);
    let hi = from.iter().fold(first, |a, g| a.max(*g)) + IVec3::splat(2);
    let dims = hi - lo;
    let at = |p: IVec3| {
        let q = p - lo;
        (q.cmpge(IVec3::ZERO).all() && q.cmplt(dims).all())
            .then(|| (q.x + dims.x * (q.y + dims.y * q.z)) as usize)
    };
    let mut seen = vec![false; dims.element_product().max(0) as usize];
    let mut queue = vec![first];
    if let Some(s) = at(first).and_then(|i| seen.get_mut(i)) {
        *s = true;
    }
    while let Some(p) = queue.pop() {
        for q in FACES.map(|f| p + f) {
            if let Some(s) = at(q).and_then(|i| seen.get_mut(i))
                && !*s
                && object.joined((p, q), joins)
            {
                *s = true;
                queue.push(q);
            }
        }
    }
    beside
        .iter()
        .all(|p| at(*p).and_then(|i| seen.get(i)).copied().unwrap_or(false))
}

/// The most voxels a column is read through.
const COLUMN: u32 = 16;

/// The most samples a patch's columns are read for one after another;
/// more, at once (`Physics::bears`).
const AT_ONCE: usize = 32;

impl<K: Key> Physics<K> {
    /// Knocks `voxels` out of `owner`'s matter (what took the work that
    /// knocks them out, `yields`), and makes a body of each piece that left
    /// cut free (`voxphys_matter::Object::loose`): of the still matter, each no
    /// longer joined face to face to its lowest layer of bricks (the bottom
    /// of the world); of a body, each but the largest, going on as it went
    /// there, each known by the key `fresh` makes of its id. A body with
    /// nothing left
    /// is gone. Gives the new bodies.
    pub fn knock(
        &mut self,
        owner: Owner,
        voxels: &[IVec3],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        Self::knock_in(self, owner, voxels, fresh)
    }

    /// `knock`, its host `h` told (`Hooks`).
    pub fn knock_in(
        h: &mut impl Hooks<K>,
        owner: Owner,
        voxels: &[IVec3],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let changes: Vec<(IVec3, Option<Voxel>)> = voxels.iter().map(|v| (*v, None)).collect();
        Self::cut_in(h, owner, &changes, fresh)
    }

    /// Knocks out what the last step crushed (`yields`) of the owners `of`
    /// takes, keeping the ledger: each voxel's work is added to what it has
    /// taken over the steps, and a voxel crushed through its depth
    /// (`Yield::through`: gone whatever its ledger says), or one whose
    /// take has reached its knock energy (`knocks_at`), is knocked out
    /// (`knock`) and struck off. A sheet's voxel that folds (`Yield::folds`)
    /// is folded instead (`fold`). Called once a step after it, this is
    /// the whole protocol of destruction; a user who wants to knock by
    /// other rules (keep a wall's rubble, say) reads `yields` instead: the
    /// yields of owners `of` leaves are kept there. A voxel changed by any
    /// edit (`edit`, `knock`, `fold`) has its take struck off. Gives the
    /// new bodies, in owner order.
    pub fn knock_yields(
        &mut self,
        of: impl Fn(Owner) -> bool,
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        Self::knock_yields_in(self, of, fresh)
    }

    /// `knock_yields`, its host `h` told (`Hooks`).
    pub fn knock_yields_in(
        h: &mut impl Hooks<K>,
        of: impl Fn(Owner) -> bool,
        mut fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let p = h.physics_mut();
        let mut gone: BTreeMap<Owner, Gone> = BTreeMap::new();
        // (The yields of the owners `of` leaves stay for `yields`.)
        let (mine, others): (Vec<Yield>, Vec<Yield>) = std::mem::take(&mut p.yields)
            .into_iter()
            .partition(|y| of(y.owner));
        p.yields = others;
        for y in mine {
            let voxel = y.voxel.to_array();
            let need = p.knocks_at(y.material, p.object(y.owner).map_or(0.0, Object::voxel_m));
            let taken = p.taken.entry((y.owner, voxel)).or_insert(0.0);
            *taken += y.work;
            if y.through || *taken >= need {
                p.taken.remove(&(y.owner, voxel));
                let (knocked, folded) = gone.entry(y.owner).or_default();
                if y.folds {
                    folded.push((y.voxel, y.into))
                } else {
                    knocked.push(y.voxel)
                }
            }
        }
        let mut made = Vec::new();
        for (owner, (mut knocked, folded)) in gone {
            knocked.sort_unstable_by_key(|v| v.to_array());
            knocked.dedup();
            made.extend(Self::knock_in(h, owner, &knocked, &mut fresh));
            made.extend(Self::fold_in(h, owner, &folded, &mut fresh));
        }
        made
    }

    /// Folds the matter of each of `owner`'s voxels `crushed`, a sheet's
    /// crushed through its depth, each pushed along its way (its frame:
    /// `Yield::folds`), on to where it has room (`fold_to`), one after
    /// another; knocks out those with none. A body's folds stay its own (a
    /// fold is its sheet bent, not cut, however its voxels now touch);
    /// of the still matter, a body is made of each piece no longer held
    /// up, as `knock` does (a dent pushed out of its sheet: as standing
    /// pieces fall). Gives the new bodies.
    pub fn fold(
        &mut self,
        owner: Owner,
        crushed: &[(IVec3, Vec3)],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        Self::fold_in(self, owner, crushed, fresh)
    }

    /// `fold`, its host `h` told (`Hooks`).
    pub fn fold_in(
        h: &mut impl Hooks<K>,
        owner: Owner,
        crushed: &[(IVec3, Vec3)],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let p = h.physics_mut();
        let Some(object) = p.key(owner).and_then(|k| p.scene.object_mut(k)) else {
            return Vec::new();
        };
        let before = crate::sheet::Before::of(object);
        // (Each voxel, what it is now.)
        let mut changes = Vec::new();
        for (v, into) in crushed {
            let to = fold_to(object, *v, *into);
            if to == Some(*v) {
                continue;
            }
            let voxel = object.get(*v);
            changes.push((*v, None));
            match to {
                // (Moved with its coat and layers.)
                Some(to) if object.move_voxel(*v, to) => changes.push((to, voxel)),
                _ => {
                    object.set(*v, None);
                }
            }
        }
        if p.is_still(owner) {
            return Self::cut_in(h, owner, &changes, fresh);
        }
        // (Each a voxel's matter gone, or come where there was none.)
        let changed: Vec<IVec3> = changes.iter().map(|(v, _)| *v).collect();
        Self::changed_in(h, owner, (&changed, &changed), (before, &[]));
        Vec::new()
    }

    /// Makes `changes` to `owner`'s matter (`edit`), and a body of each
    /// piece that left cut free (`release`, from each change and the
    /// voxels beside it). Gives the new bodies.
    fn cut_in(
        h: &mut impl Hooks<K>,
        owner: Owner,
        changes: &[(IVec3, Option<Voxel>)],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        Self::edit_in(h, owner, changes);
        let from: Vec<IVec3> = changes
            .iter()
            .flat_map(|(v, _)| std::iter::once(*v).chain(FACES.map(|f| *v + f)))
            .collect();
        Self::release_in(h, owner, &from, fresh)
    }

    /// What each contact that gave did to the matter that gave: each point
    /// that gave, its work shared among the stretches its samples' columns
    /// crossed as it closed on them over the step, by what each holds over
    /// how far it was crushed (crushed through its depth, `through`: a
    /// sample's column as wide as the voxel; one coarser than the samples
    /// is crushed through only where they crossed it, and goes once its
    /// knock is taken), summed by voxel.
    pub(crate) fn yielded(&self, constraints: &[Constraint], owners: &[Whose]) -> Vec<Yield> {
        let mut out: BTreeMap<(Owner, [i32; 3]), Yield> = BTreeMap::new();
        let size = |owner: Owner| self.object(owner).map_or(0.0, Object::voxel_m);
        for (c, w) in constraints.iter().zip(owners) {
            // (The samples' face a side: the finer voxel's.)
            let finer = size(Owner::Body(w.a)).min(size(w.b));
            for p in c.points.iter().filter(|p| p.work > 0.0) {
                // Each stretch its samples crossed: its giver, its share
                // (what it holds over how far), whether crushed through,
                // and where.
                let mut crossed = Vec::new();
                let range = p.samples.0 as usize..p.samples.1 as usize;
                let mine = c.samples.get(range.clone()).unwrap_or(&[]);
                for (x, t) in mine.iter().zip(w.bearing.get(range).unwrap_or(&[])) {
                    let (d0, d1) = (
                        solver::depth(p, x.rel, p.sep),
                        solver::depth(p, x.rel, p.least),
                    );
                    let column = c
                        .stretches
                        .get(x.stretches.0 as usize..x.stretches.1 as usize);
                    let column = column.unwrap_or(&[]);
                    for (k, length, held) in solver::pieces(column, (d0, d1)) {
                        let giver = w.gives.get(x.stretches.0 as usize + k).copied().flatten();
                        if let Some(g) = giver.filter(|_| held.is_finite() && held > 0.0) {
                            let to = column.get(k).map_or(f32::INFINITY, |s| s.to);
                            let whole = size(g.0) <= finer;
                            // (Into `a` along the normal, into `b` against it.)
                            let way = if g.0 == w.b { -t.normal } else { t.normal };
                            let into = self
                                .placed(g.0)
                                .map_or(way, |(_, pose)| pose.rot.inverse() * way);
                            crossed.push((g, held * length, whole && d1 >= to, (t.point, into)));
                        }
                    }
                }
                // What the point did, shared among them.
                let all: f32 = crossed.iter().map(|c| c.1).sum();
                for ((owner, voxel, material, folds), share, through, (at, into)) in crossed {
                    let by = if owner == w.b { Owner::Body(w.a) } else { w.b };
                    let going = match by {
                        Owner::Body(id) => self.body(id).map_or(Vec3::ZERO, |b| b.velocity_at(at)),
                        Owner::Still => Vec3::ZERO,
                    };
                    let y = out.entry((owner, voxel.to_array())).or_insert(Yield {
                        owner,
                        voxel,
                        material,
                        work: 0.0,
                        through: false,
                        folds,
                        into,
                        going,
                    });
                    y.work += p.work * share / all;
                    y.through |= through;
                }
            }
        }
        out.into_values().collect()
    }

    /// The column bearing sample `t` (of `a`'s, against `b`) crushes as the
    /// two close on each other there, a voxel `step` (m) at a time to
    /// `deep` (m): each voxel of the two's matter along its normal, into
    /// each from its surface, the weaker of the two that meet giving first.
    /// A giving voxel holds its strength over the sample's face (`step`²) as
    /// it is crushed, the work its strength times the volume crushed, until
    /// it has taken what knocks it out; then it is gone, and the rest of
    /// its depth closes freely. A thin sheet or plate gives as it is met
    /// (`sheet`): folding in its plane, or bent and stretched, it holds
    /// through its whole depth; broken or cut round a patch, it is gone
    /// once its knock is taken. Onto `stretches`, with
    /// who gives in each onto `gives`.
    fn column(
        &self,
        (a, b): ((Owner, &Object, Quat), (Owner, &Object, Quat)),
        (t, patch): (&Touch, f32),
        (step, deep): (f32, f32),
        (stretches, gives, sheets): (&mut Vec<Stretch>, &mut Vec<Giver>, &mut Sheets<'_>),
    ) {
        // (The normal is from `b` toward `a`: into `a` along it.)
        let (ca, cb) = (
            Column::new(a, t.voxels.0, (t.normal, patch)),
            Column::new(b, t.voxels.1, (-t.normal, patch)),
        );
        let face = step * step;
        // (From as deep as it is now: what was crushed has been knocked out,
        // and what is still there holds. An overlap read as matter already
        // crushed away held nothing and took no work: a piece pressed in, a
        // crumpled panel settling, fell on through with its contacts
        // reporting no force.)
        let start = (-t.sep).max(0.0);
        let (mut ka, mut kb, mut z) = (0u32, 0u32, start);
        let mut last: Option<(Owner, IVec3)> = None;
        let (mut at_a, mut at_b) = (ca.at(0, step), cb.at(0, step));
        // (Still matter cannot carry a fold: what of it is crushed through
        // goes with what crushed it.)
        let folds = |owner: Owner, x: Voxel| {
            !self.is_still(owner) && self.materials.get(x.material).is_some_and(sheet::folds)
        };
        // (What each side's voxel there gives at, read again only when that
        // side goes on.)
        let (mut ga, mut gb) = (
            ca.gives((self, sheets), at_a),
            cb.gives((self, sheets), at_b),
        );
        while z < start + deep && ka.max(kb) < COLUMN {
            let ((va, xa), (vb, xb)) = (at_a, at_b);
            let ((sa, fa), (sb, fb)) = (ga, gb);
            if sa.is_infinite() && sb.is_infinite() {
                stretches.push(Stretch {
                    to: f32::INFINITY,
                    holds: f32::INFINITY,
                });
                gives.push(None);
                return;
            }
            let (held, goes, giving, size) = if sa <= sb {
                ka += 1;
                at_a = ca.at(ka, step);
                ga = ca.gives((self, sheets), at_a);
                let folds = xa.is_some_and(|x| folds(ca.owner, x));
                (
                    sa,
                    fa,
                    xa.map(|x| (ca.owner, va, x.material, folds)),
                    ca.object.voxel_m(),
                )
            } else {
                kb += 1;
                at_b = cb.at(kb, step);
                gb = cb.gives((self, sheets), at_b);
                let folds = xb.is_some_and(|x| folds(cb.owner, x));
                (
                    sb,
                    fb,
                    xb.map(|x| (cb.owner, vb, x.material, folds)),
                    cb.object.voxel_m(),
                )
            };
            let same = giving.map(|g| (g.0, g.1));
            let holds = held * face;
            let knock = giving.map_or(0.0, |g| self.knocks_at(g.2, size));
            // (A fold takes nothing out until it is crushed through; what
            // breaks round a patch, its round's share.)
            let lasts = match goes {
                Goes::Knocked if holds > 0.0 => (knock / holds).min(step),
                Goes::Broken(share) if holds > 0.0 => (knock * share / holds).min(step),
                _ => step,
            };
            match stretches.last_mut() {
                // (A coarser voxel read again: the same, while it holds.)
                Some(s) if same.is_some() && same == last && s.holds > 0.0 => s.to += step,
                _ => {
                    stretches.push(Stretch {
                        to: z + lasts,
                        holds,
                    });
                    gives.push(giving);
                    if lasts < step {
                        stretches.push(Stretch {
                            to: z + step,
                            holds: 0.0,
                        });
                        gives.push(None);
                    }
                }
            }
            z += step;
            last = same;
        }
    }

    /// The stress (Pa) a voxel of material `id` gives way at crushed: its
    /// row's crush strength times the share of its voxel it fills (a sheet
    /// is its solid's thickness there); one with none never gives (what is
    /// never built into the world: worn and carried things).
    pub(crate) fn strength(&self, id: MaterialId) -> f32 {
        match self.materials.get(id) {
            Some(m) if m.crush_mpa > 0.0 => m.crush_mpa * 1e6 * m.fill,
            _ => f32::INFINITY,
        }
    }

    /// `k_y,θ` (or `k_c,θ`) of row `id` at the temperature of `owner`'s
    /// voxel `v`: 1 where the row has `Weakens::NONE` or the owner's heat
    /// layer is empty (one emptiness check, then one brick lookup).
    pub(crate) fn hot_factor(&self, owner: Owner, v: IVec3, id: MaterialId) -> f32 {
        let Some(weakens) = self
            .materials
            .get(id)
            .map(|m| m.weakens)
            .filter(|w| !w.is_none())
        else {
            return 1.0;
        };
        let Some(heat) = self
            .object(owner)
            .map(|o| &o.layers().heat)
            .filter(|h| !h.is_empty())
        else {
            return 1.0;
        };
        weakens.strength(self.ambient_c + heat.get(v).theta)
    }

    /// What knocks a voxel `size` (m) a side of material `id` out pressed
    /// (J): its row's `knock_j` (a voxel 1/32 m a side's, of the solid), as
    /// much of it as the voxel's size and fill hold. A living tissue's (one
    /// blood flows through) is its crushing strength through its strain at
    /// it, strength over modulus, at most its whole depth: a press is slow,
    /// and its `knock_j` is a round's channel torn in a millisecond (fitted
    /// to Fackler's wound profiles). Bone breaks at 1.3 % (133 MPa over
    /// 10.1 GPa: 53 J a voxel); the soft tissues are crushed through their
    /// depth, flowing out of the way. One with no `knock_j` is crushed
    /// through its depth: its strength over its whole volume. (Knocked out
    /// by no work, it held a contact over no way at all: a hole only the
    /// contact saw, never taken out, and a heavy body fell on through the
    /// ground behind it.)
    pub fn knocks_at(&self, id: MaterialId, size: f32) -> f32 {
        let Some(m) = self.materials.get(id) else {
            return 0.0;
        };
        let crushed = m.crush_mpa * 1e6 * m.fill * size.powi(3);
        if m.perfusion > 0.0 {
            return crushed * (m.crush_mpa / m.modulus_mpa).min(1.0);
        }
        if m.knock_j > 0.0 {
            m.knock_j * m.fill * (size * 32.0).powi(3)
        } else {
            crushed
        }
    }

    /// Each of `patch`'s bearing samples (between `a` and `b`, `finer` the
    /// finer voxel) with the point of `points` nearest it (a point that
    /// stands for none, for itself), by how much farther it is, with the
    /// column it crushes: the samples (each point given its own), their
    /// columns' stretches, the samples' touches, and who gives in each
    /// stretch.
    pub(crate) fn bears(
        &self,
        (a, b): (Owner, Owner),
        patch: &Patch,
        (finer, sheets): (f32, &mut Sheets<'_>),
        points: &mut [Point],
    ) -> (Vec<Sample>, Vec<Stretch>, Vec<Touch>, Vec<Giver>) {
        let side = |owner: Owner| self.placed(owner).map(|(o, pose)| (owner, o, pose.rot));
        let (Some(sa), Some(sb)) = (side(a), side(b)) else {
            return (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        };
        // One column a line of voxels: of the samples on a line along the
        // normal through the sampled side's voxels, the nearest, its column
        // crushing the line (a wall met edge-on has samples along its sides
        // near the face, each reading the same voxels; a voxel's face has
        // several).
        let mut lead: Vec<Touch> = patch.bearing.clone();
        lead.sort_by(|x, y| x.sep.total_cmp(&y.sep));
        let basis_a = (sa.2.inverse() * patch.normal).any_orthonormal_pair();
        let basis_b = (sb.2.inverse() * -patch.normal).any_orthonormal_pair();
        let mut met: BTreeSet<[i32; 2]> = BTreeSet::new();
        lead.retain(|t| {
            let (object, v, (e1, e2)) = match t.from {
                Some(false) => (sb.1, t.voxels.1, basis_b),
                _ => (sa.1, t.voxels.0, basis_a),
            };
            let c = object.centre_of(v);
            let line = [
                (c.dot(e1) / finer).floor() as i32,
                (c.dot(e2) / finer).floor() as i32,
            ];
            met.insert(line)
        });
        // (The patch as a disc of its columns' faces.)
        let disc = (lead.len() as f32 * finer * finer / std::f32::consts::PI).sqrt();
        let mut mine: Vec<(usize, Touch)> = Vec::new();
        for t in &lead {
            let nearest = patch.points.iter().enumerate().min_by(|x, y| {
                x.1.point
                    .distance_squared(t.point)
                    .total_cmp(&y.1.point.distance_squared(t.point))
            });
            if let Some((i, _)) = nearest {
                mine.push((i, *t));
            }
        }
        for (i, t) in patch.points.iter().enumerate() {
            if !mine.iter().any(|(j, _)| *j == i) {
                mine.push((i, *t));
            }
        }
        mine.sort_by_key(|(i, _)| *i);
        let deep = patch.closes + finer;
        // Each sample's column (many, at once), in the points' order.
        mine.retain(|(i, _)| *i < points.len());
        let columns: Vec<(Vec<Stretch>, Vec<Giver>, sheet::Reads)> = if mine.len() > AT_ONCE {
            let forked = sheets.fork();
            mine.par_iter()
                .map(|(_, t)| {
                    let (mut stretches, mut gives, mut sheets) =
                        (Vec::new(), Vec::new(), forked.fork());
                    let into = (&mut stretches, &mut gives, &mut sheets);
                    self.column((sa, sb), (t, disc), (finer, deep), into);
                    (stretches, gives, sheets.new)
                })
                .collect()
        } else {
            mine.iter()
                .map(|(_, t)| {
                    let (mut stretches, mut gives) = (Vec::new(), Vec::new());
                    let into = (&mut stretches, &mut gives, &mut *sheets);
                    self.column((sa, sb), (t, disc), (finer, deep), into);
                    (stretches, gives, sheet::Reads::default())
                })
                .collect()
        };
        let (mut samples, mut stretches, mut gives) = (Vec::new(), Vec::new(), Vec::new());
        let mut bearing = Vec::with_capacity(mine.len());
        let mut made = mine.iter().zip(columns).peekable();
        for (i, p) in points.iter_mut().enumerate() {
            let start = samples.len() as u32;
            let mut own_samples = Vec::new();
            while let Some(((_, t), (own_stretches, own_gives, reads))) =
                made.next_if(|((j, _), _)| *j == i)
            {
                let own = patch.points.get(i).map_or(*t, |o| *o);
                let from = stretches.len() as u32;
                stretches.extend(own_stretches);
                gives.extend(own_gives);
                sheets.new.extend(reads);
                let to = stretches.len() as u32;
                let (rel, off) = (t.sep - own.sep, t.point - own.point);
                own_samples.push((
                    Sample {
                        rel,
                        off,
                        stretches: (from, to),
                    },
                    *t,
                ));
            }
            // (Nearest first: the solver reads them only as far as they
            // reach, `solver::press`.)
            own_samples.sort_by(|x, y| x.0.rel.total_cmp(&y.0.rel));
            for (x, t) in own_samples {
                samples.push(x);
                bearing.push(t);
            }
            p.samples = (start, samples.len() as u32);
            p.unbounded = samples
                .get(start as usize..)
                .unwrap_or(&[])
                .iter()
                .any(|x| {
                    stretches
                        .get(x.stretches.0 as usize)
                        .is_some_and(|s| s.holds.is_infinite())
                });
        }
        (samples, stretches, bearing, gives)
    }
}
