//! Matter that gives way: the pieces no longer held up released as bodies
//! of their own, with every layer they hold (`Physics::release`), and the
//! one rule of what holds an owner up (`Physics::held`).

use std::collections::BTreeSet;

use glam::IVec3;
use voxphys_matter::scene::box_of;
use voxphys_matter::{BRICK, FACES, Object, Piece, Pose, Voxel};

use crate::{BodyId, Hooks, Key, Kind, Owner, Physics};

/// Fast voxel-aware `rests` using precomputed per-material lookup tables:
/// between two structural voxels, or two that carry nothing but their weight
/// (no shear strength: glass, board, contents, earth), yes. Between one of
/// each, only down: matter that carries nothing holds onto the structural
/// voxel under it, and holds one over it up only where its run under that
/// one reaches the ground `held`.
pub(crate) fn rests_voxels<'a>(
    object: &'a Object,
    carries_mat: &'a [bool],
    joins_mat: &'a [bool],
    held: &'a impl Fn(IVec3) -> bool,
) -> impl Fn(IVec3, Voxel, IVec3, Voxel) -> bool + 'a {
    let carries_v = move |v: Voxel| {
        carries_mat
            .get(usize::from(v.material.0))
            .copied()
            .unwrap_or(false)
    };
    let joins_v = move |v: Voxel| {
        joins_mat
            .get(usize::from(v.material.0))
            .copied()
            .unwrap_or(true)
    };
    move |p: IVec3, pv: Voxel, q: IVec3, qv: Voxel| {
        let cp = carries_v(pv);
        let cq = carries_v(qv);
        if cp == cq {
            return true;
        }
        if p.z == q.z {
            return false;
        }
        let (up_carries, mut down, mut down_carries) =
            if q.z > p.z { (cq, p, cp) } else { (cp, q, cq) };
        if !up_carries {
            return true;
        }
        // (A structural voxel on weight-only matter: down that run.)
        loop {
            if held(down) {
                return true;
            }
            let below = down - IVec3::Z;
            let below_v = object.get(below);
            let solid = below_v.is_some_and(joins_v);
            if down_carries || !solid || object.cracked(below, 2) {
                return false;
            }
            down = below;
            down_carries = below_v.is_some_and(carries_v);
        }
    }
}

impl<K: Key> Physics<K> {
    /// A body of `object` known by `key` (a body `key` was is taken out
    /// first), its host told it is a piece (`Hooks::piece`: what it
    /// carries moved with it from where it was cut, not brought in as
    /// `add_as` brings it).
    fn add_body_in(
        h: &mut impl Hooks<K>,
        key: K,
        object: Object,
        pose: Pose,
        kind: Kind,
    ) -> BodyId {
        Self::take_in(h, key);
        let p = h.physics_mut();
        p.scene.insert(key, object, pose);
        let id = p.make(key, kind).unwrap_or(BodyId(u32::MAX));
        h.piece(id);
        id
    }

    /// What holds `owner` up, the one rule of it: of the still matter (and
    /// a static body), its voxels below its lowest layer of bricks (the
    /// bottom of the world, `Object::bottom`); of a moving body, nothing.
    pub fn held(&self, owner: Owner) -> impl Fn(IVec3) -> bool + use<K> {
        self.held_with(owner, None)
    }

    /// `held`, with the voxels its host holds up besides
    /// (`Hooks::holds`).
    pub fn held_in<H: Hooks<K>>(h: &H, owner: Owner) -> impl Fn(IVec3) -> bool + use<K, H> {
        h.physics().held_with(owner, h.holds(owner))
    }

    /// `held`, with the voxels `pressed` held up besides.
    fn held_with(
        &self,
        owner: Owner,
        pressed: Option<BTreeSet<[i32; 3]>>,
    ) -> impl Fn(IVec3) -> bool + use<K> {
        let bottom = self
            .is_still(owner)
            .then(|| self.object(owner).and_then(Object::bottom))
            .flatten();
        move |v: IVec3| {
            bottom.is_some_and(|b| v.z < b)
                || pressed.as_ref().is_some_and(|p| p.contains(&v.to_array()))
        }
    }

    /// Each piece of `owner` that is no longer held up (`held`), walked
    /// from `from` (cracks honoured, liquid joining nothing:
    /// `Object::loose`), split off with all its layers into a dynamic body
    /// in place, each known by the key `fresh` makes of its id. A liquid
    /// goes with the first piece it touches. A body's pieces get its
    /// velocity at their middle, and its largest piece stays that body (a
    /// body with nothing left is gone). Gives the new bodies, largest
    /// first.
    pub fn release(
        &mut self,
        owner: Owner,
        from: &[IVec3],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        Self::release_in(self, owner, from, fresh)
    }

    /// `release`, its host `h` told (`Hooks`): what holds `owner` up
    /// (`holds`), each change (`changed`), the whole bricks gone
    /// (`bricks_gone`), each piece made a body (`piece`, and `split` from
    /// a body), and the body left with nothing removed.
    pub fn release_in<H: Hooks<K>>(
        h: &mut H,
        owner: Owner,
        from: &[IVec3],
        mut fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        let held = Self::held_in(h, owner);
        let p = h.physics();
        let still = p.is_still(owner);
        let Some((object, pose)) = p.placed(owner) else {
            return Vec::new();
        };
        let pieces: Vec<Piece> = {
            let joins_mat: Vec<bool> = (0..p.materials.len().min(256))
                .map(|i| {
                    p.materials
                        .get(voxphys_matter::MaterialId(i as u8))
                        .is_none_or(|m| m.flows.is_none())
                })
                .collect();
            let joins = |v: Voxel| {
                joins_mat
                    .get(usize::from(v.material.0))
                    .copied()
                    .unwrap_or(true)
            };
            match owner {
                _ if still => {
                    let carries_mat: Vec<bool> = (0..p.materials.len().min(256))
                        .map(|i| {
                            p.materials
                                .get(voxphys_matter::MaterialId(i as u8))
                                .is_some_and(|m| m.shear_mpa > 0.0)
                        })
                        .collect();
                    let across = rests_voxels(object, &carries_mat, &joins_mat, &held);
                    with_liquid(
                        object,
                        object.loose_across_voxels(from, &held, joins, across),
                        &joins,
                    )
                }
                Owner::Body(_) if crate::crush::joined_near(object, from, &joins) => Vec::new(),
                Owner::Body(_) => {
                    // (A landing's held voxels hold its load, not its pieces.)
                    let pieces = with_liquid(object, object.loose(from, |_| false, joins), &joins);
                    pieces.into_iter().skip(1).collect()
                }
                Owner::Still => Vec::new(),
            }
        };
        let mut made = Vec::new();
        for piece in pieces {
            let p = h.physics_mut();
            let Some(key) = p.key(owner) else { break };
            let Some(object) = p.scene.object_mut(key) else {
                break;
            };
            let before = crate::sheet::Before::of(object);
            let cut = object.split_off(&piece);
            if cut.is_empty() {
                continue;
            }
            let gone = touched(&piece);
            Self::changed_in(h, owner, (&gone, &gone), (before, &piece.whole));
            h.bricks_gone(owner, &piece.whole);
            let p = h.physics_mut();
            if still {
                p.wake_on(owner, (&piece, pose), cut.voxel_m());
            }
            if !piece.whole.is_empty()
                && let Some(object) = p.object(owner)
            {
                // (What its whole bricks' voxels took went with them.)
                let gone = |o: &Owner, v: &[i32; 3]| {
                    *o == owner && object.get(IVec3::from_array(*v)).is_none()
                };
                let gone: Vec<(Owner, [i32; 3])> = p
                    .taken
                    .keys()
                    .filter(|(o, v)| gone(o, v))
                    .copied()
                    .collect();
                for k in gone {
                    p.taken.remove(&k);
                }
            }
            let next = p.next_id();
            let id = Self::add_body_in(h, fresh(next), cut, pose, Kind::Dynamic);
            let p = h.physics_mut();
            if let Owner::Body(parent) = owner
                && let (Some(b), Some(at)) = (p.body(parent), p.body(id).map(|b| b.middle))
            {
                let (linear, angular) = (b.velocity_at(at), b.angular);
                p.set_velocity(id, linear, angular);
                h.split(parent, id);
            }
            made.push(id);
        }
        if let Owner::Body(id) = owner
            && h.physics().object(owner).is_none_or(Object::is_empty)
        {
            Self::remove_in(h, id);
        }
        made
    }
}

impl<K: Key> Physics<K> {
    /// Wakes what rests on or against `piece`'s whole bricks, just split
    /// off `owner` (placed at `pose`; voxels `s` on a side): each body in
    /// contact with `owner` within two voxels of their box. (`changed` was
    /// told only their corners.)
    fn wake_on(&mut self, owner: Owner, (piece, pose): (&Piece, Pose), s: f32) {
        let mut corners = piece
            .whole
            .iter()
            .map(|k| (*k * BRICK, (*k + IVec3::ONE) * BRICK));
        let Some(first) = corners.next() else { return };
        let (lo, hi) = corners.fold(first, |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        let (a, b) = box_of((lo.as_vec3() * s, hi.as_vec3() * s), |c| pose.to_world(c));
        let near = |id: BodyId| {
            self.bounds(id, 2.0 * s)
                .is_some_and(|(l, h)| l.cmple(b).all() && h.cmpge(a).all())
        };
        let woken: Vec<BodyId> = self
            .kept
            .keys()
            .filter_map(|(id, other)| (*other == owner).then_some(*id))
            .filter(|id| near(*id))
            .collect();
        for id in woken {
            self.wake(id);
        }
    }
}

/// The voxels a piece split off changed, as `Physics::changed` is told of
/// them: its voxels; each whole brick's eight corners where it is at the
/// piece's edge (what was made of the matter near a brick is within reach
/// of one of them), and one voxel of each brick inside it (what was made
/// of its own matter).
fn touched(piece: &Piece) -> Vec<IVec3> {
    let mut out = piece.voxels.clone();
    let whole: std::collections::BTreeSet<[i32; 3]> =
        piece.whole.iter().map(|k| k.to_array()).collect();
    let at = [0, BRICK - 1];
    for key in &piece.whole {
        let inside = (-1..=1).all(|z| {
            (-1..=1)
                .all(|y| (-1..=1).all(|x| whole.contains(&(*key + IVec3::new(x, y, z)).to_array())))
        });
        if inside {
            out.push(*key * BRICK);
            continue;
        }
        for z in at {
            for y in at {
                for x in at {
                    out.push(*key * BRICK + IVec3::new(x, y, z));
                }
            }
        }
    }
    out
}

/// `pieces` with the liquid (voxels `joins` says no of) that touches them
/// shared out: each liquid voxel joined through liquid to some piece goes
/// with the one nearest it through the liquid (the first in their order
/// where two are as near). A tank's fuel goes with the skin round it, and
/// a tank cut in two keeps the fuel of each half in that half.
fn with_liquid(
    object: &Object,
    mut pieces: Vec<Piece>,
    joins: &impl Fn(Voxel) -> bool,
) -> Vec<Piece> {
    let liquid = |p: IVec3| object.get(p).is_some_and(|v| !joins(v));
    // (Breadth first from every piece at once, each liquid voxel the
    // first piece's to reach it.)
    let mut queue: std::collections::VecDeque<(usize, IVec3)> = Default::default();
    for (i, piece) in pieces.iter().enumerate() {
        let next = piece.voxels.iter().flat_map(|p| FACES.map(|f| *p + f));
        queue.extend(next.filter(|q| liquid(*q)).map(|q| (i, q)));
    }
    if queue.is_empty() {
        return pieces;
    }
    let mut claimed: std::collections::BTreeMap<[i32; 3], usize> = Default::default();
    while let Some((i, p)) = queue.pop_front() {
        if claimed.contains_key(&p.to_array()) || pieces.iter().any(|q| q.holds(p)) {
            continue;
        }
        claimed.insert(p.to_array(), i);
        queue.extend(
            FACES
                .map(|f| p + f)
                .into_iter()
                .filter(|q| liquid(*q))
                .map(|q| (i, q)),
        );
    }
    for (p, i) in claimed {
        if let Some(piece) = pieces.get_mut(i) {
            piece.voxels.push(IVec3::from_array(p));
            piece.len += 1;
        }
    }
    for piece in &mut pieces {
        piece.voxels.sort_unstable_by_key(|p| (p.z, p.y, p.x));
    }
    pieces
}
