//! Where two objects' matter meets (`docs/engine.md` §3): the first
//! side's surface samples against the second's smoothed field (and the
//! second's against the first's, for a query); the samples of a pair moving
//! faster than the field reaches walked along their motion through the
//! other's voxels; and each patch that touches reduced to a few points.

use glam::{IVec3, Mat3, Vec3};
use voxphys_matter::scene::box_of;
use voxphys_matter::{BRICK, FACES, MaterialId, Object, Pose};

use rayon::prelude::*;

use crate::field::{Access, Lack, Map, Reading, Shape, Table};

mod met;
use met::{AS_FIRST, AS_SECOND, SWEPT};
pub(crate) use met::{Kept, Meeting, Met};

/// One side of a pair: its object and the box its voxels fill (voxel
/// coordinates, the upper one past the last: its own exactly, or one round
/// them), what is made of it, where it is, the tones of its voxels whose
/// samples meet nothing of the other (`Physics::pass_still`), and where
/// the pair touched last step (the world) with the normal there toward
/// this side (`near_side`).
pub(crate) struct Side<'a> {
    pub object: &'a Object,
    pub bounds: Option<(IVec3, IVec3)>,
    pub shape: Access<'a>,
    pub pose: Pose,
    pub passes: &'a [u8],
    /// Where the pair touched last step (the world), and the normal there
    /// toward this side, in the other side's frame.
    pub came: &'a [(Vec3, Vec3)],
    /// What its bricks met already (`Met`).
    pub met: Met<'a>,
}

/// A sample near the other side: the point midway between the two
/// surfaces (the world), the normal from the second side toward the
/// first, how far apart they are along it (m; overlapping, less than
/// nought), the voxels that meet there (each in its own object) and their
/// materials, and whether it is a sample of the first side's surface or
/// the second's (none: a sample swept along the pair's motion, the first
/// side's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Touch {
    pub point: Vec3,
    pub normal: Vec3,
    pub sep: f32,
    pub voxels: (IVec3, IVec3),
    pub materials: (MaterialId, MaterialId),
    pub from: Option<bool>,
}

/// How a pair moves this step: the speculative margin (m), and the first
/// side's motion relative to the second's over the step, if it is too
/// fast for the field (m).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Motion {
    pub margin: f32,
    pub sweep: Option<Vec3>,
    /// Whether the second side's samples are put against the first's field
    /// too (not when the second is the still matter: smoothed wide, the
    /// flatter side, its samples are not the ones that bear).
    pub both: bool,
}

/// Where `a` and `b` touch: their samples within the margin, clustered
/// into patches, each reduced to a few points. `voxel` is the finer of
/// the two voxels.
pub(crate) fn patches(
    (a, b): (&mut Side, &mut Side),
    around: &[Around],
    motion: Motion,
    voxel: f32,
) -> Vec<Patch> {
    let mut touches = Vec::new();
    collide(a, b, motion, &mut touches);
    uncover(&mut touches, (a, b), around, motion.margin);
    // What it may close on this step: as far as it goes.
    let closes = motion.sweep.map_or(motion.margin, |d| d.length() + voxel);
    reduce(&touches, voxel * voxel * 0.5, (voxel, closes))
}

/// Another object's matter near a pair (`uncover`): the object, where it
/// is, and the box its voxels fill (the world).
pub(crate) struct Around<'a> {
    pub object: &'a Object,
    pub pose: Pose,
    pub bounds: (Vec3, Vec3),
}

/// Whether some of `around` has matter at `at` (the world).
fn filled(around: &[Around], at: Vec3) -> bool {
    around.iter().any(|c| {
        at.cmpge(c.bounds.0).all()
            && at.cmple(c.bounds.1).all()
            && c.object
                .get(c.object.voxel_at(c.pose.to_local(at)))
                .is_some()
    })
}

/// How much a touch's normal leans on a covered face (the cosine) for it to
/// be read off that face (`uncover`).
const LEANS: f32 = 0.2;

/// How many voxels on through its own matter a touch's sample may be from
/// the voxel it was read off (`uncover`).
const ON_THROUGH: usize = 3;

/// A voxel's face as a sample sees it (`uncover`): how far past it the
/// sample is (voxels; less than nought, inside), its way out, and whether
/// it is bare and whether covered.
type Face = (f32, Vec3, bool, bool);

/// Each touch read off a face of its voxel that another object's matter
/// (of `around`) covers flush where the sample meets it, read again off
/// the voxels' own faces. Two objects laid flush meet each other with
/// faces inside the two, and what slides from one onto the other meets
/// neither (Bullet's internal edges, Box2D's ghost vertices): read off such
/// a face, the edge the averaging rounds tilts what slides over it back
/// against it, and the overlap left alone (`solver::SLOP`) stands as a
/// step (a sled sliding at 2 m/s from the still ground onto a static plate
/// laid flush with it stopped dead at the seam).
///
/// A face is covered where its point nearest the sample (kept off its rim)
/// has another object's matter just past it: within the overlap the solver
/// leaves alone (`solver::SLOP`), flush; across a wider gap it is a face.
/// The touch is taken to the voxel its sample is over, on from the one it
/// was read off through their own matter (the averaging's tilt reaches a
/// voxel or two in from an edge; past more, or past no voxel of theirs, it
/// is left as it is). If it leans on a covered face of that voxel or is
/// past one, it is read again: past one, it is gone (what covers the face
/// meets the sample there); else it is read off that voxel's bare faces
/// that are not covered, and no farther: never off a face run on as a
/// plane past its voxel.
fn uncover(touches: &mut Vec<Touch>, (a, b): (&Side, &Side), around: &[Around], margin: f32) {
    if around.is_empty() {
        return;
    }
    touches.retain_mut(|t| {
        let Some(first) = t.from else {
            return true;
        };
        // The side whose field it read, and its voxel there.
        let (side, v) = if first {
            (b, t.voxels.1)
        } else {
            (a, t.voxels.0)
        };
        let (object, dv) = (side.object, side.object.voxel_m());
        if object.get(v).is_none() {
            return true;
        }
        let out = if first { t.normal } else { -t.normal };
        let sample = t.point + out * (0.5 * t.sep);
        let local = side.pose.to_local(sample) / dv;
        // Voxel `w`'s faces as the sample sees them.
        let flush = crate::solver::SLOP / dv;
        let faces = |w: IVec3| {
            let p = local - w.as_vec3();
            let nearest = p.clamp(Vec3::splat(flush), Vec3::splat(1.0 - flush));
            FACES.map(|e| {
                let bare = object.get(w + e).is_none();
                let e = e.as_vec3();
                let past = (p - Vec3::splat(0.5)).dot(e) - 0.5;
                let at = nearest + e.abs() * (Vec3::splat(0.5) + e * (0.5 + flush) - nearest);
                let covered = bare && filled(around, side.pose.to_world((w.as_vec3() + at) * dv));
                (past, e, bare, covered)
            })
        };
        let leans = side.pose.rot.inverse() * out;
        // The voxel it is over: on from its own through its own matter.
        let (mut w, mut f) = (v, faces(v));
        for _ in 0..ON_THROUGH {
            let Some((_, e, ..)) = f.iter().find(|(past, _, bare, _)| *past > 0.0 && !*bare) else {
                break;
            };
            w += e.as_ivec3();
            f = faces(w);
        }
        if f.iter().any(|(past, _, bare, _)| *past > 0.0 && !*bare) {
            return true;
        }
        let on = |(past, e, _, covered): &Face| *covered && (*past > 0.0 || leans.dot(*e) > LEANS);
        if !f.iter().any(on) {
            return true;
        }
        if f.iter().any(|(past, .., covered)| *past > 0.0 && *covered) {
            return false;
        }
        // Its distance from the bare faces it is past, else from the
        // nearest bare face that is not covered.
        let outside: Vec3 = f
            .iter()
            .filter(|(past, ..)| *past > 0.0)
            .map(|(past, e, ..)| *e * *past)
            .sum();
        let (sep, normal) = if outside != Vec3::ZERO {
            (outside.length(), outside.normalize_or_zero())
        } else {
            let open = f.iter().filter(|(_, _, bare, covered)| *bare && !*covered);
            match open.max_by(|x, y| x.0.total_cmp(&y.0)) {
                Some((past, e, ..)) => (*past, *e),
                None => return false,
            }
        };
        let sep = sep * dv;
        if sep >= margin {
            return false;
        }
        let n = side.pose.rot * normal;
        t.normal = if first { n } else { -n };
        t.sep = sep;
        t.point = sample - n * (0.5 * sep);
        true
    });
}

/// Every sample of either side within `motion.margin` of the other.
pub(crate) fn collide(a: &mut Side, b: &mut Side, motion: Motion, out: &mut Vec<Touch>) {
    // How far they may close on each other this step: the margin, or as
    // far as the one goes swept along.
    let closes = motion.margin + motion.sweep.map_or(0.0, Vec3::length);
    against(a, b, (motion.margin, closes), true, out);
    if motion.both {
        against(b, a, (motion.margin, closes), false, out);
    }
    // Swept one way, the first side's samples leading along the pair's
    // relative motion through the second's voxels (whichever moves): the
    // other way the second's samples meet the first's faces turned every
    // way, and the patch they make is not the face met.
    if let Some(d) = motion.sweep {
        let field = out.len();
        swept(a, b, d, out);
        // A sample going into matter meets it before what it reads beside
        // it farther off (the field's nearest is where it is, not where it
        // goes): its field touches farther than its swept one are gone.
        let mut ahead: Map<IVec3, f32> = Map::default();
        for t in out.get(field..).unwrap_or(&[]) {
            let e = ahead.entry(t.voxels.0).or_insert(f32::INFINITY);
            *e = e.min(t.sep);
        }
        out.retain(|t| t.from != Some(true) || ahead.get(&t.voxels.0).is_none_or(|s| t.sep <= *s));
    }
}

/// The bricks of `src` within `margin` (m) and a voxel of `dst`'s box:
/// the least and the most (brick coordinates).
fn bricks_near(src: &Side, dst: &Side, margin: f32) -> Option<(IVec3, IVec3)> {
    let (lo, hi) = dst.bounds?;
    let (slo, shi) = src.bounds?;
    let s = dst.object.voxel_m();
    let (a, b) = box_of((lo.as_vec3() * s, hi.as_vec3() * s), |c| {
        src.pose.to_local(dst.pose.to_world(c))
    });
    let v = src.object.voxel_m();
    let brick = |p: Vec3| (p / v).floor().as_ivec3().div_euclid(IVec3::splat(BRICK));
    let grow = Vec3::splat(margin + v);
    let (a, b) = (brick(a - grow), brick(b + grow));
    let bricks = |p: IVec3| p.div_euclid(IVec3::splat(BRICK));
    let (a, b) = (a.max(bricks(slo)), b.min(bricks(shi - IVec3::ONE)));
    a.cmple(b).all().then_some((a, b))
}

/// Each brick from `lo` to `hi`, z then y then x: a fixed order.
fn each_brick((lo, hi): (IVec3, IVec3)) -> impl Iterator<Item = IVec3> {
    (lo.z..=hi.z).flat_map(move |z| {
        (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| IVec3::new(x, y, z)))
    })
}

/// How one side's bricks are seen from the other's frame (`against`).
struct View {
    turn: Mat3,
    shift: Vec3,
    /// The two's voxels (m).
    sv: f32,
    dv: f32,
    per_dv: f32,
    /// The other's bricks' box (its voxels), widened by as far as its
    /// field reads.
    reads: (Vec3, Vec3),
    margin: f32,
    /// How far the two may close on each other this step (m).
    closes: f32,
}

impl View {
    /// The other's bricks a brick `key`'s samples may read (a probe reads
    /// the field's brick its point is in, and one voxel past it; a sample
    /// lies within two of its own voxels of its brick).
    fn theirs(&self, key: IVec3) -> (IVec3, IVec3) {
        self.theirs_of((key, key))
    }

    /// The other's bricks the samples of the bricks from `lo` to `hi`
    /// (inclusive) may read (`theirs`).
    fn theirs_of(&self, (lo, hi): (IVec3, IVec3)) -> (IVec3, IVec3) {
        let (a, b) = (lo * BRICK, (hi + IVec3::ONE) * BRICK);
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in 0..8 {
            let pick = |bit: i32, l: i32, h: i32| if i & bit == 0 { l } else { h };
            let corner = IVec3::new(pick(1, a.x, b.x), pick(2, a.y, b.y), pick(4, a.z, b.z));
            let p = self.theirs_at(corner.as_vec3() * self.sv);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        let spill = Vec3::splat(1.0 + 2.0 * self.sv / self.dv);
        let brick = |p: Vec3| p.floor().as_ivec3().div_euclid(IVec3::splat(BRICK));
        (brick(lo - spill), brick(hi + spill))
    }

    /// Whether no sample in the box from `lo` to `hi` (the first's frame,
    /// m) can meet `dst`, by what its field reads round there
    /// (`field::Shape::none_nearer`): nothing as near as the margin.
    fn none_near(&self, dst: &mut Side, table: &mut Table, (lo, hi): (Vec3, Vec3)) -> bool {
        if lo.cmpgt(hi).any() {
            return true;
        }
        // The box it is turned into: round its middle, as far as its half
        // reaches along each of the other's axes.
        let (middle, half) = (
            self.theirs_at(0.5 * (lo + hi)),
            0.5 * (hi - lo) * self.per_dv,
        );
        let m = self.turn;
        let reach = Vec3::new(
            m.row(0).abs().dot(half),
            m.row(1).abs().dot(half),
            m.row(2).abs().dot(half),
        );
        // (A sample out of the box the other's field reads is not probed.)
        let (a, b) = (
            (middle - reach).max(self.reads.0),
            (middle + reach).min(self.reads.1),
        );
        a.cmpgt(b).any()
            || dst
                .shape
                .none_nearer(table, (a, b), self.margin * self.per_dv)
    }

    /// A point of the first's frame (m) in the other's voxels.
    fn theirs_at(&self, p: Vec3) -> Vec3 {
        (self.turn * p + self.shift) * self.per_dv
    }
}

/// `src`'s samples against `dst`'s field. `first`: whether `src` is the
/// pair's first side (the normal is from the second toward the first).
/// What a brick's samples would read that is not made yet is made after,
/// for all such bricks together, and those bricks met then.
fn against(
    src: &mut Side,
    dst: &mut Side,
    (margin, closes): (f32, f32),
    first: bool,
    out: &mut Vec<Touch>,
) {
    let Some(range) = bricks_near(src, dst, margin) else {
        return;
    };
    let Some((dlo, dhi)) = dst.object.brick_bounds() else {
        return;
    };
    let far = Vec3::splat(dst.shape.deepest() + 1.0);
    let view = View {
        turn: Mat3::from_quat(dst.pose.rot.inverse() * src.pose.rot),
        shift: dst.pose.to_local(src.pose.at),
        sv: src.object.voxel_m(),
        dv: dst.object.voxel_m(),
        per_dv: 1.0 / dst.object.voxel_m(),
        reads: (dlo.as_vec3() - far, dhi.as_vec3() + far),
        margin,
        closes,
    };
    let keys: Vec<IVec3> = each_brick(range)
        .filter(|k| src.object.has_brick(*k))
        .collect();
    // Many bricks, read only (`Access::Read`): met a run of them at a time,
    // at once, the runs' touches in the bricks' order.
    if let (Access::Read(s, _), Access::Read(d, _)) = (&src.shape, &dst.shape)
        && keys.len() > RUN
    {
        let (s, d): (&Shape, &Shape) = (s, d);
        let runs: Vec<Run> = keys
            .par_chunks(RUN)
            .map(|keys| {
                let (mut a, mut b) = (src.reading(s), dst.reading(d));
                let mut met = Vec::new();
                bricks_against((&mut a, &mut b), &view, keys, first, &mut met);
                (met, a.met.now, a.shape.lack(), b.shape.lack())
            })
            .collect();
        for (met, kept, a, b) in runs {
            out.extend(met);
            src.met.now.extend(kept);
            src.shape.add(a);
            dst.shape.add(b);
        }
        return;
    }
    bricks_against((src, dst), &view, &keys, first, out);
}

/// What a run of bricks met at once met (`against`): its touches, what
/// its bricks met kept (`Met`), and what each side lacked.
type Run = (Vec<Touch>, Vec<(Meeting, Box<[Touch]>)>, Lack, Lack);

/// How many bricks a run met at once is (`against`).
const RUN: usize = 16;

/// The samples of `src`'s bricks `keys` (in the bricks' order) against
/// `dst`'s field, onto `out` in that order (`against`).
fn bricks_against(
    (src, dst): (&mut Side, &mut Side),
    view: &View,
    keys: &[IVec3],
    first: bool,
    out: &mut Vec<Touch>,
) {
    let (Some(lo), Some(hi)) = (
        keys.iter().copied().reduce(IVec3::min),
        keys.iter().copied().reduce(IVec3::max),
    ) else {
        return;
    };
    // The other's bricks they may read, each looked up once.
    let mut table = Table::default();
    dst.shape.table(view.theirs_of((lo, hi)), &mut table);
    let (mut later, from) = (Vec::new(), out.len());
    let part = if first { AS_FIRST } else { AS_SECOND };
    for key in keys {
        // (What it met in an earlier round, as it was.)
        if let Some(met) = src.met.before((part, *key)) {
            out.extend_from_slice(met);
            continue;
        }
        let start = out.len();
        match brick_against((src, dst), view, *key, first, (&mut table, false), out) {
            Some(()) => {
                let met = out.get(start..).unwrap_or(&[]);
                src.met.keep((part, *key), met);
            }
            None => later.push(*key),
        }
    }
    if later.is_empty() {
        return;
    }
    // What they read, made together: their samples, and the fields those
    // are moved onto the surface by (a sample may read the brick beside its
    // own); then only the other's bricks their middles and their samples
    // fall in, the bricks their probes read.
    let unsampled: Vec<IVec3> = later
        .iter()
        .copied()
        .filter(|k| !src.shape.has_samples(*k))
        .collect();
    let own: Vec<IVec3> = unsampled
        .iter()
        .flat_map(|k| each_brick((*k - IVec3::ONE, *k + IVec3::ONE)))
        .collect();
    src.shape.make(src.object, &own);
    src.shape.make_samples(src.object, &unsampled);
    let mut read = Vec::new();
    for key in &later {
        let middle = (*key * BRICK).as_vec3() + Vec3::splat(0.5 * BRICK as f32);
        read.push(Shape::brick_of(view.theirs_at(middle * view.sv)));
        let samples = src.shape.made(*key).map_or(&[][..], |s| &s.list);
        for s in samples.iter().filter(|s| !src.passes.contains(&s.tone)) {
            let p = view.theirs_at(s.at);
            if p.cmpge(view.reads.0).all() && p.cmplt(view.reads.1).all() {
                read.push(Shape::brick_of(p));
            }
        }
    }
    read.sort_unstable_by_key(|k| k.to_array());
    read.dedup();
    dst.shape.make(dst.object, &read);
    // (Read only, what it lacks is made before it is met again.)
    if src.shape.stuck() || dst.shape.stuck() {
        return;
    }
    for key in later {
        brick_against((src, dst), view, key, first, (&mut table, true), out);
    }
    // In the bricks' order, as if all had been made already (what is made
    // when must not change what is met).
    if let Some(met) = out.get_mut(from..) {
        let brick = |t: &Touch| {
            let v = if first { t.voxels.0 } else { t.voxels.1 };
            let k = v.div_euclid(IVec3::splat(BRICK));
            (k.z, k.y, k.x)
        };
        met.sort_by_key(brick);
    }
}

/// Brick `key`'s samples of `src` against `dst`'s field, onto `out`; none
/// (and nothing put out) if what they read is not made yet, unless `make`.
fn brick_against(
    (src, dst): (&mut Side, &mut Side),
    view: &View,
    key: IVec3,
    first: bool,
    (table, make): (&mut Table, bool),
    out: &mut Vec<Touch>,
) -> Option<()> {
    let beyond = view.margin * view.per_dv;
    // A brick none of whose samples are where the other's field reads
    // anything that near meets nothing.
    let made = if make {
        Some(src.shape.samples(src.object, key))
    } else {
        src.shape.made(key)
    };
    if let Some(samples) = made
        && view.none_near(dst, table, samples.all)
    {
        return Some(());
    }
    // Nor has one none of whose bricks there has matter within its field's
    // reach (asked first: what is far apart is made nothing of).
    if !dst.shape.may_meet(dst.object, view.theirs(key)) {
        return Some(());
    }
    // A brick whose middle the field reads farther off than the brick
    // reaches, and the margin, has no sample within it.
    let half = 0.5 * BRICK as f32 * 3.0f32.sqrt() * view.sv;
    let middle =
        view.theirs_at(((key * BRICK).as_vec3() + Vec3::splat(0.5 * BRICK as f32)) * view.sv);
    // (The field reads a distance: a sample `off` from the middle is no
    // nearer than the middle is, less that, and a voxel for the smoothing.)
    let far = match dst
        .shape
        .probe_through(dst.object, table, (middle, f32::INFINITY), make)?
    {
        Some((sep, ..)) if sep * view.dv > half + view.margin => return Some(()),
        Some((sep, ..)) => (sep - 1.0) * view.dv - view.margin,
        None => f32::NEG_INFINITY,
    };
    if !make && !src.shape.has_samples(key) {
        return None;
    }
    let (dst_rot, src_pose, came) = (dst.pose.rot, src.pose, src.came);
    let start = out.len();
    let passes = src.passes;
    let samples = src.shape.samples(src.object, key).list.iter();
    for s in samples.filter(|s| s.off >= far && !passes.contains(&s.tone)) {
        let p = view.theirs_at(s.at);
        if p.cmplt(view.reads.0).any() || p.cmpge(view.reads.1).any() {
            continue;
        }
        let Some(found) = dst
            .shape
            .probe_through(dst.object, table, (p, beyond), make)
        else {
            out.truncate(start);
            return None;
        };
        let Some(reading) = found else { continue };
        let at = src_pose.to_world(s.at);
        let Some((apart, out_n)) = near_side(
            dst,
            (p, view.dv),
            reading,
            (at, came),
            view.closes * view.per_dv,
        ) else {
            continue;
        };
        // The other's matter: the voxel just inside its surface there. Where
        // the field, blurred over a voxel round each, put its surface so far
        // off that that is no matter, it misread how deep the sample is:
        // walked out along its normal through the matter the sample is in
        // instead. (Read off the field, a sample 0.25 m into the ground read
        // 0.53 m, the voxel just inside came out the empty one over the
        // ground, and a heavy body crushing its foot fell through it.)
        let inside = dst.object.voxel_at((p - out_n * (apart + 0.5)) * view.dv);
        let misread = apart < -0.5 && dst.object.get(inside).is_none();
        let walked = if misread {
            out_of(dst.object, (p, out_n))
        } else {
            None
        };
        let (apart, inside) = walked.map_or((apart, inside), |(t, last)| (-t, last));
        let sep = apart * view.dv;
        if sep >= view.margin {
            continue;
        }
        let n = dst_rot * out_n;
        let at = src_pose.to_world(s.at) - n * (0.5 * sep);
        let theirs = dst.object.get(inside).map_or(s.material, |v| v.material);
        let from = Some(first);
        out.push(if first {
            let (voxels, materials) = ((s.voxel, inside), (s.material, theirs));
            Touch {
                point: at,
                normal: n,
                sep,
                voxels,
                materials,
                from,
            }
        } else {
            let (voxels, materials) = ((inside, s.voxel), (theirs, s.material));
            Touch {
                point: at,
                normal: -n,
                sep,
                voxels,
                materials,
                from,
            }
        });
    }
    Some(())
}

/// A reading of `dst`'s field at `p` (its frame, in voxels of `dv` m) by
/// a sample at `at` (the world): its separation and normal from the side
/// the pair came from (`came`: where it touched last step, and the normal
/// there); none if it has no side. `reach` is as far as the pair may
/// close on each other this step (in `dst`'s voxels).
///
/// A thin part is read by its distance, the same either side. A sample
/// pressed past its middle reads the far side (a soft foot into a door's
/// leaf two voxels deep), as does one pressed through it (a sole through
/// a crate's board a voxel thick): read so, it would be pushed on through.
/// Read against the way the pair touched nearest it, and not the way it
/// touched about as near (what holds a thin part on both its faces,
/// fingers round a gun's guard), or with no side at all (at the middle of
/// a part two voxels deep), it is read from the near side: its depth the
/// way to the near face, walked through the part (none past the part's
/// reach: it is not thin there). A sample clear of the far face came
/// through only if the step could carry it there from the near face: one
/// farther off is beside the far face (a thigh's edge against the other
/// thigh, touched on its other face a little way off; read from the near
/// side it was 3.4 voxels deep). At the middle, touching nothing before,
/// it reads nothing.
fn near_side(
    dst: &Side,
    (p, dv): (Vec3, f32),
    (apart, out, thin): Reading,
    (at, came): (Vec3, &[(Vec3, Vec3)]),
    reach: f32,
) -> Option<(f32, Vec3)> {
    if !thin {
        return Some((apart, out));
    }
    // At the middle, the axis it is thin along (walked out both ways).
    let middle = out == Vec3::ZERO;
    let out = if middle {
        let thin =
            |e: Vec3| through(dst.object, (p, e), 0.0).zip(through(dst.object, (p, -e), 0.0));
        *Vec3::AXES.iter().find(|e| thin(**e).is_some())?
    } else {
        out
    };
    // Where the pair touched nearest it the reading's way, or turned
    // round from it (within 60 degrees; another face it meets, the ground
    // under it, is neither), and the normal there (its frame).
    // (Its normals are in `dst`'s frame already, `Side::came`; the
    // nearest by its distance squared.)
    let nearest = |agrees: bool| {
        let by = came.iter().map(|(q, n)| (q.distance_squared(at), *n));
        let way = |n: Vec3| {
            if agrees {
                n.dot(out) > 0.0
            } else {
                n.dot(out) < -OPPOSED
            }
        };
        let near = by
            .filter(|(_, n)| way(*n))
            .min_by(|x, y| x.0.total_cmp(&y.0));
        near.map(|(d, n)| (d.sqrt(), n))
    };
    let (opposed, agrees) = (nearest(false), nearest(true));
    // (One way touched, the other not about as near.)
    let alone = |a: Option<(f32, Vec3)>, b: Option<(f32, Vec3)>| {
        a.filter(|(d, _)| b.is_none_or(|(e, _)| e > d + THIN_DEEPEST * dv))
            .map(|(_, n)| n)
    };
    // Back through it the reading's way turned round.
    let way = match (alone(opposed, agrees), alone(agrees, opposed), middle) {
        (Some(_), ..) => -out,
        (None, Some(_), true) => out,
        (None, _, true) => return None,
        (None, _, false) => return Some((apart, out)),
    };
    match through(dst.object, (p, way), apart.max(0.0)) {
        Some(t) if apart <= 0.0 || t <= reach => Some((-t, way)),
        _ => (!middle).then_some((apart, out)),
    }
}

/// How nearly a contact's normal is turned round from a reading's to have
/// come from its other side (the cosine: within 60 degrees).
const OPPOSED: f32 = 0.5;

/// How far from `from` along `way` (`object`'s frame, in its voxels) the
/// matter it meets within `lead` goes on to, if it ends within
/// `THIN_DEEPEST` voxels of where it starts and is met no farther off than
/// it is deep.
fn through(object: &Object, (from, way): (Vec3, Vec3), lead: f32) -> Option<f32> {
    let v = object.voxel_m();
    // (A hair over, for the rounding of where it was read.)
    let lead = lead + 0.05;
    let mut run: Option<(f32, f32)> = None;
    object.walk_with(from * v, way, (lead + THIN_DEEPEST) * v, |c| {
        let (t_in, t_out) = (c.t_in / v, c.t_out / v);
        match run {
            None if t_in <= lead => run = Some((t_in, t_out)),
            // (Through what follows on.)
            Some((start, end)) if t_in <= end + 1e-4 => run = Some((start, t_out)),
            _ => return false,
        }
        true
    });
    // (Pressed through it no farther than it is thick.)
    run.filter(|(start, end)| end - start < THIN_DEEPEST && *start <= end - start)
        .map(|(_, end)| end)
}

/// How deep a thin part is read from its near side at most (voxels).
const THIN_DEEPEST: f32 = 3.0;

/// How far along `way` (`object`'s frame, in its voxels) the matter point
/// `p` is in goes on to, and its last voxel there: the run of voxels it is
/// in, walked out to its end; none if `p` is in none, or the run goes on
/// past `DEEPEST`. (Walked a voxel past it, so that a run that does is
/// told by where it ends, not by how its end rounds.)
fn out_of(object: &Object, (p, way): (Vec3, Vec3)) -> Option<(f32, IVec3)> {
    let v = object.voxel_m();
    let mut end: Option<(f32, IVec3)> = None;
    object.walk_with(p * v, way, (DEEPEST + 1.0) * v, |c| {
        let (t_in, t_out) = (c.t_in / v, c.t_out / v);
        let on = match end {
            None => t_in <= 1e-4,
            Some((e, _)) => t_in <= e + 1e-4,
        };
        if on {
            end = Some((t_out, c.voxel));
        }
        on
    });
    end.filter(|(e, _)| *e <= DEEPEST)
}

/// How deep a sample is walked out of what it is in at most (voxels).
const DEEPEST: f32 = 8.0;

/// `src`'s samples that lead along `motion` (its motion relative to
/// `dst`'s this step, m) walked through `dst`'s voxels: the first met
/// makes a contact before it is reached.
fn swept(src: &mut Side, dst: &mut Side, motion: Vec3, out: &mut Vec<Touch>) {
    let length = motion.length();
    if length <= 0.0 {
        return;
    }
    let way = motion / length;
    let Some(range) = bricks_near(src, dst, length) else {
        return;
    };
    let back = dst.pose.rot.inverse();
    let (dir, reach) = (back * way, length + dst.object.voxel_m());
    let (src_pose, passes) = (src.pose, src.passes);
    for key in each_brick(range) {
        if !src.object.has_brick(key) {
            continue;
        }
        // (What it met in an earlier round, as it was; none kept of a brick
        // whose samples it lacked.)
        if let Some(met) = src.met.before((SWEPT, key)) {
            out.extend_from_slice(met);
            continue;
        }
        let (start, lacked) = (out.len(), !src.shape.has_samples(key));
        for s in src.shape.samples(src.object, key).list.iter() {
            if (src_pose.rot * s.out).dot(way) <= 0.0 || passes.contains(&s.tone) {
                continue;
            }
            let from = src_pose.to_world(s.at);
            let Some(hit) = dst
                .object
                .walk(dst.pose.to_local(from), dir, reach)
                .into_iter()
                .next()
            else {
                continue;
            };
            if hit.normal == IVec3::ZERO {
                continue;
            }
            let n = dst.pose.rot * hit.normal.as_vec3();
            let closing = -way.dot(n);
            if closing <= 0.0 {
                continue;
            }
            let sep = hit.t_in * closing;
            let at = from - n * (0.5 * sep);
            let (voxels, materials) = ((s.voxel, hit.voxel), (s.material, hit.matter.material));
            out.push(Touch {
                point: at,
                normal: n,
                sep,
                voxels,
                materials,
                from: None,
            });
        }
        if !lacked {
            let met = out.get(start..).unwrap_or(&[]);
            src.met.keep((SWEPT, key), met);
        }
    }
}

/// A patch: touches of one pair whose normals agree, reduced to a few
/// points, with the mean normal, how many samples it had and the area
/// they stand for (m²), and the samples that bear (`bearing`): each
/// stands for its voxel's face of the matter that meets (`docs/engine.md`
/// §7), what the contact's strength is summed over.
#[derive(Debug, Clone)]
pub(crate) struct Patch {
    pub normal: Vec3,
    pub points: Vec<Touch>,
    pub samples: u32,
    pub area: f32,
    pub bearing: Vec<Touch>,
    /// How far (m) the pair may close this step.
    pub closes: f32,
    /// Whether its first point is the vertex of a cupped patch (`vertex`):
    /// where it bears, between its samples.
    pub cupped: bool,
}

/// How near two normals are to be one patch's (the cosine between).
const SAME_PATCH: f32 = 0.9;
/// How much farther than a patch's nearest sample one may be and still be
/// among those that bear (voxels), and more by how far it is along the
/// patch from those that are that near: a face tilted by up to about 3°
/// bears throughout, a smoothed edge, curving away faster, does not.
const BEARING: f32 = 0.02;
const TILT: f32 = 0.05;
/// How much nearer a patch must be than a wider one of the same surface to
/// bear instead (voxels).
const TIE: f32 = 0.25;
/// Normals nearer than 60° are one surface's (`reduce`).
const ONE_SURFACE: f32 = 0.5;
/// The most patches a pair keeps.
const MOST_PATCHES: usize = 6;
/// The most normals told apart before they are kept to `MOST_PATCHES`.
const MOST_GROUPS: usize = 4 * MOST_PATCHES;

/// A pair's touches, clustered by normal and each patch reduced to at
/// most five points: four that span it (Jolt's `PruneContactPoints`:
/// the farthest from its middle weighted by depth, the farthest from
/// that, the farthest either side of the line between), and its deepest
/// if it is deeper than those. `face` is the area one sample stands for;
/// `closes` how far (m) the pair may close this step.
pub(crate) fn reduce(touches: &[Touch], face: f32, (voxel, closes): (f32, f32)) -> Vec<Patch> {
    // Each group's normals summed, that sum's way, and its members.
    let mut groups: Vec<(Vec3, Vec3, Vec<&Touch>)> = Vec::new();
    // The two groups whose ways are most alike.
    let alike = |groups: &[(Vec3, Vec3, Vec<&Touch>)]| {
        let pairs = groups.iter().enumerate().flat_map(|(i, a)| {
            groups
                .iter()
                .enumerate()
                .skip(i + 1)
                .map(move |(j, b)| (i, j, a.1.dot(b.1)))
        });
        pairs.max_by(|x, y| x.2.total_cmp(&y.2))
    };
    for t in touches {
        let near = groups
            .iter()
            .position(|(_, way, _)| way.dot(t.normal) > SAME_PATCH);
        let near = near.or_else(|| {
            (groups.len() >= MOST_GROUPS).then(|| {
                let dots = groups.iter().map(|(_, way, _)| way.dot(t.normal));
                dots.enumerate()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(0, |(i, _)| i)
            })
        });
        match near.and_then(|i| groups.get_mut(i)) {
            Some((sum, way, members)) => {
                *sum += t.normal;
                *way = sum.normalize_or_zero();
                members.push(t);
            }
            None => groups.push((t.normal, t.normal.normalize_or_zero(), vec![t])),
        }
    }
    // Kept to the most patches by joining the most alike, whatever order
    // they were met in (a fast pair's swept touches come last: joined to
    // whichever came first, the face it is going into was lost among its
    // edges), and those whose ways came to agree joined: a flat face's
    // samples met after its edge's, its way not yet turned to theirs, are
    // a second patch of the face, and only one of the two would bear
    // (half the face, by which is the nearer).
    while let Some((i, j, dot)) = alike(&groups) {
        if groups.len() <= MOST_PATCHES && dot <= SAME_PATCH {
            break;
        }
        let (sum, _, members) = groups.swap_remove(j);
        if let Some(g) = groups.get_mut(i) {
            g.0 += sum;
            g.1 = g.0.normalize_or_zero();
            g.2.extend(members);
        }
    }
    let mut patches: Vec<(f32, Patch)> = groups
        .into_iter()
        .filter_map(|(_, _, members)| patch(&members, face, (voxel, closes)))
        .collect();

    // A curved or rounded surface's samples round where it bears read it
    // tilted: of patches whose normals are near, one surface's, only the
    // nearest bears (of two about as near, the wider).
    patches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut kept: Vec<(f32, Patch)> = Vec::new();
    for (least, p) in patches {
        match kept
            .iter_mut()
            .find(|(_, k)| k.normal.dot(p.normal) > ONE_SURFACE)
        {
            // About as near, and wider: the surface bears there instead.
            Some((l, k)) if least < *l + TIE * voxel && p.area > k.area => (*l, *k) = (least, p),
            Some(_) => {}
            None => kept.push((least, p)),
        }
    }
    kept.into_iter().map(|(_, p)| p).collect()
}

/// A cluster's patch, and its nearest sample's separation.
///
/// Its points are samples of one side only, held against the other's
/// surface as a plane through the patch: exact while the other side is
/// flat there. So they are taken from the side whose samples read the
/// other's normals most alike (the other is the flatter). Those that bear
/// (nearly as near as the nearest: a smoothed edge's samples stand off the
/// face that bears) are reduced to the few that span them; a patch no
/// wider than the samples' spacing bears at one point (`vertex`): its
/// samples, lumpier than the fit through them, would catch.
fn patch(members: &[&Touch], face: f32, (voxel, closes): (f32, f32)) -> Option<(f32, Patch)> {
    let spread = |first: bool| {
        let normals = members.iter().filter(|t| t.from == Some(first));
        let (sum, n) = normals.fold((Vec3::ZERO, 0.0f32), |(s, n), t| (s + t.normal, n + 1.0));
        (n > 0.0).then(|| 1.0 - sum.length() / n)
    };
    // (Two about as flat: the first side's, so the points stay the same
    // side's step to step and are warm started.)
    let first = match (spread(true), spread(false)) {
        (Some(a), Some(b)) => a <= b + FLAT_ALIKE,
        (a, _) => a.is_some(),
    };
    let side: Vec<Touch> = members
        .iter()
        .filter(|t| t.from.is_none_or(|f| f == first))
        .map(|t| **t)
        .collect();
    let least = side.iter().map(|t| t.sep).fold(f32::INFINITY, f32::min);
    let core = |t: &&Touch| t.sep <= least + BEARING * voxel;
    let mean = side
        .iter()
        .filter(core)
        .map(|t| t.normal)
        .sum::<Vec3>()
        .try_normalize()?;
    let (u, w) = mean.any_orthonormal_pair();
    let flat = |p: Vec3| glam::Vec2::new(p.dot(u), p.dot(w));
    let (lo, hi) = side.iter().filter(core).fold(
        (glam::Vec2::INFINITY, glam::Vec2::NEG_INFINITY),
        |(lo, hi), t| (lo.min(flat(t.point)), hi.max(flat(t.point))),
    );
    let away = |t: &Touch| {
        let p = flat(t.point);
        (p - p.clamp(lo, hi)).length()
    };
    let deepest = side
        .iter()
        .copied()
        .min_by(|a, b| a.sep.total_cmp(&b.sep))?;
    let wide = (hi - lo).length() > 2.0 * voxel;
    let swept = members.iter().any(|t| t.from.is_none());
    // A patch no wider than the samples' spacing on a curved surface bears
    // at its vertex; one on a flat face, at its corners.
    let tip = if swept || wide {
        None
    } else {
        vertex(&side, deepest, (u, w), voxel)
    };
    let (normal, points) = if swept {
        // Moving fast: held off wherever it may meet within the step, its
        // samples spread over what leads (a tumbling thing's corners and
        // faces alike).
        (deepest.normal, spread_out(&side, deepest, MOST_SWEPT))
    } else {
        match tip {
            Some(v) => {
                // And where else it nearly touches, apart from there (a tilted
                // disc on two ridges meets each), or is pressed in (a soft
                // part pressed into the ground at both its ends bears at
                // both, however deep the one: that it bears at the other is
                // no threshold's).
                let elsewhere = |t: &&Touch| {
                    t.sep <= (least + ELSEWHERE * voxel).max(0.0)
                        && t.point.distance(v.point) > APART * voxel
                };
                let others: Vec<Touch> = side.iter().filter(elsewhere).copied().collect();
                let mut points = vec![v];
                points.extend(prune(&others, deepest.normal, voxel).into_iter().take(3));
                (deepest.normal, points)
            }
            None => {
                let bears = |t: &&Touch| t.sep <= least + BEARING * voxel + TILT * away(t);
                let normal = side
                    .iter()
                    .filter(bears)
                    .map(|t| t.normal)
                    .sum::<Vec3>()
                    .try_normalize()?;
                (normal, spread_near(&side, deepest, voxel))
            }
        }
    };
    let area = side.iter().filter(core).count() as f32 * face;
    // What bears: the samples overlapping and those the step may close on
    // (`closes`: the matter it meets as it gives, within the step).
    let reach = least.max(0.0) + closes;
    let bearing = side.iter().filter(|t| t.sep <= reach).copied().collect();
    let samples = members.len() as u32;
    let cupped = tip.is_some();
    Some((
        least,
        Patch {
            normal,
            points,
            samples,
            area,
            bearing,
            closes,
            cupped,
        },
    ))
}

/// At most five of `members` within a voxel of the nearest (`first`),
/// spread over them, the nearer preferred: from `first`, each next the
/// farthest from those taken, the distance weighed down by how much
/// farther it is than `first` (a rounded rim's samples, standing off, are
/// taken after the face's that bear). Each is held off by its own
/// separation; a tilted face's high side, taken, catches it as it comes
/// down. Each next is more than a voxel from those taken (weighed), but
/// for the first three, more than half a voxel: a one-voxel chip's face
/// samples stand 0.7 of a voxel apart, and taken a voxel apart it bore on
/// one or two of them, a line it rocked on without end, never asleep (and
/// kept the ragdoll it lay against awake). Three is what rests.
///
/// And of a few (`FEW`), the nearest left out as well, last: a face of a
/// few samples (a part's end, two or three voxels across) is rim nearly
/// throughout, rounded by the smoothing, and bears on one middle sample or
/// two; tipped, it bears on the next, a voxel away, before its rim. Spread,
/// the five were its nearest and its rim: the next was none of them, and
/// the part pivoted on its nearest while the next sank in unheld, within
/// the slop, a little at each rock; and what it sank kept it rocking (a
/// limp body's feet standing on their soles' ends, 4 by 2 voxels: 0 of 8
/// limp bodies asleep in 10 s).
fn spread_near(members: &[Touch], first: Touch, voxel: f32) -> Vec<Touch> {
    // Each near one, how much its distance is weighed down, and its least
    // distance (squared) from those taken so far.
    let mut near: Vec<(Touch, f32, f32)> = members
        .iter()
        .filter(|t| t.sep <= first.sep + voxel)
        .map(|t| {
            let higher = (t.sep - first.sep) / voxel * NEAR_PREFERRED;
            (
                *t,
                1.0 + higher * higher,
                first.point.distance_squared(t.point),
            )
        })
        .collect();
    let mut taken = vec![first];
    while taken.len() < 5 {
        let score = |(_, down, far): &(Touch, f32, f32)| far / down;
        let Some(&next) = near.iter().max_by(|a, b| score(a).total_cmp(&score(b))) else {
            break;
        };
        let spaced = if taken.len() < 3 { 0.25 } else { 1.0 };
        if score(&next) <= spaced * voxel * voxel {
            break;
        }
        taken.push(next.0);
        for (t, _, far) in &mut near {
            *far = far.min(next.0.point.distance_squared(t.point));
        }
    }
    // (Last: the five are solved first, and hold what they held.)
    let apart = |t: &&(Touch, f32, f32)| {
        taken
            .iter()
            .all(|k| k.point.distance_squared(t.0.point) > 0.25 * voxel * voxel)
    };
    let left = near
        .iter()
        .filter(apart)
        .min_by(|a, b| a.0.sep.total_cmp(&b.0.sep));
    // (The face's samples: those within `FEW_WITHIN` of the nearest. Within
    // a voxel, a sole's side ring was counted too, where the face it stood
    // on read true, and the rule went off on a thick plinth and stayed on
    // a thin one: a narrow pillar rocked on the one for seconds and slept
    // at once on the other.)
    let face = near
        .iter()
        .filter(|(t, ..)| t.sep <= first.sep + FEW_WITHIN * voxel)
        .count();
    if let Some(&(next, ..)) = left.filter(|_| face <= FEW) {
        taken.push(next);
    }
    taken
}

/// How strongly a nearer sample is preferred among those spread over a
/// patch (`spread_near`).
const NEAR_PREFERRED: f32 = 4.0;
/// The most near samples of a patch that takes the nearest left out too, a
/// face three voxels square (`spread_near`). (Each of a patch's points holds
/// what its nearest samples hold, `crush::bears`: every sample a point,
/// each held a sample's worth, and the one solved first as a thing landed
/// gave, a ridden motorcycle sinking into the ground in one of four nearby
/// starts.)
const FEW: usize = 9;
/// How much farther than a patch's nearest sample (voxels) one is and is
/// still the same face's, for counting a few (`spread_near`): a sole's
/// side ring stands half a voxel up or more. Measured, not derived: set
/// at the side ring's height and checked on one shape, a narrow pillar on
/// plinths of three heights (the test of it).
const FEW_WITHIN: f32 = 0.5;

/// At most `most` of `members` spread over them: from `first`, each next
/// the farthest from those taken.
fn spread_out(members: &[Touch], first: Touch, most: usize) -> Vec<Touch> {
    let mut taken = vec![first];
    while taken.len() < most {
        let far = |t: &Touch| {
            taken
                .iter()
                .map(|k| k.point.distance_squared(t.point))
                .fold(f32::INFINITY, f32::min)
        };
        let Some(next) = members
            .iter()
            .copied()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
        else {
            break;
        };
        if far(&next) <= 0.0 {
            break;
        }
        taken.push(next);
    }
    taken
}

/// At most five of `members` that span them (`reduce`).
fn prune(members: &[Touch], normal: Vec3, voxel: f32) -> Vec<Touch> {
    let flat = |p: Vec3| p - normal * p.dot(normal);
    let n = members.len() as f32;
    let middle = flat(members.iter().map(|t| t.point).sum::<Vec3>() / n);
    let weight = |t: &Touch| (-t.sep).max(0.0) + voxel;
    let best = |score: &dyn Fn(&Touch) -> f32| {
        members
            .iter()
            .copied()
            .max_by(|a, b| score(a).total_cmp(&score(b)))
    };
    let mut kept: Vec<Touch> = Vec::new();
    let Some(p1) = best(&|t| (flat(t.point) - middle).length_squared().max(1e-8) * weight(t))
    else {
        return kept;
    };
    kept.push(p1);
    let Some(p2) = best(&|t| (flat(t.point) - flat(p1.point)).length_squared()) else {
        return kept;
    };
    let line = flat(p2.point) - flat(p1.point);
    let far = 0.25 * voxel;
    if line.length() > far {
        kept.push(p2);
        let side = |t: &Touch| line.cross(flat(t.point) - flat(p1.point)).dot(normal);
        for sign in [1.0f32, -1.0] {
            if let Some(p) = best(&|t| sign * side(t))
                && sign * side(&p) > far * line.length()
            {
                kept.push(p);
            }
        }
    }
    let deepest = members
        .iter()
        .copied()
        .min_by(|a, b| a.sep.total_cmp(&b.sep));
    let least = kept.iter().map(|t| t.sep).fold(f32::INFINITY, f32::min);
    if let Some(d) = deepest
        && d.sep < least - far
    {
        kept.push(d);
    }
    kept
}

/// The most points a patch of a pair moving fast keeps.
const MOST_SWEPT: usize = 12;
/// How much farther than a point-like patch's nearest sample others may be,
/// and how far apart from it at least, to bear as well (voxels).
const ELSEWHERE: f32 = 0.25;
const APART: f32 = 3.0;
/// The least curvature (per voxel; a ball's is its radius's inverse) a
/// patch's separations must have both ways for it to bear at a point: one
/// 50 voxels round.
const CUPPED: f32 = 0.02;
/// How far from a point-like patch's deepest sample its vertex may be, and
/// how much nearer (voxels).
const VERTEX_REACH: f32 = FIT;
const VERTEX_DEEPER: f32 = 0.5;
/// How much more one side's samples' normals may spread than the other's
/// for the two to count as about as flat (`patch`).
const FLAT_ALIKE: f32 = 0.01;
/// How far round a point-like patch's deepest sample the samples are fitted
/// (voxels).
const FIT: f32 = 4.0;

/// Where a patch that bears at a point bears: the vertex of the
/// paraboloid fitted to its samples' separations about `deepest` across the
/// patch (axes `u`, `w`), weighted to nought at `FIT` so it moves smoothly
/// as the samples near it change. The samples are a voxel apart, and a
/// curved surface's nearest point lies between them; their small lumps
/// (a voxel ball is round to a tenth of a voxel) average out. None if the
/// fit is not cupped, or its vertex is not within the patch.
fn vertex(members: &[Touch], deepest: Touch, (u, w): (Vec3, Vec3), voxel: f32) -> Option<Touch> {
    let (x, y, sep) = fit(members, deepest.point, (u, w), voxel)?;
    // The nearest point lies between the deepest sample and its
    // neighbours, and is not much nearer than it: a fit that says
    // otherwise was not of one cupped surface.
    let sep = sep * voxel;
    if x.hypot(y) > VERTEX_REACH || sep < deepest.sep - VERTEX_DEEPER * voxel {
        return None;
    }
    let point =
        deepest.point + (u * x + w * y) * voxel - deepest.normal * (0.5 * (deepest.sep - sep));
    Some(Touch {
        point,
        sep,
        ..deepest
    })
}

/// The vertex of the paraboloid fitted to `members`' separations across
/// the patch (axes `u`, `w`, voxels from `origin`) within `FIT` of it:
/// where it is, and its separation (voxels); none if not cupped.
fn fit(
    members: &[Touch],
    origin: Vec3,
    (u, w): (Vec3, Vec3),
    voxel: f32,
) -> Option<(f32, f32, f32)> {
    // h = a + b·x + c·y + d·x² + e·x·y + f·y², x and y in voxels from
    // `origin`.
    let mut m = [[0.0f32; 6]; 6];
    let mut rhs = [0.0f32; 6];
    for t in members {
        let d = (t.point - origin) / voxel;
        let (x, y) = (d.dot(u), d.dot(w));
        let r2 = (x * x + y * y) / (FIT * FIT);
        if r2 >= 1.0 {
            continue;
        }
        let weight = (1.0 - r2) * (1.0 - r2);
        let basis = [1.0, x, y, x * x, x * y, y * y];
        for (row, bi) in m.iter_mut().zip(basis) {
            for (cell, bj) in row.iter_mut().zip(basis) {
                *cell += weight * bi * bj;
            }
        }
        for (r, bi) in rhs.iter_mut().zip(basis) {
            *r += weight * bi * t.sep / voxel;
        }
    }
    let [a, b, c, d, e, f] = solve(m, rhs)?;
    // Cupped both ways (a ridge or a flat is not a point): its curvature's
    // least, the Hessian's least eigenvalue.
    let (hxx, hxy, hyy) = (2.0 * d, e, 2.0 * f);
    let least = 0.5 * (hxx + hyy) - (0.25 * (hxx - hyy) * (hxx - hyy) + hxy * hxy).sqrt();
    if least <= CUPPED {
        return None;
    }
    let det = hxx * hyy - hxy * hxy;
    let (x, y) = ((-b * hyy + c * hxy) / det, (-c * hxx + b * hxy) / det);
    Some((x, y, a + 0.5 * (b * x + c * y)))
}

/// `m x = rhs` by Gauss-Jordan elimination with partial pivoting; none if
/// singular.
fn solve<const N: usize>(mut m: [[f32; N]; N], mut rhs: [f32; N]) -> Option<[f32; N]> {
    let at = |m: &[[f32; N]; N], i: usize, j: usize| m.get(i).and_then(|r| r.get(j)).copied();
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| {
            let (a, b) = (at(&m, i, col).unwrap_or(0.0), at(&m, j, col).unwrap_or(0.0));
            a.abs().total_cmp(&b.abs())
        })?;
        m.swap(col, pivot);
        rhs.swap(col, pivot);
        let (row, r) = (*m.get(col)?, *rhs.get(col)?);
        let p = *row.get(col)?;
        if p.abs() < 1e-9 {
            return None;
        }
        for i in (0..N).filter(|i| *i != col) {
            let f = at(&m, i, col)? / p;
            for (cell, v) in m.get_mut(i)?.iter_mut().zip(row) {
                *cell -= f * v;
            }
            *rhs.get_mut(i)? -= f * r;
        }
    }
    let mut out = [0.0f32; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = rhs.get(i)? / at(&m, i, i)?;
    }
    Some(out)
}
