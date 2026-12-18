//! Islands: bodies that touch or are joined, directly or through others, with the constraints
//! between them. No constraint reaches from one island into another, so each runs the step's
//! substeps on its own working copies, and islands run side by side on threads.
//!
//! Every constraint reads and moves only its own two bodies, so solving an island alone, its
//! constraints in the order the whole simulation would solve them, gives each body exactly what
//! solving everything together would: the same numbers, bit for bit, however the islands are
//! shared between threads. Bodies nothing moves (the world, rocks, a kinematic steering wheel)
//! join no island: each island that touches one has its own copy, which it moves (if it moves
//! at all) exactly as every other copy does, and the last island, which holds every body nothing
//! moves, writes them back. A moving body nothing touches or joins is an island of its own.

use glam::{DMat3, DQuat, DVec3};

use crate::beam::{Cold, Link, Node};
use crate::body::{Body, turned};
use crate::joint::Joint;
use crate::math::rotation_vector;
use crate::sim::{Contact, Settings, contact_velocity, each, solve_contact, solve_link};
use crate::terrain::Terrain;

/// Islands run on one thread unless those besides the biggest have this much work between them:
/// starting a thread costs more than a small island saves.
const WORTH_THREADS: usize = 300;
/// Most threads the islands run on.
const MOST_THREADS: usize = 4;

/// The threads islands may run on here: the cores, read once (reading them again rereads the
/// cgroup files on Linux, and a step asks), up to `MOST_THREADS`.
pub(crate) fn threads() -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    cores.min(MOST_THREADS)
}

/// One island's working copies, with where each came from.
#[derive(Default)]
pub(crate) struct Island {
    /// The global slot of each body, and its copy (without its collider, which no substep
    /// reads). The first `owned` are this island's to write back.
    pub slots: Vec<u32>,
    pub bodies: Vec<Body>,
    pub owned: usize,
    /// Joints by global slot, with their bodies' places in `bodies`.
    pub joints: Vec<(u32, u32, u32, Joint)>,
    /// Contacts by their place in the step's list, `a` and `b` turned into places in `bodies`.
    pub contacts: Vec<(usize, Contact)>,
    /// Beams by their place in the step's list, `ka` and `kb` turned into places in `nodes`, and
    /// each node's `body` into a place in `bodies`.
    pub links: Vec<(usize, Link, Cold)>,
    pub nodes: Vec<Node>,
    /// Each body's place in `nodes`, by its place in `bodies`.
    node_at: Vec<u32>,
}

impl Island {
    /// An island to fill afresh: `spare` emptied (its room kept), or a new one.
    pub fn reuse(spare: Option<Island>) -> Island {
        let Some(mut i) = spare else {
            return Island::default();
        };
        i.slots.clear();
        i.bodies.clear();
        i.owned = 0;
        i.joints.clear();
        i.contacts.clear();
        i.links.clear();
        i.nodes.clear();
        i.node_at.clear();
        i
    }

    /// Adds global body `slot` as one of the island's own; returns its place.
    pub fn own(&mut self, slot: u32, body: &Body) -> u32 {
        self.slots.push(slot);
        self.bodies.push(bare(body));
        self.bodies.len() as u32 - 1
    }

    /// The place of body `slot`, which nothing moves, a copy made if it is new here.
    pub fn copy(&mut self, slot: u32, body: &Body) -> u32 {
        let found = self.slots.iter().skip(self.owned).position(|s| *s == slot);
        match found {
            Some(k) => (self.owned + k) as u32,
            None => self.own(slot, body),
        }
    }

    /// The place in `nodes` of `node`, whose body is at place `body` here; added if new.
    pub fn node(&mut self, node: &Node, body: u32) -> u32 {
        if self.node_at.len() < self.bodies.len() {
            self.node_at.resize(self.bodies.len(), u32::MAX);
        }
        match self.node_at.get_mut(body as usize) {
            Some(k) if *k != u32::MAX => *k,
            Some(k) => {
                *k = self.nodes.len() as u32;
                self.nodes.push(Node { body, ..*node });
                *k
            }
            None => u32::MAX,
        }
    }

    /// How much solving there is in it, to share islands out between threads.
    /// Bodies nothing moves cost next to nothing, so only moving ones count.
    fn work(&self) -> usize {
        let moving = self.bodies.iter().filter(|b| b.is_dynamic()).count();
        moving + 2 * self.links.len() + 4 * (self.joints.len() + self.contacts.len())
    }

    /// The step's `n` substeps of `h`, as `Sim::step` describes them.
    fn run(&mut self, settings: Settings, h: f64, n: u32, ground: Option<&dyn Terrain>) {
        for k in 0..n {
            // Contacts alternate direction each substep, so no corner of a resting box is always
            // solved first: a fixed order tilts the body the same way every time and it creeps.
            let reverse = k % 2 == 1;
            integrate(&mut self.bodies, settings, h);
            self.solve_beams(h);
            self.solve_positions(h, reverse, ground);
            update_velocities(&mut self.bodies, h);
            self.solve_velocities(settings, h, reverse);
        }
    }

    fn solve_beams(&mut self, h: f64) {
        if self.links.is_empty() {
            return;
        }
        for node in &mut self.nodes {
            if let Some(b) = self.bodies.get(node.body as usize) {
                node.pos = b.position;
                node.rot = b.rotation;
                node.prev = b.prev_position;
                node.prev_rot = b.prev_rotation;
            }
        }
        let inv_h2 = 1.0 / (h * h);
        let nodes = &mut self.nodes;
        for (_, link, cold) in self.links.iter_mut() {
            link.lambda = 0.0;
            solve_link(link, cold, nodes, h, inv_h2, false);
        }
        for (_, link, cold) in self.links.iter_mut().rev() {
            solve_link(link, cold, nodes, h, inv_h2, true);
        }
        for node in &self.nodes {
            if let Some(b) = self.bodies.get_mut(node.body as usize) {
                b.position = node.pos;
                b.rotation = node.rot;
            }
        }
    }

    fn solve_positions(&mut self, h: f64, reverse: bool, ground: Option<&dyn Terrain>) {
        for (_, a, b, joint) in self.joints.iter_mut() {
            if let Ok([a, b]) = self.bodies.get_disjoint_mut([*a as usize, *b as usize]) {
                joint.solve_position(a, b, h);
            }
        }
        let bodies = &mut self.bodies;
        each(&mut self.contacts, reverse, |(_, c)| {
            if let Ok([a, b]) = bodies.get_disjoint_mut([c.a as usize, c.b as usize]) {
                solve_contact(c, a, b, h, ground);
            }
        });
    }

    fn solve_velocities(&mut self, settings: Settings, h: f64, reverse: bool) {
        let rest_speed = 2.0 * settings.gravity.length() * h;
        let bodies = &mut self.bodies;
        each(&mut self.contacts, reverse, |(_, c)| {
            if let Ok([a, b]) = bodies.get_disjoint_mut([c.a as usize, c.b as usize]) {
                contact_velocity(c, a, b, h, rest_speed);
            }
        });
        for (_, a, b, joint) in self.joints.iter_mut() {
            if let Ok([a, b]) = self.bodies.get_disjoint_mut([*a as usize, *b as usize]) {
                joint.solve_velocity(a, b, h);
            }
        }
    }
}

/// A body's copy for the substeps: everything but its collider.
fn bare(b: &Body) -> Body {
    Body {
        position: b.position,
        rotation: b.rotation,
        inv_mass: b.inv_mass,
        inv_inertia: b.inv_inertia,
        velocity: b.velocity,
        angular_velocity: b.angular_velocity,
        prev_position: b.prev_position,
        prev_rotation: b.prev_rotation,
        force: b.force,
        torque: b.torque,
        collider: None,
        asleep: None,
        still: 0.0,
    }
}

/// Runs every island's substeps, side by side on up to `threads` threads when there is enough to
/// do. A thread the system refuses leaves its islands to this one.
pub(crate) fn run_all(
    islands: &mut [Island],
    settings: Settings,
    h: f64,
    n: u32,
    ground: Option<&dyn Terrain>,
    threads: usize,
) {
    let threads = threads.min(islands.len());
    let (total, biggest) = if threads < 2 {
        (0, 0)
    } else {
        islands.iter().fold((0usize, 0usize), |(t, b), i| {
            let w = i.work();
            (t + w, b.max(w))
        })
    };
    if threads < 2 || total - biggest < WORTH_THREADS {
        for island in islands.iter_mut() {
            island.run(settings, h, n, ground);
        }
        return;
    }
    // The biggest first, each to the thread with least to do so far.
    let mut order: Vec<(usize, &mut Island)> = islands.iter_mut().map(|i| (i.work(), i)).collect();
    order.sort_unstable_by_key(|(w, _)| std::cmp::Reverse(*w));
    let mut bins: Vec<(usize, Vec<&mut Island>)> = (0..threads).map(|_| (0, Vec::new())).collect();
    for (work, island) in order {
        if let Some(bin) = bins.iter_mut().min_by_key(|(w, _)| *w) {
            bin.0 += work;
            bin.1.push(island);
        }
    }
    // Each thread takes its islands out of its slot; a slot whose thread the system refused is
    // run here, after this thread's own. Every island runs, whatever its work: the last one, of
    // bodies nothing moves, counts none, yet moves the kinematic ones.
    let slots: Vec<std::sync::Mutex<Vec<&mut Island>>> = bins
        .into_iter()
        .filter(|(_, bin)| !bin.is_empty())
        .map(|(_, bin)| std::sync::Mutex::new(bin))
        .collect();
    let run = |slot: &std::sync::Mutex<Vec<&mut Island>>| {
        let bin = std::mem::take(&mut *slot.lock().unwrap_or_else(|e| e.into_inner()));
        for island in bin {
            island.run(settings, h, n, ground);
        }
    };
    std::thread::scope(|s| {
        let (mine, theirs) = slots
            .split_first()
            .map_or((None, &[][..]), |(m, t)| (Some(m), t));
        let mut refused = Vec::new();
        for slot in theirs {
            let run = &run;
            if std::thread::Builder::new()
                .spawn_scoped(s, move || run(slot))
                .is_err()
            {
                refused.push(slot);
            }
        }
        mine.into_iter().chain(refused).for_each(run);
    });
}

pub(crate) fn integrate(bodies: &mut [Body], s: Settings, h: f64) {
    for b in bodies {
        b.prev_position = b.position;
        b.prev_rotation = b.rotation;
        if b.inv_mass > 0.0 {
            b.velocity += (s.gravity + b.force * b.inv_mass) * h;
            b.velocity = b.velocity.clamp_length_max(s.max_speed);
        }
        b.position += b.velocity * h;
        if b.inv_inertia != DVec3::ZERO {
            // Euler's equations in the body frame, gyroscopic term included: a spinning wheel
            // resists being leaned. Taken at the spin the substep begins with, the gyroscopic
            // term gains energy, by about the square of the turn it gives the spin each
            // substep: a bumper torn off a car, tumbling free at 60 rad/s (a turn of 0.027 rad a
            // substep), went from 566 J to 47 kJ in three seconds. So it is taken halfway
            // through the substep (the implicit midpoint rule), which keeps a free body's energy
            // and angular momentum.
            let inv = b.rotation.inverse();
            let w = inv * b.angular_velocity;
            // (Every component is positive: a body that turns has all three moments.)
            let inertia = b.inv_inertia.recip();
            let w = gyroscopic(w + (inv * b.torque) * b.inv_inertia * h, inertia, h);
            b.angular_velocity = (b.rotation * w).clamp_length_max(s.max_angular_speed);
            b.turn(b.angular_velocity * h);
        } else if b.inv_mass == 0.0 {
            // Kinematic: turns as told. A particle never turns.
            b.rotation = turned(b.rotation, b.angular_velocity * h);
        }
    }
}

/// Newton steps for the gyroscopic term, from the spin the substep begins with: for a thin part
/// turning a quarter of a radian a substep (500 rad/s at 1/1920 s), the third reaches rounding.
const GYRO_STEPS: usize = 3;

/// The body-frame spin `w` (principal moments `inertia`) after a substep `h` of turning free:
/// `x` with I·(x − w) + h·m × I·m = 0 at the midpoint m = (w + x) / 2, by Newton's method.
fn gyroscopic(w: DVec3, inertia: DVec3, h: f64) -> DVec3 {
    let i = DMat3::from_diagonal(inertia);
    // How small a Jacobian's determinant is as good as none, for this body's moments.
    let tiny = inertia.max_element().powi(3) * 1e-12;
    let mut x = w;
    for _ in 0..GYRO_STEPS {
        let m = (w + x) * 0.5;
        let im = inertia * m;
        let residual = inertia * (x - w) + m.cross(im) * h;
        // A Jacobian that cannot be inverted gives no step: keep the last spin found. (A spin
        // about a principal axis can make it singular, and there the spin found is already
        // the answer: it has no gyroscopic term.)
        let jacobian = i + (skew(m) * i - skew(im)) * (0.5 * h);
        if jacobian.determinant().abs() <= tiny {
            break;
        }
        let next = x - jacobian.inverse() * residual;
        if !next.is_finite() {
            break;
        }
        x = next;
    }
    x
}

/// The matrix that takes `u` to `v × u`.
fn skew(v: DVec3) -> DMat3 {
    DMat3::from_cols(
        DVec3::new(0.0, v.z, -v.y),
        DVec3::new(-v.z, 0.0, v.x),
        DVec3::new(v.y, -v.x, 0.0),
    )
}

pub(crate) fn update_velocities(bodies: &mut [Body], h: f64) {
    for b in bodies {
        if b.inv_mass > 0.0 {
            b.velocity = (b.position - b.prev_position) / h;
        }
        if b.inv_inertia != DVec3::ZERO {
            let dq: DQuat = b.rotation * b.prev_rotation.inverse();
            let dq = if dq.w < 0.0 { -dq } else { dq };
            // The exact angle: 2·vec(dq) falls short by θ²/24 a substep, which would brake a
            // free wheel at 100 rad/s by about a sixth of its spin a second.
            b.angular_velocity = rotation_vector(dq) / h;
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DQuat, DVec3};

    use crate::seq::Seq;
    use crate::{Body, BodyId, Collider, Error, JointKind, Material, Plane, Settings, Shape, Sim};

    /// Many small heaps apart from each other, each its own island: balls on the ground, on
    /// each other, hung from the world, and on a platform that is moved under several at once.
    fn heaps(threads: usize) -> Result<Vec<u64>, Error> {
        let mut seq = Seq(12);
        let mut sim = Sim::new(Settings {
            substeps: 8,
            ..Settings::default()
        });
        sim.threads = threads;
        let material = Material::new(0.8, 0.6, 0.2);
        let ball = |at: DVec3| {
            let collider = Collider::new(Shape::Sphere { radius: 0.2 }, material);
            Body::solid(at, DQuat::IDENTITY, collider, 800.0)
        };
        let platform = Body::fixed(DVec3::new(0.0, 2.0, 10.0), DQuat::IDENTITY)
            .with_collider(Collider::new(
                Shape::cuboid(DVec3::new(40.0, 0.1, 1.0))?,
                material,
            ))
            .with_velocity(DVec3::X * 0.5);
        sim.add_body(platform)?;
        for k in 0..45 {
            let at = DVec3::new(k as f64 - 22.0, 0.0, 0.0);
            let lower = sim.add_body(ball(at + DVec3::Y * 0.19)?)?;
            sim.add_body(ball(
                at + DVec3::new(seq.range(-0.1, 0.1), 0.6, seq.range(-0.1, 0.1)),
            )?)?;
            if k % 3 == 0 {
                let hung = sim.add_body(ball(at + DVec3::new(0.0, 1.0, 5.0))?)?;
                let anchor = at + DVec3::new(0.3, 1.5, 5.0);
                sim.add_joint(
                    BodyId::WORLD,
                    hung,
                    anchor,
                    DQuat::IDENTITY,
                    JointKind::ball(),
                )?;
            }
            if k % 4 == 0 {
                sim.add_body(ball(at + DVec3::new(0.0, 2.35, 10.0))?)?;
            }
            sim.apply_impulse(lower, seq.point(20.0), at)?;
        }
        let ground = Plane::tilted(DVec3::ZERO, 0.05, material);
        for _ in 0..30 {
            sim.step(1.0 / 300.0, Some(&ground))?;
        }
        Ok(sim
            .bodies()
            .flat_map(|(_, b)| {
                let (p, q, v, w) = (b.position, b.rotation, b.velocity, b.angular_velocity);
                [
                    p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, w.x, w.y, w.z,
                ]
            })
            .map(f64::to_bits)
            .collect())
    }

    #[test]
    fn islands_on_threads_move_bit_for_bit_as_on_one() -> Result<(), Error> {
        let alone = heaps(1)?;
        assert!(alone.len() > 13 * 90);
        for threads in [2, 4, 7] {
            assert!(
                heaps(threads)? == alone,
                "{threads} threads moved it otherwise"
            );
        }
        Ok(())
    }
}
