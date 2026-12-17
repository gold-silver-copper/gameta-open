//! Trampling: the world's bushes, grass, ocotillo, cholla and tree limbs as small soft bodies
//! near what moves. Each stem the world lays out (`borrego_world::Stem`) becomes a light rigid capsule
//! welded at its root, to the ground, the trunk or the stem it grows from, by a plastic joint:
//! a spring up to the stem's yield torque, past which it bends for good, and past its break
//! angle (or, for brittle wood and cactus joints, past its snapping torque) it breaks off. So a
//! tyre, a frame or a body pushing through a bush bends its stems over and stays slowed by the
//! work that takes; nothing here knows about wheels.
//!
//! What was trampled stays trampled: when a plant leaves the solver its stems' poses are kept
//! (`Kept`), for the session, and it comes back into the solver bent as it was. Every plant ever
//! touched is drawn stem by stem from then on, from its bodies while live and from what was
//! kept while not, so the replay draws it as it stood at each moment (`draw`).

use crate::sets::borrego::look::{Pose, Poses};
use borrego_world::{Form, Plant, PlantKey, World};
use glam::{DQuat, DVec3, Quat, Vec2, Vec3};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use xpbd::{
    Body, BodyId, BrokenJoint, Collider, ContactReport, Filter, JointKind, Material, Plastic,
    Shape, Sim,
};

/// A plant comes into the solver when a mover is within this distance of its crown (m), now or
/// along where the mover will be in `AHEAD` seconds: what moves reaches about this far across
/// from the body it is followed by (the buggy's wheels, a thrown rider's limbs).
const WAKE: f64 = 1.5;
const AHEAD: f64 = 0.4;
/// It leaves once nothing moving is within this distance of its crown and it has settled...
const SLEEP: f64 = 4.0;
/// ...or, settled or not, once nothing is within this one.
const FORGET: f64 = 40.0;
/// Settled: every stem slower than this (m/s, rad/s).
const SETTLED: (f64, f64) = (0.05, 0.5);
/// The most stems in the solver at once; the plants farthest from what moves wait.
const MOST_STEMS: usize = 600;
/// How far plants are looked for around a mover (m): the widest crown and `WAKE`.
const LOOK: f32 = 6.0;
/// A stem turned this far from how it grew is bent over (rad).
const BENT: f64 = 0.3;
/// Loose pieces are found by cells this wide (m).
const STRAY_CELL: f64 = 4.0;
/// Trampled plants are found for drawing by cells this wide (m).
const DRAW_CELL: f32 = 32.0;
/// A stem rooted in the ground turns about a point this far above the ground beyond its own
/// radius, so pressed flat it lies on the ground instead of on its own end (m).
const CLEAR: f64 = 0.005;
/// Collision layer of stems. They touch what moves, never each other, the rocks or trunks
/// (they grow among them) or a vehicle's seat.
pub const STEM: u32 = 1 << 8;
/// Twigs and leaves sliding on what they touch.
const TWIGS: Material = Material {
    static_friction: 0.5,
    dynamic_friction: 0.4,
    restitution: 0.0,
};

/// What a form's stems are made of. Each stem's wood is a rod of the radius the world gives it
/// (the drawing's too): its mass is the wood's plus what it carries, its yield torque the
/// wood's yield stress over the section's bending modulus, π r³ / 4. So a bigger plant's
/// thicker stems are heavier and stronger by the same rule.
#[derive(Clone, Copy, Debug)]
struct Wood {
    /// kg/m³ of the wood (or of a cactus joint's spiny bulk).
    density: f64,
    /// kg of leaves and twigs each stem carries on a plant one metre tall, going with the cube
    /// of its height.
    foliage: f64,
    /// Pa: the stress at its root past which it bends for good.
    stress: f64,
    /// rad of springing before it yields: sets the stiffness.
    give: f64,
    /// rad of bending for good before it breaks: large for wood that bends, small for brittle
    /// wood, which snaps soon after it starts to give.
    break_angle: f64,
    /// Pa over the section past which a joint pulls off (cholla joints), or infinite.
    pull: f64,
}

impl Wood {
    fn of(form: Form) -> Option<Wood> {
        let w = |density, foliage, stress, give, break_angle| {
            Some(Wood {
                density,
                foliage,
                stress,
                give,
                break_angle,
                pull: f64::INFINITY,
            })
        };
        // Bushes bend over and stay bent, pressed flat, and their stems crack only when folded
        // further (dragged back under a wheel, bent over a frame); grass only bends; ocotillo
        // canes spring and snap (dry wood yields at about 60 MPa); cholla joints hang on a
        // narrow neck and come off at a touch; tree limbs where a body meets them are dry and
        // brittle: they crack, sag, then fall.
        match form {
            Form::Creosote => w(700.0, 0.11, 65e6, 0.25, 1.9),
            Form::Shrub => w(700.0, 0.25, 40e6, 0.25, 1.9),
            Form::Bursage => w(700.0, 0.63, 45e6, 0.3, 2.1),
            Form::Grass => w(300.0, 0.44, 60e6, 0.4, 100.0),
            Form::Ocotillo => w(500.0, 0.0, 60e6, 0.35, 0.12),
            Form::Cholla => Some(Wood {
                pull: 1_500.0,
                ..w(25.0, 0.0, 2_500.0, 0.15, 0.1)?
            }),
            Form::SmokeTree => w(700.0, 0.08, 12e6, 0.08, 0.35),
            Form::PaloVerde => w(700.0, 0.05, 12e6, 0.08, 0.35),
            Form::Evergreen
            | Form::Beech
            | Form::Pine
            | Form::Spruce
            | Form::Cypress
            | Form::Palm
            | Form::Barrel => None,
        }
    }
}

/// Where plants come from: the world, or a test's own.
pub trait Flora {
    /// Every plant with stems standing within `reach` of `p`, each with whether it is scrub.
    fn plants_near(&self, p: Vec2, reach: f32, out: &mut Vec<(Plant, bool)>);
}

impl Flora for World {
    fn plants_near(&self, p: Vec2, reach: f32, out: &mut Vec<(Plant, bool)>) {
        let stemmed = |plant: &Plant| Wood::of(plant.form).is_some();
        out.extend(
            World::plants_near(self, p, reach)
                .filter(stemmed)
                .map(|p| (p, false)),
        );
        out.extend(self.scrub_near(p, reach).filter(stemmed).map(|p| (p, true)));
    }
}

/// A stem as it was left: the point it turns about (its root, for one grown on another stem
/// or a trunk) and how it is turned (its line along the frame's Y), how far it has bent for
/// good, and whether it broke off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub root: DVec3,
    pub turn: DQuat,
    pub bent: f64,
    pub loose: bool,
}

/// A stem's body, and where on it the stem's root and frame are.
#[derive(Clone, Copy, Debug)]
struct Held {
    body: BodyId,
    root: DVec3,
    turn: DQuat,
}

impl Held {
    fn rest(&self, pose: Pose) -> (DVec3, DQuat) {
        (pose.apply(self.root), pose.rot * self.turn)
    }
}

/// A plant in the solver: every stem has a body, a broken-off one too (it lies loose).
struct Live {
    since: f64,
    stems: Vec<Held>,
    /// None once broken off.
    joints: Vec<Option<xpbd::JointId>>,
    /// Bending for good each stem came in with.
    bent: Vec<f64>,
    /// When each stem broke off, if it has: before `since` for one that came in loose.
    broke: Vec<Option<f64>>,
}

/// A plant ever touched: what it is, when first, and its stems each time it was left, from
/// when (the first standing as it grew, from when it was first touched), as far back as the
/// replay reaches and the one before.
struct Kept {
    plant: Plant,
    scrub: bool,
    touched: f64,
    left: VecDeque<(f64, Vec<Rest>)>,
    /// From each stem's turning point to where it meets the ground or what it grows from, in
    /// the stem's frame: where its drawing starts.
    foot: Vec<DVec3>,
    /// The cells of `Brush::strays` its loose pieces were last left in.
    strays: Vec<(i32, i32)>,
}

impl Kept {
    /// Its stems as last left.
    fn last(&self) -> &[Rest] {
        self.left.back().map_or(&[], |(_, r)| r.as_slice())
    }

    /// Its stems as left last before `time`.
    fn at(&self, time: f64) -> &[Rest] {
        self.left
            .iter()
            .rev()
            .find(|(since, _)| *since <= time)
            .or(self.left.front())
            .map_or(&[], |(_, r)| r.as_slice())
    }
}

/// A spell a plant spent in the solver, kept while the replay can reach it.
struct Spell {
    key: PlantKey,
    from: f64,
    until: f64,
    stems: Vec<Held>,
    broke: Vec<Option<f64>>,
}

/// A stem as drawn this frame: the plant's form and stem number, its root, how its frame is
/// turned, the plant's height (its stems are drawn at that scale) and its own number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StemDraw {
    pub form: Form,
    pub stem: u8,
    pub root: Vec3,
    pub turn: Quat,
    pub height: f32,
    pub variety: f32,
    pub scrub: bool,
    pub loose: bool,
}

/// What brushing through plants made heard over one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rustle {
    /// Power of twigs dragged over what moves (W), weighed by each one's level.
    pub brush: f32,
    /// Stems that broke, weighed by level.
    pub snap: f32,
}

#[derive(Default)]
pub struct Brush {
    live: BTreeMap<PlantKey, Live>,
    kept: HashMap<PlantKey, Kept>,
    cells: HashMap<(i32, i32), Vec<PlantKey>>,
    /// Plants by the cells (`STRAY_CELL` wide) their loose pieces lie in, so a piece thrown
    /// far from its plant brings it back into the solver when something comes near the piece.
    strays: HashMap<(i32, i32), Vec<PlantKey>>,
    spells: VecDeque<Spell>,
    /// Which plant and stem each live stem body is.
    owner: HashMap<BodyId, (PlantKey, usize)>,
    stems: usize,
    found: Vec<(Plant, bool)>,
    complained: bool,
}

/// How a plant's stems stand as it grew: each turning about its root, lifted off the ground
/// for one rooted there (`CLEAR`), in its own frame.
fn standing(plant: &Plant) -> Vec<Rest> {
    plant
        .stems()
        .iter()
        .map(|s| Rest {
            root: pivot(plant, s),
            turn: s.turn.as_dquat(),
            bent: 0.0,
            loose: false,
        })
        .collect()
}

/// Where a stem turns: its root, lifted by its radius and `CLEAR` if that is in the ground.
fn pivot(plant: &Plant, s: &borrego_world::Stem) -> DVec3 {
    s.root.as_dvec3() + DVec3::Y * lift(plant, s)
}

fn lift(plant: &Plant, s: &borrego_world::Stem) -> f64 {
    let in_ground = s.parent.is_none() && s.root.y <= plant.at.y + 1e-3;
    if in_ground {
        f64::from(s.radius) + CLEAR
    } else {
        0.0
    }
}

/// Each stem's foot (where its drawing starts, in the ground) from its turning point, in the
/// stem's own frame: carried with the stem, so the stem is drawn from the ground as it stands.
fn feet(plant: &Plant) -> Vec<DVec3> {
    plant
        .stems()
        .iter()
        .map(|s| s.turn.as_dquat().inverse() * (DVec3::NEG_Y * lift(plant, s)))
        .collect()
}

impl Brush {
    /// Whether `body` is one of the plants' stems.
    pub fn owns(&self, body: BodyId) -> bool {
        self.owner.contains_key(&body)
    }

    /// Live plants and stems.
    pub fn live(&self) -> (usize, usize) {
        (self.live.len(), self.stems)
    }

    /// How many plants have been touched, and how many of their stems are bent over (past
    /// `BENT` from how they grew) or broken off, in the solver or as last left.
    pub fn trampled(&self, sim: &Sim) -> (usize, usize) {
        let mut bent = 0;
        for (key, k) in &self.kept {
            let live = self.live.get(key);
            for (i, (grew, rest)) in standing(&k.plant).iter().zip(k.last()).enumerate() {
                let now = live
                    .and_then(|l| {
                        let h = l.stems.get(i)?;
                        let b = sim.body(h.body)?;
                        let loose = l.joints.get(i).is_some_and(|j| j.is_none());
                        let pose = Pose {
                            pos: b.position,
                            rot: b.rotation,
                        };
                        Some((h.rest(pose).1, loose))
                    })
                    .unwrap_or((rest.turn, rest.loose));
                if now.1 || grew.turn.angle_between(now.0) > BENT {
                    bent += 1;
                }
            }
        }
        (self.kept.len(), bent)
    }

    /// A trampled plant's stems as last left.
    #[cfg(test)]
    pub fn kept(&self, key: PlantKey) -> Option<&[Rest]> {
        self.kept.get(&key).map(|k| k.last())
    }

    /// Brings plants near `movers` (where each is and how fast it goes) into the solver and
    /// lets those far from all of them go, keeping how they were left. Stems are built for
    /// steps of `dt` at the solver's substeps.
    pub fn update(
        &mut self,
        sim: &mut Sim,
        flora: &dyn Flora,
        movers: &[(DVec3, DVec3)],
        now: f64,
        dt: f64,
    ) {
        let mut found = std::mem::take(&mut self.found);
        found.clear();
        // Where each mover is and will be: points along its way, no farther apart than it
        // reaches.
        let mut points: Vec<DVec3> = Vec::new();
        for (at, v) in movers {
            let ahead = *v * AHEAD;
            let n = (ahead.length() / WAKE).ceil().clamp(0.0, 16.0) as usize;
            points.extend((0..=n).map(|i| *at + ahead * (i as f64 / n.max(1) as f64)));
        }
        let mut looked: Vec<(i32, i32)> = Vec::new();
        for p in &points {
            // Points close together look once.
            let cell = ((p.x / 2.0).floor() as i32, (p.z / 2.0).floor() as i32);
            if looked.contains(&cell) {
                continue;
            }
            looked.push(cell);
            flora.plants_near(Vec2::new(p.x as f32, p.z as f32), LOOK, &mut found);
        }
        let gap = |plant: &Plant, from: &[DVec3]| {
            from.iter()
                .map(|p| {
                    let d = DVec3::new(
                        p.x - f64::from(plant.at.x),
                        0.0,
                        p.z - f64::from(plant.at.z),
                    );
                    d.length()
                })
                .fold(f64::INFINITY, f64::min)
                - f64::from(plant.crown)
        };
        let mut wanted: BTreeMap<PlantKey, (f64, Plant, bool)> = BTreeMap::new();
        for (plant, scrub) in &found {
            let d = gap(plant, &points);
            if d < WAKE {
                wanted.insert(plant.key(*scrub), (d, *plant, *scrub));
            }
        }
        // Plants whose loose pieces lie near, however far from the plant.
        for p in &points {
            let (cx, cz) = stray_cell(*p);
            for key in (cx - 2..=cx + 2)
                .flat_map(|x| (cz - 2..=cz + 2).map(move |z| (x, z)))
                .filter_map(|c| self.strays.get(&c))
                .flatten()
            {
                let Some(k) = self.kept.get(key) else {
                    continue;
                };
                let d = loose_gap(k, &[*p]);
                if d < WAKE && wanted.get(key).is_none_or(|(w, ..)| d < *w) {
                    wanted.insert(*key, (d, k.plant, k.scrub));
                }
            }
        }
        self.found = found;
        let here: Vec<DVec3> = movers.iter().map(|(p, _)| *p).collect();
        // Out first, so the room they leave can be taken.
        let leaving: Vec<PlantKey> = self
            .live
            .iter()
            .filter(|(key, _)| !wanted.contains_key(key))
            .filter(|(key, live)| {
                let Some(k) = self.kept.get(key) else {
                    return true;
                };
                let d = gap(&k.plant, &here).min(live_gap(sim, live, &here));
                d > FORGET || (d > SLEEP && settled(sim, live))
            })
            .map(|(key, _)| *key)
            .collect();
        for key in leaving {
            self.take_out(sim, key, now);
        }
        let mut coming: Vec<(f64, PlantKey, Plant, bool)> = wanted
            .into_iter()
            .filter(|(key, _)| !self.live.contains_key(key))
            .map(|(key, (d, plant, scrub))| (d, key, plant, scrub))
            .collect();
        coming.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, key, plant, scrub) in coming {
            let n = plant.form.stems().len();
            if self.stems + n > MOST_STEMS {
                break;
            }
            if let Err(e) = self.put_in(sim, key, plant, scrub, now, dt)
                && !self.complained
            {
                eprintln!("cannot bring a plant into the solver: {e}");
                self.complained = true;
            }
        }
        let reach = crate::sets::borrego::replay::SECONDS;
        while self.spells.front().is_some_and(|s| now - s.until > reach) {
            self.spells.pop_front();
        }
    }

    /// Brings a plant into the solver as it was last left. If the solver refuses any of it,
    /// none of it stays.
    fn put_in(
        &mut self,
        sim: &mut Sim,
        key: PlantKey,
        plant: Plant,
        scrub: bool,
        now: f64,
        dt: f64,
    ) -> Result<(), xpbd::Error> {
        let Some(wood) = Wood::of(plant.form) else {
            return Ok(());
        };
        let rests = match self.kept.get(&key) {
            Some(k) => k.last().to_vec(),
            None => standing(&plant),
        };
        let mut added = Vec::new();
        let built = build(sim, &plant, &wood, &rests, dt, &mut added);
        let (stems, joints) = match built {
            Ok(b) => b,
            Err(e) => {
                for id in added {
                    sim.remove_body(id);
                }
                return Err(e);
            }
        };
        self.kept.entry(key).or_insert_with(|| {
            self.cells.entry(draw_cell(plant.at)).or_default().push(key);
            Kept {
                plant,
                scrub,
                touched: now,
                left: VecDeque::from([(now, rests.clone())]),
                foot: feet(&plant),
                strays: Vec::new(),
            }
        });
        for (i, h) in stems.iter().enumerate() {
            self.owner.insert(h.body, (key, i));
        }
        self.stems += stems.len();
        self.live.insert(
            key,
            Live {
                since: now,
                stems,
                joints,
                bent: rests.iter().map(|r| r.bent).collect(),
                broke: rests
                    .iter()
                    .map(|r| r.loose.then_some(f64::NEG_INFINITY))
                    .collect(),
            },
        );
        Ok(())
    }

    /// Takes a live plant out of the solver, keeping its stems as they are now.
    fn take_out(&mut self, sim: &mut Sim, key: PlantKey, now: f64) {
        let Some(live) = self.live.remove(&key) else {
            return;
        };
        if let Some(kept) = self.kept.get_mut(&key) {
            let mut rests = kept.last().to_vec();
            for (i, rest) in rests.iter_mut().enumerate() {
                let Some(held) = live.stems.get(i) else {
                    continue;
                };
                let Some(b) = sim.body(held.body) else {
                    continue;
                };
                let (root, turn) = held.rest(Pose {
                    pos: b.position,
                    rot: b.rotation,
                });
                let joint = live
                    .joints
                    .get(i)
                    .copied()
                    .flatten()
                    .and_then(|j| sim.joint(j));
                *rest = Rest {
                    root,
                    turn,
                    bent: live.bent.get(i).copied().unwrap_or(0.0)
                        + joint.map_or(0.0, |j| j.bent()),
                    loose: joint.is_none(),
                };
            }
            // Where its loose pieces lie now.
            for cell in kept.strays.drain(..) {
                if let Some(list) = self.strays.get_mut(&cell) {
                    list.retain(|k| *k != key);
                }
            }
            for rest in rests.iter().filter(|r| r.loose) {
                let cell = stray_cell(rest.root);
                if !kept.strays.contains(&cell) {
                    kept.strays.push(cell);
                    self.strays.entry(cell).or_default().push(key);
                }
            }
            kept.left.push_back((now, rests));
            // What the replay can no longer reach goes, but for the last left before then.
            let reach = now - crate::sets::borrego::replay::SECONDS;
            while kept.left.get(1).is_some_and(|(since, _)| *since <= reach) {
                kept.left.pop_front();
            }
        }
        for held in &live.stems {
            self.owner.remove(&held.body);
            sim.remove_body(held.body);
        }
        self.stems = self.stems.saturating_sub(live.stems.len());
        self.spells.push_back(Spell {
            key,
            from: live.since,
            until: now,
            stems: live.stems,
            broke: live.broke,
        });
    }

    /// Notes the stems that broke off in the last step (their joints are gone), and what was
    /// heard and thrown: twigs dragged over what moves rustle and shed leaves, breaking stems
    /// crack and throw splinters.
    pub fn after_step(
        &mut self,
        sim: &Sim,
        fx: &mut crate::sets::borrego::fx::Fx,
        level: &dyn Fn(DVec3) -> f32,
        now: f64,
        dt: f64,
    ) -> Rustle {
        let mut heard = Rustle::default();
        for BrokenJoint { b, absorbed, .. } in &sim.events().broken_joints {
            let Some((key, i)) = self.owner.get(b).copied() else {
                continue;
            };
            let Some(live) = self.live.get_mut(&key) else {
                continue;
            };
            if let Some(j) = live.joints.get_mut(i) {
                *j = None;
            }
            if let Some(t) = live.broke.get_mut(i) {
                *t = Some(now);
            }
            let Some(body) = sim.body(*b) else {
                continue;
            };
            let form = self.kept.get(&key).map(|k| k.plant.form);
            let strength = (absorbed.max(1.0)).ln().clamp(0.5, 4.0) as f32;
            heard.snap += level(body.position) * strength.min(2.0) * 0.5;
            let pose = Pose {
                pos: body.position,
                rot: body.rotation,
            };
            let root = live.stems.get(i).map_or(body.position, |h| h.rest(pose).0);
            if let Some(form) = form {
                fx.splinters(
                    root.as_vec3(),
                    body.velocity.as_vec3(),
                    wood_colour(form),
                    strength,
                );
            }
        }
        for c in sim.contacts() {
            let (stem, other) = match (self.owner.get(&c.a), self.owner.get(&c.b)) {
                (Some(s), None) => (s, c.b),
                (None, Some(s)) => (s, c.a),
                _ => continue,
            };
            if other == BodyId::WORLD {
                continue;
            }
            let slide = sliding(sim, c);
            let power = (c.impulse / dt * slide) as f32;
            if power <= 0.0 {
                continue;
            }
            heard.brush += power * level(c.point);
            let form = self.kept.get(&stem.0).map(|k| k.plant.form);
            if let Some(colour) = form.and_then(leaf_colour) {
                let mover = sim
                    .body(other)
                    .map_or(DVec3::ZERO, |b| b.point_velocity(c.point));
                fx.leaves(
                    c.point.as_vec3(),
                    mover.as_vec3(),
                    colour,
                    power * dt as f32,
                );
            }
        }
        heard
    }

    /// The stems of every trampled plant within `reach` of `eye`, as they stood at `time`
    /// drawn with `poses`; and the plants that are drawn that way, which the renderer leaves
    /// out of its standing plants (but for their trunks).
    pub fn draw(
        &self,
        poses: &Poses,
        time: f64,
        eye: Vec3,
        reach: f32,
        out: &mut Vec<StemDraw>,
        hidden: &mut HashSet<PlantKey>,
    ) {
        out.clear();
        hidden.clear();
        let lo = draw_cell(eye - Vec3::splat(reach));
        let hi = draw_cell(eye + Vec3::splat(reach));
        for cx in lo.0..=hi.0 {
            for cz in lo.1..=hi.1 {
                for key in self.cells.get(&(cx, cz)).into_iter().flatten() {
                    self.draw_plant(*key, poses, time, out, hidden);
                }
            }
        }
    }

    fn draw_plant(
        &self,
        key: PlantKey,
        poses: &Poses,
        time: f64,
        out: &mut Vec<StemDraw>,
        hidden: &mut HashSet<PlantKey>,
    ) {
        let Some(kept) = self.kept.get(&key) else {
            return;
        };
        if time < kept.touched {
            return;
        }
        hidden.insert(key);
        let p = &kept.plant;
        // In the solver at that time: drawn from its bodies. Otherwise as last left before
        // then.
        let spell = self
            .live
            .get(&key)
            .filter(|l| time >= l.since)
            .map(|l| (&l.stems, &l.broke))
            .or_else(|| {
                self.spells
                    .iter()
                    .rev()
                    .find(|s| s.key == key && (s.from..s.until).contains(&time))
                    .map(|s| (&s.stems, &s.broke))
            });
        let left = kept.at(time);
        for (i, rest) in left.iter().enumerate() {
            let from_body = spell.and_then(|(stems, broke)| {
                let held = stems.get(i)?;
                let (root, turn) = held.rest(poses.get(held.body)?);
                let loose = broke.get(i).copied().flatten().is_some_and(|t| t <= time);
                Some((root, turn, loose))
            });
            let (root, turn, loose) = from_body.unwrap_or((rest.root, rest.turn, rest.loose));
            let foot = kept.foot.get(i).copied().unwrap_or(DVec3::ZERO);
            out.push(StemDraw {
                form: p.form,
                stem: i as u8,
                root: (root + turn * foot).as_vec3(),
                turn: turn.as_quat(),
                height: p.height,
                variety: p.variety,
                scrub: kept.scrub,
                loose,
            });
        }
    }
}

/// The substep count stems are built for, as vehicles are: no stiffer than this resolves, so
/// a stem bends the same at it or any finer count.
const COARSEST: u32 = 8;

/// Builds a plant's stems in `sim` as `rests` says, each added body noted in `added`: a body
/// per stem, welded by a plastic joint where it grows unless it broke off. Returns each stem's
/// body and joint.
fn build(
    sim: &mut Sim,
    plant: &Plant,
    wood: &Wood,
    rests: &[Rest],
    dt: f64,
    added: &mut Vec<BodyId>,
) -> Result<(Vec<Held>, Vec<Option<xpbd::JointId>>), xpbd::Error> {
    let filter = Filter {
        layer: STEM,
        mask: !(STEM | vehicles::rig::SEAT),
        group: 0,
    };
    let h = f64::from(plant.height);
    // Built for the coarsest substep, whatever the solver runs at: a stiffness capped by the
    // substep it is built at would make the same stem stiffer at finer counts.
    let substep = dt / f64::from(COARSEST);
    let laid = plant.stems();
    let mut stems: Vec<Held> = Vec::with_capacity(laid.len());
    let mut joints = Vec::with_capacity(laid.len());
    for (stem, rest) in laid.iter().zip(rests) {
        let length = f64::from((stem.tip - stem.root).length()).max(0.02);
        let radius = f64::from(stem.radius).clamp(0.002, length * 0.45);
        let section = std::f64::consts::PI * radius * radius;
        let mass = (wood.density * section * length + wood.foliage * h * h * h).max(0.005);
        // The collider runs from the root to the tip.
        let shape = Shape::Capsule {
            half_height: (length * 0.5 - radius).max(0.0),
            radius,
        };
        let collider = Collider::new(shape, TWIGS).with_filter(filter);
        // A rod's turning about its middle, and about its own line.
        let across = mass * (length * length / 12.0 + radius * radius / 4.0);
        let along = mass * radius * radius * 0.5;
        let centre = rest.root + rest.turn * DVec3::Y * (length * 0.5);
        let body = Body::dynamic(centre, rest.turn, mass, DVec3::new(across, along, across))?
            .with_collider(collider);
        let id = sim.add_body(body)?;
        added.push(id);
        stems.push(Held {
            body: id,
            root: DVec3::Y * (-length * 0.5),
            turn: DQuat::IDENTITY,
        });
        // A stem that broke off lies loose.
        if rest.loose {
            joints.push(None);
            continue;
        }
        let base = stem
            .parent
            .and_then(|p| stems.get(p))
            .map_or(BodyId::WORLD, |p| p.body);
        let joint = sim.add_joint(base, id, rest.root, rest.turn, JointKind::Fixed)?;
        // Stiff enough to spring back `give` at the yield torque, but no stiffer than the
        // coarsest substep resolves for bending about the root (as a beam's cap, 1/(2 w h²),
        // for the stem's turning across its line), so a bend is the same at that count or any
        // finer one. Its twist about its own line, whose turning is far
        // smaller, is locked by the same spring stiffer than that: the twist simply stays
        // rigid. Damped near critically for bending. Breaking comes from bending, never from
        // the damper, which xpbd caps at the yield torque.
        let yield_torque = wood.stress * section * radius / 4.0;
        let root_turning = across + mass * length * length / 4.0;
        let stiffness = (yield_torque / wood.give).min(root_turning / (2.0 * substep * substep));
        sim.set_joint_plastic(
            joint,
            Some(Plastic {
                stiffness,
                damping: 1.5 * (stiffness * root_turning).sqrt(),
                yield_torque,
                break_angle: (wood.break_angle - rest.bent).max(0.02),
            }),
        )?;
        sim.set_joint_strength(joint, wood.pull * section, f64::INFINITY)?;
        joints.push(Some(joint));
    }
    Ok((stems, joints))
}

fn stray_cell(p: DVec3) -> (i32, i32) {
    (
        (p.x / STRAY_CELL).floor() as i32,
        (p.z / STRAY_CELL).floor() as i32,
    )
}

/// How far the nearest of `from` is, on the level, from any of a plant's loose pieces as last
/// left, beyond the piece's half length.
fn loose_gap(kept: &Kept, from: &[DVec3]) -> f64 {
    let stems = kept.plant.stems();
    kept.last()
        .iter()
        .zip(&stems)
        .filter(|(r, _)| r.loose)
        .flat_map(|(r, s)| {
            let half = f64::from((s.tip - s.root).length()) * 0.5;
            let centre = r.root + r.turn * DVec3::Y * half;
            from.iter()
                .map(move |p| DVec3::new(p.x - centre.x, 0.0, p.z - centre.z).length() - half)
        })
        .fold(f64::INFINITY, f64::min)
}

/// How far the nearest of `from` is, on the level, from any of a live plant's stems' bodies.
fn live_gap(sim: &Sim, live: &Live, from: &[DVec3]) -> f64 {
    live.stems
        .iter()
        .filter_map(|h| sim.body(h.body))
        .flat_map(|b| {
            from.iter()
                .map(move |p| DVec3::new(p.x - b.position.x, 0.0, p.z - b.position.z).length())
        })
        .fold(f64::INFINITY, f64::min)
}

/// Every stem of a live plant has stopped moving.
fn settled(sim: &Sim, live: &Live) -> bool {
    live.stems.iter().all(|h| {
        sim.body(h.body).is_none_or(|b| {
            b.velocity.length() < SETTLED.0 && b.angular_velocity.length() < SETTLED.1
        })
    })
}

/// How fast the two surfaces at a contact slide over each other (m/s).
fn sliding(sim: &Sim, c: &ContactReport) -> f64 {
    let v = |id: BodyId| {
        sim.body(id)
            .map_or(DVec3::ZERO, |b| b.point_velocity(c.point))
    };
    let rel = v(c.a) - v(c.b);
    (rel - c.normal * rel.dot(c.normal)).length()
}

fn draw_cell(p: Vec3) -> (i32, i32) {
    (
        (p.x / DRAW_CELL).floor() as i32,
        (p.z / DRAW_CELL).floor() as i32,
    )
}

/// sRGB colour of the leaves a form sheds when brushed, if it has any to shed.
fn leaf_colour(form: Form) -> Option<[u8; 4]> {
    match form {
        Form::Creosote | Form::Shrub => Some([92, 98, 54, 255]),
        Form::Bursage => Some([140, 145, 112, 255]),
        Form::Grass => Some([190, 172, 120, 255]),
        Form::PaloVerde => Some([125, 136, 70, 255]),
        Form::SmokeTree => Some([150, 158, 166, 255]),
        _ => None,
    }
}

/// sRGB colour of a form's broken wood or flesh.
fn wood_colour(form: Form) -> [u8; 4] {
    match form {
        Form::Cholla => [214, 199, 133, 255],
        Form::PaloVerde => [120, 140, 84, 255],
        Form::Grass => [178, 163, 115, 255],
        _ => [150, 132, 104, 255],
    }
}

#[cfg(test)]
mod tests;
