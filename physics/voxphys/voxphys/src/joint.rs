//! Joints and muscles (`docs/engine.md` §5), solved soft with the
//! contacts in every substep, before them (Box2D v3's soft step): each
//! warm started from its last impulses, solved with a bias that pulls what
//! has come apart back together, and solved again without it (relax), so
//! that correcting adds no energy.
//!
//! - **Fixed**: held as joined, up to the most force along its axis and
//!   across it and the most torque; pushed past any, it gives way and is
//!   gone (a nail drawn or sheared, a bolt torn out). A structure that
//!   bends or breaks as a whole is its parts so joined (§7).
//! - **Ball**: its two points together; its second frame's x (the bone)
//!   swung no further than a cone from the first's, and twisted about it
//!   within a range (the swing and the twist split as the old engine's fork has
//!   them: the twist measured across the shortest swing).
//! - **Hinge**: its points together, its frames' z one axis, the angle
//!   about it within a range measured about the range's middle (so a hinge
//!   pressed past one end never reads as past the other).
//! - **Universal**: its points together, turned about two axes, one fixed
//!   in each part (each frame's z), each within its range, the angle
//!   between the two axes kept: two hinges with a bone between them (an
//!   ankle's talocrural and subtalar joints, the talus between: Inman 1976,
//!   "The Joints of the Ankle"). Its turn read as Z-X-Z Euler angles, the
//!   middle one the axes' angle, about their common perpendicular (the
//!   frames' x).
//! - **Held**: its points together no harder than a most force, turning
//!   freely; pulled harder, they slip.
//! - **Drive**: Box2D v3's motor joint: the first part's frame driven onto
//!   the second's (its target, on what supports it: the still matter or a
//!   body) by springs of its muscle's hertz, its point no harder than its
//!   push across the target's z and its bear along it, its turn than its
//!   muscle's most (tilt) and most second (about z). Nothing in it is
//!   rigid; with no muscle it does nothing.
//!
//! What has come apart is pulled back in the biased pass, as Box2D v3's
//! soft step has it: each row (a point, a limit pressed past its end, a
//! hinge's axes, a universal's angle between its axes, a fixed joint's
//! turn) a spring of the joint's hertz and damping on how far apart it
//! is, its impulse real and warm started, solved with friction and the
//! rest; the relax pass takes back the speed it gave. A soft row without
//! that spring is a damper only: each biased pass dropped a tenth of the
//! impulse it carried, and under a load the joint opened at a steady
//! 0.11·K·F·h (a light foot's ankle under a standing body's weight, some
//! 4 cm/s), a gap then closed by moving the light part, where friction
//! does not reach. With its spring the joint rests stretched by its load
//! over its stiffness, still.
//!
//! In the pseudo-velocity pass (`State::pv`, `State::pw`: the contacts'
//! push out of an overlap, thrown away after the substep) a joint is a
//! rigid carry: it keeps its two parts' pseudo-velocities at it together,
//! so a part pushed out of the ground brings its neighbours along in
//! place, never in motion, and it never closes a gap of its own.
//!
//! A limit is a one-sided row: short of its end, it only takes the speed
//! that would carry the joint past within the substep (speculative); past
//! it, it stops the joint going further and springs it back.
//!
//! A **muscle** is a force-limited motor: a spring of `hertz` and damping
//! `ratio` toward its target turn and speed, on the effective inertia of
//! the two parts it turns (Box2D v3's joint springs), its impulse no more
//! than its most torque over the substep: its strength is its most, its
//! stiffness only how closely it follows. It is an implicit spring (Catto
//! 2011, "Soft Constraints"): stable at any hertz, solved in both passes (a
//! spring is physical). A muscle switched off has no row and nothing to
//! warm start. Its **bias** is a torque fed forward (what holds up the
//! weight beyond it), summed with the spring's within the same most: so a
//! spring need not sag to bear a load. A joint's **damping** (N·m·s/rad)
//! is its tissue's: equal and opposite turns on its two parts, so their
//! angular momentum is kept.

use glam::{Mat2, Mat3, Quat, Vec2, Vec3};

use crate::solver::{Soft, State};

mod join;
use crate::{BodyId, Owner};

/// A joint's place among the joints: its creation order, never reused.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct JointId(pub u32);

/// What a fixed joint holds: the most force along its axis (N: a nail's
/// withdrawal), across it (N: its shear), and the most torque (N·m).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Holds {
    pub along: f32,
    pub across: f32,
    pub torque: f32,
}

/// A joint's frame on one of its parts: where it holds and how it is
/// turned, in that part's object frame (the still matter's: the world).
/// Its x is a ball's bone (its swing away from it, its twist about it), its
/// z a hinge's axis. A joint's first part is the body `Physics::join` is
/// given first, its second the owner given second (the still matter, or a
/// body); `frames[0]` is on the first, `frames[1]` on the second. **A
/// joint's turn is its second frame against its first**
/// (`Physics::turn_of`): a hinge's angle, its range and its muscle's
/// target are all in that sense. A body hinged to the still matter as the
/// first part, turned by θ about the axis in the world, reads −θ: a
/// flipper that swings up by θ has its range from −θ to 0, and is aimed
/// up by a target of −θ (`Physics::aim` composes these).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    pub at: Vec3,
    pub turn: Quat,
}

/// What a joint is, and its limits (rad).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Joining {
    Fixed(Holds),
    /// Swung within `swing` of the first frame's x, twisted within `twist`.
    Ball {
        swing: f32,
        twist: (f32, f32),
    },
    /// Turned about z within `range` (rad, the second frame against the
    /// first; measured about the range's middle, so it never wraps to the
    /// other end; it reaches ±π from the middle, so (−π, π) still has an
    /// end there). A range wider than a whole turn, (−1e4, 1e4) say, has
    /// no end to meet: the hinge is an axle, turning without end.
    Hinge {
        range: (f32, f32),
    },
    /// Turned about the first frame's z (fixed in the first part) and the
    /// second's (in the second), within `first` and `second`, the two
    /// axes held `between` apart about the frames' x (as they stand at
    /// rest, both frames' x along the axes' common perpendicular).
    Universal {
        between: f32,
        first: (f32, f32),
        second: (f32, f32),
    },
    /// Its two points held together no harder than `most` (N), turning
    /// freely: pulled harder, they slip apart (a hand's grip on what it
    /// drags; whose it is to let go once slipped off).
    Held {
        most: f32,
    },
    /// The first part driven onto its target, the second frame (Box2D v3's
    /// motor joint), by its muscle: its point no harder than `push` (N)
    /// across the target's z and `bear` (N) along it, its turn no harder
    /// than the muscle's `most` tilting z and `most_second` about it.
    /// Moved each step by `Physics::reframe`.
    Drive {
        push: f32,
        bear: f32,
    },
}

/// A universal joint's turn (the second frame against the first) as its
/// two angles, about the first axis and about the second (rad): its
/// Z-X-Z Euler angles' first and last. A turn off the joint's (its middle
/// angle not its axes') is read as the nearest it reaches.
pub fn universal_angles(q: Quat) -> (f32, f32) {
    let m = Mat3::from_quat(q);
    (m.z_axis.x.atan2(-m.z_axis.y), m.x_axis.z.atan2(m.y_axis.z))
}

/// A universal joint's turn, its axes `between` apart, turned `first`
/// about the first and `second` about the second (rad).
pub fn universal_turn(between: f32, (first, second): (f32, f32)) -> Quat {
    Quat::from_rotation_z(first) * Quat::from_rotation_x(between) * Quat::from_rotation_z(second)
}

/// A muscle: a spring of `hertz` and damping `ratio` (1: critical) on
/// the effective inertia of what it turns, pushing with at most `most`
/// (N·m; a universal's about its first axis, and `most_second` about its
/// second: each axis its own muscles; a drive's tilting its target's z,
/// and `most_second` about it), turning the second frame toward the first
/// turned `target` (a drive's: its first part's frame toward its target
/// turned `target`), the second turning against the first at `speed`
/// (rad/s, the first frame's axes; a drive's, its target's). A hinge's
/// target is its turn about z. **With no target it is a motor**: it
/// turns the second against the first at `speed` (a body hinged to the
/// still matter as the first part turns at −`speed`), with no spring and
/// no error, its impulse clamped at its most each substep: an engine's
/// torque on a wheel at a speed, or a brake (speed nought, most the
/// brake's). A drive's point is pulled by a spring of the same hertz
/// and ratio, target or none: its point has no motor yet (a body walked
/// at a speed still needs a target moved on ahead each step). `bias` is a torque fed forward (N·m, the
/// first frame's axes) on the second part, its opposite on the first,
/// summed with the spring's before the most clamps them: what holds up
/// the load beyond the joint, so that the spring holds its target without
/// sagging. (A hinge takes its share about its axis, a universal its
/// shares about its two.) With no hertz the muscle is its bias alone.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Muscle {
    pub hertz: f32,
    pub ratio: f32,
    pub most: f32,
    pub most_second: f32,
    pub target: Option<Quat>,
    pub speed: Vec3,
    pub bias: Vec3,
}

/// A joint between body `a` and `b` (or the still matter): its frames on
/// each, what it is, its muscle, its damping (N·m·s/rad), whether its two
/// bodies meet (Box2D's `collideConnected`), and how fast its target moves
/// against `b` (a drive's: m/s, the world's).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Joint {
    pub a: BodyId,
    pub b: Owner,
    pub frames: [Frame; 2],
    pub joining: Joining,
    pub muscle: Option<Muscle>,
    pub damping: f32,
    pub collide: bool,
    pub going: Vec3,
    pub alive: bool,
}

/// A joint's impulses (N·s, N·m·s): its point's, its fixed turn's, its
/// hinge's two across its axis (a universal's one, holding its axes
/// apart), its limits' (a ball's swing and its twist's two ends; a
/// hinge's two ends; a universal's two each), its muscle's and its
/// damping's.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Impulses {
    pub linear: Vec3,
    pub angular: Vec3,
    pub align: Vec2,
    pub limits: [f32; 4],
    pub motor: Vec3,
    pub damper: Vec3,
}

impl Impulses {
    /// Its vectors turned by `q`.
    fn turned(self, q: Quat) -> Self {
        Self {
            linear: q * self.linear,
            angular: q * self.angular,
            motor: q * self.motor,
            damper: q * self.damper,
            ..self
        }
    }
}

/// What the last step's joint did: its impulses kept for warm starting
/// (its first part's frame), the force and torque it pressed its second
/// part with (N, N·m: the step's mean, the world's), and how long it has
/// been held at its most, every substep of every step since (s).
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Held {
    pub impulses: Impulses,
    pub force: Vec3,
    pub torque: Vec3,
    pub at_most: f32,
}

/// A joint as the solver holds it for a step: its states' places, its arms
/// (the world's axes, at the step's start), how far its two points were
/// apart then, its frames' turns on each part, its impulses, and how many
/// substeps it was pushed past what it holds.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub id: JointId,
    pub a: usize,
    pub b: usize,
    pub ra: Vec3,
    pub rb: Vec3,
    pub apart: Vec3,
    pub fa: Quat,
    pub fb: Quat,
    pub joining: Joining,
    pub muscle: Option<Muscle>,
    pub damping: f32,
    /// A drive's target's speed against its first part (the world's), and
    /// how far it has gone since the step began.
    pub going: Vec3,
    pub gone: Vec3,
    pub soft: Soft,
    pub i: Impulses,
    /// What of its equality rows' impulses (`lambda`'s order) answers the
    /// contacts on its tree (`tree::Response::apply`): the contacts'
    /// impulses carried through it, not its own. A contact on a tree is
    /// warm started through the tree (`Constraint::warm_start`), which
    /// carries its share into the joints again; so a joint warm starts its
    /// own impulses alone (else the contact's share would be given twice),
    /// and its softness lets go of its own alone (the contact's share is
    /// the contact's, let go with the contact's softness: let go by the
    /// joint's instead, what the two pushed against each other came out as
    /// motion, a plank hinged by its end into a wall spun at 122 rad/s).
    pub borne: [f32; 6],
    /// Its impulses summed over the step's substeps: on its point, and its
    /// turn.
    pub sum: (Vec3, Vec3),
    /// Pushed past what it holds (at its most: a fixed joint's holds, a
    /// held one's most, a drive's push or bear, a muscle's most) in this
    /// substep's biased pass, and in how many of the step's: through all of
    /// them, the step's mean force is what it holds, and a fixed joint
    /// gives way (one substep's jolt is not the step's force:
    /// `docs/engine.md` §5, the fork's PR #12).
    pub over: bool,
    pub at_most: u32,
    /// Where it was last read to be (`Now`), and its parts' turns since the
    /// step began then: read again only once they have turned (a substep's
    /// warm start, its pass and its tally share one).
    pub now: Option<(Quat, Quat, Now)>,
    /// What its passes in a substep share (`Shared`), and its parts' turns
    /// it was read at.
    pub shared: Option<(Quat, Quat, Shared)>,
    /// What this substep's biased pass leaves it to carry (`Row::carry`).
    pub carry: Carry,
    /// Its equality rows (its point, a hinge's axes, a universal's angle
    /// between its axes, a fixed joint's turn) solved with its tree's
    /// (`tree::Forest`), not here; and what its last pass found: its point
    /// held, slipped, its fixed turn held.
    pub tree: bool,
    /// It gave in this step (a fixed joint pushed past what it holds): out
    /// of its tree for the rest of the step, for a tree takes its rows as
    /// rigid.
    pub gave: bool,
    pub held: bool,
    pub slips: bool,
    pub turn: bool,
}

/// A joint's equality rows for its tree's solve (`tree::Forest`): each
/// row's Jacobian on its first part and on its second (linear, angular:
/// the speed it measures is theirs dotted with the parts' velocities), and
/// how far off it is (m or rad).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Equality {
    pub n: usize,
    pub rows: [Jacobian; 6],
    pub off: [f32; 6],
}

/// One equality row's Jacobian: on the first part and on the second.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Jacobian {
    pub a: [Vec3; 2],
    pub b: [Vec3; 2],
}

/// What a joint carries in this substep's pseudo-velocity pass
/// (`Row::carry`): whether its point does (it holds, and has not
/// slipped), whether a fixed joint's turn does (it held), and its
/// limits' carries so far.
///
/// Its point's effective mass and its turns' coupling to the point are
/// kept from the biased pass: within a substep its parts' turns, and so
/// their inertia, stand still.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Carry {
    point: bool,
    turn: bool,
    limits: [f32; 4],
    mass: Option<Mat3>,
    coupling: Coupling,
}

/// What a joint's passes share while its parts' turns stand still (within
/// a substep's pass, and from one substep's relax to the next's biased
/// pass): its point's effective mass, its turns' coupling with the point
/// holding, and its damper's effective mass.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shared {
    mass: Option<Mat3>,
    held: Coupling,
    damp: Option<Mat3>,
}

/// A joint's stiffness against a contact's, and its damping ratio. No
/// stiffer than a contact: Box2D's twice the contact's hertz left an
/// ankle's point, between a light foot and the ground under a body's
/// weight, coming apart after the contacts' one relax pass, and the warm
/// start did work over it (a slumping body's legs kicked up, 57.6 J from
/// nowhere: seed 3022). Damped 20 times critically, not Box2D v3's twice:
/// the joint rests stretched by its load over its stiffness whatever its
/// damping, but its bias rate falls from 406/s to 54/s, and the energy a
/// spring back can give with it (a limp body's feet pushed out of the
/// ground, its ankles opened and sprung back: up to 9.8 J a step at twice
/// critical, under 1 J at twenty times with the relax passes four).
const JOINT_RATE: f32 = 1.0;
const JOINT_DAMPING: f32 = 20.0;

/// Below this length the bisector of a ball's two bones leaves its twist
/// undefined (past some 174° of swing), and the twist is not limited: the
/// fork's (its PR #6).
const TWIST_UNDEFINED: f32 = 0.1;

fn skew(r: Vec3) -> Mat3 {
    Mat3::from_cols(
        Vec3::new(0.0, r.z, -r.y),
        Vec3::new(-r.z, 0.0, r.x),
        Vec3::new(r.y, -r.x, 0.0),
    )
}

fn inverse(k: Mat3) -> Option<Mat3> {
    let k = crate::solver::free_axes(k);
    let det = k.determinant();
    (det.is_finite() && det.abs() > 1e-12).then(|| k.inverse())
}

/// A turn as its axis times its angle, the shorter way round.
fn rotation_vector(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let (axis, angle) = q.to_axis_angle();
    if angle.is_finite() {
        axis * angle
    } else {
        Vec3::ZERO
    }
}

/// `angle` read within a half turn of `middle`.
fn about(angle: f32, middle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    middle + (angle - middle + PI).rem_euclid(TAU) - PI
}

/// A pass's soft terms: its bias rate, mass scale and impulse scale (the
/// relax pass's: nought, one, nought).
type Scales = (f32, f32, f32);

/// One side of a limit: its impulse's change, `c` how far short of its end
/// (negative past it), `speed` how fast that closes (the rate of `c`), `k`
/// the inverse of its effective mass, `scales` the pass's. Short of its
/// end, only the speed that would carry it past within the substep is
/// taken; past it, the speed going further, and with the bias how far past
/// sprung back.
fn limit_side(
    impulse: &mut f32,
    (c, speed, k): (f32, f32, f32),
    (bias_rate, mass_scale, impulse_scale): Scales,
    h: f32,
) -> f32 {
    let (rate, (mass_scale, impulse_scale)) = if c > 0.0 {
        (c / h, (1.0, 0.0))
    } else {
        (bias_rate * c, (mass_scale, impulse_scale))
    };
    let change = -(mass_scale * (speed + rate) / k) - impulse_scale * *impulse;
    let new = (*impulse + change).max(0.0);
    let change = new - *impulse;
    *impulse = new;
    change
}

/// A turn about an axis (or a twist's gradient) and its angle (rad).
type Turned = Option<(Vec3, f32)>;

/// Where a joint is now: its two frames' turns (the world's), and as its
/// kind reads them: a ball's swing (its axis and angle) and twist (its
/// gradient and angle), a hinge's axis and angle, or a universal's two
/// angles (each its gradient: how fast it turns as the second part turns
/// against the first) and its row holding its axes apart (its axis and
/// how far off it is) (nought for another kind). Within a substep's pass its parts' turns stand still (only
/// their speeds change), so it is read once a pass.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Now {
    fa: Quat,
    fb: Quat,
    swing: Turned,
    twist: Turned,
    hinge: (Vec3, f32),
    axes: [Turned; 2],
    apart: (Vec3, f32),
}

impl Now {
    fn of(row: &Row, sa: &State, sb: &State) -> Self {
        let (fa, fb) = (sa.dq * sa.rot0 * row.fa, sb.dq * sb.rot0 * row.fb);
        let mut now = Self {
            fa,
            fb,
            swing: None,
            twist: None,
            hinge: (Vec3::ZERO, 0.0),
            axes: [None; 2],
            apart: (Vec3::ZERO, 0.0),
        };
        match row.joining {
            Joining::Ball { .. } => (now.swing, now.twist) = Self::ball(fa, fb),
            Joining::Hinge { .. } => {
                let q = fa.inverse() * fb;
                now.hinge = (fa * Vec3::Z, 2.0 * q.z.atan2(q.w));
            }
            Joining::Universal { between, .. } => {
                (now.axes, now.apart) = Self::universal(fa, fb, between);
            }
            _ => {}
        }
        now
    }

    /// How far the second frame is turned off the first (a fixed joint's
    /// error: twice its turn's vector part, the shorter way round).
    fn off(&self) -> Vec3 {
        let err = self.fb * self.fa.inverse();
        let err = if err.w < 0.0 { -err } else { err };
        2.0 * Vec3::new(err.x, err.y, err.z)
    }

    /// A universal's two angles and its row holding its axes `between`
    /// apart, its frames turned `fa` and `fb`. Its turn against the first
    /// part is the two axes' speeds and the speed about their common
    /// perpendicular, so each angle's gradient is its axis's dual: across
    /// the other axis and the perpendicular.
    fn universal(fa: Quat, fb: Quat, between: f32) -> ([Turned; 2], (Vec3, f32)) {
        let (a1, a2) = (fa * Vec3::Z, fb * Vec3::Z);
        let apart = (a2.cross(a1), a1.dot(a2) - between.cos());
        let across = a1.cross(a2);
        let sin = across.length();
        if sin <= f32::EPSILON {
            return ([None; 2], apart);
        }
        let n = across / sin;
        let (first, second) = universal_angles(fa.inverse() * fb);
        (
            [
                Some((a2.cross(n) / sin, first)),
                Some((n.cross(a1) / sin, second)),
            ],
            apart,
        )
    }

    /// A ball's swing and twist, its frames turned `fa` and `fb`.
    fn ball(fa: Quat, fb: Quat) -> (Turned, Turned) {
        let cones = [fa * Vec3::X, fb * Vec3::X];
        let across = cones[0].cross(cones[1]);
        let length = across.length();
        let swing = (length > f32::EPSILON)
            .then(|| (across / length, length.atan2(cones[0].dot(cones[1]))));
        // The twist: the turn about the second bone left once the shortest
        // swing has carried the first onto it; its gradient how fast it
        // turns as the second part turns against the first (the old
        // engine's fork's, its PR #6).
        let twist = ((cones[0] + cones[1]).length() > TWIST_UNDEFINED).then(|| {
            let mut q = fb * fa.inverse();
            if q.w < 0.0 {
                q = -q;
            }
            let (v, c) = (Vec3::new(q.x, q.y, q.z), cones[0]);
            let (sin, cos) = (v.dot(c), q.w);
            let gradient = (cos * (cos * c + v.cross(c)) + sin * v) / (sin * sin + cos * cos);
            (gradient, 2.0 * sin.atan2(cos))
        });
        (swing, twist)
    }
}

/// Turns `sa` and `sb` by an angular impulse `p` (`sb` by it, `sa` by its
/// opposite).
fn turn(sa: &mut State, sb: &mut State, p: Vec3) {
    sa.w -= sa.inv_i * p;
    sb.w += sb.inv_i * p;
}

/// A muscle's spring over a substep `h`: its bias rate, mass scale and
/// impulse scale (Box2D v3's `b2MakeSoft`). None, for no hertz.
fn spring(m: &Muscle, h: f32) -> Option<(f32, f32, f32)> {
    (m.hertz > 0.0 && m.hertz.is_finite()).then(|| Soft::new(m.hertz, m.ratio.max(0.0), h).terms())
}

/// `x` within `most` either way, and whether it was past it (a most of
/// nought is no strength to be at).
fn capped(x: f32, most: f32) -> (f32, bool) {
    let most = most.max(0.0);
    (x.clamp(-most, most), most > 0.0 && x.abs() > most)
}

/// `v` no longer than `most`, and whether it was (as `capped`).
fn capped_length(v: Vec3, most: f32) -> (Vec3, bool) {
    let most = most.max(0.0);
    (v.clamp_length_max(most), most > 0.0 && v.length() > most)
}

/// How a joint's turns are taken while its point holds: each turned about
/// the point, not about its parts' middles. An angular impulse moves the
/// joint's point apart unless the point answers it; solved one after the
/// other, the point gave back as spin what a limit took (a rod pressed
/// past its limit and moved back kept turning about its end at the speed
/// the bias gave it). So the point's answer goes with each turn (the
/// point's rows eliminated: their Schur complement), and the turn's
/// effective mass is the parts' about the point.
#[derive(Debug, Clone, Copy, Default)]
struct Coupling {
    /// The inverse of the turns' effective mass, the point's taken out.
    k: Mat3,
    /// The point's velocity per unit of angular impulse, and its mass.
    across: Mat3,
    point_mass: Mat3,
    ra: Vec3,
    rb: Vec3,
    /// The turns' effective mass (`k`'s inverse), if any.
    turn_mass: Option<Mat3>,
}

impl Coupling {
    /// `held`: whether the point holds (answers the turns); `mass` the
    /// point's effective mass.
    fn new(row: &Row, (sa, sb): (&State, &State), (held, mass): (bool, Option<Mat3>)) -> Self {
        let k = sa.inv_i + sb.inv_i;
        let (ra, rb) = row.arms(sa, sb);
        let none = Self {
            k,
            across: Mat3::ZERO,
            point_mass: Mat3::ZERO,
            ra,
            rb,
            turn_mass: inverse(k),
        };
        if !held {
            return none;
        }
        let across = -(skew(rb) * sb.inv_i + skew(ra) * sa.inv_i);
        let Some(point_mass) = mass else { return none };
        let k = k - across.transpose() * point_mass * across;
        Self {
            k,
            across,
            point_mass,
            ra,
            rb,
            turn_mass: inverse(k),
        }
    }

    /// The point's answer to an angular impulse `p`.
    fn answer(&self, p: Vec3) -> Vec3 {
        -(self.point_mass * (self.across * p))
    }

    /// Moves the two's turns by a pseudo angular impulse `p`, the point's
    /// answer moving their places: carried in place, never set turning
    /// (`State::pw`).
    fn shift(&self, sa: &mut State, sb: &mut State, p: Vec3) {
        sa.pw -= sa.inv_i * p;
        sb.pw += sb.inv_i * p;
        let answer = self.answer(p);
        sa.push_apart(-answer, self.ra);
        sb.push_apart(answer, self.rb);
    }
}

/// The inverse of a point's effective mass, its arms `ra` and `rb`.
fn point_k(sa: &State, sb: &State, (ra, rb): (Vec3, Vec3)) -> Mat3 {
    Mat3::from_diagonal(sa.inv_mass + sb.inv_mass)
        - skew(ra) * sa.inv_i * skew(ra)
        - skew(rb) * sb.inv_i * skew(rb)
}

/// The effective mass of a hinge's two rows across its axis, `u1` and
/// `u2`, its turns' inverse effective mass `k`.
fn across_mass(k: Mat3, u1: Vec3, u2: Vec3) -> Option<Mat2> {
    let kk = Mat2::from_cols(
        Vec2::new(u1.dot(k * u1), u2.dot(k * u1)),
        Vec2::new(u1.dot(k * u2), u2.dot(k * u2)),
    );
    let det = kk.determinant();
    (det.is_finite() && det.abs() > 1e-12).then(|| kk.inverse())
}

impl Row {
    pub fn prepare(&mut self, contact_rate: f32, h: f32) {
        self.gave = false;
        self.soft = Soft::new(JOINT_RATE * contact_rate / h, JOINT_DAMPING, h);
        self.sum = (Vec3::ZERO, Vec3::ZERO);
        self.gone = Vec3::ZERO;
        self.at_most = 0;
    }

    fn states(&self, states: &[State]) -> Option<(State, State)> {
        Some((*states.get(self.a)?, *states.get(self.b)?))
    }

    fn store(&self, states: &mut [State], sa: State, sb: State) {
        crate::solver::store(states, (self.a, self.b), (sa, sb));
    }

    /// Its arms as the two are turned now.
    fn arms(&self, sa: &State, sb: &State) -> (Vec3, Vec3) {
        (sa.dq * self.ra, sb.dq * self.rb)
    }

    /// The axes its limits push about now, each with its sign (toward the
    /// limit's far end).
    fn limit_axes(&self, now: &Now) -> [(Vec3, f32); 4] {
        let none = (Vec3::ZERO, 0.0);
        match self.joining {
            Joining::Ball { .. } => [
                now.swing.map_or(none, |(axis, _)| (axis, -1.0)),
                now.twist.map_or(none, |(g, _)| (g, 1.0)),
                now.twist.map_or(none, |(g, _)| (g, -1.0)),
                none,
            ],
            Joining::Hinge { .. } => [(now.hinge.0, 1.0), (now.hinge.0, -1.0), none, none],
            Joining::Universal { .. } => {
                let [first, second] = now.axes.map(|a| a.map_or(Vec3::ZERO, |(g, _)| g));
                [(first, 1.0), (first, -1.0), (second, 1.0), (second, -1.0)]
            }
            _ => [none; 4],
        }
    }

    /// The hinge's two rows across its axis: each its axis, and how far
    /// off it is.
    fn across(now: &Now) -> [(Vec3, f32); 2] {
        let z = now.hinge.0;
        [Vec3::X, Vec3::Y].map(|e| {
            let b = now.fb * e;
            (b.cross(z), z.dot(b))
        })
    }

    /// Its angular impulse now: its fixed turn's, its hinge's across its
    /// axis, its limits', its muscle's and its damping's.
    fn angular(&self, now: &Now) -> Vec3 {
        let mut p = self.i.angular + self.i.motor + self.i.damper;
        match self.joining {
            Joining::Hinge { .. } => {
                let [(u1, _), (u2, _)] = Self::across(now);
                p += u1 * self.i.align.x + u2 * self.i.align.y;
            }
            Joining::Universal { .. } => p += now.apart.0 * self.i.align.x,
            _ => {}
        }
        for ((axis, sign), impulse) in self.limit_axes(now).into_iter().zip(self.i.limits) {
            p += axis * (sign * impulse);
        }
        p
    }

    /// Where it is now (`Now`), its parts as `sa` and `sb` are turned.
    fn now(&mut self, sa: &State, sb: &State) -> Now {
        match self.now {
            Some((a, b, now)) if a == sa.dq && b == sb.dq => now,
            _ => {
                let now = Now::of(self, sa, sb);
                self.now = Some((sa.dq, sb.dq, now));
                now
            }
        }
    }

    pub fn warm_start(&mut self, states: &mut [State]) {
        self.i = self.own();
        self.borne = [0.0; 6];
        let Some((mut sa, mut sb)) = self.states(states) else {
            return;
        };
        let (ra, rb) = self.arms(&sa, &sb);
        sa.push(-self.i.linear, ra);
        sb.push(self.i.linear, rb);
        let now = self.now(&sa, &sb);
        turn(&mut sa, &mut sb, self.angular(&now));
        self.store(states, sa, sb);
    }

    /// Solved once: with `bias`, softly, what has come apart sprung back;
    /// without, rigid, only its speeds stopped (relax); with `springs`, its
    /// muscle, its damping and a drive's reach too (once a pass: a soft row
    /// solved again is a stiffer one). A fixed joint's impulses kept within
    /// what it holds (the substep's share of it); each biased pass that
    /// would pass it, or that finds it at its most, counted.
    pub fn solve(&mut self, states: &mut [State], h: f32, (bias, springs): (bool, bool)) {
        let Some((mut sa, mut sb)) = self.states(states) else {
            return;
        };
        self.over = false;
        // Soft in the biased pass, rigid in the relax (`Soft`).
        let scales = if bias {
            self.soft.terms()
        } else {
            (0.0, 1.0, 0.0)
        };
        // The point first: each turn after it is taken about the point, its
        // answer keeping the point's speed as the point left it; but a
        // point that does not hold (a drive's, or a fixed joint's pushed
        // past what it holds: its impulse at its most) answers nothing, and
        // the turns are taken about the parts' middles.
        // (The point's effective mass: the parts' speeds change within the
        // pass, not their turns, nor so their inertia.)
        let shared = self.shared(&sa, &sb, h);
        let mass = shared.mass;
        let (held, slips) = match self.joining {
            Joining::Drive { push, bear } => {
                if springs {
                    self.reach(&mut sa, &mut sb, mass, (push, bear), h);
                }
                (false, false)
            }
            _ if self.tree => (true, false),
            _ => self.point(&mut sa, &mut sb, (scales, mass), h),
        };
        let (c, damp) = if held {
            (shared.held, shared.damp)
        } else {
            let c = Coupling::new(self, (&sa, &sb), (false, mass));
            (c, self.damp_mass(&c, h))
        };
        let now = self.now(&sa, &sb);
        if springs {
            self.damp(&mut sa, &mut sb, (&c, damp), h);
            self.drive(&mut sa, &mut sb, (&c, &now), h);
        }
        self.limit(&mut sa, &mut sb, (&c, &now), (scales, h));
        let mut turn = true;
        match self.joining {
            _ if self.tree => {}
            Joining::Fixed(holds) => {
                turn = self.lock(&mut sa, &mut sb, (&c, &now, scales), (holds, h));
            }
            Joining::Hinge { .. } => self.align(&mut sa, &mut sb, (&c, &now), scales),
            Joining::Universal { .. } => self.apart(&mut sa, &mut sb, (&c, &now), scales),
            _ => {}
        }
        (self.held, self.slips, self.turn) = (held, slips, turn);
        if bias {
            self.carry = Carry {
                point: false,
                turn: false,
                limits: [0.0; 4],
                mass,
                coupling: c,
            };
        }
        self.store(states, sa, sb);
    }

    /// The pass ended (its tree's rows solved too): with `bias`, what the
    /// pseudo-velocity's sweep carries, and whether it was at its most.
    pub fn settle(&mut self, bias: bool) {
        if bias {
            (self.carry.point, self.carry.turn) = (self.held && !self.slips, self.turn);
            if self.over {
                self.at_most += 1;
            }
        }
    }

    /// Whether it joins a tree: it holds its points together, and does not
    /// slip (all but a drive and a held joint, and a fixed joint once it
    /// has given this step).
    pub fn treeable(&self) -> bool {
        !self.gave && !matches!(self.joining, Joining::Drive { .. } | Joining::Held { .. })
    }

    /// Its equality rows as its parts stand in `states` (`Equality`).
    pub fn equality(&mut self, states: &[State]) -> Option<Equality> {
        let (sa, sb) = self.states(states)?;
        let (ra, rb) = self.arms(&sa, &sb);
        let mut e = Equality::default();
        let apart = self.apart + (sb.dp - sa.dp) + (rb - self.rb) - (ra - self.ra);
        for (k, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
            *e.rows.get_mut(k)? = Jacobian {
                a: [-axis, -ra.cross(axis)],
                b: [axis, rb.cross(axis)],
            };
            *e.off.get_mut(k)? = apart.dot(axis);
        }
        let now = self.now(&sa, &sb);
        let mut turns: Vec<(Vec3, f32)> = Vec::new();
        match self.joining {
            Joining::Hinge { .. } => turns.extend(Self::across(&now)),
            Joining::Universal { .. } => turns.push(now.apart),
            Joining::Fixed(_) => {
                let off = now.off();
                turns.extend([Vec3::X, Vec3::Y, Vec3::Z].map(|u| (u, off.dot(u))));
            }
            Joining::Ball { .. } | Joining::Held { .. } | Joining::Drive { .. } => {}
        }
        e.n = 3 + turns.len();
        for (k, (u, off)) in turns.into_iter().enumerate() {
            *e.rows.get_mut(3 + k)? = Jacobian {
                a: [Vec3::ZERO, -u],
                b: [Vec3::ZERO, u],
            };
            *e.off.get_mut(3 + k)? = off;
        }
        Some(e)
    }

    /// Its equality rows' impulses, in `equality`'s order.
    pub fn lambda(&self) -> [f32; 6] {
        let (l, a, g) = (self.i.linear, self.i.align, self.i.angular);
        match self.joining {
            Joining::Hinge { .. } => [l.x, l.y, l.z, a.x, a.y, 0.0],
            Joining::Universal { .. } => [l.x, l.y, l.z, a.x, 0.0, 0.0],
            Joining::Fixed(_) => [l.x, l.y, l.z, g.x, g.y, g.z],
            Joining::Ball { .. } | Joining::Held { .. } | Joining::Drive { .. } => {
                [l.x, l.y, l.z, 0.0, 0.0, 0.0]
            }
        }
    }

    /// Its impulses, its equality rows' `l` (`lambda`'s order).
    fn with_lambda(&self, [x, y, z, p, q, r]: [f32; 6]) -> Impulses {
        let mut i = self.i;
        i.linear = Vec3::new(x, y, z);
        match self.joining {
            Joining::Hinge { .. } => i.align = Vec2::new(p, q),
            Joining::Universal { .. } => i.align.x = p,
            Joining::Fixed(_) => i.angular = Vec3::new(p, q, r),
            Joining::Ball { .. } | Joining::Held { .. } | Joining::Drive { .. } => {}
        }
        i
    }

    /// Its impulses less what it bears for the contacts on its tree
    /// (`borne`): its own.
    pub fn own(&self) -> Impulses {
        let mut l = self.lambda();
        for (l, b) in l.iter_mut().zip(self.borne) {
            *l -= b;
        }
        self.with_lambda(l)
    }

    /// `change` (`lambda`'s order) times `by` added to its impulses, as
    /// what it bears for a contact on its tree (`borne`).
    pub fn add_lambda(&mut self, change: &[f32; 6], by: f32) {
        let mut l = self.lambda();
        for ((l, b), c) in l.iter_mut().zip(&mut self.borne).zip(change) {
            *b += c * by;
            *l += c * by;
        }
        self.set_lambda(l);
    }

    pub fn set_lambda(&mut self, l: [f32; 6]) {
        self.i = self.with_lambda(l);
    }

    /// `l` (`lambda`'s order) kept within what it holds over the substep
    /// `h`: a held joint's point within its most (past it, it slips), a
    /// fixed joint's point within what it holds along and across its axis
    /// and its turn within its most torque (past either, it gives).
    pub fn capped(&mut self, l: [f32; 6], states: &[State], h: f32) -> [f32; 6] {
        let [x, y, z, p, q, r] = l;
        let mut point = Vec3::new(x, y, z);
        match self.joining {
            Joining::Held { most } => {
                let (capped, slips) = capped_length(point, most * h);
                point = capped;
                self.slips |= slips;
                self.over |= slips;
            }
            Joining::Fixed(holds) => {
                let Some((sa, _)) = self.states(states) else {
                    return l;
                };
                if let Some(most) = self.past_holds(&sa, point, (holds, h)) {
                    self.over = true;
                    self.held = false;
                    self.gave = true;
                    point = most;
                }
                let turn = Vec3::new(p, q, r);
                let most = holds.torque.max(0.0) * h;
                if turn.length() > most {
                    self.over = true;
                    self.turn = false;
                    self.gave = true;
                    let t = turn.clamp_length_max(most);
                    return [point.x, point.y, point.z, t.x, t.y, t.z];
                }
            }
            _ => {}
        }
        [point.x, point.y, point.z, p, q, r]
    }

    /// A fixed joint's point's impulse `point` over the substep `h`, if it
    /// is past what the joint `holds` along its axis or across it: the
    /// most it holds of it.
    fn past_holds(&self, sa: &State, point: Vec3, (holds, h): (Holds, f32)) -> Option<Vec3> {
        if !(h > 0.0 && h.is_finite()) {
            return None;
        }
        let axis = sa.dq * sa.rot0 * self.fa * Vec3::X;
        let along = point.dot(axis);
        let across = point - axis * along;
        let (most_along, most_across) = (holds.along.max(0.0) * h, holds.across.max(0.0) * h);
        (along.abs() > most_along || across.length() > most_across).then(|| {
            axis * along.clamp(-most_along, most_along) + across.clamp_length_max(most_across)
        })
    }

    /// Its two parts' pseudo-velocities (`State::pv`, `State::pw`) carried
    /// together, rigidly, one sweep: its point, its limits pressed past
    /// their ends (one-sided, never pulling), a hinge's axes, a universal's
    /// angle between its axes, a fixed joint's turn; each turn about the
    /// point where the point holds (`Coupling`). No bias: it closes no gap
    /// of its own (the biased pass springs those back), it only keeps the
    /// contacts' push out from opening one. The most a row changed how far
    /// it moves its parts this substep (m: a turn's at its arms).
    pub fn carry(&mut self, states: &mut [State], h: f32) -> f32 {
        let Some((mut sa, mut sb)) = self.states(states) else {
            return 0.0;
        };
        let Carry {
            mass, coupling: c, ..
        } = self.carry;
        let (ra, rb) = (c.ra, c.rb);
        let mut most = 0.0f32;
        if let (true, Some(mass), false) = (self.carry.point, mass, self.tree) {
            let pcdot = sb.pseudo_at(rb) - sa.pseudo_at(ra);
            let carry = -(mass * pcdot);
            sa.push_apart(-carry, ra);
            sb.push_apart(carry, rb);
            most = (sb.pseudo_at(rb) - sa.pseudo_at(ra) - pcdot).length() * h;
        }
        let now = self.now(&sa, &sb);
        let arm = ra.length().max(rb.length());
        let mut shift = |sa: &mut State, sb: &mut State, p: Vec3| {
            let was = sb.pw - sa.pw;
            c.shift(sa, sb, p);
            most = most.max((sb.pw - sa.pw - was).length() * h * arm);
        };
        let k = c.k;
        let axes = self.limit_axes(&now);
        for ((short, (axis, sign)), carried) in self
            .shorts(&now)
            .into_iter()
            .zip(axes)
            .zip(self.carry.limits.iter_mut())
        {
            let kk = axis.dot(k * axis);
            let Some(_) = short.filter(|s| *s < 0.0 && kk > f32::EPSILON) else {
                continue;
            };
            let moving = sign * axis.dot(sb.pw - sa.pw);
            let total = (*carried - moving / kk).max(0.0);
            shift(&mut sa, &mut sb, axis * (sign * (total - *carried)));
            *carried = total;
        }
        match self.joining {
            _ if self.tree => {}
            Joining::Fixed(_) if self.carry.turn => {
                if let Some(mass) = c.turn_mass {
                    let back = -(mass * (sb.pw - sa.pw));
                    shift(&mut sa, &mut sb, back);
                }
            }
            Joining::Hinge { .. } => {
                let [(u1, _), (u2, _)] = Self::across(&now);
                if let Some(mass) = across_mass(k, u1, u2) {
                    let along = Vec2::new(u1.dot(sb.pw - sa.pw), u2.dot(sb.pw - sa.pw));
                    let back = -(mass * along);
                    shift(&mut sa, &mut sb, u1 * back.x + u2 * back.y);
                }
            }
            Joining::Universal { .. } => {
                let (u, _) = now.apart;
                let kk = u.dot(k * u);
                if kk.is_finite() && kk > 1e-12 {
                    let back = -u.dot(sb.pw - sa.pw) / kk;
                    shift(&mut sa, &mut sb, u * back);
                }
            }
            _ => {}
        }
        self.store(states, sa, sb);
        most
    }

    /// Turns its parts by an angular impulse `p`, its point answering it.
    fn turn(&mut self, sa: &mut State, sb: &mut State, p: Vec3, c: &Coupling) {
        turn(sa, sb, p);
        let answer = c.answer(p);
        self.i.linear += answer;
        sa.push(-answer, c.ra);
        sb.push(answer, c.rb);
    }

    /// What its passes share now (`Shared`), its parts as `sa` and `sb`
    /// are turned: read again only once they have turned.
    fn shared(&mut self, sa: &State, sb: &State, h: f32) -> Shared {
        match self.shared {
            Some((a, b, shared)) if a == sa.dq && b == sb.dq => shared,
            _ => {
                let mass = inverse(point_k(sa, sb, self.arms(sa, sb)));
                let held = Coupling::new(self, (sa, sb), (true, mass));
                let shared = Shared {
                    mass,
                    held,
                    damp: self.damp_mass(&held, h),
                };
                self.shared = Some((sa.dq, sb.dq, shared));
                shared
            }
        }
    }

    /// Its damper's effective mass with its turns coupled as `c`.
    fn damp_mass(&self, c: &Coupling, h: f32) -> Option<Mat3> {
        if !(self.damping > 0.0 && self.damping.is_finite()) {
            return None;
        }
        inverse(c.k + Mat3::from_diagonal(Vec3::splat(1.0 / (h * self.damping))))
    }

    /// Its tissue's damping on the two parts' turning against each other.
    fn damp(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        (c, mass): (&Coupling, Option<Mat3>),
        h: f32,
    ) {
        if !(self.damping > 0.0 && self.damping.is_finite()) {
            return;
        }
        let gamma = 1.0 / (h * self.damping);
        let Some(mass) = mass else { return };
        let change = -(mass * (sb.w - sa.w + gamma * self.i.damper));
        self.i.damper += change;
        self.turn(sa, sb, change, c);
    }

    /// A drive's point: its target (the first part's frame, moving at
    /// `going`) and the second part's point pulled together by a spring of
    /// its muscle's, no harder than `push` across the target's z and `bear`
    /// along it. A spring is physical: solved in both passes, in the
    /// velocities. With no muscle, or no strength, it does nothing.
    fn reach(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        mass: Option<Mat3>,
        (push, bear): (f32, f32),
        h: f32,
    ) {
        let soft = self.muscle.as_ref().and_then(|m| spring(m, h));
        let (Some((bias_rate, mass_scale, impulse_scale)), Some(mass)) = (soft, mass) else {
            self.i.linear = Vec3::ZERO;
            return;
        };
        if push <= 0.0 && bear <= 0.0 {
            self.i.linear = Vec3::ZERO;
            return;
        }
        let (ra, rb) = self.arms(sa, sb);
        let c = self.apart + (sb.dp - sa.dp) + (rb - self.rb) - (ra - self.ra) - self.gone;
        let cdot = sb.velocity_at(rb) - sa.velocity_at(ra) - self.going;
        let total = self.i.linear
            - mass_scale * (mass * (cdot + bias_rate * c))
            - impulse_scale * self.i.linear;
        let z = sa.dq * sa.rot0 * self.fa * Vec3::Z;
        let along = total.dot(z);
        let (along, over_along) = capped(along, bear * h);
        let (across, over_across) = capped_length(total - z * total.dot(z), push * h);
        self.over |= over_along || over_across;
        let total = z * along + across;
        let impulse = total - self.i.linear;
        self.i.linear = total;
        sa.push(-impulse, ra);
        sb.push(impulse, rb);
    }

    /// Its muscle: turning the second frame toward the first turned its
    /// target, its bias fed forward, no harder than its most torque (a
    /// drive's, its tilt of the target's z no harder than its most, its
    /// turn about it than its most second).
    fn drive(&mut self, sa: &mut State, sb: &mut State, (c, now): (&Coupling, &Now), h: f32) {
        let k = c.k;
        let Some(m) = self.muscle else {
            self.i.motor = Vec3::ZERO;
            return;
        };
        // No hertz: no spring, only the bias. No target: a motor, a rigid
        // row at its speed.
        let (bias_rate, mass_scale, impulse_scale) = match m.target {
            Some(_) => spring(&m, h).unwrap_or((0.0, 0.0, 1.0)),
            None => (0.0, 1.0, 0.0),
        };
        let spin = sb.w - sa.w - now.fa * m.speed;
        let most = m.most * h;
        // The bias's impulse over the substep (the world's).
        let fed = now.fa * m.bias * h;
        // A row's total impulse: its impulse `held` before, its speed and
        // its error along it, the inverse of its effective mass, and the
        // bias's share of it `fed` (the spring's is the rest).
        let row = |held: f32, speed: f32, error: f32, kk: f32, fed: f32| {
            let spring = held - fed;
            fed + spring - mass_scale * (speed + bias_rate * error) / kk - impulse_scale * spring
        };
        let mut over = false;
        let new = match self.joining {
            Joining::Hinge { .. } => {
                let (axis, angle) = now.hinge;
                let target = m.target.map(|t| 2.0 * t.z.atan2(t.w));
                let error = target.map_or(0.0, |t| about(angle - t, 0.0));
                let kk = axis.dot(k * axis);
                if kk <= f32::EPSILON {
                    return;
                }
                let held = self.i.motor.dot(axis);
                let (total, at) = capped(row(held, spin.dot(axis), error, kk, fed.dot(axis)), most);
                over = at;
                axis * total
            }
            Joining::Universal { .. } => {
                // About each axis as a hinge's about its one, each no
                // harder than its muscles (its impulse along its angle's
                // gradient: its torque about its axis).
                let [Some((d1, first)), Some((d2, second))] = now.axes else {
                    return;
                };
                let (a1, a2) = (now.fa * Vec3::Z, now.fb * Vec3::Z);
                let aim = m.target.map_or((first, second), universal_angles);
                let mut new = Vec3::ZERO;
                for ((d, a), (angle, aim, most)) in [(d1, a1), (d2, a2)]
                    .into_iter()
                    .zip([(first, aim.0, most), (second, aim.1, m.most_second * h)])
                {
                    let kk = d.dot(k * d);
                    if kk <= f32::EPSILON {
                        continue;
                    }
                    let error = about(angle - aim, 0.0);
                    let held = self.i.motor.dot(a);
                    let (total, at) = capped(row(held, spin.dot(d), error, kk, fed.dot(a)), most);
                    over |= at;
                    new += d * total;
                }
                new
            }
            _ => {
                let error = m.target.map_or(Vec3::ZERO, |t| {
                    rotation_vector(now.fb * (now.fa * t).inverse())
                });
                let Some(mass) = c.turn_mass else { return };
                let total = self.i.motor
                    - mass_scale * (mass * (spin + bias_rate * error))
                    - impulse_scale * (self.i.motor - fed);
                if let Joining::Drive { .. } = self.joining {
                    let z = now.fa * Vec3::Z;
                    let (about_z, at_z) = capped(total.dot(z), m.most_second * h);
                    let (tilt, at_tilt) = capped_length(total - z * total.dot(z), most);
                    over = at_z || at_tilt;
                    z * about_z + tilt
                } else {
                    let (total, at) = capped_length(total, most);
                    over = at;
                    total
                }
            }
        };
        self.over |= over;
        self.turn(sa, sb, new - self.i.motor, c);
        self.i.motor = new;
    }

    /// Its limits: a ball's swing and twist, a hinge's angle, a universal's
    /// two. Their speed past their ends stopped, and with the bias how far
    /// past sprung back (`limit_side`).
    fn limit(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        (c, now): (&Coupling, &Now),
        (scales, h): (Scales, f32),
    ) {
        let k = c.k;
        let shorts = self.shorts(now);
        let axes = self.limit_axes(now);
        for (side, (short, (axis, sign))) in shorts.into_iter().zip(axes).enumerate() {
            let mut impulse = self.i.limits.get(side).copied().unwrap_or(0.0);
            let kk = axis.dot(k * axis);
            let change = match short {
                Some(short) if kk > f32::EPSILON => {
                    let speed = sign * axis.dot(sb.w - sa.w);
                    limit_side(&mut impulse, (short, speed, kk), scales, h)
                }
                _ => {
                    impulse = 0.0;
                    0.0
                }
            };
            if let Some(i) = self.i.limits.get_mut(side) {
                *i = impulse;
            }
            if change != 0.0 {
                self.turn(sa, sb, axis * (sign * change), c);
            }
        }
    }

    /// How far short of its end each of its limits is (rad; negative past
    /// it), in `limit_axes`' order; none where a side has none.
    fn shorts(&self, now: &Now) -> [Option<f32>; 4] {
        match self.joining {
            Joining::Ball { swing, twist } => {
                let s = now.swing.map(|(_, angle)| swing - angle);
                let t = now
                    .twist
                    .map(|(_, angle)| about(angle, (twist.0 + twist.1) * 0.5));
                [s, t.map(|t| t - twist.0), t.map(|t| twist.1 - t), None]
            }
            Joining::Hinge { range } => {
                let angle = about(now.hinge.1, (range.0 + range.1) * 0.5);
                [Some(angle - range.0), Some(range.1 - angle), None, None]
            }
            Joining::Universal { first, second, .. } => {
                let short = |a: Turned, r: (f32, f32)| {
                    a.map(|(_, angle)| {
                        let t = about(angle, (r.0 + r.1) * 0.5);
                        (t - r.0, r.1 - t)
                    })
                };
                let (a, b) = (short(now.axes[0], first), short(now.axes[1], second));
                [
                    a.map(|a| a.0),
                    a.map(|a| a.1),
                    b.map(|b| b.0),
                    b.map(|b| b.1),
                ]
            }
            _ => [None; 4],
        }
    }

    /// A hinge's two parts kept turning about its one axis, and with the
    /// bias its axes sprung back together.
    fn align(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        (c, now): (&Coupling, &Now),
        (bias_rate, mass_scale, impulse_scale): Scales,
    ) {
        let [(u1, c1), (u2, c2)] = Self::across(now);
        let Some(mass) = across_mass(c.k, u1, u2) else {
            return;
        };
        let along = Vec2::new(u1.dot(sb.w - sa.w), u2.dot(sb.w - sa.w));
        let change = -mass_scale * (mass * (along + bias_rate * Vec2::new(c1, c2)))
            - impulse_scale * self.i.align;
        self.i.align += change;
        self.turn(sa, sb, u1 * change.x + u2 * change.y, c);
    }

    /// A universal's two axes kept their angle apart, and with the bias
    /// sprung back to it.
    fn apart(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        (c, now): (&Coupling, &Now),
        (bias_rate, mass_scale, impulse_scale): Scales,
    ) {
        let (u, off) = now.apart;
        let kk = u.dot(c.k * u);
        if !kk.is_finite() || kk <= 1e-12 {
            return;
        }
        let change = -mass_scale * (u.dot(sb.w - sa.w) + bias_rate * off) / kk
            - impulse_scale * self.i.align.x;
        self.i.align.x += change;
        self.turn(sa, sb, u * change, c);
    }

    /// A fixed joint's turn: the second part held as joined to the first
    /// (with the bias, its turn off it sprung back), no harder than it
    /// holds. Whether it held.
    fn lock(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        (c, now, (bias_rate, mass_scale, impulse_scale)): (&Coupling, &Now, Scales),
        (holds, h): (Holds, f32),
    ) -> bool {
        let Some(mass) = c.turn_mass else {
            return false;
        };
        let impulse = -mass_scale * (mass * (sb.w - sa.w + bias_rate * now.off()))
            - impulse_scale * self.i.angular;
        let total = self.i.angular + impulse;
        let most = holds.torque.max(0.0) * h;
        let gives = total.length() > most;
        let total = total.clamp_length_max(most);
        self.over |= gives;
        self.turn(sa, sb, total - self.i.angular, c);
        self.i.angular = total;
        !gives
    }

    /// Where it holds: its two points together (a fixed joint's no harder
    /// than it holds along its axis and across it, a held one's than its
    /// most). Whether it held (false: it gave, or there is no point to
    /// hold), and whether it slipped (a held joint pulled past its most).
    ///
    /// With the bias, how far apart they are is sprung back (Box2D v3's
    /// soft point).
    fn point(
        &mut self,
        sa: &mut State,
        sb: &mut State,
        ((bias_rate, mass_scale, impulse_scale), mass): (Scales, Option<Mat3>),
        h: f32,
    ) -> (bool, bool) {
        let (ra, rb) = self.arms(sa, sb);
        let Some(mass) = mass else {
            return (false, false);
        };
        let (mut held, mut slips) = (true, false);
        let cdot = sb.velocity_at(rb) - sa.velocity_at(ra);
        let apart = self.apart + (sb.dp - sa.dp) + (rb - self.rb) - (ra - self.ra);
        let mut total = self.i.linear
            - mass_scale * (mass * (cdot + bias_rate * apart))
            - impulse_scale * self.i.linear;
        if let Joining::Held { most } = self.joining {
            (total, slips) = capped_length(total, most * h);
            self.over |= slips;
        }
        if let Joining::Fixed(holds) = self.joining
            && let Some(most) = self.past_holds(sa, total, (holds, h))
        {
            self.over = true;
            held = false;
            total = most;
        }
        let impulse = total - self.i.linear;
        self.i.linear = total;
        sa.push(-impulse, ra);
        sb.push(impulse, rb);
        (held, slips)
    }

    /// The substep's impulses added to the step's, and a drive's target
    /// moved on.
    pub fn tally(&mut self, states: &[State], h: f32) {
        self.gone += self.going * h;
        let Some((sa, sb)) = self.states(states) else {
            return;
        };
        let now = self.now(&sa, &sb);
        self.sum.0 += self.i.linear;
        self.sum.1 += self.angular(&now);
    }
}
