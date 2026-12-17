//! Which bodies may meet this step (their boxes, swept by their going,
//! awake) and where they meet: the broad phase and the narrow.

use glam::{IVec3, Mat3, Vec3};
use rayon::prelude::*;
use voxphys_matter::scene::box_of;
use voxphys_matter::{BRICK, Object, Pose, Scene};

use crate::contact::{self, Around, Kept, Met, Motion, Patch, Side};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::field::{self, Access, Lack, Shape};
use crate::{BodyId, Filter, Found, Key, Kind, Owner, Physics};

impl<K: Key> Physics<K> {
    /// A body's box in the world (m): its voxels', turned, widened by
    /// `grow` (m).
    pub fn bounds(&self, id: BodyId, grow: f32) -> Option<(Vec3, Vec3)> {
        let body = self.body(id)?;
        let object = self.object(Owner::Body(id))?;
        let (lo, hi) = body.voxel_box()?;
        let s = object.voxel_m();
        let pose = body.pose();
        let (a, b) = box_of((lo.as_vec3() * s, hi.as_vec3() * s), |c| pose.to_world(c));
        Some((a - Vec3::splat(grow), b + Vec3::splat(grow)))
    }

    /// The box `owner`'s voxels fill (voxel coordinates, the upper one
    /// past the last): a body's exactly, the still matter's bricks'.
    pub(crate) fn voxel_box_of(&self, owner: Owner) -> Option<(IVec3, IVec3)> {
        match owner {
            Owner::Still => self.object(owner)?.brick_bounds(),
            Owner::Body(id) => self.body(id)?.voxel_box(),
        }
    }

    /// The still matter's fields its awake bodies may read in the next few
    /// steps made ahead, off the step (`Shape::make_ahead`): its bricks
    /// within each pushed body's box as it goes for `AHEAD` steps of `dt`
    /// (swept along its velocity, widened by its turn and a voxel of the
    /// still matter's), the slowest bodies' first, `AHEAD_MOST` at most.
    /// Only bricks that may have a field are looked over, `AHEAD_LOOKED`
    /// at most: a body flung fast sweeps a box as long as its speed, and
    /// one at 1000 m/s swept tens of millions of bricks (gigabytes, in one
    /// step).
    pub(crate) fn still_ahead(&mut self, dt: f32) {
        let Some(still) = self.scene.object(self.still_key) else {
            return;
        };
        let Some((least, most)) = self.still.reached(still) else {
            return;
        };
        // (The still matter's frame is the world's.)
        let (s, per) = (still.voxel_m(), 1.0 / still.voxel_m());
        let mut boxes = Vec::new();
        for (id, b) in self.bodies() {
            // (What is not pushed never meets the still matter.)
            if b.kind != Kind::Dynamic || b.asleep() || !self.filter(id).meets(Filter::DEFAULT) {
                continue;
            }
            // (Turned any way, it is within its reach of its middle.)
            let turn = (b.angular.length() * b.reach * dt * AHEAD).min(2.0 * b.reach);
            let Some((lo, hi)) = self.bounds(id, turn + 2.0 * s) else {
                continue;
            };
            let way = b.linear * dt * AHEAD;
            let (lo, hi) = (lo.min(lo + way), hi.max(hi + way));
            let (lo, hi) = (
                Shape::brick_of(lo * per).max(least),
                Shape::brick_of(hi * per).min(most),
            );
            boxes.push((b.linear.length(), lo, hi));
        }
        boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (Each once, the first time it comes.)
        let mut seen = field::Set::default();
        let keys: Vec<IVec3> = boxes
            .into_iter()
            .flat_map(|(_, lo, hi)| field::boxed(lo, hi + IVec3::ONE))
            .filter(|k| seen.insert(*k))
            .take(AHEAD_LOOKED)
            .collect();
        self.still.make_ahead(still, &keys, AHEAD_MOST);
    }

    /// How far a body reaches from its middle (m).
    pub(crate) fn reach(&self, id: BodyId) -> f32 {
        self.body(id).map_or(0.0, |b| b.reach)
    }

    /// The pairs whose boxes, widened by their motion this step, overlap:
    /// sorted by the first body, then the other (still matter first). (What
    /// is not pushed, kinematic and static bodies, never meets its like:
    /// each of those is swept against the pushed alone.)
    pub(crate) fn pairs(&self, dt: f32) -> Vec<(BodyId, Owner)> {
        // (What is not pushed: kinematic and static bodies.)
        let fixed = |id: BodyId| self.body(id).is_some_and(|b| b.kind != Kind::Dynamic);
        let mut boxes: Vec<(BodyId, Vec3, Vec3, bool)> = Vec::new();
        for (id, b) in self.bodies() {
            let moving = b.linear.length() + b.angular.length() * self.reach(id);
            let s = self.object(Owner::Body(id)).map_or(0.0, Object::voxel_m);
            if let Some((lo, hi)) = self.bounds(id, moving * dt + 2.0 * s) {
                boxes.push((id, lo, hi, fixed(id)));
            }
        }
        boxes.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.0.cmp(&b.0)));
        // The pushed ones' places among them.
        let pushed: Vec<usize> = (0..boxes.len())
            .filter(|i| boxes.get(*i).is_some_and(|b| !b.3))
            .collect();
        let mut pairs = Vec::new();
        let joined = self.joined.as_ref().map_or(&[][..], |j| &j.pairs);
        let meet = |(a, alo, ahi): (BodyId, Vec3, Vec3), (b, blo, bhi): (BodyId, Vec3, Vec3)| {
            let (x, y) = if a < b { (a, b) } else { (b, a) };
            let met = alo.cmple(bhi).all()
                && blo.cmple(ahi).all()
                && self.filter(x).meets(self.filter(y))
                && joined.binary_search(&(x, y)).is_err();
            let (x, y) = if self.is_still(Owner::Body(x)) {
                (y, x)
            } else {
                (x, y)
            };
            met.then_some((x, Owner::Body(y)))
        };
        for (i, &(a, alo, ahi, a_fixed)) in boxes.iter().enumerate() {
            if a_fixed {
                // (Two that never move never meet; the one that moves is
                // the first, its samples met against the other's matter.)
                let after = pushed.partition_point(|k| *k <= i);
                for (b, blo, bhi, _) in pushed.iter().skip(after).filter_map(|k| boxes.get(*k)) {
                    if blo.x > ahi.x {
                        break;
                    }
                    pairs.extend(meet((a, alo, ahi), (*b, *blo, *bhi)));
                }
                continue;
            }
            if self.filter(a).meets(Filter::DEFAULT) && self.still_meets((alo, ahi)) {
                pairs.push((a, Owner::Still));
            }
            for (b, blo, bhi, _) in boxes.iter().skip(i + 1) {
                if blo.x > ahi.x {
                    break;
                }
                pairs.extend(meet((a, alo, ahi), (*b, *blo, *bhi)));
            }
        }
        pairs.sort();
        pairs
    }

    /// Whether the box from `lo` to `hi` (the world, m) meets a brick of
    /// the still matter that holds anything (one over more bricks than
    /// `STILL_BRICKS`: whether it meets the bricks' box).
    fn still_meets(&self, (lo, hi): (Vec3, Vec3)) -> bool {
        let Some(object) = self.object(Owner::Still) else {
            return false;
        };
        let Some((slo, shi)) = object.brick_bounds() else {
            return false;
        };
        let side = object.voxel_m() * BRICK as f32;
        let brick = |p: Vec3| (p / side).floor().as_ivec3();
        let (a, b) = (
            brick(lo).max(slo / BRICK),
            brick(hi).min(shi / BRICK - IVec3::ONE),
        );
        if a.cmpgt(b).any() {
            return false;
        }
        let n = (b - a + IVec3::ONE).as_i64vec3();
        if n.x * n.y * n.z > STILL_BRICKS {
            return true;
        }
        (a.z..=b.z).any(|z| {
            (a.y..=b.y).any(|y| (a.x..=b.x).any(|x| object.has_brick(IVec3::new(x, y, z))))
        })
    }

    /// Whether `owner`'s matter moves this step: a body neither static
    /// nor asleep.
    pub fn awake(&self, owner: Owner) -> bool {
        match owner {
            Owner::Still => false,
            Owner::Body(id) => self
                .body(id)
                .is_some_and(|b| b.kind != Kind::Static && !b.asleep()),
        }
    }

    /// Whether `owner`'s matter stands still for good: the still matter, or
    /// a static body (met as the still matter is: never sampled, smoothed
    /// wide).
    pub fn is_still(&self, owner: Owner) -> bool {
        match owner {
            Owner::Still => true,
            Owner::Body(id) => self.body(id).is_some_and(|b| b.kind == Kind::Static),
        }
    }

    /// Each pair with a side awake tested; a sleeping side met is woken,
    /// and its own pairs tested in turn. A pair the pre-test finds too far
    /// apart to meet this step is not met (`cannot_meet`); the rest are met
    /// at once, reading only what is made of their shapes; one that lacks
    /// anything is met again on its own, making it. What it did, counted.
    pub(crate) fn narrow(&mut self, pairs: &[(BodyId, Owner)], dt: f32) -> (Vec<Found>, Tally) {
        let mut tested = vec![false; pairs.len()];
        let mut found = Vec::new();
        let mut tally = Tally::default();
        let joined = self.joined.take().unwrap_or_default();
        let figures = &joined.figures;
        let nearby = Near::of(pairs);
        loop {
            let now: Vec<(BodyId, Owner)> = tested
                .iter_mut()
                .zip(pairs)
                .filter(|(done, (a, b))| !**done && (self.awake(Owner::Body(*a)) || self.awake(*b)))
                .map(|(done, pair)| {
                    *done = true;
                    *pair
                })
                .collect();
            if now.is_empty() {
                break;
            }
            let (near, started) = (now.len(), Instant::now());
            let now: Vec<(BodyId, Owner)> = now
                .into_iter()
                .filter(|(a, b)| !self.cannot_meet(*a, *b, dt))
                .collect();
            tally.pretest += started.elapsed();
            tally.apart += near - now.len();
            tally.met += now.len();
            for (a, b) in &now {
                self.sync_pair(*a, *b);
            }
            let met = self.meet_all(&now, dt, (&mut tally, figures), &nearby);
            for ((a, b), patches) in now.into_iter().zip(met) {
                let patches = match patches {
                    Some(patches) => patches,
                    None => {
                        let started = Instant::now();
                        let patches = self.collide(a, b, dt, &nearby);
                        tally.meetings += 1;
                        *tally.of(self.class(a, b, figures)) += started.elapsed();
                        patches
                    }
                };
                if !patches.is_empty() {
                    tally.touched += 1;
                    for owner in [Owner::Body(a), b] {
                        if let Owner::Body(id) = owner
                            && !self.is_still(owner)
                        {
                            self.wake(id);
                        }
                    }
                }
                found.push(Found { a, b, patches });
            }
        }
        found.sort_by_key(|x| (x.a, x.b));
        self.joined = Some(joined);
        (found, tally)
    }

    /// Whether pair `a`, `b` cannot meet this step: no motion to read, or
    /// too far apart (`apart`).
    fn cannot_meet(&self, a: BodyId, b: Owner, dt: f32) -> bool {
        self.motion(a, b, dt)
            .is_none_or(|motion| self.apart(a, b, motion))
    }

    /// Which of the narrow phase's times pair `a`, `b`'s goes to: one
    /// figure's own (`figures`: each body's figure), the still matter's,
    /// or another's (`Tally::of`).
    fn class(&self, a: BodyId, b: Owner, figures: &[usize]) -> Class {
        let figure = |id: BodyId| figures.get(id.0 as usize).copied();
        match b {
            _ if self.is_still(b) => Class::Still,
            Owner::Body(id) if figure(a).is_some() && figure(a) == figure(id) => Class::Own,
            _ => Class::Other,
        }
    }

    /// Pairs `now` met at once, reading only what their shapes have made;
    /// what those that lacked anything lacked made (each shape's at once),
    /// and they met again, a few times, each brick that lacked nothing not
    /// met again (`contact::Met`); none for one that still lacks.
    fn meet_all(
        &mut self,
        now: &[(BodyId, Owner)],
        dt: f32,
        (tally, figures): (&mut Tally, &[usize]),
        near: &Near,
    ) -> Vec<Option<Vec<Patch>>> {
        let mut met: Vec<Option<Vec<Patch>>> = vec![None; now.len()];
        let mut kept: Vec<Kept> = (0..now.len()).map(|_| Kept::default()).collect();
        let mut asked: Vec<usize> = (0..now.len()).collect();
        for _ in 0..MEET_AGAIN {
            if asked.is_empty() {
                break;
            }
            tally.meetings += asked.len();
            let this = &*self;
            let tried: Vec<_> = asked
                .par_iter()
                .with_min_len(SMALL)
                .map(|i| {
                    let started = Instant::now();
                    let meeting = match (now.get(*i), kept.get(*i)) {
                        (Some((a, b)), Some(kept)) => this.collide_read((*a, *b), dt, kept, near),
                        _ => (
                            Some(Vec::new()),
                            (Lack::default(), Lack::default()),
                            Vec::new(),
                        ),
                    };
                    (meeting, started.elapsed())
                })
                .collect();
            let mut lacks: BTreeMap<Owner, Lack> = BTreeMap::new();
            let mut again = Vec::new();
            for (i, ((patches, (la, lb), found), took)) in asked.into_iter().zip(tried) {
                if let Some((a, b)) = now.get(i) {
                    *tally.of(self.class(*a, *b, figures)) += took;
                    for (owner, lack) in [(Owner::Body(*a), la), (*b, lb)] {
                        if !lack.is_nothing() {
                            lacks.entry(owner).or_default().add(lack);
                        }
                    }
                }
                match patches {
                    Some(patches) => {
                        if let Some(m) = met.get_mut(i) {
                            *m = Some(patches);
                        }
                    }
                    None => {
                        again.push(i);
                        if let Some(kept) = kept.get_mut(i) {
                            kept.extend(found);
                        }
                    }
                }
            }
            self.make_lacking(&lacks);
            asked = again;
        }
        met
    }

    /// What each shape of `lacks` lacked made, the shapes at once.
    fn make_lacking(&mut self, lacks: &BTreeMap<Owner, Lack>) {
        if lacks.is_empty() {
            return;
        }
        let Physics {
            scene,
            keys,
            still_key,
            still,
            shapes,
            ..
        } = self;
        let fill = |shape: &mut Shape, object: Option<&Object>, lack: Option<&Lack>| {
            let (Some(object), Some(lack)) = (object, lack) else {
                return;
            };
            shape.have_none(&lack.none);
            shape.make(object, &lack.fields);
            shape.make_samples(object, &lack.samples);
        };
        rayon::join(
            || fill(still, scene.object(*still_key), lacks.get(&Owner::Still)),
            || {
                shapes
                    .par_iter_mut()
                    .with_min_len(SMALL_SHAPES)
                    .enumerate()
                    .for_each(|(i, shape)| {
                        if let Some(lack) = lacks.get(&Owner::Body(BodyId(i as u32))) {
                            let object = keys.get(i).and_then(|k| scene.object(*k));
                            fill(shape, object, Some(lack));
                        }
                    });
            },
        );
    }

    /// Pair `a`, `b`'s shapes made to forget what their matter no longer is.
    fn sync_pair(&mut self, a: BodyId, b: Owner) {
        let scene = &self.scene;
        let object = |owner: Owner| match owner {
            Owner::Still => scene.object(self.still_key),
            Owner::Body(id) => self.keys.get(id.0 as usize).and_then(|k| scene.object(*k)),
        };
        if let (Some(o), Some(shape)) = (object(Owner::Body(a)), self.shapes.get_mut(a.0 as usize))
        {
            shape.sync(o);
        }
        match b {
            Owner::Still => {
                if let Some(o) = object(b) {
                    self.still.sync(o);
                }
            }
            Owner::Body(id) => {
                if let (Some(o), Some(shape)) = (object(b), self.shapes.get_mut(id.0 as usize)) {
                    shape.sync(o);
                }
            }
        }
    }

    /// Where pair `a`, `b`'s matter meets this step.
    pub(crate) fn collide(&mut self, a: BodyId, b: Owner, dt: f32, near: &Near) -> Vec<Patch> {
        let Some(pair) = self.pair(a, b, dt) else {
            return Vec::new();
        };
        let around = self.around((a, b), near);
        let (ia, still) = (a.0 as usize, &mut self.still);
        let (sa, sb) = match b {
            Owner::Still => (self.shapes.get_mut(ia), Some(still)),
            Owner::Body(id) => {
                // (Either may come first among the shapes: a static body
                // is a pair's second whatever its place.)
                let ib = id.0 as usize;
                let (lo, hi) = self.shapes.split_at_mut(ia.max(ib));
                let (low, high) = (lo.get_mut(ia.min(ib)), hi.first_mut());
                if ia < ib { (low, high) } else { (high, low) }
            }
        };
        let (Some(sa), Some(sb)) = (sa, sb) else {
            return Vec::new();
        };
        let scene = &self.scene;
        let (Some(oa), Some(ob)) = (scene.object(pair.keys.0), scene.object(pair.keys.1)) else {
            return Vec::new();
        };
        sa.sync(oa);
        sb.sync(ob);
        let around = read_around(scene, &around);
        let sides = (Access::Make(sa), Access::Make(sb));
        meet(&pair, (oa, ob), sides, (&around, None))
            .0
            .unwrap_or_default()
    }

    /// As `collide`, reading only what is made of their shapes (synced
    /// already), and what its bricks met in an earlier round as they met it
    /// (`kept`): none if either lacked anything; what each lacked; and what
    /// its bricks met (`contact::Met`).
    fn collide_read(&self, (a, b): (BodyId, Owner), dt: f32, kept: &Kept, near: &Near) -> Meeting {
        let nothing = (
            Some(Vec::new()),
            (Lack::default(), Lack::default()),
            Vec::new(),
        );
        let Some(pair) = self.pair(a, b, dt) else {
            return nothing;
        };
        let sa = self.shapes.get(a.0 as usize);
        let sb = match b {
            Owner::Still => Some(&self.still),
            Owner::Body(id) => self.shapes.get(id.0 as usize),
        };
        let objects = (
            self.scene.object(pair.keys.0),
            self.scene.object(pair.keys.1),
        );
        let (Some(sa), Some(sb), (Some(oa), Some(ob))) = (sa, sb, objects) else {
            return nothing;
        };
        let read = (
            Access::Read(sa, Lack::default()),
            Access::Read(sb, Lack::default()),
        );
        let around = read_around(&self.scene, &self.around((a, b), near));
        meet(&pair, (oa, ob), read, (&around, Some(kept)))
    }

    /// What is near pair `a`, `b` but the two (`Near`), as its meeting reads
    /// it (`contact::Around`): each one's key, pose and box. What is near
    /// either of the two that is pushed: whatever is where they meet is near
    /// it (a static body or the still matter is near all that is pushed
    /// round it).
    fn around(&self, (a, b): (BodyId, Owner), near: &Near) -> Nearby<K> {
        let pushed = |o: &Owner| match o {
            Owner::Body(id) => self.body(*id).is_some_and(|b| b.kind == Kind::Dynamic),
            Owner::Still => false,
        };
        let a = Owner::Body(a);
        let mut others: Vec<Owner> = [a, b]
            .iter()
            .filter(|o| pushed(o))
            .flat_map(|o| near.0.get(o).into_iter().flatten().copied())
            .filter(|o| *o != a && *o != b)
            .collect();
        others.sort();
        others.dedup();
        others
            .into_iter()
            .filter_map(|o| {
                let key = self.key(o)?;
                let pose = self.scene.pose(key)?;
                let bounds = match o {
                    Owner::Still => (Vec3::NEG_INFINITY, Vec3::INFINITY),
                    Owner::Body(id) => self.bounds(id, 0.0)?,
                };
                Some((key, pose, bounds))
            })
            .collect()
    }

    /// What pair `a`, `b`'s meeting reads but its shapes.
    fn pair(&self, a: BodyId, b: Owner, dt: f32) -> Option<Pair<K>> {
        let motion = self.motion(a, b, dt)?;
        let b_still = self.is_still(b);
        let (ka, kb) = (self.key(Owner::Body(a))?, self.key(b)?);
        let poses = (self.scene.pose(ka)?, self.scene.pose(kb)?);
        let body = self.bodies.get(a.0 as usize)?;
        // (Against the still matter, its voxels that pass through it meet
        // none of it.)
        let passes: Vec<u8> = if b_still {
            body.passes
                .iter()
                .filter(|(_, o)| *o == b)
                .map(|(t, _)| *t)
                .collect()
        } else {
            Vec::new()
        };
        // Where the pair touched last step, and the normal there toward
        // each side, in the other's frame (what each side's samples read).
        let (mut came_a, mut came_b) = (Vec::new(), Vec::new());
        let (to_a, to_b) = (poses.0.rot.inverse(), poses.1.rot.inverse());
        for k in self.kept.get(&(a, b)).into_iter().flatten() {
            let at = body.middle + body.rot * k.arm;
            came_a.push((at, to_b * k.normal));
            came_b.push((at, to_a * -k.normal));
        }
        let boxes = (self.voxel_box_of(Owner::Body(a)), self.voxel_box_of(b));
        Some(Pair {
            keys: (ka, kb),
            boxes,
            poses,
            passes,
            came: (came_a, came_b),
            motion,
            b_still,
        })
    }

    /// Whether two bodies are too far apart for their matter to meet this
    /// step: their voxels' boxes, each turned with its body, apart along
    /// some axis (`Boxed::apart`) by more than they may close and a voxel
    /// more. (A sample lies on the smoothed surface, within its voxels'
    /// faces, and touches only within the margin: boxes farther apart than
    /// the margin and the sweep have no samples within it. The voxel is
    /// for the rounding.)
    fn apart(&self, a: BodyId, b: Owner, motion: Motion) -> bool {
        let Owner::Body(id) = b else { return false };
        let (Some(x), Some(y)) = (self.boxed(a), self.boxed(id)) else {
            return false;
        };
        let voxel = self
            .object(Owner::Body(a))
            .map_or(0.0, Object::voxel_m)
            .max(self.object(b).map_or(0.0, Object::voxel_m));
        let closes = motion.margin + motion.sweep.map_or(0.0, Vec3::length);
        x.apart(&y, closes + voxel)
    }

    /// Body `id`'s voxels' box as it is turned (`Boxed`).
    fn boxed(&self, id: BodyId) -> Option<Boxed> {
        let body = self.body(id)?;
        let s = self.object(Owner::Body(id))?.voxel_m();
        let (lo, hi) = body.voxel_box()?;
        let (lo, hi) = (lo.as_vec3() * s, hi.as_vec3() * s);
        let pose = body.pose();
        Some(Boxed {
            middle: pose.to_world(0.5 * (lo + hi)),
            axes: Mat3::from_quat(pose.rot),
            half: 0.5 * (hi - lo),
        })
    }

    /// How pair `a`, `b` moves this step (`contact::Motion`).
    pub(crate) fn motion(&self, a: BodyId, b: Owner, dt: f32) -> Option<Motion> {
        let ba = self.body(a)?;
        let voxel_a = self.object(Owner::Body(a))?.voxel_m();
        let (vb, wb, reach_b, voxel_b) = match b {
            Owner::Still => (Vec3::ZERO, 0.0, 0.0, self.object(b)?.voxel_m()),
            Owner::Body(id) => {
                let bb = self.body(id)?;
                (
                    bb.linear,
                    bb.angular.length(),
                    self.reach(id),
                    self.object(b)?.voxel_m(),
                )
            }
        };
        let voxel = voxel_a.min(voxel_b);
        let closing =
            (ba.linear - vb).length() + ba.angular.length() * self.reach(a) + wb * reach_b;
        let travel = closing * dt;
        let band = 2.0 * field::BODY.0 * voxel;
        let margin = (voxel + travel).min(band + voxel);
        // (Swept along the linear motion only: turning is bounded by the
        // margin.)
        let linear = (ba.linear - vb) * dt;
        let sweep = (linear.length() > band).then_some(linear);
        Some(Motion {
            margin,
            sweep,
            both: false,
        })
    }
}

/// What is near a pair (`Physics::around`): each one's key, pose and box.
type Nearby<K> = Vec<(K, Pose, (Vec3, Vec3))>;

/// `nearby`'s objects as a pair's meeting reads them.
fn read_around<'a, K: Key>(scene: &'a Scene<K>, nearby: &Nearby<K>) -> Vec<Around<'a>> {
    nearby
        .iter()
        .filter_map(|(key, pose, bounds)| {
            Some(Around {
                object: scene.object(*key)?,
                pose: *pose,
                bounds: *bounds,
            })
        })
        .collect()
}

/// Each body's partners among a step's pairs (`Physics::pairs`): what is
/// near it.
pub(crate) struct Near(BTreeMap<Owner, Vec<Owner>>);

impl Near {
    fn of(pairs: &[(BodyId, Owner)]) -> Self {
        let mut near: BTreeMap<Owner, Vec<Owner>> = BTreeMap::new();
        for (a, b) in pairs {
            near.entry(Owner::Body(*a)).or_default().push(*b);
            near.entry(*b).or_default().push(Owner::Body(*a));
        }
        Self(near)
    }
}

/// Where a pair touched last step, each with the normal there toward one
/// side (`contact::Side::came`).
type Came = Vec<(Vec3, Vec3)>;

/// A box of voxels (voxel coordinates, the upper one past the last).
type VoxelBox = (IVec3, IVec3);

/// A box turned: its middle (the world), its axes (its columns) and its
/// half sizes along them (m).
struct Boxed {
    middle: Vec3,
    axes: Mat3,
    half: Vec3,
}

impl Boxed {
    /// Whether it and `other` are more than `slack` (m) apart along some
    /// axis: one of either's three, or one across a pair of them (the
    /// separating axis test; Gottschalk, Lin and Manocha 1996).
    fn apart(&self, other: &Boxed, slack: f32) -> bool {
        let mine = [self.axes.x_axis, self.axes.y_axis, self.axes.z_axis];
        let theirs = [other.axes.x_axis, other.axes.y_axis, other.axes.z_axis];
        let between = other.middle - self.middle;
        // How far apart they are along `l` past their halves and the
        // slack, as long as `l` is.
        let gap = |l: Vec3| {
            let reach = |axes: &[Vec3; 3], half: Vec3| -> f32 {
                axes.iter()
                    .zip(half.to_array())
                    .map(|(u, h)| h * u.dot(l).abs())
                    .sum()
            };
            between.dot(l).abs()
                - reach(&mine, self.half)
                - reach(&theirs, other.half)
                - slack * l.length()
        };
        mine.iter().chain(&theirs).any(|l| gap(*l) > 0.0)
            || mine.iter().any(|u| {
                theirs.iter().any(|v| {
                    let l = u.cross(*v);
                    l.length_squared() > PARALLEL && gap(l) > 0.0
                })
            })
    }
}

/// Below this, two axes' crossing (its length squared) is too short to
/// test along: they are as good as parallel, and their faces' axes test it.
const PARALLEL: f32 = 1e-6;

/// How many bricks of the still matter a box may span and be looked over
/// brick by brick (`Physics::still_meets`).
const STILL_BRICKS: i64 = 64;

/// How many steps ahead a body's going is looked for the still matter's
/// fields it may read (`Physics::still_ahead`): made off one step, they
/// are kept as the next begins, ready a step before it gets there.
const AHEAD: f32 = 3.0;

/// The most of the still matter's bricks made ahead at a step
/// (`Physics::still_ahead`), each some 0.3 ms of one core: what a body
/// flung fast past walls would ask of hundreds is made a few steps' worth
/// at a time, the rest as it is asked.
const AHEAD_MOST: usize = 32;

/// The most of the still matter's bricks looked over for those to make
/// ahead at a step (`Physics::still_ahead`): a few hundred awake bodies'
/// boxes (each a few dozen bricks); the fastest's past that are not.
const AHEAD_LOOKED: usize = 16_384;

/// The fewest pairs met on one thread, and shapes made on one: fewer are
/// not worth sharing out (a meeting takes some microseconds).
const SMALL: usize = 8;
const SMALL_SHAPES: usize = 64;

/// What the narrow phase did (`Work`): pairs its pre-test found apart,
/// pairs met and touching, meetings run, and its time on the pre-test,
/// on one figure's own pairs, on the still matter's, and on the rest (one
/// core's).
#[derive(Debug, Default)]
pub(crate) struct Tally {
    pub apart: usize,
    pub met: usize,
    pub touched: usize,
    pub meetings: usize,
    pub pretest: Duration,
    pub own: Duration,
    pub still: Duration,
    pub other: Duration,
}

/// Which of the narrow phase's times a pair's goes to (`Tally`).
#[derive(Debug, Clone, Copy)]
enum Class {
    Own,
    Still,
    Other,
}

impl Tally {
    fn of(&mut self, class: Class) -> &mut Duration {
        match class {
            Class::Own => &mut self.own,
            Class::Still => &mut self.still,
            Class::Other => &mut self.other,
        }
    }
}

/// How many times pairs that lacked what they read are met again, what
/// they lacked made between (`Physics::meet_all`); past that, on their own,
/// making it.
const MEET_AGAIN: usize = 4;

/// What a pair's meeting reads but its objects and shapes: their keys and
/// poses, the first's tones that pass through the second, where it touched
/// last step (`contact::Side::came`), how it moves, and whether the second
/// stands still for good.
struct Pair<K> {
    keys: (K, K),
    boxes: (Option<VoxelBox>, Option<VoxelBox>),
    poses: (Pose, Pose),
    passes: Vec<u8>,
    came: (Came, Came),
    motion: Motion,
    b_still: bool,
}

/// A pair's meeting: where it meets, none if either shape lacked anything
/// to read (`Access`); what each lacked; and what its bricks met
/// (`contact::Met`).
type Meeting = (
    Option<Vec<Patch>>,
    (Lack, Lack),
    Vec<(contact::Meeting, Box<[contact::Touch]>)>,
);

/// Where `pair` meets, its objects through their shapes, and what each
/// shape lacked if either lacked anything to read (`Access`); its bricks
/// that met in an earlier round as they met (`kept`), and what they meet
/// now kept, if `kept` is given.
fn meet<K>(
    pair: &Pair<K>,
    (oa, ob): (&Object, &Object),
    (sa, sb): (Access, Access),
    (around, kept): (&[Around], Option<&Kept>),
) -> Meeting {
    let (pa, pb) = pair.poses;
    let (came_a, came_b) = &pair.came;
    let met = || Met {
        before: kept,
        now: Vec::new(),
    };
    let (ba, bb) = pair.boxes;
    let mut side_a = Side {
        object: oa,
        bounds: ba,
        shape: sa,
        pose: pa,
        passes: &pair.passes,
        came: came_a,
        met: met(),
    };
    let mut side_b = Side {
        object: ob,
        bounds: bb,
        shape: sb,
        pose: pb,
        passes: &[],
        came: came_b,
        met: met(),
    };
    let voxel = oa.voxel_m().min(ob.voxel_m());
    // One side's samples against the other's field: the finer's (it
    // resolves the meeting better), of two alike the smaller's (the
    // more curved, as a rule); never the still matter's.
    let finer =
        oa.voxel_m() < ob.voxel_m() || (oa.voxel_m() == ob.voxel_m() && oa.len() <= ob.len());
    let motion = pair.motion;
    let patches = if pair.b_still || finer {
        contact::patches((&mut side_a, &mut side_b), around, motion, voxel)
    } else {
        let turned = Motion {
            sweep: motion.sweep.map(|d| -d),
            ..motion
        };
        let mut patches = contact::patches((&mut side_b, &mut side_a), around, turned, voxel);
        for p in &mut patches {
            p.normal = -p.normal;
            for t in &mut p.points {
                t.normal = -t.normal;
                t.materials = (t.materials.1, t.materials.0);
                t.voxels = (t.voxels.1, t.voxels.0);
            }
            for t in &mut p.bearing {
                t.normal = -t.normal;
                t.materials = (t.materials.1, t.materials.0);
                t.voxels = (t.voxels.1, t.voxels.0);
            }
        }
        patches
    };
    let stuck = side_a.shape.stuck() || side_b.shape.stuck();
    // (What its bricks met is read only if it is met again: else let go
    // here, on whichever thread met it, not one by one after.)
    let mut found = Vec::new();
    if stuck {
        found = side_a.met.now;
        found.extend(side_b.met.now);
    }
    (
        (!stuck).then_some(patches),
        (side_a.shape.lack(), side_b.shape.lack()),
        found,
    )
}
