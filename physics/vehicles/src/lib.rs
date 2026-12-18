//! The dirt bike, the dune buggy and a road coupé as soft bodies on `xpbd`, with their rider and
//! driver as ragdolls (the buggy and the coupé are two plans for one builder, `car.rs`). No graphics: `Vehicle::looks` says what to draw, bound to the bodies it moves with.
//! See README.md here and games/borrego/docs/architecture.md, `vehicles`.
//!
//! Each step: `vehicle.drive(&mut sim, &ground, &controls, dt)`, then `sim.step(dt, Some(&ground))`.
//! `drive` reads what the last step did (tyre contacts, impacts, broken parts) into
//! `telemetry()`, and sets the forces and drives for the next one.

pub mod bike;
pub mod body;
pub mod buggy;
pub mod car;
pub mod chain;
pub mod coupe;
pub mod engine;
pub mod keys;
pub mod look;
pub mod rider;
pub mod rig;
pub mod suspension;
pub mod tyre;
pub mod wheel;

use xpbd::{BodyId, DQuat, DVec3, Error, Sim};

pub use look::{Look, Mesh};
pub use tyre::Contact;

/// What the player asks for, each step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// -1 (left) to 1 (right).
    pub steer: f64,
    /// Bike only: the rider's weight, -1 (back) to 1 (forward).
    pub lean: f64,
    /// Turns the starter while the engine is dead.
    pub start: bool,
}

/// What the ground gives a tyre, from `borrego-world`'s Surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    /// Most pull per newton of load.
    pub grip: f64,
    /// How stiffly the pull builds with slip: 1 on hard-packed earth.
    pub firmness: f64,
    /// Rolling resistance per newton of load.
    pub rolling: f64,
}

impl Grip {
    /// Hard-packed earth.
    pub const FIRM: Grip = Grip {
        grip: 1.0,
        firmness: 1.0,
        rolling: 0.025,
    };
}

/// The ground the vehicles drive on: the solver's terrain and what its surface gives a tyre.
/// The game implements it over `borrego-world`, so this crate needs neither `borrego-world` nor its types.
pub trait Ground: xpbd::Terrain {
    fn grip(&self, x: f64, z: f64) -> Grip;
}

/// A flat plane that grips like hard earth, or like `grip`: a test ground.
#[derive(Debug, Clone, Copy)]
pub struct Flat {
    pub plane: xpbd::Plane,
    pub grip: Grip,
}

impl Flat {
    pub fn new(height: f64) -> Flat {
        Flat {
            plane: xpbd::Plane {
                point: DVec3::new(0.0, height, 0.0),
                normal: DVec3::Y,
                material: xpbd::Material::new(0.9, 0.8, 0.1),
            },
            grip: Grip::FIRM,
        }
    }
}

impl xpbd::Terrain for Flat {
    fn height(&self, at: DVec3) -> f64 {
        self.plane.height(at)
    }
    fn sample(&self, at: DVec3) -> (f64, DVec3) {
        self.plane.sample(at)
    }
    fn material(&self, at: DVec3) -> xpbd::Material {
        self.plane.material(at)
    }
}

impl Ground for Flat {
    fn grip(&self, _x: f64, _z: f64) -> Grip {
        self.grip
    }
}

/// Smoothstep: 0 below `lo`, 1 above `hi`, eased between.
pub(crate) fn smooth(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bike,
    Buggy,
    /// A rear-driven road coupé (`coupe.rs`).
    Coupe,
}

/// A hit on the vehicle or its rider in the last step, for sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    pub point: DVec3,
    /// Closing speed (m/s).
    pub speed: f64,
    /// Whether the rider's body took it.
    pub rider: bool,
}

/// What the vehicle did in the last step.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Telemetry {
    /// Forward speed (m/s).
    pub speed: f64,
    pub rpm: f64,
    /// 1 and up; 0 in reverse.
    pub gear: usize,
    pub running: bool,
    /// Throttle opening and crank load (share of peak), and whether the limiter cut: for sound.
    pub opening: f64,
    pub load: f64,
    pub cut: bool,
    /// The limiter (rpm) and firings per two turns: for the synthesiser.
    pub limit: f64,
    pub cylinders: f64,
    /// Each wheel's contact, front first (bike: front, rear; buggy: front left, front right,
    /// rear left, rear right); None in the air or once the wheel has come off.
    pub wheels: Vec<Option<Contact>>,
    /// Each wheel's centre, spin (rad/s, forward +) and radius: for trails and roost.
    pub hubs: Vec<(DVec3, f64, f64)>,
    pub impacts: Vec<Impact>,
    /// Beams that snapped in the last step.
    pub broken: usize,
    /// Whether the rider is still aboard.
    pub ridden: bool,
}

/// A vehicle in a sim: its parts, rider and state.
#[derive(Debug, Clone)]
pub struct Vehicle {
    pub kind: Kind,
    body: Body,
    /// Every body it put in the sim, rider included; its joints and beams go with them.
    bodies: Vec<BodyId>,
    looks: Vec<Look>,
    telemetry: Telemetry,
    /// What a rider seated later is built for: the collision group and the substep (s).
    group: u32,
    h: f64,
    /// The focus body's pose in the vehicle's own frame as built, from which the frame is
    /// found again however the vehicle has since moved.
    home: (DVec3, DQuat),
}

#[derive(Debug, Clone)]
enum Body {
    Bike(Box<bike::Bike>),
    Car(Box<car::Car>),
}

impl Vehicle {
    /// Puts a vehicle of `kind` with its rider in `sim`, its origin (on the ground midway between
    /// the axles) at `at`, facing `heading` radians round from -Z (towards -X for a quarter
    /// turn). Beam stiffness is chosen for steps of `dt` at the sim's current substep count:
    /// spawn under the coarsest substep count the game will run. Every collider of the vehicle
    /// and its rider is in collision `group` (nonzero, one per vehicle), so its own parts never
    /// collide with each other and two vehicles always do.
    pub fn spawn(
        sim: &mut Sim,
        kind: Kind,
        at: DVec3,
        heading: f64,
        dt: f64,
        group: u32,
    ) -> Result<Vehicle, Error> {
        let plan = match kind {
            Kind::Bike => None,
            Kind::Buggy => Some(buggy::plan()),
            Kind::Coupe => Some(coupe::plan()),
        };
        Vehicle::build(sim, kind, plan, at, heading, dt, group)
    }

    /// The same for a four-wheeler built from `plan` (the buggy's or the coupé's with numbers
    /// changed, or another car altogether).
    pub fn spawn_car(
        sim: &mut Sim,
        kind: Kind,
        plan: car::Plan,
        at: DVec3,
        heading: f64,
        dt: f64,
        group: u32,
    ) -> Result<Vehicle, Error> {
        Vehicle::build(sim, kind, Some(plan), at, heading, dt, group)
    }

    fn build(
        sim: &mut Sim,
        kind: Kind,
        plan: Option<car::Plan>,
        at: DVec3,
        heading: f64,
        dt: f64,
        group: u32,
    ) -> Result<Vehicle, Error> {
        if group == 0 {
            return Err(Error::OutOfRange("collision group", 0.0));
        }
        if !(dt.is_finite() && dt > 0.0) {
            return Err(Error::OutOfRange("time step", dt));
        }
        if !(at.is_finite() && heading.is_finite()) {
            return Err(Error::NotFinite("spawn pose"));
        }
        let mut rig = rig::Rig::new(sim, at, heading, group, dt);
        let built = match plan {
            None => bike::Bike::build(&mut rig).map(|b| Body::Bike(Box::new(b))),
            Some(plan) => car::Car::build(&mut rig, plan).map(|b| Body::Car(Box::new(b))),
        };
        let body = rig.or_undo(built)?;
        let (h, turn) = (rig.h, rig.turn);
        let mut v = Vehicle {
            kind,
            body,
            bodies: rig.bodies,
            looks: rig.looks,
            telemetry: Telemetry::default(),
            group,
            h,
            home: (DVec3::ZERO, DQuat::IDENTITY),
        };
        let (p, r) = v.focus(sim).ok_or(Error::NotFinite("vehicle focus"))?;
        v.home = (turn.inverse() * (p - at), turn.inverse() * r);
        v.telemetry.ridden = true;
        Ok(v)
    }

    /// Takes the vehicle and its rider out of the sim.
    pub fn remove(self, sim: &mut Sim) {
        for b in self.bodies {
            sim.remove_body(b);
        }
    }

    /// Reads the last step and sets up the next: call before each `sim.step`.
    pub fn drive(
        &mut self,
        sim: &mut Sim,
        ground: &dyn Ground,
        controls: &Controls,
        dt: f64,
    ) -> Result<(), Error> {
        if !(dt.is_finite() && dt > 0.0) {
            return Err(Error::OutOfRange("time step", dt));
        }
        let c = Controls {
            throttle: finite_or_zero(controls.throttle).clamp(0.0, 1.0),
            brake: finite_or_zero(controls.brake).clamp(0.0, 1.0),
            steer: finite_or_zero(controls.steer).clamp(-1.0, 1.0),
            lean: finite_or_zero(controls.lean).clamp(-1.0, 1.0),
            start: controls.start,
        };
        match &mut self.body {
            Body::Bike(b) => b.drive(sim, ground, &c, dt)?,
            Body::Car(b) => b.drive(sim, ground, &c, dt)?,
        }
        self.observe(sim);
        Ok(())
    }

    fn observe(&mut self, sim: &Sim) {
        let mut t = std::mem::take(&mut self.telemetry);
        t.wheels.clear();
        t.hubs.clear();
        t.impacts.clear();
        let (speed, engine, rider) = match &self.body {
            Body::Bike(b) => (b.speed(sim), &b.engine, b.rider.as_ref()),
            Body::Car(b) => (b.speed(sim), &b.engine, b.driver.as_ref()),
        };
        t.speed = speed;
        t.rpm = engine.revs;
        t.gear = engine.gear;
        t.running = engine.running;
        t.opening = engine.opening();
        t.load = engine.load();
        t.cut = engine.cut();
        t.limit = engine.spec.limit;
        t.cylinders = engine.spec.cylinders;
        t.ridden = rider.is_some_and(|r| !r.thrown) || self.unmanned();
        for w in self.wheels() {
            t.wheels.push(w.tyre.contact.filter(|_| w.attached(sim)));
            let centre = sim.body(w.rim).map_or(DVec3::ZERO, |b| b.position);
            t.hubs.push((centre, w.spin(sim), w.spec.tyre.radius));
        }
        let rider_bodies: &[BodyId] = rider.map_or(&[], |r| &r.bodies);
        let mine = |id: BodyId| self.bodies.contains(&id);
        for k in sim.contacts() {
            if k.approach_speed > 1.5 && (mine(k.a) || mine(k.b)) {
                t.impacts.push(Impact {
                    point: k.point,
                    speed: k.approach_speed,
                    rider: rider_bodies.contains(&k.a) || rider_bodies.contains(&k.b),
                });
            }
        }
        t.broken = sim
            .events()
            .broken_beams
            .iter()
            .filter(|b| mine(b.a) || mine(b.b))
            .count();
        self.telemetry = t;
    }

    /// Sets the vehicle and rider rolling at `speed` (m/s) along its own forward, wheels
    /// turning to match: a rolling start.
    pub fn launch(&self, sim: &mut Sim, speed: f64) {
        let Some((_, rot)) = self.focus(sim) else {
            return;
        };
        let forward = rot * DVec3::NEG_Z;
        for &id in &self.bodies {
            if let Some(b) = sim.body_mut(id) {
                b.velocity = forward * speed;
                b.angular_velocity = DVec3::ZERO;
            }
        }
        for w in self.wheels() {
            let spin = -(rot * DVec3::X) * (speed / w.spec.tyre.radius);
            for id in [w.hub, w.rim] {
                if let Some(b) = sim.body_mut(id) {
                    b.angular_velocity = spin;
                }
            }
        }
    }

    pub fn telemetry(&self) -> &Telemetry {
        &self.telemetry
    }

    /// What to draw, bound to the bodies it moves with: the vehicle and its rider now.
    pub fn looks(&self) -> &[Look] {
        &self.looks
    }

    /// Every body the vehicle and rider own.
    pub fn bodies(&self) -> &[BodyId] {
        &self.bodies
    }

    /// The body a chase camera follows: the bike's engine, the buggy's floor.
    pub fn focus_body(&self) -> BodyId {
        match &self.body {
            Body::Bike(b) => b.engine_body,
            Body::Car(b) => b.floor,
        }
    }

    /// The focus body's pose.
    pub fn focus(&self, sim: &Sim) -> Option<(DVec3, DQuat)> {
        sim.body(self.focus_body())
            .map(|b| (b.position, b.rotation))
    }

    /// The vehicle's own frame as it stands now: where its origin is (on the ground midway
    /// between the axles, as built) and how it is turned, read from the focus body.
    pub fn frame(&self, sim: &Sim) -> Option<(DVec3, DQuat)> {
        let (p, r) = self.focus(sim)?;
        let turn = r * self.home.1.inverse();
        Some((p - turn * self.home.0, turn))
    }

    /// Which way the vehicle faces, as a spawn heading: radians round from -Z towards -X.
    pub fn heading(&self, sim: &Sim) -> Option<f64> {
        let (_, turn) = self.frame(sim)?;
        let f = turn * DVec3::NEG_Z;
        Some((-f.x).atan2(-f.z))
    }

    /// Sets the vehicle down (`place`) at the first of `spots` (each (x, z) and a heading) where
    /// no part of it lies in anything else, and says whether there was one. With none it is
    /// left at the last spot, lying in something: the solver throws what is set down inside
    /// another body, so the game takes it away again, or leaves it where it was.
    pub fn set_down_clear(
        &self,
        sim: &mut Sim,
        ground: &dyn xpbd::Terrain,
        spots: impl IntoIterator<Item = ((f64, f64), f64)>,
    ) -> bool {
        spots.into_iter().any(|(at, heading)| {
            self.place(sim, ground, at, heading);
            !sim.overlapping(&self.bodies)
        })
    }

    /// Stands the vehicle up with a rider on it (`place`, then `mount`) at the first of `spots`
    /// where neither lies in anything, and returns the rider's looks. A rider sits where the
    /// vehicle alone may be clear, so the two are asked about together. With no spot clear, or
    /// no rider to be had, the vehicle is put back exactly as it lay, nobody on it, and the
    /// error says which.
    pub fn stand_up_clear(
        &mut self,
        sim: &mut Sim,
        ground: &dyn xpbd::Terrain,
        spots: impl IntoIterator<Item = ((f64, f64), f64)>,
    ) -> Result<Vec<Look>, Error> {
        self.dismount(sim);
        let pose = |b: &xpbd::Body| (b.position, b.rotation, b.velocity, b.angular_velocity);
        let lay: Vec<_> = self
            .bodies
            .iter()
            .filter_map(|id| Some((*id, pose(sim.body(*id)?))))
            .collect();
        let mut spots = spots.into_iter();
        let mounted = match spots.next() {
            Some((at, heading)) => {
                self.place(sim, ground, at, heading);
                self.mount(sim)
            }
            None => Err(Error::NoRoom),
        };
        let stood = mounted.and_then(|looks| {
            let clear = !sim.overlapping(&self.bodies) || self.set_down_clear(sim, ground, spots);
            clear.then_some(looks).ok_or(Error::NoRoom)
        });
        if stood.is_err() {
            self.dismount(sim);
            for (id, (position, rotation, velocity, angular_velocity)) in lay {
                if let Some(b) = sim.body_mut(id) {
                    b.position = position;
                    b.rotation = rotation;
                    b.velocity = velocity;
                    b.angular_velocity = angular_velocity;
                }
            }
        }
        stood
    }

    /// Moves the vehicle and its rider rigidly to stand at (x, z), facing `heading`, at rest,
    /// along the ground under its wheels (`lay`), set down with its lowest point just clear of
    /// `ground`. Nothing is bent or mended: dents and bent parts come along as they are, and
    /// parts knocked off stay where they lie. Picking a fallen vehicle up.
    pub fn place(&self, sim: &mut Sim, ground: &dyn xpbd::Terrain, at: (f64, f64), heading: f64) {
        /// How far above the ground it is set down (m).
        const CLEAR: f64 = 0.02;
        self.lay(sim, ground, at, heading);
        let held = self.held(sim);
        let gap = held
            .iter()
            .filter_map(|id| sim.body(*id))
            .filter_map(lowest_point)
            .map(|p| p.y - ground.height(p))
            .fold(f64::INFINITY, f64::min);
        if gap.is_finite() {
            for &id in &held {
                if let Some(b) = sim.body_mut(id) {
                    b.position.y += CLEAR - gap;
                }
            }
        }
    }

    /// Moves the vehicle and its rider rigidly to stand at (x, z), facing `heading`, at rest, on
    /// the plane fitted through the ground under its wheels: a four-wheeler leans to the
    /// ground both ways, as it stands on it; a bike pitches with the ground along its wheels but
    /// stays upright across it, as its rider holds it. (Stood level, on a hill it dropped onto
    /// its downhill wheels, or stood in the hill.) One built standing on level ground is left as
    /// it stands.
    pub fn lay(&self, sim: &mut Sim, ground: &dyn xpbd::Terrain, (x, z): (f64, f64), heading: f64) {
        let Some((origin, turn)) = self.frame(sim) else {
            return;
        };
        let at = DVec3::new(x, ground.height(DVec3::new(x, origin.y, z)), z);
        let level = DQuat::from_rotation_y(heading);
        // The ground's rise under the wheels, ahead and to the right, where they stand level.
        let (ahead, right) = (level * DVec3::NEG_Z, level * DVec3::X);
        // (Its wheels' rims: where it stands on the ground.)
        let under: Vec<DVec3> = self
            .wheels()
            .iter()
            .filter_map(|w| sim.body(w.rim))
            .map(|b| {
                let p = at + level * (turn.inverse() * (b.position - origin));
                p.with_y(ground.height(p))
            })
            .collect();
        let n = under.len().max(1) as f64;
        let height = under.iter().map(|p| p.y).sum::<f64>() / n;
        // The ground's rise along `along` fitted through the wheels, and how far from their
        // middle the origin stands along it.
        let rise = |along: DVec3| {
            let mid = under.iter().map(|p| p.dot(along)).sum::<f64>() / n;
            let (mut sxy, mut sxx) = (0.0, 0.0);
            for p in &under {
                let d = p.dot(along) - mid;
                sxy += d * (p.y - height);
                sxx += d * d;
            }
            (
                if sxx > 1e-6 { sxy / sxx } else { 0.0 },
                at.dot(along) - mid,
            )
        };
        let (pitch, ahead_of) = rise(ahead);
        let (roll, right_of) = if self.bike().is_some() {
            (0.0, 0.0)
        } else {
            rise(right)
        };
        // On the plane through the ground under its wheels, not the ground at its origin: on a
        // crest or in a dip its wheels start on the ground.
        let at = if under.is_empty() {
            at
        } else {
            at.with_y(height + pitch * ahead_of + roll * right_of)
        };
        let up = (right + DVec3::Y * roll)
            .cross(ahead + DVec3::Y * pitch)
            .normalize_or(DVec3::Y);
        let by = DQuat::from_rotation_arc(DVec3::Y, up) * level * turn.inverse();
        for &id in &self.held(sim) {
            if let Some(b) = sim.body_mut(id) {
                b.position = at + by * (b.position - origin);
                b.rotation = (by * b.rotation).normalize();
                b.velocity = DVec3::ZERO;
                b.angular_velocity = DVec3::ZERO;
            }
        }
    }

    /// Its wheels, front first.
    fn wheels(&self) -> Vec<&wheel::Wheel> {
        match &self.body {
            Body::Bike(b) => vec![&b.front, &b.rear],
            Body::Car(b) => b.wheels.iter().collect(),
        }
    }

    /// The vehicle's bodies still held to its chassis through joints and beams, its rider's (not
    /// a thrown one's: they hold nothing) and the buggy's steering wheel: not the parts knocked
    /// off it.
    fn held(&self, sim: &Sim) -> Vec<BodyId> {
        let rider = self.rider().filter(|r| !r.thrown);
        let rider: &[BodyId] = rider.map_or(&[], |r| &r.bodies);
        let mine = |id: BodyId| self.bodies.contains(&id);
        let links: Vec<(BodyId, BodyId)> = sim
            .joints()
            .map(|(_, j)| j.bodies())
            .chain(sim.beams().map(|(_, b)| b.bodies()))
            .filter(|&(a, b)| mine(a) && mine(b))
            .collect();
        let mut held = vec![self.focus_body()];
        held.extend(rider.iter().copied());
        // A car's steering wheel is set each step where the column holds it, by no joint.
        if let Body::Car(b) = &self.body {
            held.push(b.steering);
        }
        let mut grew = true;
        while grew {
            grew = false;
            for &(a, b) in &links {
                for (from, to) in [(a, b), (b, a)] {
                    if held.contains(&from) && !held.contains(&to) {
                        held.push(to);
                        grew = true;
                    }
                }
            }
        }
        held
    }

    /// Takes the rider or driver off and out of the sim (thrown or still aboard). Returns
    /// whether there was one. Their looks leave `looks` with them.
    pub fn dismount(&mut self, sim: &mut Sim) -> bool {
        let rider = match &mut self.body {
            Body::Bike(b) => b.rider.take(),
            Body::Car(b) => b.driver.take(),
        };
        let Some(rider) = rider else {
            return false;
        };
        for id in &rider.bodies {
            sim.remove_body(*id);
        }
        self.bodies.retain(|id| !rider.bodies.contains(id));
        // The rider's looks go with the bodies they drew.
        self.looks.retain(|look| look.drawn(sim));
        self.telemetry.ridden = false;
        true
    }

    /// Seats a new rider or driver, holding on, in the vehicle as it stands (any rider there
    /// goes first, its looks with it), who straightens the bike's bars first. Built for the
    /// substep the vehicle was. The vehicle should be upright: a rider is built sitting level.
    /// Returns the new rider's looks, also added to `looks`.
    pub fn mount(&mut self, sim: &mut Sim) -> Result<Vec<Look>, Error> {
        self.dismount(sim);
        if let Body::Bike(b) = &self.body {
            b.straighten(sim);
        }
        let (at, heading) = match (self.frame(sim), self.heading(sim)) {
            (Some((at, _)), Some(h)) => (at, h),
            _ => return Err(Error::NotFinite("vehicle frame")),
        };
        let mut rig = rig::Rig::with_substep(sim, at, heading, self.group, self.h);
        let built = match &self.body {
            Body::Bike(b) => bike::Bike::seat(&mut rig, b.crown, b.crown_home, b.engine_body),
            Body::Car(b) => match &b.plan.seat {
                Some(seat) => car::Car::seat(&mut rig, b.floor, &b.hoop, seat, &b.plan.steering),
                None => Err(Error::OutOfRange("seats", 0.0)),
            },
        };
        let rider = rig.or_undo(built)?;
        self.bodies.extend(rig.bodies);
        let looks = rig.looks;
        match &mut self.body {
            Body::Bike(b) => b.ride(rider),
            Body::Car(b) => b.driver = Some(rider),
        }
        self.looks.extend(looks.iter().cloned());
        self.telemetry.ridden = true;
        Ok(looks)
    }

    /// The rider or driver, while there is one.
    pub fn rider(&self) -> Option<&rider::Rider> {
        match &self.body {
            Body::Bike(b) => b.rider.as_ref(),
            Body::Car(b) => b.driver.as_ref(),
        }
    }

    pub fn bike(&self) -> Option<&bike::Bike> {
        match &self.body {
            Body::Bike(b) => Some(b),
            Body::Car(_) => None,
        }
    }

    /// The buggy's parts.
    pub fn buggy(&self) -> Option<&car::Car> {
        self.car().filter(|_| self.kind == Kind::Buggy)
    }

    /// A four-wheeler's parts: the buggy's or the coupé's.
    pub fn car(&self) -> Option<&car::Car> {
        match &self.body {
            Body::Car(b) => Some(b),
            Body::Bike(_) => None,
        }
    }

    /// Whether this vehicle answers its controls with nobody aboard (a car planned without a
    /// driver's seat).
    fn unmanned(&self) -> bool {
        matches!(&self.body, Body::Car(b) if b.plan.seat.is_none())
    }

    /// The driver changes gear by hand from now on (or the box by itself again).
    pub fn set_manual(&mut self, manual: bool) {
        match &mut self.body {
            Body::Bike(b) => b.engine.manual = manual,
            Body::Car(b) => b.engine.manual = manual,
        }
    }

    /// One gear up or down, by hand. Down from first is reverse.
    pub fn shift(&mut self, up: bool) {
        match &mut self.body {
            Body::Bike(b) => b.engine.shift(up),
            Body::Car(b) => b.engine.shift(up),
        }
    }

    /// Pulls a car's handbrake lever to `share` (0 to 1). A bike has none.
    pub fn set_handbrake(&mut self, share: f64) {
        if let Body::Car(b) = &mut self.body {
            b.handbrake = finite_or_zero(share).clamp(0.0, 1.0);
        }
    }

    /// Asks a car's front wheels for an angle outright (rad, right positive; within its lock),
    /// in place of `Controls::steer`, which asks for a share of what the tyres can use at this
    /// speed: for a game whose own layer decides the angle. None: `steer` again.
    pub fn set_wheel(&mut self, angle: Option<f64>) {
        if let Body::Car(b) = &mut self.body {
            b.wheel = angle.filter(|a| a.is_finite());
        }
    }

    /// After `launch`: the gearbox in the gear for the speed it rolls at, the engine turning
    /// with the wheels, so it does not have to change up through the box first.
    pub fn in_gear(&mut self, sim: &Sim) {
        let (engine, driven): (&mut engine::Engine, &wheel::Wheel) = match &mut self.body {
            Body::Bike(b) => (&mut b.engine, &b.rear),
            Body::Car(b) => match b.wheels.last() {
                Some(w) => (&mut b.engine, w),
                None => return,
            },
        };
        engine.roll(driven.spin(sim));
    }
}

/// The lowest point of a body's collider, if it has one.
fn lowest_point(b: &xpbd::Body) -> Option<DVec3> {
    let (points, round) = b.collider_points()?;
    let low = points
        .into_iter()
        .reduce(|a, d| if d.y < a.y { d } else { a })?;
    Some(low - DVec3::Y * round)
}

fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}
