//! The contact solver: Box2D v3's soft step (Catto, "Solver2D", 2024;
//! `docs/engine.md` §4). Each step is cut into substeps; in each,
//! velocities are integrated, last substep's impulses applied again (warm
//! starting), the contacts solved as soft constraints with a bias that
//! pushes overlap out, positions integrated, and the contacts solved
//! again without the bias (relax). Then restitution, once. A point's
//! separation within the step is its separation at the start moved by the
//! two bodies' motion since.
//!
//! The push out of an overlap is split from the impulse that stops the two
//! closing (split impulse, as Bullet's `splitImpulse`): what stops them is real and
//! warm started, and holds a load; what would push them apart past
//! stopping moves only positions, as a pseudo-velocity thrown away after
//! the substep, so pushing out never becomes motion, nor reaches what is
//! jointed to the matter pushed (`docs/engine.md` §4).
//!
//! The pseudo-velocity is solved after the biased pass, on its own: the
//! contacts' pushes out and the joints' rigid carries (so a part pushed out
//! brings what it is joined to along), swept in turn until they agree, the
//! contacts last; skipped when no contact pushes.

use std::f32::consts::TAU;

use glam::{Mat3, Quat, Vec2, Vec3};
use rayon::prelude::*;
use std::collections::HashMap;
use std::time::Duration;
use web_time::Instant;

use crate::joint::Row;
use crate::tree::{Joints, Response};

/// Substeps a step by default (Macklin et al. 2019, "Small Steps": more
/// substeps beat more iterations; 12 at a 120 Hz step). A game may take
/// fewer (`Rates::substeps`): its stacks a little softer, its solve
/// cheaper.
pub(crate) const SUBSTEPS: u32 = 12;
/// The stiffest a contact is, as a share of the substep rate, and its
/// damping ratio: Box2D v3's cap on a contact's hertz (a quarter of the
/// substep rate) and its damping ratio. A point is a spring of its samples'
/// stiffness (`Point::spring`), its hertz √(k/m)/2π for its normal mass m,
/// but never past the cap: the stiffest the solver holds, as a spring of the
/// lighter body's mass times the frequency squared, so a 2,100 kg steel
/// block resting on a 1.1 kg one of rigid matter presses it in by its
/// weight over that: 4 mm at 360 Hz, 6 cm at 90 Hz
/// (measured). Stiff matter (stone, metal, wood,
/// bone) is past the cap; soft matter (flesh, rubber, earth) is its own.
const CONTACT_RATE: f32 = 0.25;
const CONTACT_DAMPING: f32 = 10.0;
/// A soft contact's damping ratio: critical, the least at which a body
/// pressed into soft matter comes to rest without springing back (a body
/// that falls does not bounce), and so with the least force at impact.
const SOFT_DAMPING: f32 = 1.0;
/// The overlap left alone, not pushed out (m): Box2D's linear slop. A
/// thing resting on two supports that differ by a hair would otherwise
/// rock between them, each pushed out in turn.
pub(crate) const SLOP: f32 = 0.005;
/// The pseudo-velocity sweeps a substep, at most, and how little a sweep
/// moves anything (m) once they have converged (`docs/engine.md` §4): a
/// contact's push out carried through the joints to what they join.
const MOST_SWEEPS: usize = 8;
const SWEPT: f32 = 1e-4;
/// The relax passes a substep of an island with joints by default
/// (`Rates::relax`; Box2D v3's one):
/// each takes back more of the speed the joints' springs back gave in the
/// biased pass, through chains of parts one pass reaches only partly; the
/// muscles and dampers, soft, are solved in the first alone (a limp body's
/// feet pushed out of the ground: up to 1.3 J a step with one, under 1 J
/// with four). With the trees two hold the engine's tests, but a body
/// knocked down did not get itself up in the shooter's: four kept. A game
/// may take fewer: its chains of parts a little springier, its solve
/// cheaper.
pub(crate) const RELAX: u32 = 4;
/// The least way (m) a sample's hold is averaged over (`mean`).
const MEAN_WAY: f32 = 1e-6;
/// The slowest closing that bounces (m/s): Box2D's restitution threshold.
const BOUNCE_FROM: f32 = 1.0;
/// The most a body turns in a substep (rad): Box2D v3's `B2_MAX_ROTATION`.
/// Turned further, a step's straight move is no turn at all.
const MOST_TURN: f32 = 0.25 * std::f32::consts::PI;

/// A soft constraint's coefficients for a substep (Catto 2011, "Soft
/// Constraints"; Box2D v3 `b2MakeSoft`).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Soft {
    bias_rate: f32,
    mass_scale: f32,
    impulse_scale: f32,
}

impl Soft {
    pub(crate) fn new(hertz: f32, zeta: f32, h: f32) -> Self {
        let omega = TAU * hertz;
        let a1 = 2.0 * zeta + h * omega;
        let a2 = h * omega * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self {
            bias_rate: omega / a1,
            mass_scale: a2 * a3,
            impulse_scale: a3,
        }
    }

    /// Its bias rate, mass scale and impulse scale.
    pub(crate) fn terms(&self) -> (f32, f32, f32) {
        (self.bias_rate, self.mass_scale, self.impulse_scale)
    }
}

/// A body as the solver moves it: its velocities, how far it has moved and
/// turned since the step began, and its inverse mass and inertia (the
/// world's axes, as it is turned now). Index 0 is still matter.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    pub v: Vec3,
    pub w: Vec3,
    pub dp: Vec3,
    pub dq: Quat,
    pub rot0: Quat,
    /// The inverse of its mass along each of the world's axes: nought
    /// along a locked one (`Physics::lock`), as its inverse inertia is
    /// about a locked one.
    pub inv_mass: Vec3,
    pub inv_i: Mat3,
    pub inv_i_local: Mat3,
    /// What of a turn its locks let through (a mask on its inverse
    /// inertia, kept as it turns).
    pub turns: Mat3,
    /// Integrated: dynamic and awake, or kinematic.
    pub moves: bool,
    /// Pulled by gravity.
    pub falls: bool,
    /// The force (N) and torque (N·m) put on it through the step.
    pub force: Vec3,
    pub torque: Vec3,
    /// Its pseudo-velocities this substep: what pushes it out of an overlap,
    /// moving its place and turn but never its motion (`Constraint::solve`).
    pub pv: Vec3,
    pub pw: Vec3,
}

impl State {
    pub const STILL: Self = Self {
        v: Vec3::ZERO,
        w: Vec3::ZERO,
        dp: Vec3::ZERO,
        dq: Quat::IDENTITY,
        rot0: Quat::IDENTITY,
        inv_mass: Vec3::ZERO,
        inv_i: Mat3::ZERO,
        inv_i_local: Mat3::ZERO,
        turns: Mat3::IDENTITY,
        moves: false,
        falls: false,
        force: Vec3::ZERO,
        torque: Vec3::ZERO,
        pv: Vec3::ZERO,
        pw: Vec3::ZERO,
    };

    pub(crate) fn velocity_at(&self, r: Vec3) -> Vec3 {
        self.v + self.w.cross(r)
    }

    pub(crate) fn push(&mut self, impulse: Vec3, r: Vec3) {
        self.v += impulse * self.inv_mass;
        self.w += self.inv_i * r.cross(impulse);
    }

    pub(crate) fn pseudo_at(&self, r: Vec3) -> Vec3 {
        self.pv + self.pw.cross(r)
    }

    pub(crate) fn push_apart(&mut self, impulse: Vec3, r: Vec3) {
        self.pv += impulse * self.inv_mass;
        self.pw += self.inv_i * r.cross(impulse);
    }
}

/// One point of a contact: its arms from each body's middle (the world's
/// axes, at the step's start), its separation then less the arms' part,
/// and its impulses (normal and the two tangents').
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Point {
    pub ra: Vec3,
    pub rb: Vec3,
    pub adjusted: f32,
    pub normal_impulse: f32,
    pub tangent_impulse: Vec2,
    /// The normal impulses summed over the step's substeps, and the most.
    pub total: f32,
    pub most: f32,
    /// The closing speed along the normal at the step's start (m/s).
    pub closing: f32,
    /// Its separation at the step's start (m).
    pub sep: f32,
    /// Its samples' place in its constraint's `samples`: what it holds
    /// as it closes (`holds`).
    pub samples: (u32, u32),
    /// The most it pushes now (N), and the least it was apart over the
    /// step (m). Pushed past what it holds, it gives: the two go on into
    /// each other, slowed by it, and `work` (J) is what that did.
    pub cap: f32,
    pub least: f32,
    pub work: f32,
    /// Whether it gives in this substep: pushed past its cap.
    pub gives: bool,
    /// Each of its samples' spring (N/m, `Physics::spring`): the two
    /// voxels that meet there pressed end to end, a layer `layer` (m) deep.
    pub spring: f32,
    pub layer: f32,
    /// The share of the work pressing its samples in that they lose
    /// springing back (`Physics::spring`).
    pub loss: f32,
    /// Last solved: how many of its samples pressed on elastically, and
    /// how far the deepest was in (m, past the slop).
    pub pressed: u32,
    pub deepest: f32,
    /// What its samples press from (m): touching, if it is soft (its
    /// samples' springs under the cap, `prepare`); else past the slop.
    pub slop: f32,
    /// It is a cupped patch's vertex: where its samples bear already.
    pub vertex: bool,
    /// One of its samples meets what neither side of gives (`mean`): it
    /// holds without bound wherever it is.
    pub unbounded: bool,
    /// This substep's push out of the overlap (N·s): what the biased pass
    /// would push the two apart with, standing still, past stopping them;
    /// and what it has pushed so far, as a pseudo-velocity (`push_out`).
    pub push: f32,
    pub pushed: f32,
    /// How fast a point still apart may close (m/s: its gap over the
    /// substep, as its velocity row has it): none for one touching.
    pub room: f32,
    /// This substep's: its mass along its normal (kg, the biased pass's:
    /// its bodies' inertia turns only as they move), and how fast its push
    /// out may close it (m/s: `room` less what its velocities close it at,
    /// which the push out leaves alone), read at its first sweep.
    pub mass: f32,
    pub sweep_room: f32,
}

/// A sample a point stands for: how much farther than the point it is
/// (m), where it is from the point (m, the world's axes), and its column's
/// stretches' place in its constraint's `stretches`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    pub rel: f32,
    pub off: Vec3,
    pub stretches: (u32, u32),
}

/// A stretch of a sample's column (`docs/engine.md` §7): as the two
/// close on each other there, the weaker matter in its way gives first,
/// a voxel at a time, crushed through its depth; each stretch is how deep
/// (m, from touching) closing it ends, and what the sample holds the while
/// (N: the giving voxel's strength over the sample's face; nought through
/// what is hollow, unbounded where neither gives).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stretch {
    pub to: f32,
    pub holds: f32,
}

/// How far (m) a sample `rel` farther than point `p`, `apart` (m), has
/// closed on what it meets: its overlap past the point's slop (nought
/// within it: the overlap the solver leaves alone is neither pressed nor
/// crushed matter), less than nought apart.
pub(crate) fn depth(p: &Point, rel: f32, apart: f32) -> f32 {
    let overlap = -(apart + rel);
    if overlap > 0.0 {
        (overlap - p.slop).max(0.0)
    } else {
        overlap
    }
}

/// A patch's contact between bodies `a` and `b` (indices of the states):
/// its normal (from `a` toward `b`), its tangents, the materials' mix, and
/// its points.
#[derive(Debug, Clone)]
pub(crate) struct Constraint {
    pub a: usize,
    pub b: usize,
    pub normal: Vec3,
    pub tangents: (Vec3, Vec3),
    pub friction: f32,
    pub restitution: f32,
    /// The most rolling (and spinning) torque per newton pressing (m): the
    /// materials' rolling resistance times the arm it rolls on, resisting
    /// its turn against the other about any axis (spinning about the
    /// normal too: a point contact has no friction against it otherwise);
    /// and its angular impulse (the world's axes).
    pub rolling: f32,
    pub rolling_impulse: Vec3,
    pub points: Vec<Point>,
    /// Each point's samples (`Point::samples`), and their columns'
    /// stretches: as a point closes, it holds what its samples met hold
    /// where they are.
    pub samples: Vec<Sample>,
    pub stretches: Vec<Stretch>,
    /// The face a sample stands for (m²).
    pub face: f32,
}

/// The states `sa` and `sb` put back at `a` and `b`.
pub(crate) fn store(states: &mut [State], (a, b): (usize, usize), (sa, sb): (State, State)) {
    if let Some(s) = states.get_mut(a) {
        *s = sa;
    }
    if let Some(s) = states.get_mut(b) {
        *s = sb;
    }
}

/// Point `i`'s response along its normal (`dir` 0) or a tangent.
fn response(art: &[[Response; 3]], (i, dir): (usize, usize)) -> Option<&Response> {
    art.get(i).and_then(|r| r.get(dir))
}

/// An impulse `lambda` along `d` at arms `ra` and `rb` given to the two
/// (`sa`, `sb`: the states at `ends`, as the solve holds them): by its
/// tree's `response` where it has one (to all its parts and joints), else
/// to the two alone.
fn give(
    (sa, sb): (&mut State, &mut State),
    (states, joints): (&mut [State], &mut Joints),
    (response, (a, b)): (Option<&Response>, (usize, usize)),
    (d, lambda, (ra, rb)): (Vec3, f32, (Vec3, Vec3)),
) {
    if lambda == 0.0 {
        return;
    }
    let Some(response) = response else {
        sa.push(-d * lambda, ra);
        sb.push(d * lambda, rb);
        return;
    };
    store(states, (a, b), (*sa, *sb));
    response.apply(lambda, states, joints);
    if let (Some(x), Some(y)) = (states.get(a), states.get(b)) {
        (*sa, *sb) = (*x, *y);
    }
}

fn arm_mass(s: &State, r: Vec3, n: Vec3) -> f32 {
    let rn = r.cross(n);
    along(s.inv_mass, n) + rn.dot(s.inv_i * rn)
}

/// An inverse mass along each of the world's axes `m`, along a unit `n`:
/// the one of every axis unless one is locked (so an unlocked body's sum
/// rounds as it did before locks).
pub(crate) fn along(m: Vec3, n: Vec3) -> f32 {
    if m.x == m.y && m.y == m.z {
        m.x
    } else {
        n.dot(m * n)
    }
}

/// `k`, an inverse effective mass, with each axis that moves nothing (a
/// locked axis of both bodies, or of one against what does not move:
/// its row and column nought) made one: an impulse along it moves
/// nothing, and what is left inverts.
pub(crate) fn free_axes(k: Mat3) -> Mat3 {
    let mut k = k;
    for (i, unit) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        if k.row(i) == Vec3::ZERO && k.col(i) == Vec3::ZERO {
            *k.col_mut(i) = unit;
        }
    }
    k
}

fn inverse(k: f32) -> f32 {
    if k > 0.0 { 1.0 / k } else { 0.0 }
}

/// The effective mass of the two at arms `ra` and `rb` along `n`, as they
/// are turned now. In three dimensions a body's inertia in the world's
/// axes turns with it, and so does what an impulse at a fixed arm does: a
/// mass taken at the step's start, on a body that has turned since (a thin
/// spent case spinning at hundreds of rad/s turns a radian a step), asks
/// for an impulse that overshoots several times, and each overshoot is
/// energy from nowhere.
fn mass_along(sa: &State, sb: &State, (ra, rb): (Vec3, Vec3), n: Vec3) -> f32 {
    inverse(arm_mass(sa, ra, n) + arm_mass(sb, rb, n))
}

/// What point `p`'s samples do when it is `apart` (m) and closes
/// `closing` (m) more within the substep.
#[derive(Debug, Clone, Copy, Default)]
struct Press {
    /// What they hold (N): each the mean of what its column holds over the
    /// way it goes (`mean`). So a thin thing met fast holds only as long as
    /// it lasts: what it can take, not a wall's stop.
    holds: f32,
    /// How many press on elastically, how far in (m, past the slop) they
    /// are summed, and the deepest: each in past the slop, its spring
    /// pushing no harder than the matter where it is holds (`at`). One
    /// pressed past that has been crushed there: its overlap is what was
    /// crushed, and pushing it out would give back the work that crushed it.
    pressing: u32,
    into: f32,
    deepest: f32,
    /// How far (m) the deepest is in past its layer's depth: the layer
    /// pressed flat, what is behind it meets.
    flat: f32,
    /// How far apart (m) its nearest sample is: what the point may close
    /// before any of its samples touches (less than nought, touching).
    gap: f32,
}

fn press(
    (samples, stretches): (&[Sample], &[Stretch]),
    p: &Point,
    apart: f32,
    closing: f32,
) -> Press {
    let own = samples
        .get(p.samples.0 as usize..p.samples.1 as usize)
        .unwrap_or(&[]);
    // A soft point is apart while all its samples are; a stiff one, while
    // it is itself (Box2D's).
    let soft = p.slop == 0.0 && !own.is_empty();
    let mut out = Press {
        gap: if soft { f32::INFINITY } else { apart },
        ..Press::default()
    };
    // (Nearest first, `Physics::bears`: past the first that does not reach
    // its matter within the substep, none does, and none holds anything
    // but what holds without bound, `unbounded`.)
    let way = closing.max(0.0);
    for x in own {
        let column = column(stretches, x);
        let deep = depth(p, x.rel, apart);
        if soft {
            out.gap = out.gap.min(-deep);
        }
        if deep + way.max(MEAN_WAY) <= 0.0 {
            break;
        }
        out.holds += mean(column, deep, way);
        if elastic(p, column, deep) > 0.0 {
            out.pressing += 1;
            out.into += deep;
            out.deepest = out.deepest.max(deep);
            out.flat = out.flat.max(deep - p.layer);
        }
    }
    if p.unbounded {
        out.holds = f32::INFINITY;
    }
    // A cupped patch's vertex stands for its patch: soft, and reaching its
    // matter within the substep, it presses in on its samples' springs and
    // holds, at least, what they hold pressed in until the first is at its
    // strength (`spread`), not only what those its way reaches hold.
    if soft && p.vertex && out.gap <= closing.max(0.0) {
        out.holds = out.holds.max(spread(own, stretches, p.spring));
    }
    out
}

/// What a soft vertex's samples `own` hold (N), each a spring of `spring`
/// (N/m) pressing from touching (Winkler's foundation), as the point
/// presses in until the first of them is at its strength: the patch they
/// stand for pressed flat, borne across its width. A soft surface meets
/// the ground at one place and spreads its load over the patch it flattens
/// as it presses in, crushing nowhere until the first is at its strength;
/// borne on the samples the substep's way reaches alone (microns, at rest),
/// a curved patch was held by its nearest one: a limp body's rounded back,
/// its 43 kg trunk on flesh that crushes at 0.5 MPa, held 90 to 290 N of
/// its 420 and gave at every substep, the rest hung on its limbs, which
/// slid, and the body crept on for seconds.
fn spread(own: &[Sample], stretches: &[Stretch], spring: f32) -> f32 {
    if !(spring > 0.0 && spring.is_finite()) {
        return 0.0;
    }
    let holds = |x: &Sample| at(column(stretches, x), 0.0);
    // How far in (m, past the point) the first is at its strength.
    let first = own
        .iter()
        .filter(|x| holds(x) > 0.0)
        .map(|x| x.rel + holds(x) / spring)
        .fold(f32::INFINITY, f32::min);
    if !first.is_finite() {
        return 0.0;
    }
    own.iter()
        .map(|x| (spring * (first - x.rel)).clamp(0.0, holds(x)))
        .sum()
}

/// Sample `x`'s column's stretches.
fn column<'a>(stretches: &'a [Stretch], x: &Sample) -> &'a [Stretch] {
    stretches
        .get(x.stretches.0 as usize..x.stretches.1 as usize)
        .unwrap_or(&[])
}

/// How hard (N) a sample of point `p` `deep` (m, `depth`) into its matter
/// `column` presses as a spring: no harder than the matter there holds
/// (past that it has been crushed); else nought. A stiff point's (one held
/// at the solver's cap, `Constraint::prepare`) presses wherever its matter
/// holds, at most what it holds: its overlap past the slop is the solver's
/// (its samples' springs bend far less: solid wood's some microns at its
/// strength), and it gives only pushed past its cap.
fn elastic(p: &Point, column: &[Stretch], deep: f32) -> f32 {
    let (force, holds) = (p.spring * deep, at(column, deep));
    match force > 0.0 && holds > 0.0 {
        true if p.slop > 0.0 => force.min(holds),
        true if force <= holds => force,
        _ => 0.0,
    }
}

/// What `column` holds (N) `deep` (m) past touching: the stretch there's
/// (past the last, the last's).
fn at(column: &[Stretch], deep: f32) -> f32 {
    column
        .iter()
        .find(|s| s.to > deep)
        .or_else(|| column.last())
        .map_or(0.0, |s| s.holds)
}

/// Each piece of the way from `deep` to `end` (m, closed past touching)
/// through `column`: the stretch it is in, how long it is (m), and what it
/// holds (N). Past the last stretch, the last holds on.
pub(crate) fn pieces(
    column: &[Stretch],
    (deep, end): (f32, f32),
) -> impl Iterator<Item = (usize, f32, f32)> + '_ {
    let starts = std::iter::once(0.0).chain(column.iter().map(|s| s.to));
    let ends = column
        .iter()
        .map(|s| s.to)
        .chain(std::iter::once(f32::INFINITY));
    let last = column.len().saturating_sub(1);
    starts.zip(ends).enumerate().filter_map(move |(k, (a, b))| {
        let (from, to) = (a.max(deep), b.min(end));
        let k = k.min(last);
        let held = column.get(k).map_or(0.0, |s| s.holds);
        (to > from).then_some((k, to - from, held))
    })
}

/// What `column` holds on average (N) over the way from `deep` to
/// `deep + way` (m): the work of crushing what it meets on the way over
/// the way, touching or not (the way to touching is free, and a sample that
/// does not reach its matter within it holds nothing yet). The impulse it
/// can give over a substep is that mean times the substep: the work over the
/// speed. Where neither side gives, unbounded.
fn mean(column: &[Stretch], deep: f32, way: f32) -> f32 {
    if column.first().is_some_and(|s| s.holds.is_infinite()) {
        return f32::INFINITY;
    }
    let way = way.max(MEAN_WAY);
    let work: f32 = pieces(column, (deep.max(0.0), deep + way))
        .map(|(_, length, held)| if held > 0.0 { held * length } else { 0.0 })
        .sum();
    work / way
}

/// Point `p` moved to the middle of its samples' springs pressing (each
/// weighed by its force), across `n`; its samples' places and separations
/// kept.
fn centre(p: &mut Point, (own, stretches): (&mut [Sample], &[Stretch]), n: Vec3) {
    let (mut weight, mut at, mut rel) = (0.0, Vec3::ZERO, 0.0);
    for x in own.iter() {
        let force = elastic(p, column(stretches, x), depth(p, x.rel, p.sep));
        (weight, at, rel) = (weight + force, at + x.off * force, rel + x.rel * force);
    }
    if weight <= 0.0 {
        return;
    }
    let (at, rel) = (at / weight, rel / weight);
    let at = at - n * at.dot(n);
    (p.ra, p.rb) = (p.ra + at, p.rb + at);
    (p.sep, p.adjusted) = (p.sep + rel, p.adjusted + rel);
    for x in own {
        (x.rel, x.off) = (x.rel - rel, x.off - at);
    }
}

impl Constraint {
    /// Its points' softness, closing speeds and caps from the states at the
    /// step's start.
    pub fn prepare(&mut self, states: &[State], h: f32) {
        let (Some(sa), Some(sb)) = (states.get(self.a), states.get(self.b)) else {
            return;
        };
        let n = self.normal;
        for p in &mut self.points {
            let own = self
                .samples
                .get_mut(p.samples.0 as usize..p.samples.1 as usize);
            let own = own.unwrap_or(&mut []);
            // Soft, if its samples pressing from touching make a spring under
            // the cap: each presses from touching (Winkler's), its force
            // growing from nought as it goes in, and the point pushes where
            // they press (their springs' middle; a cupped patch's vertex is
            // there already), so that their turn on the bodies is theirs.
            // Stiff matter, held at the cap, keeps the slop.
            p.slop = 0.0;
            let pressing = own
                .iter()
                .filter(|x| elastic(p, column(&self.stretches, x), depth(p, x.rel, p.sep)) > 0.0)
                .count();
            // (Matter that holds nothing where it meets, hollow or crushed
            // through, is no spring.)
            let holds = own
                .iter()
                .any(|x| at(column(&self.stretches, x), 0.0) > 0.0);
            let mass = mass_along(sa, sb, (p.ra, p.rb), n);
            let hertz = (pressing.max(1) as f32 * p.spring / mass).sqrt() / TAU;
            if hertz >= CONTACT_RATE / h || !holds {
                p.slop = SLOP;
            } else if !p.vertex {
                centre(p, (own, &self.stretches), n);
            }
            p.closing = (sb.velocity_at(p.rb) - sa.velocity_at(p.ra)).dot(n);
            p.total = 0.0;
            p.most = 0.0;
            p.work = 0.0;
            p.least = p.sep;
            p.cap = press((&self.samples, &self.stretches), p, p.sep, -p.closing * h).holds;
            p.normal_impulse = p.normal_impulse.min(p.cap * h);
        }
        self.rolling = self.rolling.max(self.hysteresis());
    }

    /// The rolling torque per newton pressing (m) its soft samples' own
    /// loss makes: rolled, the matter ahead is pressed in and that behind
    /// springs back, giving back all but its hysteresis α of the work, so
    /// the pressure leans ahead. On a Winkler foundation under a cylinder
    /// (each sample its own spring, as here) the work pressing in per
    /// length rolled is ½κd² and the load (4/3)κad, so the force holding it
    /// back is (3/16)·α·(a/R) of the load (Greenwood, Minshall and Tabor's
    /// account of rolling friction, 1961, a share α of the work pressing in
    /// lost, worked for this foundation), and its
    /// torque about the middle (3/16)·α·a a newton: a the half-width of the
    /// patch pressing, here from its springs' spread across it (a parabola
    /// of pressure over ±a spreads a²/5), the narrower way (the way it
    /// rolls most easily), each sample a face a voxel wide.
    fn hysteresis(&self) -> f32 {
        let (t1, t2) = self.tangents;
        let (mut weight, mut loss, mut at) = (0.0f32, 0.0f32, glam::Vec2::ZERO);
        let (mut m_xx, mut m_xy, mut m_yy) = (0.0f32, 0.0f32, 0.0f32);
        for p in self.points.iter().filter(|p| p.slop == 0.0 && p.loss > 0.0) {
            let own = self.samples.get(p.samples.0 as usize..p.samples.1 as usize);
            for x in own.unwrap_or(&[]) {
                let force = elastic(p, column(&self.stretches, x), depth(p, x.rel, p.sep));
                if force > 0.0 {
                    let place = p.ra + x.off;
                    let place = glam::Vec2::new(place.dot(t1), place.dot(t2));
                    weight += force;
                    loss += force * p.loss;
                    let d1 = place - at;
                    at += d1 * (force / weight);
                    let d2 = place - at;
                    m_xx += force * d1.x * d2.x;
                    m_xy += force * d1.x * d2.y;
                    m_yy += force * d1.y * d2.y;
                }
            }
        }
        if weight <= 0.0 {
            return 0.0;
        }
        let face = self.face / 12.0;
        let (xx, xy, yy) = (face + m_xx / weight, m_xy / weight, face + m_yy / weight);
        // The spread the narrower way: the least eigenvalue.
        let narrow = 0.5 * (xx + yy) - (0.25 * (xx - yy) * (xx - yy) + xy * xy).sqrt();
        let half_width = (5.0 * narrow.max(0.0)).sqrt();
        3.0 / 16.0 * (loss / weight) * half_width
    }

    fn states(&self, states: &[State]) -> Option<(State, State)> {
        Some((*states.get(self.a)?, *states.get(self.b)?))
    }

    fn store(&self, states: &mut [State], sa: State, sb: State) {
        store(states, (self.a, self.b), (sa, sb));
    }

    /// Last substep's impulses applied again: where it meets a tree of
    /// joined parts, through the tree (`art`, as `solve` gives them), its
    /// joints bearing their share again (`Row::borne`).
    pub fn warm_start(
        &self,
        states: &mut [State],
        (art, joints): (Option<&[[Response; 3]]>, &mut Joints),
    ) {
        let Some((mut sa, mut sb)) = self.states(states) else {
            return;
        };
        let (t1, t2) = self.tangents;
        let ends = (self.a, self.b);
        for (i, p) in self.points.iter().enumerate() {
            let Some(art) = art else {
                let impulse = self.normal * p.normal_impulse
                    + t1 * p.tangent_impulse.x
                    + t2 * p.tangent_impulse.y;
                sa.push(-impulse, p.ra);
                sb.push(impulse, p.rb);
                continue;
            };
            let rows = [
                (self.normal, p.normal_impulse),
                (t1, p.tangent_impulse.x),
                (t2, p.tangent_impulse.y),
            ];
            for (dir, (d, lambda)) in rows.into_iter().enumerate() {
                give(
                    (&mut sa, &mut sb),
                    (states, &mut *joints),
                    (response(art, (i, dir)), ends),
                    (d, lambda, (p.ra, p.rb)),
                );
            }
        }
        sa.w -= sa.inv_i * self.rolling_impulse;
        sb.w += sb.inv_i * self.rolling_impulse;
        self.store(states, sa, sb);
    }

    /// The contact solved once: with `bias`, overlap pushed out softly;
    /// without, only velocities (relax). A point pushes no more than its
    /// cap; giving, the work it did as the two closed (with `bias`: the
    /// speeds the positions move by) is kept.
    ///
    /// Of the biased impulse, what stops the two closing is real (their
    /// velocities, warm started: it holds a load); what would push them
    /// apart past that is pseudo (`State::pv`): it moves them out of the
    /// overlap and is gone after the substep, so pushing out gives no
    /// energy. The two together are Box2D v3's soft push: a soft point
    /// still rests pressed in by its load over its spring.
    ///
    /// Where it meets a tree of joined parts, each of its impulses is
    /// taken by the whole tree (`art`: each point's response along its
    /// normal and tangents, `tree::Response`), its joints holding: a foot
    /// under a body meets the body's mass behind it.
    pub fn solve(
        &mut self,
        states: &mut [State],
        (inv_h, bias): (f32, bool),
        (art, joints): (Option<&[[Response; 3]]>, &mut Joints),
    ) {
        let Some((mut sa, mut sb)) = self.states(states) else {
            return;
        };
        let n = self.normal;
        let mut pressing = 0.0;
        let h = 1.0 / inv_h;
        let ends = (self.a, self.b);
        let mut kick = |(sa, sb): (&mut State, &mut State), states: &mut [State], at, push| {
            give(
                (sa, sb),
                (states, &mut *joints),
                (art.and_then(|r| response(r, at)), ends),
                push,
            );
        };
        let along = |sa: &State, sb: &State, at, arms, d| match art.and_then(|r| response(r, at)) {
            Some(r) => inverse(r.k),
            None => mass_along(sa, sb, arms, d),
        };
        // (A point its tree holds rigidly takes no impulse, and keeps none.)
        let held = |at| {
            art.and_then(|r| response(r, at))
                .is_some_and(Response::held)
        };
        for (i, p) in self.points.iter_mut().enumerate() {
            if held((i, 0)) {
                (p.normal_impulse, p.tangent_impulse) = (0.0, Vec2::ZERO);
                continue;
            }
            let mass = along(&sa, &sb, (i, 0), (p.ra, p.rb), n);
            if bias {
                p.mass = mass;
            }
            // The separation now: at the start, moved by the bodies since.
            let d = (sb.dp - sa.dp) + (sb.dq * p.rb - sa.dq * p.ra);
            let s = d.dot(n) + p.adjusted;
            p.least = p.least.min(s);
            let vn = (sb.velocity_at(p.rb) - sa.velocity_at(p.ra)).dot(n);
            let pressed = press((&self.samples, &self.stretches), p, s, -vn * h);
            // (Giving, what it holds is the substep's: the relax, after the
            // positions have moved, takes back none of what it gave.)
            if bias || !p.gives {
                p.cap = pressed.holds;
            }
            (p.pressed, p.deepest) = (pressed.pressing, pressed.deepest);
            let cap = p.cap * h;
            // Overlap past the slop is pushed out by the samples that press
            // on elastically, softly: a spring of theirs summed (Winkler's
            // foundation: each sample its own spring), at the hertz it makes
            // with the point's mass, never past the cap, pushing against
            // how far in they are on average; one pressed past its layer's
            // depth, flat, at the cap, against how far past it is. What was
            // crushed is not pushed out (`Press`). Apart (a soft point while
            // all its samples are, `Press::gap`), it may close that far.
            let closes = if pressed.gap > 0.0 {
                pressed.gap * inv_h
            } else {
                0.0
            };
            let (push, mass_scale, impulse_scale) = if pressed.gap > 0.0 {
                (closes, 1.0, 0.0)
            } else if bias && pressed.flat > 0.0 {
                let (bias_rate, mass_scale, impulse_scale) =
                    Soft::new(CONTACT_RATE * inv_h, CONTACT_DAMPING, h).terms();
                (bias_rate * -pressed.flat, mass_scale, impulse_scale)
            } else if bias && pressed.pressing > 0 {
                let n = pressed.pressing as f32;
                let omega = (n * p.spring / mass).sqrt();
                let hertz = (omega / TAU).min(CONTACT_RATE * inv_h);
                let soft = Soft::new(hertz, SOFT_DAMPING, h);
                let (bias_rate, mass_scale, impulse_scale) = soft.terms();
                (bias_rate * -(pressed.into / n), mass_scale, impulse_scale)
            } else {
                (0.0, 1.0, 0.0)
            };
            let lambda = -mass * mass_scale * (vn + push) - impulse_scale * p.normal_impulse;
            // What it would take past its cap to stop, it gives.
            if bias {
                p.gives = cap > 0.0 && p.normal_impulse + lambda > cap;
            }
            let total = (p.normal_impulse + lambda).clamp(0.0, cap);
            // Real, what stops the two closing (no more than the gap they
            // may close); pseudo, what is left, less the pseudo-speed apart
            // they have already.
            let stops = (p.normal_impulse - mass * (vn + closes)).max(0.0);
            let real = total.min(stops);
            let lambda = real - p.normal_impulse;
            p.normal_impulse = real;
            p.most = p.most.max(real);
            pressing += real;
            kick(
                (&mut sa, &mut sb),
                states,
                (i, 0),
                (n, lambda, (p.ra, p.rb)),
            );
            if bias {
                (p.push, p.pushed, p.room) = (total - real, 0.0, closes);
            }
        }
        let (t1, t2) = self.tangents;
        for (i, p) in self.points.iter_mut().enumerate() {
            if held((i, 0)) {
                continue;
            }
            let arms = (p.ra, p.rb);
            let mass = Vec2::new(
                along(&sa, &sb, (i, 1), arms, t1),
                along(&sa, &sb, (i, 2), arms, t2),
            );
            let dv = sb.velocity_at(p.rb) - sa.velocity_at(p.ra);
            let lambda = -mass * Vec2::new(dv.dot(t1), dv.dot(t2));
            let most = self.friction * p.normal_impulse;
            let total = (p.tangent_impulse + lambda).clamp_length_max(most);
            let lambda = total - p.tangent_impulse;
            p.tangent_impulse = total;
            kick((&mut sa, &mut sb), states, (i, 1), (t1, lambda.x, arms));
            kick((&mut sa, &mut sb), states, (i, 2), (t2, lambda.y, arms));
        }
        // The turn against the other, stopped about every axis at once: by
        // the whole of the two's inverse inertia as they are turned now (a
        // thin body's is far from round, and its axes far from the
        // normal's: stopped one axis at a time, each stop would turn it the
        // more about the others).
        let k = free_axes(sa.inv_i + sb.inv_i);
        let det = k.determinant();
        if self.rolling > 0.0 && det.is_finite() && det > 0.0 {
            let lambda = -(k.inverse() * (sb.w - sa.w));
            let total = (self.rolling_impulse + lambda).clamp_length_max(self.rolling * pressing);
            let lambda = total - self.rolling_impulse;
            self.rolling_impulse = total;
            sa.w -= sa.inv_i * lambda;
            sb.w += sb.inv_i * lambda;
        }
        self.store(states, sa, sb);
    }

    /// Its overlap pushed out as a pseudo-velocity (`State::pv`), one
    /// sweep: each point's push (`Point::push`) less the pseudo-speed apart
    /// the two have already, kept pushing (accumulated, never pulling), so
    /// that sweeps repeated with the joints' converge on both. Every point,
    /// one with no push of its own too, keeps the pseudo-velocity from
    /// closing it past its gap (a point still apart may close up to its
    /// gap, less what the two close at in their velocities; one touching,
    /// not at all): else a light body pushed out of one side is driven into
    /// what presses on its other (a 1 kg block of bone pushed out of the
    /// ground into the 2,100 kg block resting on it, squeezed out from
    /// under it). The most a point's push changed how far it moves this
    /// substep (m). Its velocities, and its mass along its normal, are as
    /// they were at the first sweep (`first`) and the biased pass: only
    /// the pseudo-velocities move between sweeps.
    pub fn push_out(
        &mut self,
        states: &mut [State],
        (h, first): (f32, bool),
        art: Option<&[[Response; 3]]>,
    ) -> f32 {
        let Some((mut sa, mut sb)) = self.states(states) else {
            return 0.0;
        };
        let n = self.normal;
        let mut most = 0.0f32;
        let (a, b) = (self.a, self.b);
        for (i, p) in self.points.iter_mut().enumerate() {
            let response = art.and_then(|r| r.get(i)).and_then(|r| r.first());
            if response.is_some_and(Response::held) {
                continue;
            }
            let mass = p.mass;
            let pvn = (sb.pseudo_at(p.rb) - sa.pseudo_at(p.ra)).dot(n);
            if first {
                let vn = (sb.velocity_at(p.rb) - sa.velocity_at(p.ra)).dot(n);
                p.sweep_room = if p.room > 0.0 {
                    (p.room + vn).max(0.0)
                } else {
                    0.0
                };
            }
            let total = (p.pushed + p.push - mass * (pvn + p.sweep_room)).max(0.0);
            let apart = total - p.pushed;
            p.pushed = total;
            match response {
                Some(r) => {
                    store(states, (a, b), (sa, sb));
                    r.apply_pseudo(apart, states);
                    if let (Some(x), Some(y)) = (states.get(a), states.get(b)) {
                        (sa, sb) = (*x, *y);
                    }
                }
                // (Nothing more to push: nothing moves.)
                None if apart == 0.0 => {}
                None => {
                    sa.push_apart(-n * apart, p.ra);
                    sb.push_apart(n * apart, p.rb);
                }
            }
            most = most.max((apart / mass.max(f32::MIN_POSITIVE)).abs() * h);
        }
        self.store(states, sa, sb);
        most
    }

    /// What each point that gave did: its cap over the way the two then
    /// close (the speeds the positions move by, after every push).
    pub fn gave(&mut self, states: &[State], h: f32) {
        let Some((sa, sb)) = self.states(states) else {
            return;
        };
        let n = self.normal;
        for p in self.points.iter_mut().filter(|p| p.gives) {
            let moved = |s: &State, r: Vec3| s.velocity_at(r) + s.pseudo_at(r);
            let closing = -(moved(&sb, p.rb) - moved(&sa, p.ra)).dot(n);
            p.work += p.cap * h * closing.max(0.0);
        }
    }

    /// Bounce, once after the substeps: the closing speed at the step's
    /// start reversed by the restitution, where it closed fast enough.
    pub fn restitute(&mut self, states: &mut [State], h: f32) {
        if self.restitution == 0.0 {
            return;
        }
        let Some((mut sa, mut sb)) = self.states(states) else {
            return;
        };
        let n = self.normal;
        for p in &mut self.points {
            if p.closing > -BOUNCE_FROM || p.most == 0.0 {
                continue;
            }
            let mass = mass_along(&sa, &sb, (p.ra, p.rb), n);
            let vn = (sb.velocity_at(p.rb) - sa.velocity_at(p.ra)).dot(n);
            let lambda = -mass * (vn + self.restitution * p.closing);
            let total = (p.normal_impulse + lambda).clamp(0.0, p.cap * h);
            let lambda = total - p.normal_impulse;
            p.normal_impulse = total;
            p.total += lambda;
            sa.push(-n * lambda, p.ra);
            sb.push(n * lambda, p.rb);
        }
        self.store(states, sa, sb);
    }

    fn tally(&mut self) {
        for p in &mut self.points {
            p.total += p.normal_impulse;
        }
    }
}

/// One step of `dt` (s) for `states` under `gravity`, its joints `joints`
/// and contacts `constraints` (each warm started from their impulses), the
/// joints solved first: island by island, the islands at once
/// (`Island`). An island's joints and contacts push only its own states, so
/// each solved apart, in their order, comes out as all solved together.
pub(crate) fn step(
    states: &mut [State],
    (joints, constraints): (&mut [Row], &mut [Constraint]),
    gravity: Vec3,
    (dt, substeps, relax): (f32, u32, u32),
) -> (Duration, Duration) {
    let mut islands = Island::all(states, joints, constraints);
    if islands.is_empty() {
        return (Duration::ZERO, Duration::ZERO);
    }
    let took: Vec<Duration> = if islands.len() == 1 {
        islands
            .iter_mut()
            .map(|island| {
                let started = Instant::now();
                island.solve(gravity, (dt, substeps, relax));
                started.elapsed()
            })
            .collect()
    } else {
        islands
            .par_iter_mut()
            .map(|island| {
                let started = Instant::now();
                island.solve(gravity, (dt, substeps, relax));
                started.elapsed()
            })
            .collect()
    };
    for island in islands {
        island.put_back(states);
    }
    (
        took.iter().sum(),
        took.into_iter().max().unwrap_or_default(),
    )
}

/// What a joint or a contact pushes: a body that moves and has mass or
/// inertia to push.
fn pushed(s: &State) -> bool {
    s.moves && (s.inv_mass != Vec3::ZERO || s.inv_i != Mat3::ZERO)
}

/// The states a group of joints and contacts push (joined through them)
/// and those it only reads (the still matter, kinematic bodies: moved, as
/// the solver moves them, alike in each island that reads them), its
/// joints and contacts in their order, each pointed at the island's own
/// states while it is solved.
#[derive(Default)]
struct Island<'a> {
    /// Each of its states' place among all, and whether it is its own (to
    /// be put back).
    of: Vec<(usize, bool)>,
    /// The place of each state it only reads, by its place among all.
    read: HashMap<usize, usize>,
    states: Vec<State>,
    joints: Vec<(&'a mut Row, (usize, usize))>,
    constraints: Vec<(&'a mut Constraint, (usize, usize))>,
}

impl<'a> Island<'a> {
    /// The islands of `states`: each moving state's (its own alone if it
    /// is pushed by nothing), in the order of their least state.
    fn all(
        states: &[State],
        joints: &'a mut [Row],
        constraints: &'a mut [Constraint],
    ) -> Vec<Self> {
        let n = states.len();
        let is_pushed = |i: usize| states.get(i).is_some_and(pushed);
        let mut parent: Vec<usize> = (0..n).collect();
        let ends = joints
            .iter()
            .map(|j| (j.a, j.b))
            .chain(constraints.iter().map(|c| (c.a, c.b)));
        for (a, b) in ends {
            if is_pushed(a) && is_pushed(b) {
                crate::island::join(&mut parent, a, b);
            }
        }
        // Each moving state's island, and its place there.
        let fresh = |islands: &mut Vec<Self>| {
            islands.push(Self::default());
            islands.len() - 1
        };
        let mut islands: Vec<Self> = Vec::new();
        let mut island_of = vec![usize::MAX; n];
        let mut place = vec![usize::MAX; n];
        for (i, s) in states.iter().enumerate().filter(|(_, s)| s.moves) {
            let r = crate::island::root(&mut parent, i);
            let k = match island_of.get(r).copied().filter(|k| *k != usize::MAX) {
                Some(k) => k,
                None => fresh(&mut islands),
            };
            for at in [r, i] {
                if let Some(x) = island_of.get_mut(at) {
                    *x = k;
                }
            }
            if let (Some(island), Some(p)) = (islands.get_mut(k), place.get_mut(i)) {
                *p = island.states.len();
                island.of.push((i, true));
                island.states.push(*s);
            }
        }
        // A joint's or contact's island: its pushed side's (else either
        // moving side's; else the first's, joined by nothing).
        let pick = |a: usize, b: usize, islands: &mut Vec<Self>| {
            let side = [a, b].into_iter().find(|i| is_pushed(*i));
            let side = side.or_else(|| {
                [a, b]
                    .into_iter()
                    .find(|i| states.get(*i).is_some_and(|s| s.moves))
            });
            let k = match side.and_then(|i| island_of.get(i).copied()) {
                Some(k) => k,
                None => fresh(islands),
            };
            let island = islands.get_mut(k)?;
            let mut local = |i: usize| {
                if island_of.get(i) == Some(&k) {
                    return place.get(i).copied();
                }
                // (Read only: found among its others, or added.)
                if let Some(at) = island.read.get(&i) {
                    return Some(*at);
                }
                island.of.push((i, false));
                island.states.push(*states.get(i)?);
                island.read.insert(i, island.states.len() - 1);
                Some(island.states.len() - 1)
            };
            Some((k, (local(a)?, local(b)?)))
        };
        for j in joints.iter_mut() {
            if let Some((k, (a, b))) = pick(j.a, j.b, &mut islands)
                && let Some(island) = islands.get_mut(k)
            {
                let was = (j.a, j.b);
                (j.a, j.b) = (a, b);
                island.joints.push((j, was));
            }
        }
        for c in constraints.iter_mut() {
            if let Some((k, (a, b))) = pick(c.a, c.b, &mut islands)
                && let Some(island) = islands.get_mut(k)
            {
                let was = (c.a, c.b);
                (c.a, c.b) = (a, b);
                island.constraints.push((c, was));
            }
        }
        islands
    }

    /// Its step (`step`).
    fn solve(&mut self, gravity: Vec3, (dt, substeps, relax): (f32, u32, u32)) {
        let substeps = substeps.max(1);
        let h = dt / substeps as f32;
        let inv_h = 1.0 / h;
        let states = self.states.as_mut_slice();
        for (j, _) in self.joints.iter_mut() {
            j.prepare(CONTACT_RATE, h);
        }
        for (c, _) in self.constraints.iter_mut() {
            c.prepare(states, h);
        }
        // The joints' trees, solved whole (`tree`), factored as the parts
        // stand at each substep's start (and so for its relax, after the
        // positions move: the next substep's start).
        let moves: Vec<bool> = states.iter().map(pushed).collect();
        let movers = |i: usize| moves.get(i).copied().unwrap_or(false);
        let mut forest = crate::tree::Forest::new(&mut self.joints, &movers, states.len());
        forest.factor(&mut self.joints, states);
        // Each contact point's response to its impulses, where it meets a
        // tree: once a step (a substep's turns change it little, and it is
        // the most of the trees' cost).
        let mut art = forest.responses(&self.constraints, (states, &mut self.joints), &movers);
        for _ in 0..substeps {
            for s in states.iter_mut().filter(|s| s.falls) {
                // (Gravity pulls along its free axes alone.)
                let free = Vec3::select(s.inv_mass.cmpgt(Vec3::ZERO), Vec3::ONE, Vec3::ZERO);
                s.v += (gravity * free + s.force * s.inv_mass) * h;
                s.w += s.inv_i * s.torque * h;
            }

            for (j, _) in self.joints.iter_mut() {
                j.warm_start(states);
            }
            for (k, (c, _)) in self.constraints.iter().enumerate() {
                c.warm_start(states, (art.of(k, true), &mut self.joints));
            }
            for (j, _) in self.joints.iter_mut() {
                j.solve(states, h, (true, true));
            }
            forest.solve(&mut self.joints, states, (h, true));
            if self.joints.iter().any(|(j, _)| j.tree && j.gave) {
                forest = crate::tree::Forest::new(&mut self.joints, &movers, states.len());
                forest.factor(&mut self.joints, states);
                art = forest.responses(&self.constraints, (states, &mut self.joints), &movers);
            }
            for (j, _) in self.joints.iter_mut() {
                j.settle(true);
            }
            for (k, (c, _)) in self.constraints.iter_mut().enumerate() {
                c.solve(states, (inv_h, true), (art.of(k, true), &mut self.joints));
            }
            // What overlaps, pushed out, and carried by the joints to what
            // they join: swept until they agree, the contacts last
            // (`docs/engine.md` §4). Nothing to push, nothing moves.
            let pushes = self
                .constraints
                .iter()
                .any(|(c, _)| c.points.iter().any(|p| p.push > 0.0));
            for sweep in 0..if pushes { MOST_SWEEPS } else { 0 } {
                let mut most = forest.carry(&mut self.joints, states, h);
                for (j, _) in self.joints.iter_mut() {
                    most = most.max(j.carry(states, h));
                }
                for (k, (c, _)) in self.constraints.iter_mut().enumerate() {
                    most = most.max(c.push_out(states, (h, sweep == 0), art.of(k, false)));
                }
                if most < SWEPT {
                    break;
                }
            }
            for (c, _) in self.constraints.iter_mut() {
                c.gave(states, h);
            }
            for s in states.iter_mut().filter(|s| s.moves) {
                s.w = s.w.clamp_length_max(MOST_TURN * inv_h);
                s.dp += (s.v + s.pv) * h;
                let w = s.w + s.pw;
                (s.pv, s.pw) = (Vec3::ZERO, Vec3::ZERO);
                let w = Quat::from_xyzw(w.x, w.y, w.z, 0.0);
                s.dq = (s.dq + w * s.dq * (0.5 * h)).normalize();
                let r = Mat3::from_quat(s.dq * s.rot0);
                s.inv_i = s.turns * (r * s.inv_i_local * r.transpose()) * s.turns;
            }
            forest.factor(&mut self.joints, states);
            // (Without joints, no spring back to take back: one pass.)
            for pass in 0..if self.joints.is_empty() {
                1
            } else {
                relax.max(1)
            } {
                for (j, _) in self.joints.iter_mut() {
                    j.solve(states, h, (false, pass == 0));
                }
                forest.solve(&mut self.joints, states, (h, false));
                if self.joints.iter().any(|(j, _)| j.tree && j.gave) {
                    forest = crate::tree::Forest::new(&mut self.joints, &movers, states.len());
                    forest.factor(&mut self.joints, states);
                    art = forest.responses(&self.constraints, (states, &mut self.joints), &movers);
                }
                for (k, (c, _)) in self.constraints.iter_mut().enumerate() {
                    c.solve(states, (inv_h, false), (art.of(k, false), &mut self.joints));
                }
            }
            for (j, _) in self.joints.iter_mut() {
                j.tally(states, h);
            }
            for (c, _) in self.constraints.iter_mut() {
                c.tally();
            }
        }
        for (c, _) in self.constraints.iter_mut() {
            c.restitute(states, h);
        }
    }

    /// Its own states put back among all, and its joints and contacts
    /// pointed at them again.
    fn put_back(self, states: &mut [State]) {
        for ((i, own), s) in self.of.into_iter().zip(self.states) {
            if let (true, Some(at)) = (own, states.get_mut(i)) {
                *at = s;
            }
        }
        for (j, (a, b)) in self.joints {
            (j.a, j.b) = (a, b);
        }
        for (c, (a, b)) in self.constraints {
            (c.a, c.b) = (a, b);
        }
    }
}
