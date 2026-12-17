//! Thin sheets crushed (`docs/engine.md` §7): a sheet one voxel deep is
//! smeared over its voxel by the share of its depth it fills, so its
//! voxels alone would crush as a slab of that share of the solid whichever
//! way they are met. A real sheet
//! does not: met in its plane (edge-on) it folds, progressively, at the
//! thin-walled mean crushing stress, far below its steel's yield; met
//! square on (face-on) it bends over its span and hands the load to the
//! walls it is joined to (bent, it is gone only once torn out: `crush`).
//!
//! Its orientation and its panel's width are read from its matter: the
//! voxels of its own row beside it. Nothing is kept beside the voxels.
//!
//! - **A panel's voxel**: none of its row beside it along one axis (its
//!   normal), some along the other two.
//! - **A fold's**, where two or three panels meet (a box's edge): its row
//!   beside it on one side only along two or three axes (each a panel's
//!   normal), and none in the fold's inside (the voxel diagonally in).
//!   It is a voxel of each panel at once, braced by the stronger.
//! - **The panel's width** across the way it is pushed, and its **span**,
//!   are the runs of its row through the voxel, from fold to fold, where
//!   its row is an area (a wire crossing a post is not a panel as wide as
//!   the wire is long; a hole torn across a panel shortens them).
//! - **A wire's**: its row beside it along one axis only, and nothing
//!   beside it across (a fence's wire, a strip left between holes; a rod
//!   held in other matter, a bone in its flesh, is held by it). Pushed
//!   across, it bends over its run as a panel over its span; pushed along
//!   it, it is crushed as its smeared voxel.
//!
//! - **A plate's**, thicker than a voxel (a wall of boards, of brick): its
//!   row's runs through it along the three axes, the least its thickness
//!   (its normal), the plate thin where its shorter span in its plane is
//!   ten times that or more (Ventsel and Krauthammer's thin plates), and
//!   nothing at all beside it past either face (what is backed by other
//!   matter, or a still slab on the world's bottom, the ground, bears;
//!   it does not bend). Met edge-on it crushes as its smeared voxel.
//!
//! A brittle sheet (glass, drywall) breaks, it does not fold: met edge-on
//! it crushes as its smeared voxel. Square on, what has a modulus of
//! rupture (its row's `bend_mpa`: wood along its grain, gypsum, glass,
//! concrete, brick) breaks in bending at it; a ductile metal (none)
//! collapses plastically at its yield and then, bent deeper, holds on as
//! a membrane stretched. What is filled by a share but is neither (an
//! engine's iron round its bores) crushes as its smeared voxel.
//!
//! Pushed square on, a sheet or plate carries the load on the patch it is
//! met over as a whole plate (Johansen's yield lines; Jones, *Structural
//! Impact*): a load on a small patch by a fan of yield lines about it, at
//! a total load that its thickness, its strength and its span set, not by
//! the patch's voxels alone; a load over all of it at the pressure that
//! breaks or bends it over its span. Each voxel of the patch holds its
//! share of that load.

use glam::{IVec3, Vec3};
use voxphys_matter::{BRICK, Material, MaterialId, Object};

use crate::Owner;
use crate::field::Map;

/// What `gives` reads of a voxel of a sheet that the way it is pushed does
/// not change: the panels it belongs to (each by its normal), its row's
/// runs through it (m) and how many voxels deep it is (a plate's
/// thickness; a sheet's one), or that it is none; by its owner, whether
/// that is still, and the voxel, with the stamp of its object's voxels it
/// was read at, kept from step to step (a contact presses the same voxels
/// step after step, and a run is read along up to `RUN_MOST`).
pub(crate) type Reads = Map<(Owner, bool, IVec3), (u64, Option<Read>)>;

/// The reads a patch's columns take (`gives`): those kept from earlier
/// steps (read by every patch at once), and its own new ones, kept after.
#[derive(Default)]
pub(crate) struct Sheets<'a> {
    kept: Option<&'a Reads>,
    pub new: Reads,
}

impl<'a> Sheets<'a> {
    pub(crate) fn over(kept: &'a Reads) -> Self {
        Self {
            kept: Some(kept),
            new: Reads::default(),
        }
    }

    /// Reads over the same kept ones, its own new ones none yet.
    pub(crate) fn fork(&self) -> Sheets<'a> {
        Self {
            kept: self.kept,
            new: Reads::default(),
        }
    }

    /// What was read at `key` of the object's voxels as they are (`stamp`).
    fn get(&self, key: &(Owner, bool, IVec3), stamp: u64) -> Option<Option<Read>> {
        let now = |(at, read): &(u64, Option<Read>)| (*at == stamp).then_some(*read);
        self.kept
            .and_then(|k| k.get(key))
            .and_then(now)
            .or_else(|| self.new.get(key).and_then(now))
    }
}

/// `new` reads kept with `kept`, and those no longer of their object's
/// voxels as they are (`stamp`: its owner's stamp now, none if it has no
/// object) let go (all, if too many are left).
pub(crate) fn keep(kept: &mut Reads, new: Reads, stamp: impl Fn(Owner) -> Option<u64>) {
    kept.extend(new);
    let mut now: Map<Owner, Option<u64>> = Map::default();
    kept.retain(|(owner, _, _), (at, _)| {
        *now.entry(*owner).or_insert_with(|| stamp(*owner)) == Some(*at)
    });
    if kept.len() > SHEETS {
        kept.clear();
    }
}

/// An object's voxels as they were before an edit: their stamp, and its
/// lowest layer of bricks (what a still plate's read of the world's bottom
/// reads).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Before {
    stamp: u64,
    bottom: Option<i32>,
}

impl Before {
    pub(crate) fn of(object: &Object) -> Self {
        Self {
            stamp: object.stamp(),
            bottom: object.brick_bounds().map(|(lo, _)| lo.z),
        }
    }
}

/// The most lines (`Edited::lines`) an edit is read again by; past it, all
/// its owner's reads are read again.
const EDITED_LINES: usize = 1 << 16;

/// An edit of `owner`'s voxels, from its stamp `was` to `now`: the lines
/// of voxels its reads that it may have changed lie on (along each axis,
/// those within a voxel of what changed across it: a read at a voxel reads
/// its row's runs through it and through the voxels beside it, its faces
/// along them, and the voxels round it, `panels`); none, every read of it.
pub(crate) struct Edited {
    owner: Owner,
    was: u64,
    now: u64,
    lines: Option<crate::field::Set<(u8, i32, i32)>>,
}

impl Edited {
    /// `owner`'s edit from `before` to `object` as it is now, which
    /// changed the voxels `changed` and the bricks `bricks` whole.
    pub(crate) fn new(
        owner: Owner,
        (before, object): (Before, &Object),
        (changed, bricks): (&[IVec3], &[IVec3]),
    ) -> Self {
        let after = Before::of(object);
        let one = changed.iter().map(|v| (*v, *v));
        let whole = bricks
            .iter()
            .map(|k| (*k * BRICK, *k * BRICK + IVec3::splat(BRICK - 1)));
        let mut lines = crate::field::Set::default();
        let mut most = before.bottom == after.bottom;
        for (lo, hi) in one.chain(whole) {
            for (a, (b, c)) in [(0u8, (1, 2)), (1, (0, 2)), (2, (0, 1))] {
                let (lo, hi) = (lo - IVec3::ONE, hi + IVec3::ONE);
                let (lo, hi) = (lo.to_array(), hi.to_array());
                let span =
                    |i: usize| lo.get(i).copied().unwrap_or(0)..=hi.get(i).copied().unwrap_or(-1);
                for u in span(b) {
                    for w in span(c) {
                        lines.insert((a, u, w));
                    }
                }
            }
            if lines.len() > EDITED_LINES {
                most = false;
                break;
            }
        }
        Self {
            owner,
            was: before.stamp,
            now: after.stamp,
            lines: most.then_some(lines),
        }
    }

    /// Whether a read at voxel `v` may have been changed by it.
    fn touches(&self, v: IVec3) -> bool {
        self.lines.as_ref().is_none_or(|lines| {
            lines.contains(&(0, v.y, v.z))
                || lines.contains(&(1, v.x, v.z))
                || lines.contains(&(2, v.x, v.y))
        })
    }
}

/// Each read in `kept` carried over the edits `edited` (in the order they
/// were made) that cannot have changed it, its stamp made the edit's new
/// one; those an edit may have changed let go. A read whose object was
/// changed by anything else is let go by `keep` (its stamp is not its
/// object's).
pub(crate) fn carry(kept: &mut Reads, edited: &[Edited]) {
    if edited.is_empty() {
        return;
    }
    let mut of: Map<Owner, Vec<&Edited>> = Map::default();
    for e in edited {
        of.entry(e.owner).or_default().push(e);
    }
    kept.retain(|(owner, _, v), (at, _)| {
        for e in of.get(owner).into_iter().flatten() {
            if e.was == *at && e.now != *at {
                if e.touches(*v) {
                    return false;
                }
                *at = e.now;
            }
        }
        true
    });
}

/// A sheet's voxel as `panels` reads it: its panels by their normals, its
/// row's runs through it (m), how many voxels deep it is, and whether it
/// is at a free edge of its panel (nothing beside it in its plane: the
/// sheet's edge, a hole's rim).
pub(crate) type Read = ([bool; 3], [f32; 3], u16, bool);

/// How a sheet's voxel gives at its stress: held at it through its depth
/// (a fold; a ductile sheet bent and stretched: crushed through, its
/// matter folds on, `fold_to`), gone once it has taken what knocks it out
/// (crushed), or gone once it has taken its share of what breaks round
/// the patch it is met over (a plate broken or cut round a patch: what
/// breaks is the round, 2πa/s voxels of every πa²/s² under the patch, a
/// share 2s/a of each one's knock; the rest goes with it, broken out).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Goes {
    Through,
    Knocked,
    Broken(f32),
}

impl From<bool> for Goes {
    /// Held through its depth, or not.
    fn from(held: bool) -> Self {
        if held { Self::Through } else { Self::Knocked }
    }
}

/// The most voxels' sheets kept: past it, all let go (some 30 MB).
const SHEETS: usize = 1 << 19;

/// The thin-walled mean crushing force of a square tube folding
/// progressively (Abramowicz & Jones 1984, with the effective crushing
/// distance: Pm = 13.06 σ0 t^(5/3) C^(1/3), C a side's width), shared over
/// its perimeter 4C: a wall `t` thick and `C` wide folds at
/// q = 13.06/4 · σ0 t^(5/3) C^(−2/3) a metre of its edge, which over a
/// voxel's face (`s`, a share t/s of it filled) is the stress
/// σ0 · (t/s) · 13.06/4 · (t/C)^(2/3): its smeared crush strength knocked
/// down by 13.06/4 · (t/C)^(2/3), at most 1 (a wall as thick as a sixth of
/// its width squashes at yield).
const FOLD: f32 = 13.06 / 4.0;

/// A panel's span (L) pushed square on: a strip clamped at both edges (a
/// box's wall, joined to its neighbours) collapses under a pressure of
/// 16 M0/L², M0 = σ0 t²/4 its plastic moment a metre (Jones, *Structural
/// Impact*, 1989, ch. 2: a fully clamped beam's static collapse load).
const CLAMPED: f32 = 16.0;

/// A panel's span pushed square on, of what breaks in bending: a strip
/// clamped at both edges under a pressure p bends most at its edges, pL²/12
/// (Roark's *Formulas for Stress and Strain*, a fixed-ended beam under a
/// uniform load), and breaks once the stress at its faces, 6M/t², reaches
/// its modulus of rupture σb (by definition that elastic stress at the
/// breaking load): at 12 Mb/L², Mb = σb t²/6 its moment a metre at
/// breaking.
const BREAKS: f32 = 12.0;

/// A thin plate's least span to its thickness: thick plates under about
/// ten, thin ones from ten to about a hundred, membranes past (Ventsel and
/// Krauthammer, *Thin Plates and Shells*, 2001, §1.1). Thicker for its span,
/// a plate is not read as bending: it crushes as its smeared voxel.
const THIN: f32 = 10.0;

/// The longest run read (voxels): 8 m at the world's voxel, wider than any
/// panel the content builds.
const RUN_MOST: i32 = 256;

/// What a voxel of a sheet is, as its matter shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Form {
    /// A panel's, its normal along this axis.
    Panel(usize),
    /// A fold's: each axis set a panel's normal.
    Fold([bool; 3]),
    /// A wire's, its row beside it along this axis only and nothing
    /// beside it across.
    Wire(usize),
    /// Neither: it crushes as its smeared voxel.
    Neither,
}

/// The stress (Pa) voxel `v` of `object` (row `id`, `row`) gives way at,
/// pushed along `into` (its frame) over a patch `patch` (m) in radius
/// (the area the two meet over, as a disc), and whether it holds that
/// stress through its depth: a fold, or a ductile sheet bent and then
/// stretched, takes nothing out of it until it is crushed through, its
/// work the stress times the volume crushed (Pm times the crush); what
/// breaks is gone once its knock is taken. None if it is not a thin
/// sheet's (the caller takes its smeared strength).
pub(crate) fn gives(
    (object, owner, still): (&Object, Owner, bool),
    v: IVec3,
    ((id, row), sheets): ((MaterialId, &Material), &mut Sheets<'_>),
    (into, patch): (Vec3, f32),
) -> Option<(f32, Goes)> {
    // (A solid bends only if it breaks in bending: a solid of what has no
    // modulus of rupture, a ground, a tissue, crushes.)
    if row.crush_mpa <= 0.0 || (row.fill >= 1.0 && row.bend_mpa <= 0.0) {
        return None;
    }
    let (key, stamp) = ((owner, still, v), object.stamp());
    let read = match sheets.get(&key, stamp) {
        Some(read) => read,
        None => {
            let read = panels(object, v, (id, row.fill), still);
            sheets.new.insert(key, (stamp, read));
            read
        }
    };
    let (walls, runs, deep, free) = read?;
    let thick = f32::from(deep) * row.fill * object.voxel_m();
    let sheet = Sheet {
        yield_pa: row.crush_mpa * 1e6,
        rupture_pa: (row.bend_mpa * 1e6, row.bend_across_mpa * 1e6),
        fill: row.fill,
        thick,
        folds: folds(row) && deep == 1,
        voxel: object.voxel_m(),
        patch,
        free,
    };
    let u = into.normalize_or_zero();
    // A wire: no panel, its run along it.
    if !walls.contains(&true) {
        let along = runs.iter().position(|r| *r > 0.0)?;
        return Some(sheet.wire(along, u, runs.get(along).copied().unwrap_or(0.0)));
    }
    // Braced by the stronger of the panels it belongs to.
    (0..3)
        .filter(|m| walls.get(*m).copied().unwrap_or(false))
        .map(|m| sheet.wall(m, u, runs))
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// Whether a voxel of `row` crushed through folds on, its matter kept
/// (`crush::fold_to`), rather than being knocked out: a sheet's (it fills
/// a share of its voxel) of what yields and flows and does not break (a
/// ductile metal, rubber: no modulus of rupture, not brittle). Crushed
/// sheet metal folds; it does not turn to dust.
pub(crate) fn folds(row: &Material) -> bool {
    row.crush_mpa > 0.0 && row.fill < 1.0 && !row.brittle && row.bend_mpa <= 0.0
}

/// The panels voxel `v` (of row `id`, filling `fill` of its voxel; of a
/// still object if `still`) belongs to, its row's runs through it (m) and
/// how deep it is (voxels); a wire's none, and its run along it alone;
/// none if it is no thin sheet's or plate's.
fn panels(object: &Object, v: IVec3, (id, fill): (MaterialId, f32), still: bool) -> Option<Read> {
    let s = object.voxel_m();
    let walls = match form(object, v, id) {
        Form::Panel(m) => {
            let mut w = [false; 3];
            *w.get_mut(m)? = true;
            w
        }
        Form::Fold(w) => w,
        Form::Wire(a) => {
            let mut runs = [0.0; 3];
            *runs.get_mut(a)? = (run(object, v, a, id) - 1).max(1) as f32 * s;
            return Some(([false; 3], runs, 1, false));
        }
        Form::Neither => return plate(object, v, (id, fill), still),
    };
    // In each of its panels' planes (a panel's own normal is not read),
    // between their ends' middles: a box's wall from fold to fold.
    let runs = [0, 1, 2].map(|a| match width(object, v, a, (walls, id)) {
        Some(n) => (n - 1).max(1) as f32 * s,
        None => 0.0,
    });
    // (A fold is held by its other panel: never free.)
    let free = matches!(form(object, v, id), Form::Panel(m) if edge(object, v, m));
    Some((walls, runs, 1, free))
}

/// Whether voxel `v` of a panel with its normal along axis `m` is at a
/// free edge: nothing beside it along either axis in its plane.
fn edge(object: &Object, v: IVec3, m: usize) -> bool {
    (0..3)
        .filter(|a| *a != m)
        .filter_map(|a| IVec3::AXES.get(a))
        .any(|e| object.get(v + *e).is_none() || object.get(v - *e).is_none())
}

/// Voxel `v` (of row `id`, filling `fill` of its voxel; of a still object
/// if `still`) as a plate's (`Form`'s doc): its normal the axis its row
/// runs least along through it, that run its depth; thin, its shorter run
/// in its plane `THIN` times its thickness or more; nothing beside it past
/// either face; not a still slab lying on the bottom of its matter (the
/// world's bottom bears it). Its panel, its runs in its plane and its
/// depth.
fn plate(object: &Object, v: IVec3, (id, fill): (MaterialId, f32), still: bool) -> Option<Read> {
    let s = object.voxel_m();
    let runs = [0, 1, 2].map(|a| run(object, v, a, id));
    let m = (0..3).min_by_key(|a| runs.get(*a).copied().unwrap_or(0))?;
    let deep = runs.get(m).copied().unwrap_or(0);
    let span = (0..3)
        .filter(|a| *a != m)
        .filter_map(|a| runs.get(a).copied())
        .min()?;
    if deep as f32 * fill * THIN > span as f32 {
        return None;
    }
    // Its faces: the first voxel past its row each way along its normal.
    let e = IVec3::AXES.get(m).copied()?;
    let mut faces =
        [e, -e].map(|dir| v + dir * (1 + object.run(v + dir, dir, RUN_MOST, |x| x.material == id)));
    if faces.iter().any(|p| object.get(*p).is_some()) {
        return None;
    }
    if still && m == 2 {
        faces.sort_by_key(|p| p.z);
        let bottom = object.brick_bounds().map_or(i32::MIN, |(lo, _)| lo.z);
        if faces.first().is_some_and(|p| p.z < bottom) {
            return None;
        }
    }
    let mut walls = [false; 3];
    *walls.get_mut(m)? = true;
    let mut through = [0.0; 3];
    for a in (0..3).filter(|a| *a != m) {
        *through.get_mut(a)? = (runs.get(a).copied().unwrap_or(1) - 1).max(1) as f32 * s;
    }
    Some((
        walls,
        through,
        u16::try_from(deep).unwrap_or(u16::MAX),
        edge(object, v, m),
    ))
}

/// A sheet's solid's crush strength (Pa; a metal's yield), its modulus of
/// rupture along and across (Pa; none, a ductile metal's), the share of
/// its voxel it fills, its thickness (m), whether it folds in its plane (a
/// ductile sheet one voxel deep, `folds`: a thin wall; wood breaks), its voxel's size (m), the
/// radius (m) of the patch it is met over, and whether it is met at a free
/// edge.
struct Sheet {
    yield_pa: f32,
    rupture_pa: (f32, f32),
    fill: f32,
    thick: f32,
    folds: bool,
    voxel: f32,
    patch: f32,
    free: bool,
}

impl Sheet {
    /// What a panel of it with its normal along axis `m` holds pushed
    /// along `u` (a unit vector, its frame), the runs of its row through
    /// the voxel `runs` (m, along each axis): folding in its plane at
    /// the thin-walled stress (its width across the push), bending square
    /// on over its span (the shorter of its runs in its plane), each
    /// taking its own part of the push; it gives by whichever comes first,
    /// and holds through its depth if it folds or is bent and stretched.
    fn wall(&self, m: usize, u: Vec3, runs: [f32; 3]) -> (f32, Goes) {
        let smeared = self.yield_pa * self.fill;
        let (b, c) = ((m + 1) % 3, (m + 2) % 3);
        let at = |a: usize| u.to_array().get(a).copied().unwrap_or(0.0).abs();
        let run = |a: usize| runs.get(a).copied().unwrap_or(0.0);
        // Its width across the push in its plane.
        let width = if at(b) >= at(c) { run(c) } else { run(b) };
        let edge = if self.folds {
            smeared * (FOLD * (self.thick / width.max(self.thick)).powf(2.0 / 3.0)).min(1.0)
        } else {
            smeared
        };
        let (face, held) = self.square_on((run(b).min(run(c)), run(b).max(run(c))));
        let square = at(m).min(1.0);
        let along = (1.0 - square * square).sqrt();
        let folds = if along > 0.0 {
            edge / along
        } else {
            f32::INFINITY
        };
        let bends = if square > 0.0 {
            face / square
        } else {
            f32::INFINITY
        };
        let fold = if self.folds {
            Goes::Through
        } else {
            Goes::Knocked
        };
        if folds <= bends {
            (folds, fold)
        } else {
            (bends, held)
        }
    }

    /// What a wire of it along axis `a`, `run` (m) long, holds pushed
    /// along `u`: across, as a beam clamped at its ends over its run (its
    /// share of the load on the patch's length of it); along, crushed as
    /// its smeared voxel.
    fn wire(&self, a: usize, u: Vec3, run: f32) -> (f32, Goes) {
        let along = u.to_array().get(a).copied().unwrap_or(0.0).abs().min(1.0);
        let across = (1.0 - along * along).sqrt();
        let ends = if along > 0.0 {
            self.yield_pa * self.fill / along
        } else {
            f32::INFINITY
        };
        let (beam, held) = self.beam(run);
        let bends = if across > 0.0 {
            beam / across
        } else {
            f32::INFINITY
        };
        if ends <= bends {
            (ends, Goes::Knocked)
        } else {
            (bends, held)
        }
    }

    /// Its moment (N·m a metre of its width) at breaking, `bend` its
    /// modulus of rupture that way (σb t²/6, by the definition of the
    /// modulus); a ductile metal's (none along), its plastic moment σ0
    /// t²/4.
    fn moment(&self, bend: f32) -> f32 {
        let t2 = self.thick * self.thick;
        if self.rupture_pa.0 > 0.0 {
            bend * t2 / 6.0
        } else {
            self.yield_pa * t2 / 4.0
        }
    }

    /// What a ductile sheet's membrane holds bent the depth of its voxel
    /// (N) under a patch `a` (m) in radius, its edge `r` (m) out:
    /// stretched at its yield across its thickness, N0 = σ0 t, bent W
    /// under the patch and straight from there to its rim (a frustum), the
    /// work of its stretching ε = ½(W/(r − a))² over the ring between,
    /// π(r² − a²) N0 ε, its load P = π N0 W (r + a)/(r − a) (Jones,
    /// *Structural Impact*, 1989, ch. 7: past a deflection of its
    /// thickness the membrane carries the load, found from an assumed
    /// shape by its work), held at W a voxel (crushed through, the dent
    /// it leaves goes deeper still before it tears: it holds no less).
    /// None for what breaks in bending; under a patch as wide as its span,
    /// past all bending (its plug holds it).
    fn membrane(&self, a: f32, r: f32) -> f32 {
        if self.rupture_pa.0 > 0.0 {
            return 0.0;
        }
        let held = std::f32::consts::PI * self.yield_pa * self.thick * self.voxel;
        if a < r {
            held * (r + a) / (r - a)
        } else {
            f32::INFINITY
        }
    }

    /// The load (N) that shears a ductile sheet through round a cut
    /// `round` (m) long, a plug pushed out (Jones, *Structural Impact*,
    /// ch. 11: a blunt load perforates a thin plate by plugging once the
    /// shear round it reaches the plate's shear strength, σ0/√3 by von
    /// Mises): what it holds before it is cut, not bent on.
    fn plug(&self, round: f32) -> f32 {
        round * self.thick * self.yield_pa / 3f32.sqrt()
    }

    /// The pressure (Pa) it gives at pushed square on over its shorter
    /// span and its longer (m), on a patch `self.patch` in radius, and
    /// whether it holds it through its depth. A plate stronger along one
    /// way than across (wood along its grain, a board sawn along its
    /// length; masonry) is read as stronger along its longer span. Of a
    /// load on all of it, each way's strips (clamped at both ends, at its
    /// moment that way: `BREAKS`, `CLAMPED`) carrying a share
    /// (Hillerborg's strip method: the sum is held). Of a load on the
    /// patch, the stronger of two ways the plate carries it (each holds
    /// at least that: the lower-bound theorem): a fan of yield lines about
    /// it (Johansen; Jones, *Structural Impact*, ch. 2: a disc of the
    /// shorter span clamped round a central patch of radius a collapses
    /// under P = 2π(m + m′)/(1 − 2a/3R), m′ = m, the plate going on past
    /// it; orthotropic, m = √(m_along m_across), the affinity theorem); or
    /// the band of it under the patch, 2a wide, as a beam clamped at the
    /// ends of its longer span (8 M/(L − a), a clamped beam's collapse
    /// under a load over its middle): boards side by side, nothing held
    /// across their joints, each a beam. A ductile sheet holds on, its
    /// membrane bent past it, through its depth, unless the patch plugs
    /// out first (cut, its knock taken). At a free edge (the sheet's, a
    /// hole's rim), half the fan (a load at a free edge, Johansen: P =
    /// π(m + m′)), no membrane (nothing on the free side to pull against)
    /// and half the round to shear. Never more than its smeared voxel's.
    /// Broken or cut round the patch, what breaks is its round (`Goes`).
    fn square_on(&self, (span, long): (f32, f32)) -> (f32, Goes) {
        use std::f32::consts::PI;
        let (short, long) = (span.max(self.thick), long.max(span).max(self.thick));
        let (along, across) = self.rupture_pa;
        let ductile = along <= 0.0;
        let m_long = self.moment(along);
        let m_short = if ductile { m_long } else { self.moment(across) };
        let coeff = if ductile { CLAMPED } else { BREAKS };
        let uniform = coeff * (m_short / (short * short) + m_long / (long * long));
        let r = short / 2.0;
        let a = self.patch.clamp(self.thick.min(r), r);
        // (At a free edge, half a fan, nothing to hold a membrane on the
        // free side, and half the round to shear.)
        let half = if self.free { 0.5 } else { 1.0 };
        let fan = half * 4.0 * PI * (m_long * m_short).sqrt() / (1.0 - 2.0 * a / (3.0 * r));
        let band = 8.0 * m_long * 2.0 * a / (long - a);
        let membrane = if self.free { 0.0 } else { self.membrane(a, r) };
        let bent = fan.max(band) + membrane;
        let plug = if ductile {
            self.plug(half * 2.0 * PI * a)
        } else {
            f32::INFINITY
        };
        let (load, held) = if bent <= plug {
            (bent, ductile)
        } else {
            (plug, false)
        };
        let gives = uniform.max(load / (PI * a * a));
        let smeared = self.yield_pa * self.fill;
        let goes = match held {
            _ if gives >= smeared => return (smeared, Goes::from(held)),
            true => Goes::Through,
            // (What breaks: the round, of the patch's voxels.)
            false => Goes::Broken((half * 2.0 * self.voxel / a).min(1.0)),
        };
        (gives, goes)
    }

    /// The pressure (Pa) a wire `run` (m) long gives at pushed across, on
    /// a patch `self.patch` in radius along it, and whether it holds it
    /// through its depth: the greater of a clamped beam's under a pressure
    /// along all of it (`BREAKS`, `CLAMPED` over the wire's width, a
    /// voxel) and its share of the load the beam holds under the patch's
    /// length 2a about its middle, P = 8 Mp/(L − a) (Jones, ch. 2: a
    /// clamped beam's collapse under a load over its middle), with its
    /// membrane bent past it (a string at its yield force N0 bent W under
    /// the patch, straight to its ends: 2 N0 W/(L/2 − a), held at W a
    /// voxel as a sheet's), unless it is sheared through first at the patch's
    /// two ends; never more than its smeared voxel's.
    fn beam(&self, run: f32) -> (f32, Goes) {
        let run = run.max(self.thick);
        let along = self.rupture_pa.0;
        let ductile = along <= 0.0;
        let whole = if ductile { CLAMPED } else { BREAKS } * self.moment(along);
        let uniform = whole / (run * run);
        let a = self.patch.clamp(self.voxel / 2.0, run / 2.0);
        let wide = self.voxel;
        let string = if ductile && a < run / 2.0 {
            2.0 * self.yield_pa * self.thick * self.voxel / (run / 2.0 - a)
        } else if ductile {
            f32::INFINITY
        } else {
            0.0
        };
        let bent = (8.0 * self.moment(along) / (run - a).max(a) + string) * wide;
        let plug = if ductile {
            self.plug(2.0 * wide)
        } else {
            f32::INFINITY
        };
        let (load, held) = if bent <= plug {
            (bent, ductile)
        } else {
            (plug, false)
        };
        (
            uniform
                .max(load / (2.0 * a * wide))
                .min(self.yield_pa * self.fill),
            Goes::from(held),
        )
    }
}

/// Whether `p` is of row `id`.
fn same(object: &Object, p: IVec3, id: MaterialId) -> bool {
    object.get(p).is_some_and(|x| x.material == id)
}

/// Voxel `v`'s form among its row's (`Form`).
fn form(object: &Object, v: IVec3, id: MaterialId) -> Form {
    let mut none = Vec::new();
    let mut one = Vec::new();
    for (a, e) in IVec3::AXES.iter().enumerate() {
        match (same(object, v + *e, id), same(object, v - *e, id)) {
            (false, false) => none.push(a),
            (true, false) => one.push(*e),
            (false, true) => one.push(-*e),
            (true, true) => {}
        }
    }
    match (none.as_slice(), one.len()) {
        ([m], _) => Form::Panel(*m),
        // A wire: nothing at all beside it across (a rod held in other
        // matter, a bone in its flesh, is held by it).
        ([b, c], _) => {
            let free = [*b, *c]
                .iter()
                .filter_map(|a| IVec3::AXES.get(*a))
                .all(|e| object.get(v + *e).is_none() && object.get(v - *e).is_none());
            if free {
                Form::Wire(3 - b - c)
            } else {
                Form::Neither
            }
        }
        ([], 2..) => {
            // A fold: the voxel inside it (diagonally in, along each of its
            // panels at once) is not of its row (else it is a solid's edge
            // or corner, or a thick sheet's).
            if same(object, v + one.iter().sum::<IVec3>(), id) {
                return Form::Neither;
            }
            let mut walls = [false; 3];
            for e in &one {
                let a = if e.x != 0 {
                    0
                } else if e.y != 0 {
                    1
                } else {
                    2
                };
                if let Some(w) = walls.get_mut(a) {
                    *w = true;
                }
            }
            Form::Fold(walls)
        }
        _ => Form::Neither,
    }
}

/// How many voxels wide voxel `v`'s panels (`walls`, each by its normal;
/// of row `id`) are along axis `a`, if `a` lies in one of their planes:
/// where its row is an area, not a line crossing it. The least of the runs
/// along `a` through it and through its row's voxels beside it across `a`
/// in each such plane: a wire crossing a post runs on along the wire, the
/// post's voxels above and below it do not.
fn width(object: &Object, v: IVec3, a: usize, (walls, id): ([bool; 3], MaterialId)) -> Option<i32> {
    let across: Vec<usize> = (0..3)
        .filter(|m| *m != a && walls.get(*m).copied().unwrap_or(false))
        .map(|m| 3 - a - m)
        .collect();
    if across.is_empty() {
        return None;
    }
    let beside = across
        .iter()
        .filter_map(|b| IVec3::AXES.get(*b))
        .flat_map(|e| [v + *e, v - *e]);
    let through = std::iter::once(v).chain(beside.filter(|p| same(object, *p, id)));
    through.map(|p| run(object, p, a, id)).min()
}

/// How many voxels of row `id` run through `v` along axis `a`, `v`
/// included.
fn run(object: &Object, v: IVec3, a: usize, id: MaterialId) -> i32 {
    let Some(e) = IVec3::AXES.get(a).copied() else {
        return 1;
    };
    let mut n = 1;
    for dir in [e, -e] {
        n += object.run(v + dir, dir, RUN_MOST - n, |x| x.material == id);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxphys_matter::Voxel;

    const S: f32 = 1.0 / 32.0;

    fn steel(fill: f32) -> Material {
        Material {
            fill,
            crush_mpa: 250.0,
            ..Material::solid("steel", 7800.0)
        }
    }

    /// A box's walls of row 0, `n` voxels a side, one voxel deep.
    fn shell(n: IVec3) -> Object {
        let mut o = Object::new(S);
        for z in 0..n.z {
            for y in 0..n.y {
                for x in 0..n.x {
                    let p = IVec3::new(x, y, z);
                    let edge = p.cmpeq(IVec3::ZERO).any() || p.cmpeq(n - 1).any();
                    if edge {
                        o.set(p, Some(Voxel::new(MaterialId(0), 0)));
                    }
                }
            }
        }
        o
    }

    /// A physical fact: a box-section rail of 4 mm steel (a vehicle frame's,
    /// 3 by 7 voxels) pushed along its length folds at the thin-walled mean
    /// crushing force (Abramowicz & Jones 1984, 13.06 σ0 t^(5/3) C^(1/3),
    /// C the mean of its sides), within 15 % (each wall folds at its own
    /// width); pushed square on over all of it, a wall gives well below
    /// its smeared strength, and a corner holds as its stronger wall does.
    #[test]
    fn a_rail_folds_at_the_thin_walled_crushing_force() {
        let row = steel(0.004 / S);
        let n = IVec3::new(64, 3, 7);
        let o = shell(n);
        let section = n.y * n.z - (n.y - 2) * (n.z - 2);
        let mut force = 0.0;
        for z in 0..n.z {
            for y in 0..n.y {
                let p = IVec3::new(n.x / 2, y, z);
                if o.get(p).is_none() {
                    continue;
                }
                let rows = ((MaterialId(0), &row), &mut Sheets::default());
                let (stress, folds) =
                    gives((&o, Owner::Still, false), p, rows, (Vec3::X, S)).unwrap();
                assert!(folds == Goes::Through, "{p}");
                force += stress * S * S;
            }
        }
        // (Its sides' widths between their walls' middles.)
        let (b, c) = ((n.y - 1) as f32 * S, (n.z - 1) as f32 * S);
        let pm = 13.06 * 250e6 * 0.004f32.powf(5.0 / 3.0) * ((b + c) / 2.0).powf(1.0 / 3.0);
        eprintln!(
            "{section} voxels round: {:.0} kN, Pm {:.0} kN",
            force / 1e3,
            pm / 1e3
        );
        assert!((force / pm - 1.0).abs() < 0.15, "{force} against {pm}");
        // Square on over all of it, a side wall bends over its 0.19 m:
        // well below its smeared 32 MPa.
        let side = IVec3::new(n.x / 2, 0, 3);
        let rows = ((MaterialId(0), &row), &mut Sheets::default());
        let (bend, _) = gives((&o, Owner::Still, false), side, rows, (Vec3::Y, 0.1)).unwrap();
        assert!(bend < 16e6, "{bend}");
        // A corner pushed along a wall's normal holds as the other wall,
        // edge-on to it, folds.
        let corner = IVec3::new(n.x / 2, 0, 0);
        let rows = ((MaterialId(0), &row), &mut Sheets::default());
        let (held, _) = gives((&o, Owner::Still, false), corner, rows, (Vec3::Y, 0.1)).unwrap();
        assert!(held > 1e6, "{held}");
        // A solid filled by the same share is no sheet.
        let mut solid = Object::new(S);
        for p in [
            IVec3::ZERO,
            IVec3::X,
            IVec3::Y,
            IVec3::ONE,
            IVec3::Z,
            IVec3::new(1, 0, 1),
        ] {
            solid.set(p, Some(Voxel::new(MaterialId(0), 0)));
        }
        solid.set(IVec3::new(0, 1, 1), Some(Voxel::new(MaterialId(0), 0)));
        solid.set(IVec3::new(1, 1, 0), Some(Voxel::new(MaterialId(0), 0)));
        assert_eq!(
            gives(
                (&solid, Owner::Still, false),
                IVec3::ZERO,
                ((MaterialId(0), &row), &mut Sheets::default()),
                (Vec3::X, S)
            ),
            None
        );
    }

    /// A physical fact: a wire pushed across under a patch bends as a
    /// clamped beam collapses (Jones 1989), held on as a string as it is
    /// bent, far under its smeared steel; pushed along
    /// it, it is crushed as that. A plate square on carries a load on a
    /// patch as a whole plate (Johansen's fan, Jones ch. 2): a wall of
    /// 20 mm boards holds several kicks (some 1.3 kN) on a foot's patch,
    /// orthotropic (its grain's fan); a 1.6 mm steel
    /// panel (a car door's) a shin's load (2 to 6 kN) on its patch, each
    /// far over its share of a load on all of it; a glass pane breaks
    /// under a patch, an edge's crush its smeared strength.
    #[test]
    fn a_wire_bends_and_plates_carry_a_patch_as_a_whole() {
        // 3 mm steel, 64 voxels long (63 between its ends' middles).
        let row = steel(0.003 / S);
        let mut wire = Object::new(S);
        for x in 0..64 {
            wire.set(IVec3::new(x, 0, 0), Some(Voxel::new(MaterialId(0), 0)));
        }
        // (A plate's middle; the wire's.)
        let at = |o: &Object, row: &Material, into: Vec3, patch: f32| {
            let v = if o.get(IVec3::new(32, 32, 0)).is_some() {
                32
            } else {
                0
            };
            gives(
                (o, Owner::Still, false),
                IVec3::new(32, v, 0),
                ((MaterialId(0), row), &mut Sheets::default()),
                (into, patch),
            )
        };
        let span = 63.0 * S;
        // Under a hand's patch (0.1 m of it): a clamped beam's collapse
        // under a load over its middle and a string at its yield force
        // bent a voxel under it, over the patch.
        let hand = 0.05;
        let (bend, held) = at(&wire, &row, Vec3::Y, hand).unwrap();
        let m0 = 250e6 * 0.003f32.powi(2) / 4.0;
        let (collapse, string) = (
            8.0 * m0 / (span - hand),
            2.0 * 250e6 * 0.003 * S / (span / 2.0 - hand),
        );
        let want = (collapse + string) / (2.0 * hand);
        assert!(
            held == Goes::Through && (bend / want - 1.0).abs() < 1e-2,
            "{bend} against {want}"
        );
        assert!(bend < 0.1 * 250e6 * 0.003 / S, "{bend}");
        let (end, _) = at(&wire, &row, Vec3::X, S).unwrap();
        assert!((end / (250e6 * 0.003 / S) - 1.0).abs() < 1e-3, "{end}");
        // A wall of 20 mm boards (a voxel 0.64 filled; 85 MPa along the
        // grain, 2.3 across it), 64 voxels square, under a foot's patch
        // (some 0.1 by 0.25 m: a disc 0.09 m in radius).
        let plate = |deep: i32| {
            let mut o = Object::new(S);
            for y in 0..64 {
                for x in 0..64 {
                    for z in 0..deep {
                        o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                    }
                }
            }
            o
        };
        let wood = Material {
            crush_mpa: 5.0,
            bend_mpa: 85.0,
            bend_across_mpa: 2.3,
            ..steel(0.64)
        };
        let foot = 0.09f32;
        let disc = std::f32::consts::PI * foot * foot;
        let (holds, _) = at(&plate(1), &wood, Vec3::Z, foot).unwrap();
        eprintln!("a 20 mm board under a foot: {:.1} kN", holds * disc / 1e3);
        assert!(holds * disc > 5.0 * 1.3e3, "{} N", holds * disc);
        // Over all of it, several times less a voxel.
        let (all, _) = at(&plate(1), &wood, Vec3::Z, 1.0).unwrap();
        assert!(all * 4.0 < holds, "{all} against {holds}");
        // A 1.6 mm steel panel under a shin's patch (0.04 m in radius).
        let shin = 0.04f32;
        let (holds, held) = at(&plate(1), &steel(0.0016 / S), Vec3::Z, shin).unwrap();
        let load = holds * std::f32::consts::PI * shin * shin;
        eprintln!("a 1.6 mm steel panel under a shin: {:.1} kN", load / 1e3);
        assert!(held == Goes::Through && load > 6e3, "{load} N");
        // A 5 mm glass pane breaks under a patch (a fist's, 0.05 m) at the
        // fan's load, 4π(σb t²/6)/(1 - 2a/3R), and nothing holds it on.
        let glass = Material {
            brittle: true,
            crush_mpa: 30.0,
            bend_mpa: 30.0,
            bend_across_mpa: 30.0,
            ..steel(0.005 / S)
        };
        let fist = 0.05f32;
        let (broke, held) = at(&plate(1), &glass, Vec3::Z, fist).unwrap();
        let r = span / 2.0;
        let fan = 4.0 * std::f32::consts::PI * 30e6 * 0.005f32.powi(2)
            / 6.0
            / (1.0 - 2.0 * fist / (3.0 * r));
        let load = broke * std::f32::consts::PI * fist * fist;
        assert!(
            held != Goes::Through && (load / fan - 1.0).abs() < 1e-2,
            "{load} against {fan}"
        );
        let (edge, held) = at(&plate(1), &glass, Vec3::X, fist).unwrap();
        assert!(
            held == Goes::Knocked && (edge / (30e6 * 0.005 / S) - 1.0).abs() < 1e-3,
            "{edge}"
        );
        // A wall of 40 mm boards (two voxels deep) bends as one plate 40
        // mm thick; laid on a still object's bottom (a slab on the
        // world's bottom) it bears, and backed by other matter it bears.
        let mut wall = plate(2);
        let (two, _) = at(&wall, &wood, Vec3::Z, foot).unwrap();
        let (one, _) = at(&plate(1), &wood, Vec3::Z, foot).unwrap();
        assert!((two / one - 4.0).abs() < 0.1, "{two} against {one}");
        let mut sheets = Sheets::default();
        let on_bottom = ((MaterialId(0), &wood), &mut sheets);
        assert_eq!(
            gives(
                (&wall, Owner::Still, true),
                IVec3::new(32, 32, 0),
                on_bottom,
                (Vec3::Z, foot)
            ),
            None
        );
        wall.set(IVec3::new(32, 32, 2), Some(Voxel::new(MaterialId(1), 0)));
        assert_eq!(at(&wall, &wood, Vec3::Z, foot), None);
    }

    /// What a sheet's voxels read is kept over an edit that cannot change
    /// it (off every line its runs read) and read again after one that
    /// may (on one of them): a board knocked through at one end keeps the
    /// reads at the far end's corner, not those along the line through
    /// the hole.
    #[test]
    fn reads_are_carried_over_edits_off_their_lines() {
        let wood = Material {
            crush_mpa: 5.0,
            bend_mpa: 85.0,
            bend_across_mpa: 2.3,
            ..steel(0.64)
        };
        let mut o = Object::new(S);
        for y in 0..64 {
            for x in 0..64 {
                o.set(IVec3::new(x, y, 0), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
        let (far, along) = (IVec3::new(60, 60, 0), IVec3::new(60, 3, 0));
        let mut kept = Reads::default();
        let read = |o: &Object, kept: &mut Reads, v: IVec3| {
            let mut sheets = Sheets::over(kept);
            let rows = ((MaterialId(0), &wood), &mut sheets);
            let got = gives((o, Owner::Still, false), v, rows, (Vec3::Z, 0.1));
            let new = sheets.new;
            keep(kept, new, |_| Some(o.stamp()));
            got
        };
        let (was_far, was_along) = (read(&o, &mut kept, far), read(&o, &mut kept, along));
        assert_eq!(kept.len(), 2);
        // A hole at (3, 3): on the line along x through `along`.
        let before = Before::of(&o);
        o.set(IVec3::new(3, 3, 0), None);
        let edited = Edited::new(Owner::Still, (before, &o), (&[IVec3::new(3, 3, 0)], &[]));
        carry(&mut kept, &[edited]);
        keep(&mut kept, Reads::default(), |_| Some(o.stamp()));
        let stamp = o.stamp();
        let at = |v: IVec3| {
            kept.get(&(Owner::Still, false, v))
                .filter(|(s, _)| *s == stamp)
        };
        assert!(at(far).is_some(), "the far corner's read kept");
        assert!(
            at(along).is_none(),
            "the read along the hole's line read again"
        );
        assert_eq!(read(&o, &mut kept, far), was_far);
        assert_ne!(
            read(&o, &mut kept, along),
            was_along,
            "its run along x is cut"
        );
    }
}
