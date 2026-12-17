//! The simulation: the physics stepped at a fixed rate whatever the frame rate, the things in
//! it, and what follows from each step (dust and trails, sounds, the replay recording). Drawing
//! blends the last two steps so motion stays smooth.

use crate::sets::borrego::fx::{self, Fx};
use crate::sets::borrego::heights::Heights;
use crate::sets::borrego::look::{Part, Placed, Poses};
use crate::sets::borrego::props::{self, Kind, Prop};
use crate::sets::borrego::render::{Bent, FxVertex, Vertex};
use crate::sets::borrego::replay::Recorder;
use crate::sets::borrego::ride::{self, Ride};
use crate::sets::borrego::sound::{EngineNote, Heard};
use borrego_world::World;
use glam::{DVec2, DVec3};
use vehicles::{Controls, Vehicle};
use xpbd::{BodyId, Material, Settings};

/// Simulation steps per second, and solver substeps per step.
pub const RATE: u32 = 300;
pub const SUBSTEPS: u32 = 8;
/// The substep count vehicles are built for: beams as stiff as the coarsest substep resolves,
/// so they yield and absorb a crash the same at any finer count.
const COARSEST: u32 = 8;
/// One step, in seconds.
pub const DT: f64 = 1.0 / RATE as f64;
/// Most steps run in one frame (0.1 s): past this the game slows down rather than falling ever
/// further behind after a stall.
const MAX_STEPS: u32 = 30;
/// The most things at once; spawning more removes the oldest.
const MOST_THINGS: usize = 24;
/// A blow heard as a full thump: this normal impulse at this closing speed (N·s · m/s).
const FULL_HIT: f64 = 400.0;
/// Friction power heard as a loud scrape, in `fx::Touch::scrub_power` units.
const FULL_SCRUB: f32 = 6.0;
/// Power of twigs dragged over what moves heard as loud brushing (W).
const FULL_BRUSH: f32 = 3000.0;
/// Things this close to the listener are heard at full level (m).
const FULL_LEVEL_AT: f64 = 6.0;
/// Most threads the frame's meshes are drawn on, and the triangles worth a thread of its own.
const MESH_THREADS: usize = 4;
const MESH_RUN: usize = 8000;
/// Skins are checked for tearing by stretch this often (steps), and on every step a beam snaps.
const WEAR_EVERY: u32 = 5;
/// The rocks and trunks near moving things are brought into the solver this often, in
/// steps (40 times a second).
const ROCKS_EVERY: u32 = 8;

/// How loud something `distance` metres from the listener is, 0 to 1.
pub fn heard_level(distance: f64) -> f32 {
    (1.0 / (1.0 + (distance / FULL_LEVEL_AT).powi(2))) as f32
}

/// The game's fixed step: `RATE` a second, at most `MAX_STEPS` in one frame.
pub fn clock() -> window::Clock {
    window::Clock::new(RATE, MAX_STEPS)
}

/// The desert as the solver's ground: the same height function the renderer draws, read from
/// the heights sampled near moving things (`heights.rs`) where there are some.
pub struct Desert<'a> {
    pub world: &'a World,
    near: Option<&'a Heights>,
}

impl<'a> Desert<'a> {
    /// The world's ground, sampled exactly.
    pub fn new(world: &'a World) -> Self {
        Desert { world, near: None }
    }
}

impl xpbd::Terrain for Desert<'_> {
    fn height(&self, at: DVec3) -> f64 {
        let (x, z) = (at.x, at.z);
        self.near
            .and_then(|h| h.height(x, z))
            .unwrap_or_else(|| f64::from(self.world.height(x as f32, z as f32)))
    }

    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        let (x, z) = (at.x, at.z);
        self.near.and_then(|h| h.sample(x, z)).unwrap_or_else(|| {
            let (x, z) = (x as f32, z as f32);
            let (h, n) = (self.world.height(x, z), self.world.normal(x, z));
            (f64::from(h), n.as_dvec3())
        })
    }

    /// Grip is the most pull per newton the ground gives; it slides a little easier once
    /// sliding. Rock gives a little bounce, dirt none.
    fn material(&self, at: DVec3) -> Material {
        let (x, z) = (at.x, at.z);
        let s = self.world.ground(x as f32, z as f32).surface;
        let grip = f64::from(s.grip.max(0.0));
        Material::new(grip, 0.8 * grip, 0.15 * f64::from(s.hard.clamp(0.0, 1.0)))
    }
}

/// What a frame draws of the simulation: triangles laid out on the CPU, meshes carried by
/// bodies (placed on the GPU), skins and figures (bent on the GPU), and the blended effects.
#[derive(Default)]
pub struct Drawn {
    pub solids: Vec<Vertex>,
    pub carried: Vec<Placed>,
    pub bent: Vec<Bent>,
    pub effects: Vec<FxVertex>,
    /// Trampled plants, stem by stem, and which plants they are.
    pub stems: Vec<crate::sets::borrego::brush::StemDraw>,
    pub trampled: std::collections::HashSet<borrego_world::PlantKey>,
}

impl Drawn {
    /// The triangles drawn, wherever they are laid out.
    pub fn triangles(&self) -> usize {
        self.solids.len() / 3
            + self
                .carried
                .iter()
                .map(|p| p.mesh.mesh.tris.len())
                .sum::<usize>()
            + self.bent.iter().map(|b| b.rest.len() / 3).sum::<usize>()
    }
}

/// Something in the simulation: what it is made of, how it looks, what a camera follows, and,
/// for a vehicle, the vehicle (which keeps its own bodies, as a rider gets on and off).
pub struct Thing {
    pub bodies: Vec<BodyId>,
    pub parts: Vec<Part>,
    pub focus: BodyId,
    pub ride: Option<Ride>,
    /// A piece of the town's street furniture, which the town keeps count of itself.
    pub street: bool,
}

impl Thing {
    fn bodies(&self) -> &[BodyId] {
        match &self.ride {
            Some(r) => r.vehicle.bodies(),
            None => &self.bodies,
        }
    }
}

impl From<Prop> for Thing {
    fn from(p: Prop) -> Thing {
        Thing {
            bodies: p.bodies,
            parts: p.parts,
            focus: p.focus,
            ride: None,
            street: false,
        }
    }
}

pub struct Sim {
    pub phys: xpbd::Sim,
    things: Vec<Thing>,
    /// Poses after the last two steps.
    prev: Poses,
    now: Poses,
    pub fx: Fx,
    pub recorder: Recorder,
    /// Simulation time, s.
    pub time: f64,
    /// Heard since the sound last took it.
    heard: Heard,
    /// The solver refused a step: said once.
    complained: bool,
    /// Looks of things removed, kept while the replay can still show them, with when they went.
    retired: Vec<(f64, Vec<Part>)>,
    /// The last collision group handed out.
    group: u32,
    steps: u32,
    /// The world's rocks and trunks near moving things, in the solver.
    obstacles: crate::sets::borrego::rocks::Obstacles,
    /// The ground's heights near moving things, sampled for the solver.
    heights: Heights,
    /// The plants near moving things as soft bodies, and every plant trampled.
    pub brush: crate::sets::borrego::brush::Brush,
}

impl Default for Sim {
    fn default() -> Self {
        Sim {
            phys: xpbd::Sim::new(Settings {
                substeps: SUBSTEPS,
                ..Settings::default()
            }),
            things: Vec::new(),
            prev: Poses::default(),
            now: Poses::default(),
            fx: Fx::default(),
            recorder: Recorder::default(),
            time: 0.0,
            heard: Heard::default(),
            complained: false,
            retired: Vec::new(),
            group: 0,
            steps: 0,
            obstacles: crate::sets::borrego::rocks::Obstacles::default(),
            heights: Heights::default(),
            brush: crate::sets::borrego::brush::Brush::default(),
        }
    }
}

/// How many spots are tried for something set down where something else is.
const TRIES: u32 = 8;

/// Where to set a vehicle down wanted at (x, z) facing `heading`: there, then on ahead every
/// three metres.
pub fn spots((x, z): (f64, f64), heading: f64) -> impl Iterator<Item = ((f64, f64), f64)> {
    let (ahead_x, ahead_z) = (-heading.sin(), -heading.cos());
    (0..TRIES).map(move |k| {
        let far = 3.0 * f64::from(k);
        ((x + ahead_x * far, z + ahead_z * far), heading)
    })
}

impl Sim {
    /// A collision group no other thing has: a thing's own parts share one, so they never
    /// collide with each other while two things always do.
    pub fn new_group(&mut self) -> u32 {
        self.group = self.group.wrapping_add(1).max(1);
        self.group
    }

    /// Adds `thing`, removing the oldest test object if there are too many (vehicles and the
    /// town's furniture stay). A removed thing's look stays for the replay until its recording
    /// is gone.
    pub fn add(&mut self, thing: Thing) {
        let test = |t: &Thing| t.ride.is_none() && !t.street;
        if !thing.street
            && self.things.iter().filter(|t| test(t)).count() >= MOST_THINGS
            && let Some(old) = self.things.iter().position(test)
        {
            self.retire(old);
        }
        self.things.push(thing);
        self.recapture();
    }

    /// The poses after the last step, taken again now that bodies were added, removed or moved
    /// between steps.
    fn recapture(&mut self) {
        self.now = Poses::capture(&self.phys);
        self.prev = self.now.clone();
    }

    fn retire(&mut self, index: usize) {
        if index >= self.things.len() {
            return;
        }
        let old = self.things.remove(index);
        for id in old.bodies() {
            self.phys.remove_body(*id);
        }
        self.retired.push((self.time, old.parts));
    }

    /// Takes the thing chased by `focus` out of the simulation.
    pub fn remove(&mut self, focus: BodyId) {
        if let Some(i) = self.things.iter().position(|t| t.focus == focus) {
            self.retire(i);
            self.recapture();
        }
    }

    /// Puts a vehicle of `kind` with its rider aboard at (x, z) facing `heading` (radians round
    /// from north towards west, as `Vehicle::spawn`), set down on the ground there. Returns its
    /// focus body, which names it from then on.
    pub fn spawn_vehicle(
        &mut self,
        world: &World,
        kind: vehicles::Kind,
        (x, z): (f64, f64),
        heading: f64,
    ) -> Result<BodyId, xpbd::Error> {
        let group = self.new_group();
        let ground = f64::from(world.height(x as f32, z as f32));
        // Built in the air, then set down on whatever slope is there.
        let at = DVec3::new(x, ground + 1.0, z);
        let substeps = self.phys.settings.substeps;
        self.phys.settings.substeps = COARSEST;
        let built = Vehicle::spawn(&mut self.phys, kind, at, heading, DT, group);
        self.phys.settings.substeps = substeps;
        let vehicle = built?;
        // Skinned looks are given in the world as built: skinned before the vehicle moves.
        let parts = ride::parts(&self.phys, vehicle.looks());
        // Clear of what stands there: the solver throws what is set down inside another body.
        if !vehicle.set_down_clear(
            &mut self.phys,
            &crate::sets::borrego::rocks::OnTop(world),
            spots((x, z), heading),
        ) {
            vehicle.remove(&mut self.phys);
            return Err(xpbd::Error::NoRoom);
        }
        let focus = vehicle.focus_body();
        self.add(Thing {
            bodies: Vec::new(),
            parts,
            focus,
            ride: Some(Ride { vehicle }),
            street: false,
        });
        Ok(focus)
    }

    /// The vehicle named by its focus body.
    pub fn ride(&self, focus: BodyId) -> Option<&Ride> {
        self.things.iter().find(|t| t.focus == focus)?.ride.as_ref()
    }

    /// The vehicle named by its focus body, with the solver and its parts, to change it between
    /// steps (getting on and off, setting it down). Poses are taken again afterwards by
    /// `moved`.
    pub fn ride_mut(
        &mut self,
        focus: BodyId,
    ) -> Option<(&mut Ride, &mut xpbd::Sim, &mut Vec<Part>)> {
        let t = self.things.iter_mut().find(|t| t.focus == focus)?;
        Some((t.ride.as_mut()?, &mut self.phys, &mut t.parts))
    }

    /// Says bodies were moved, added or removed between steps, so drawing does not blend from
    /// where they were. Parts left with no body (a rider who got off) join the removed things'
    /// looks, kept while the replay can still show them.
    pub fn moved(&mut self) {
        for t in &mut self.things {
            let (kept, gone): (Vec<Part>, Vec<Part>) =
                t.parts.drain(..).partition(|p| p.drawn(&self.phys));
            t.parts = kept;
            if !gone.is_empty() {
                self.retired.push((self.time, gone));
            }
        }
        self.recapture();
    }

    /// The solver and the parts of the thing named by `focus`, to change it between steps.
    pub fn thing_mut(&mut self, focus: BodyId) -> Option<(&mut xpbd::Sim, &mut Vec<Part>)> {
        let t = self.things.iter_mut().find(|t| t.focus == focus)?;
        Some((&mut self.phys, &mut t.parts))
    }

    /// Everything going about the world that can hit the town: each vehicle or test object, and
    /// each rider thrown from one.
    pub fn movers(&self) -> impl Iterator<Item = BodyId> + '_ {
        self.things
            .iter()
            .filter(|t| !t.street)
            .flat_map(|t| std::iter::once(t.focus).chain(t.ride.as_ref().and_then(Ride::chased)))
    }

    /// Every vehicle, by its focus body.
    pub fn rides(&self) -> impl Iterator<Item = (BodyId, &Ride)> {
        self.things
            .iter()
            .filter_map(|t| Some((t.focus, t.ride.as_ref()?)))
    }

    /// Each running engine, by vehicle kind, with where it is.
    pub fn engines(&self) -> impl Iterator<Item = (vehicles::Kind, EngineNote, DVec3)> + '_ {
        self.rides()
            .filter_map(|(focus, r)| Some((r.kind(), r.engine()?, self.phys.body(focus)?.position)))
    }

    /// Spawns a test object, lifted clear of anything it would lie in. Returns its bodies.
    pub fn spawn(
        &mut self,
        kind: Kind,
        at: DVec3,
        heading: f64,
        velocity: DVec3,
    ) -> Result<Vec<BodyId>, xpbd::Error> {
        let group = self.new_group();
        let prop = props::spawn(&mut self.phys, kind, group, at, heading, velocity)?;
        let bodies = prop.bodies.clone();
        for _ in 0..TRIES {
            if !self.phys.overlapping(&bodies) {
                break;
            }
            for &id in &bodies {
                if let Some(b) = self.phys.body_mut(id) {
                    b.position.y += 0.5;
                }
            }
        }
        if self.phys.overlapping(&bodies) {
            for &id in &bodies {
                self.phys.remove_body(id);
            }
            return Err(xpbd::Error::NoRoom);
        }
        self.add(prop.into());
        Ok(bodies)
    }

    /// Spawns a test object dropped `height` above the ground at (x, z).
    pub fn drop_on(
        &mut self,
        world: &World,
        kind: Kind,
        (x, z): (f64, f64),
        height: f64,
        heading: f64,
        velocity: DVec3,
    ) -> Result<Vec<BodyId>, xpbd::Error> {
        let ground = f64::from(world.height(x as f32, z as f32));
        let at = DVec3::new(x, ground + props::reach_below(kind) + height, z);
        self.spawn(kind, at, heading, velocity)
    }

    /// One fixed step: the vehicles drive (the one named by `driven` with `controls`, the rest
    /// with nothing asked), the solver steps, then dust, trails, sound and the replay take in
    /// what happened. `ear` is where the listener is.
    pub fn step(&mut self, world: &World, controls: &Controls, driven: Option<BodyId>, ear: DVec3) {
        // The ground under every moving collider, as far as it can reach in the step.
        let areas: Vec<(DVec2, DVec2)> = self
            .phys
            .bodies()
            .filter(|(_, b)| b.is_dynamic())
            .filter_map(|(_, b)| {
                let c = b.collider.as_ref()?;
                let r = c.shape.bounding_radius() + c.offset.length();
                let reach =
                    r + (b.velocity.length() + b.angular_velocity.length() * r) * DT * 2.0 + 0.1;
                let at = DVec2::new(b.position.x, b.position.z);
                Some((at - reach, at + reach))
            })
            .collect();
        self.heights.prepare(&|x, z| world.height(x, z), &areas);
        let ground = Desert {
            world,
            near: Some(&self.heights),
        };
        if self.steps.is_multiple_of(ROCKS_EVERY) {
            let movers: Vec<DVec3> = self
                .phys
                .bodies()
                .filter(|(id, b)| b.is_dynamic() && !self.brush.owns(*id))
                .map(|(_, b)| b.position)
                .collect();
            self.obstacles.update(&mut self.phys, world, &movers);
            let movers: Vec<(DVec3, DVec3)> = self
                .movers()
                .filter_map(|id| self.phys.body(id))
                .map(|b| (b.position, b.velocity))
                .collect();
            self.brush
                .update(&mut self.phys, world, &movers, self.time, DT);
        }
        for t in &mut self.things {
            if let Some(r) = &mut t.ride {
                let c = if driven == Some(t.focus) {
                    *controls
                } else {
                    Controls::default()
                };
                if let Err(e) = r.drive(&mut self.phys, &ground, &c, DT)
                    && !self.complained
                {
                    eprintln!("a vehicle could not drive: {e}");
                    self.complained = true;
                }
            }
        }
        if let Err(e) = self.phys.step(DT, Some(&ground)) {
            if !self.complained {
                eprintln!("the physics refused a step: {e}");
                self.complained = true;
            }
            return;
        }
        self.time += DT;
        // Removed things' looks go once the replay can no longer reach back to them.
        let time = self.time;
        self.retired
            .retain(|(gone, _)| time - gone <= crate::sets::borrego::replay::SECONDS);
        let mut touches = fx::touches(&self.phys, world, DT);
        // Plants pressed onto the ground leave no trail of their own.
        touches.retain(|t| !self.brush.owns(t.body));
        self.fx.after_step(&touches, world, self.time, DT);
        let level = |p: DVec3| heard_level(p.distance(ear));
        let rustle = self
            .brush
            .after_step(&self.phys, &mut self.fx, &level, self.time, DT);
        self.heard.brush = rustle.brush / FULL_BRUSH;
        self.heard.twig += rustle.snap;
        self.listen(&touches, ear);
        self.prev = std::mem::replace(&mut self.now, Poses::capture(&self.phys));
        self.recorder.record(self.time, &self.now);
        self.steps = self.steps.wrapping_add(1);
        let broken = &self.phys.events().broken_beams;
        if !broken.is_empty() || self.steps.is_multiple_of(WEAR_EVERY) {
            for t in &mut self.things {
                for p in &mut t.parts {
                    p.wear(&self.now, broken, self.time);
                }
            }
        }
    }

    /// Adds what the last step made heard, each sound by its distance from `ear`.
    fn listen(&mut self, touches: &[fx::Touch], ear: DVec3) {
        let level = |p: DVec3| heard_level(p.distance(ear));
        let mut scrub = 0.0f32;
        let mut hard = 0.0f32;
        let mut roll = 0.0f32;
        for t in touches {
            let l = level(t.point);
            let s = t.scrub_power() / FULL_SCRUB * l;
            scrub += s;
            hard += s * t.ground.map_or(0.0, |g| g.hard);
            roll = roll.max(t.rolling() * l);
        }
        // Blows between bodies as well as on the ground.
        let hit: f64 = self
            .phys
            .contacts()
            .iter()
            .filter(|c| c.approach_speed > 0.5)
            // Twigs brushing past rustle instead (`brush`).
            .filter(|c| !self.brush.owns(c.a) && !self.brush.owns(c.b))
            .map(|c| c.impulse * c.approach_speed / FULL_HIT * f64::from(level(c.point)))
            .sum();
        let snap: f32 = self
            .phys
            .events()
            .broken_beams
            .iter()
            .filter_map(|b| self.phys.body(b.a))
            .map(|b| level(b.position))
            .sum();
        let h = &mut self.heard;
        // Steady sounds keep the step's value; events add up until the sound takes them.
        h.scrub = scrub;
        h.hard = if scrub > 0.0 { hard / scrub } else { h.hard };
        h.roll = roll;
        h.hit += hit as f32;
        h.snap += snap;
    }

    /// What was heard since last asked.
    pub fn take_heard(&mut self) -> Heard {
        let h = self.heard;
        self.heard.hit = 0.0;
        self.heard.snap = 0.0;
        self.heard.twig = 0.0;
        h
    }

    /// Every body's pose drawn `alpha` of the way into the next step.
    pub fn poses_at(&self, alpha: f32) -> Poses {
        self.prev.blend(&self.now, f64::from(alpha))
    }

    /// This frame's meshes: every thing (and every removed one the replay may still show) and
    /// flying grain as drawn with `poses` at simulation time `time` (the carried meshes placed,
    /// the rest laid out), then the trails and dust as seen from `eye`.
    pub fn frame(&self, poses: &Poses, time: f64, eye: glam::Vec3, out: &mut Drawn) {
        let Drawn {
            solids,
            carried,
            bent,
            effects,
            stems,
            trampled,
        } = out;
        self.brush.draw(
            poses,
            time,
            eye,
            crate::sets::borrego::render::PLANT_REACH,
            stems,
            trampled,
        );
        solids.clear();
        carried.clear();
        bent.clear();
        effects.clear();
        let parts: Vec<&Part> = self
            .things
            .iter()
            .map(|t| &t.parts)
            .chain(self.retired.iter().map(|(_, p)| p))
            .flatten()
            .filter(|p| match p.placed(poses) {
                Some(placed) => {
                    carried.push(placed);
                    false
                }
                None => match p.bent(poses, time) {
                    Some(b) => {
                        bent.push(b);
                        false
                    }
                    // Laid out on the CPU.
                    None => true,
                },
            })
            .collect();
        // Shared out between threads in runs of about equal size, kept in order, so the mesh is
        // the same however many threads drew it.
        let total: usize = parts.iter().map(|p| p.size()).sum();
        let threads = crate::sets::borrego::cores().min(MESH_THREADS).min(total / MESH_RUN + 1);
        let share = total.div_ceil(threads).max(1);
        let mut runs: Vec<&[&Part]> = Vec::with_capacity(threads);
        let (mut start, mut sum) = (0, 0);
        for (i, p) in parts.iter().enumerate() {
            sum += p.size();
            if sum >= share && runs.len() + 1 < threads {
                runs.push(parts.get(start..=i).unwrap_or_default());
                (start, sum) = (i + 1, 0);
            }
        }
        if start < parts.len() {
            runs.push(parts.get(start..).unwrap_or_default());
        }
        let draw = |run: &[&Part], out: &mut Vec<Vertex>| {
            for p in run {
                p.draw(poses, time, out);
            }
        };
        match runs.split_first() {
            Some((first, rest)) if !rest.is_empty() => std::thread::scope(|s| {
                // A run no thread could be started for is drawn here, after the first.
                let jobs: Vec<Result<_, &[&Part]>> = rest
                    .iter()
                    .map(|run| {
                        std::thread::Builder::new()
                            .spawn_scoped(s, move || {
                                let mut out = Vec::new();
                                draw(run, &mut out);
                                out
                            })
                            .map_err(|_| *run)
                    })
                    .collect();
                draw(first, solids);
                for job in jobs {
                    match job {
                        // A thread that panicked leaves its parts undrawn this frame.
                        Ok(job) => {
                            if let Ok(out) = job.join() {
                                solids.extend_from_slice(&out);
                            }
                        }
                        Err(run) => draw(run, solids),
                    }
                }
            }),
            _ => draw(&parts, solids),
        }
        self.fx.draw_grains(solids);
        self.fx.draw_blended(eye, effects);
    }

    pub fn things(&self) -> usize {
        self.things.len()
    }
}

/// The crash demo: test objects dropped and thrown together on the ground ahead of
/// (x, z) along `heading` (radians, 0 looking north), so trails, dust, a dented truss and a
/// ragdoll show within a few seconds.
pub fn crash_demo(
    sim: &mut Sim,
    world: &World,
    (x, z): (f64, f64),
    heading: f64,
) -> Result<(), xpbd::Error> {
    // Forward and right of the heading, on the level.
    let fwd = DVec3::new(heading.sin(), 0.0, -heading.cos());
    let right = DVec3::new(heading.cos(), 0.0, heading.sin());
    let at = |f: f64, r: f64| (x + fwd.x * f + right.x * r, z + fwd.z * f + right.z * r);
    // The block stands across the way; the truss is thrown broadside into its corner, so it
    // wraps round it as a frame round a post.
    sim.drop_on(
        world,
        Kind::Block,
        at(7.0, 0.0),
        -0.3,
        -heading,
        DVec3::ZERO,
    )?;
    let along = -heading + std::f64::consts::FRAC_PI_2;
    sim.drop_on(world, Kind::Truss, at(4.0, 1.2), 0.5, -heading, fwd * 11.0)?;
    sim.drop_on(
        world,
        Kind::Crate,
        at(5.0, -1.8),
        3.0,
        -heading + 0.4,
        right * 0.5,
    )?;
    // The wheels thrown in from the left, spinning faster than they roll so they roost.
    let axle = sim.drop_on(
        world,
        Kind::Axle,
        at(3.5, -4.5),
        // Clear of the ground across a slope of up to about 30°, so neither wheel starts in it.
        0.35,
        along - 0.6,
        fwd * 2.0 + right * 3.5,
    )?;
    spin_wheels(sim, &axle, 40.0);
    // The ragdoll last, so the chase camera follows it: thrown in from the right, tumbling.
    sim.drop_on(
        world,
        Kind::Ragdoll,
        at(3.5, 3.5),
        1.0,
        -heading,
        -right * 4.5 + DVec3::Y * 2.0,
    )?;
    Ok(())
}

/// Spins the wheels of an axle spawned as `bodies` (the axle first) about their own axle.
fn spin_wheels(sim: &mut Sim, bodies: &[BodyId], rate: f64) {
    for id in bodies.iter().skip(1) {
        if let Some(b) = sim.phys.body_mut(*id) {
            // The wheel's axle is its local X; turning about it, the bottom moves backwards
            // against the throw, so it digs.
            let axis = b.rotation * DVec3::X;
            let forward = b.velocity.normalize_or_zero();
            let sign = if axis.cross(DVec3::Y).dot(forward) > 0.0 {
                1.0
            } else {
                -1.0
            };
            b.angular_velocity = axis * rate * sign;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn steps_follow_real_time_whatever_the_frame_rate() {
        for fps in [30u32, 60, 144, 1000] {
            let mut clock = clock();
            let frame = Duration::from_secs(1) / fps;
            let steps: u32 = (0..fps * 5).map(|_| clock.advance(frame)).sum();
            let want = RATE * 5;
            assert!(
                steps.abs_diff(want) <= 1,
                "{fps} fps ran {steps} steps, want {want}"
            );
        }
    }

    /// The triangles drawn with the poses recorded at `time`, laid out or carried.
    fn triangles_at(sim: &Sim, time: f64) -> usize {
        let poses = sim.recorder.at(time).unwrap();
        let mut drawn = Drawn::default();
        sim.frame(&poses, time, glam::Vec3::ZERO, &mut drawn);
        drawn.triangles()
    }

    /// A thing spawned where another is (a second ragdoll or crate dropped on the first) is
    /// set down clear of it, lifted until it lies in nothing; and the spots offered for a
    /// vehicle go on ahead of the one wanted, the way it faces.
    #[test]
    fn a_thing_spawned_where_another_is_is_set_down_clear() {
        for kind in [Kind::Ragdoll, Kind::Crate] {
            let mut sim = Sim::default();
            let first = sim.spawn(kind, DVec3::Y, 0.0, DVec3::ZERO).unwrap();
            let second = sim.spawn(kind, DVec3::Y, 0.0, DVec3::ZERO).unwrap();
            assert!(!sim.phys.overlapping(&second), "{kind:?} lies in the first");
            let height = |ids: &[BodyId]| sim.phys.body(ids[0]).unwrap().position.y;
            assert!(height(&second) > height(&first), "{kind:?} was not lifted");
        }
        let north: Vec<_> = spots((10.0, 20.0), 0.0).collect();
        assert_eq!(north[0], ((10.0, 20.0), 0.0));
        assert_eq!(north[2], ((10.0, 14.0), 0.0));
        assert_eq!(north.len(), 8);
    }

    #[test]
    fn two_things_of_one_kind_collide_with_each_other() {
        let mut sim = Sim::default();
        let a = sim
            .spawn(Kind::Ragdoll, DVec3::ZERO, 0.0, DVec3::ZERO)
            .unwrap();
        let b = sim
            .spawn(Kind::Ragdoll, DVec3::X, 0.0, DVec3::ZERO)
            .unwrap();
        let filter = |id: &BodyId| {
            sim.phys
                .body(*id)
                .unwrap()
                .collider
                .as_ref()
                .unwrap()
                .filter
        };
        let (fa, fa2, fb) = (filter(&a[0]), filter(&a[1]), filter(&b[0]));
        assert!(!fa.allows(&fa2), "a ragdoll's own parts collide");
        assert!(fa.allows(&fb), "two ragdolls pass through each other");
    }

    #[test]
    fn the_replay_still_draws_things_removed_since() {
        let mut sim = Sim::default();
        let at = |i: usize| DVec3::new(i as f64 * 2.0, 1.0, 0.0);
        let one = sim.spawn(Kind::Crate, at(0), 0.0, DVec3::ZERO).unwrap();
        sim.recorder.record(0.0, &Poses::capture(&sim.phys));
        let crate_triangles = triangles_at(&sim, 0.0);
        assert!(crate_triangles > 0);
        // Enough more that the first is removed.
        for i in 1..=MOST_THINGS {
            sim.spawn(Kind::Crate, at(i), 0.0, DVec3::ZERO).unwrap();
        }
        sim.recorder.record(1.0, &Poses::capture(&sim.phys));
        assert!(
            sim.phys.body(one[0]).is_none(),
            "the first crate is still there"
        );
        assert_eq!(triangles_at(&sim, 0.0), crate_triangles);
        assert_eq!(triangles_at(&sim, 1.0), crate_triangles * MOST_THINGS);
    }

    #[test]
    fn parts_left_with_no_body_go_but_the_replay_still_shows_them() {
        let mut sim = Sim::default();
        let doll = sim
            .spawn(Kind::Ragdoll, DVec3::Y, 0.0, DVec3::ZERO)
            .unwrap();
        sim.recorder.record(0.0, &Poses::capture(&sim.phys));
        let whole = triangles_at(&sim, 0.0);
        // Its bodies taken out between steps, as a rider getting off is.
        for id in doll {
            sim.phys.remove_body(id);
        }
        sim.moved();
        assert!(sim.things.iter().all(|t| t.parts.is_empty()));
        assert_eq!(triangles_at(&sim, 0.0), whole);
        assert_eq!(sim.retired.len(), 1);
    }

    #[test]
    fn a_stall_runs_a_bounded_number_of_steps() {
        let mut clock = clock();
        let steps = clock.advance(Duration::from_secs(10));
        assert!(steps <= MAX_STEPS);
        assert!((0.0..1.0).contains(&clock.blend()));
    }
}
