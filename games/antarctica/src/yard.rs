//! The motor pool is a collection of physical machines, not a menu. Move one
//! out of the yard to drive it. The rest remain obstacles, even off camera.
use crate::chunks::scale_at;
use crate::cockpit::Cab;
use crate::flight::{Flight, Kind, ROTOR, SPAN};
use crate::port;
use crate::render::{Frustum, Shelter, ThingVertex, View};
use crate::rover::Rover;
use crate::stations::{Block, Built, Stations};
use crate::terrain::Sampler;
use crate::traverse::{Traverse, heading};
use crate::walker::{Walker, stands};
use crate::weather::Air;
use glam::{DVec2, dvec2};

/// The ground solvers reject a whole step on contact and dissipate all
/// translation. Measure that sudden delta-v, not tyre or belt speed.
pub fn shock(speed: f32) -> Option<f32> {
    (speed >= 7.5).then_some(speed)
}

/// Give the machine a short free run before the dead-man brake bites.
/// Bound the simulation even on an icy descent that defeats locked wheels.
#[derive(Default, Clone, Copy, Debug)]
pub struct Coast(f32);

impl Coast {
    pub fn brake(&mut self, dt: f32) -> bool {
        self.0 += dt.clamp(0., 0.25);
        self.0 >= 1.5
    }

    pub fn spent(self) -> bool {
        self.0 >= 60.
    }
}

#[derive(Clone, Copy)]
pub enum Vehicle {
    Flight(Flight),
    Rover(Rover),
}

pub enum Machine {
    Motor(Vehicle),
    Tractor(Box<Traverse>),
}

/// Ground position directly under the driver's seat.
#[derive(Clone, Copy)]
pub struct Berth {
    pub at: DVec2,
    pub yaw: f64,
    pub cab: Cab,
    pub h: f64,
}

impl Vehicle {
    pub fn berth(&self) -> Berth {
        match self {
            Self::Rover(r) => Berth {
                cab: Cab::Rover,
                at: r.at,
                yaw: r.yaw.into(),
                h: r.height.into(),
            },
            Self::Flight(f) => Berth {
                cab: f.kind.cab(),
                at: dvec2(f.x, f.y),
                yaw: f.yaw.into(),
                h: f.h - f.kind.eye(),
            },
        }
    }

    /// Normal dismount needs both a stopped engine and safe footing.
    pub fn park(self, s: &mut Sampler, stations: &Stations) -> Option<(Machine, Walker)> {
        let stopped = match self {
            Self::Flight(f) => Self::Flight(f.park()?),
            Self::Rover(r) => Self::Rover(r.park()?),
        };
        let outside = stopped.berth().outside(s, stations)?;
        Some((Machine::Motor(stopped), outside))
    }
}

impl Traverse {
    pub fn berth(&self) -> Berth {
        let cat = self.tractor();
        Berth {
            at: dvec2(cat.x, cat.y),
            yaw: cat.yaw,
            h: cat.h,
            cab: Cab::Cat,
        }
    }
}

impl Machine {
    fn berth(&self) -> Berth {
        match self {
            Self::Motor(v) => v.berth(),
            Self::Tractor(t) => t.berth(),
        }
    }

    fn settled(&self) -> bool {
        match self {
            Self::Motor(Vehicle::Rover(r)) => r.settled(),
            Self::Motor(Vehicle::Flight(f)) => f.settled(),
            Self::Tractor(t) => t.settled(),
        }
    }

    fn wrecked(&self) -> bool {
        match self {
            Self::Motor(Vehicle::Rover(r)) => r.impact().is_some(),
            Self::Motor(Vehicle::Flight(f)) => f.impact().is_some(),
            Self::Tractor(t) => t.impact().is_some(),
        }
    }

    fn airborne(&self) -> bool {
        matches!(self, Self::Motor(Vehicle::Flight(f)) if !f.grounded())
    }

    fn hull(&self) -> Hull {
        Hull {
            airborne: self.airborne(),
            ..self.berth().hull()
        }
    }
}

impl Berth {
    pub fn name(self) -> &'static str {
        match self.cab {
            Cab::Plane => "ski plane",
            Cab::Heli => "helicopter",
            Cab::Cat => "snowcat",
            Cab::Rover => "truck",
        }
    }

    fn scale(self) -> f64 {
        scale_at(self.at.x, self.at.y)
    }

    pub fn range(self, w: Walker) -> f64 {
        self.at.distance(dvec2(w.x(), w.y())) * self.scale()
    }

    /// Both doors are usable. Don't reach through another machine, or board
    /// from the tailplane, in flight or mid-jump. Prompts use this same test.
    pub fn reachable(self, w: Walker, stations: &Stations) -> bool {
        if !w.on.grounded || (w.h() - self.h).abs() > 1.3 || self.range(w) > 3.3 {
            return false;
        }
        let here = dvec2(w.x(), w.y());
        let delta = self.at - here;
        if delta.dot(heading(self.yaw)).abs() * self.scale() > 2.5 {
            return false;
        }
        !stations
            .solids(here.x, here.y, 4.)
            .any(|b| !b.covers(self.at.x, self.at.y, 0.) && b.crosses(here, self.at))
    }

    fn doors(self, stations: &Stations, min_top: f64) -> impl Iterator<Item = (DVec2, DVec2)> {
        let side = heading(self.yaw).perp();
        let step = match self.cab {
            Cab::Rover => 1.8,
            Cab::Cat => 2.35,
            _ => 2.25,
        };
        [side, -side].into_iter().filter_map(move |dir| {
            let p = self.at + dir * (step / self.scale());
            let blocked = stations.solids(p.x, p.y, step).any(|b| {
                f64::from(b.top()) >= min_top && (b.covers(p.x, p.y, 0.45) || b.crosses(self.at, p))
            });
            (!blocked).then_some((p, dir))
        })
    }

    /// Map position and outward unit normal. Unlike a normal dismount,
    /// jumping out does not need solid footing under the door.
    pub fn exit(self, stations: &Stations) -> Option<(DVec2, DVec2)> {
        let min_top = match self.cab {
            Cab::Heli | Cab::Plane => self.h - 0.3,
            _ => f64::NEG_INFINITY,
        };
        self.doors(stations, min_top).next()
    }

    fn outside(self, s: &mut Sampler, stations: &Stations) -> Option<Walker> {
        self.doors(stations, f64::NEG_INFINITY)
            .find_map(|(p, dir)| {
                if !stands(s, p.x, p.y) {
                    return None;
                }
                let w = Walker::set_down(s, p.x, p.y, (-dir.x).atan2(-dir.y) as f32)?;
                ((w.h() - self.h).abs() < 1.2).then_some(w)
            })
    }

    /// The collision volume in the same pose, occupied or not. Vehicles
    /// reserve the full sweep below rotors and wings; boots can walk under.
    pub fn hull(self) -> Hull {
        let k = self.scale();
        let block = |nose: f32, aft: f32, width: f32, height: f32| {
            let p = self.at + heading(self.yaw) * (f64::from(nose - aft) * 0.5 / k);
            Block {
                x: p.x,
                y: p.y,
                turn: -self.yaw as f32,
                w: width / k as f32,
                d: (nose + aft) / k as f32,
                foot: self.h as f32,
                h: height,
                color: [0.; 3],
            }
        };
        let body = match self.cab {
            Cab::Rover => block(1.9, 1.9, 1.9, 2.08),
            Cab::Cat => block(2.44, 2.3, 2.6, crate::cat::AERIAL_TOP),
            Cab::Plane => block(2.4, 6.9, 2.7, 3.3),
            Cab::Heli => block(1.7, 7.2, 2.3, 3.2),
        };
        Hull {
            body,
            airborne: false,
            tail: (self.cab == Cab::Plane).then(|| block(-5.14, 6.21, 4.32, 1.71)),
            overhead: match self.cab {
                Cab::Plane => Some(block(1., 1.2, 2. * SPAN, 3.1)),
                Cab::Heli => Some(block(ROTOR - 0.6, ROTOR + 0.6, 2. * ROTOR, 3.2)),
                _ => None,
            },
        }
    }
}

pub struct Hull {
    body: Block,
    airborne: bool,
    tail: Option<Block>,
    overhead: Option<Block>,
}

impl Hull {
    pub fn low(&self) -> impl Iterator<Item = &Block> {
        std::iter::once(&self.body)
            .chain(&self.tail)
            .filter(|_| !self.airborne)
    }

    pub fn all(&self) -> impl Iterator<Item = &Block> {
        std::iter::once(&self.body)
            .chain(&self.tail)
            .chain(&self.overhead)
    }
}

pub struct Approach {
    index: usize,
    pub name: &'static str,
    pub range: f64,
    pub turn: f64,
    pub ready: bool,
}

#[derive(Default)]
pub struct Yard {
    machines: Vec<Machine>,
    /// Once a vehicle has left its berth, keep the terrain fixed
    /// even after the driver leaves on foot or takes a map excursion.
    pub dispatched: bool,
}

impl Yard {
    pub fn stock(s: &mut Sampler, stations: &mut Stations) -> Result<Self, String> {
        let mut yard = Self::default();
        let mut stand = |x, z, degrees: f32| {
            let p = port::map(x, z);
            Walker::set_down(s, p.x, p.y, degrees.to_radians()).ok_or("No footing at the port")
        };
        let mut truck = stand(-6.8, 17.5, 235.)?;
        let mut cat = stand(8., 16., 125.)?;
        let plane = stand(-10., -1., 270.)?;
        let heli = stand(11., -1., 235.)?;
        let mut t = Traverse::roam(&mut cat, s, stations).ok_or("No snowcat footing")?;
        t.aboard = false;
        yard.machines.push(Machine::Tractor(Box::new(t)));
        yard.machines.push(Machine::Motor(Vehicle::Rover(Rover::new(
            &mut truck, s, stations,
        )?)));
        for (kind, at) in [(Kind::Plane, plane), (Kind::Heli, heli)] {
            yard.machines
                .push(Machine::Motor(Vehicle::Flight(Flight::new(kind, at, s)?)));
        }
        yard.mark(stations);
        Ok(yard)
    }

    fn mark(&self, stations: &mut Stations) {
        stations.parked.clear();
        stations
            .parked
            .extend(self.machines.iter().map(Machine::hull));
    }

    pub fn cat(&self) -> Option<&Traverse> {
        self.machines.iter().find_map(|m| match m {
            Machine::Tractor(t) => Some(t.as_ref()),
            _ => None,
        })
    }

    /// One selection for the prompt, script telemetry and the actual key.
    /// Walk up from any direction. When two doors are both in reach, prefer
    /// the one in front: stepping out facing the cab lets you get back in.
    pub fn approach(&self, w: Walker, stations: &Stations) -> Option<Approach> {
        let rank = |a: &Approach| (!a.ready, a.ready && a.turn.abs() > 90.);
        self.machines
            .iter()
            .enumerate()
            .filter(|(_, m)| m.settled() && !m.wrecked())
            .map(|(index, m)| {
                let b = m.berth();
                let d = b.at - dvec2(w.x(), w.y());
                Approach {
                    index,
                    name: b.name(),
                    range: b.range(w),
                    turn: crate::traverse::wrapped(d.x.atan2(d.y) - w.on.yaw).to_degrees(),
                    ready: b.reachable(w, stations),
                }
            })
            .min_by(|a, b| {
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| a.range.total_cmp(&b.range))
            })
    }

    pub fn board(
        &mut self,
        w: &mut Walker,
        s: &mut Sampler,
        stations: &mut Stations,
    ) -> Option<Machine> {
        let i = self.approach(*w, stations).filter(|a| a.ready)?.index;
        match self.machines.get_mut(i)? {
            Machine::Motor(Vehicle::Rover(r)) => r.seat(w),
            Machine::Motor(Vehicle::Flight(f)) => {
                w.on.pos = glam::DVec3::new(f.x, f.h - crate::walker::EYE, -f.y);
                w.on.vel = glam::DVec3::ZERO;
                w.set_yaw(f.yaw);
                w.skis = false;
            }
            Machine::Tractor(t) => {
                if !t.board_or_leave(w, s, stations) {
                    return None;
                }
            }
        }
        let m = self.machines.swap_remove(i);
        self.dispatched = true;
        self.mark(stations);
        Some(m)
    }

    /// Return ownership to the yard, not necessarily at rest.
    pub fn park(&mut self, mut m: Machine, stations: &mut Stations) {
        if let Machine::Tractor(t) = &mut m {
            t.aboard = false;
        }
        stations.parked.push(m.hull());
        self.machines.push(m);
    }

    pub fn wrecks(&self) -> usize {
        self.machines.iter().filter(|m| m.wrecked()).count()
    }

    /// Each moving machine sees every other hull, including the one the
    /// player now drives, but never its own. Restore the parked set before
    /// the player moves. Sleeping vehicles need no terrain queries.
    pub fn advance(
        &mut self,
        s: &mut Sampler,
        stations: &mut Stations,
        air: &Air,
        dt: f32,
        occupied: Option<Berth>,
    ) {
        if dt <= 0. || !dt.is_finite() || self.machines.iter().all(Machine::settled) {
            return;
        }
        for i in 0..self.machines.len() {
            let (before, rest) = self.machines.split_at_mut(i);
            let Some((m, after)) = rest.split_first_mut() else {
                break;
            };
            if m.settled() {
                continue;
            }
            let b = m.berth();
            stations.build_near(s, b.at.x, b.at.y);
            stations.parked.clear();
            stations
                .parked
                .extend(before.iter().chain(after.iter()).map(Machine::hull));
            stations.parked.extend(occupied.map(Berth::hull));
            match m {
                Machine::Motor(Vehicle::Rover(r)) => r.unattended(s, stations, dt),
                Machine::Motor(Vehicle::Flight(f)) => {
                    f.unattended(&mut Built { land: s, stations }, air, dt);
                    if f.settled()
                        && let Some(parked) = f.park()
                    {
                        *f = parked;
                    }
                }
                Machine::Tractor(t) => t.unattended(s, stations, dt),
            }
        }
        self.mark(stations);
    }

    /// The broad fuselage casts a shorter shadow than the collision
    /// envelope, which includes the tail. The cat has its own belt profile.
    pub fn shelters(&self, x: f64, y: f64, port: Option<&port::Port>) -> [Shelter; 8] {
        let mut shades = [Shelter::default(); 8];
        let mut free = shades.iter_mut();
        let k = scale_at(x, y);
        let offset = |p: DVec2| (p - dvec2(x, y)) * k;
        for m in &self.machines {
            if m.airborne() {
                continue;
            }
            let b = m.berth();
            let pos = offset(b.at);
            if pos.length_squared() > 2000. * 2000. {
                continue;
            }
            let (sin, cos) = b.yaw.sin_cos();
            let mut cast = |back: f64, size| {
                let p = pos - heading(b.yaw) * back;
                if let Some(slot) = free.next() {
                    slot.pose = [p.x as f32, -p.y as f32, cos as f32, sin as f32];
                    slot.size = size;
                }
            };
            match b.cab {
                Cab::Cat => (),
                Cab::Rover => cast(0., [0.9, 1.76, 1.75, 0.]),
                Cab::Heli => cast(0.49, [0.94, 1.74, 2.26, 0.]),
                Cab::Plane => {
                    cast(0.8, [0.77, 2.77, 2.3, 0.]);
                    cast(0.1, [SPAN, 0.92, 2.84, -1.]);
                }
            }
        }
        if let Some(base) = port.filter(|_| port::near(x, y, 2000.)) {
            for (b, slot) in base.houses().zip(free) {
                let p = offset(dvec2(b.x, b.y));
                slot.pose = [p.x as f32, -p.y as f32, 1., 0.];
                slot.size = [b.w * k as f32 / 2., b.d * k as f32 / 2., b.h, 1.];
            }
        }
        shades
    }

    pub fn faces(&self, out: &mut Vec<ThingVertex>, view: &View, clip: &Frustum, s: &mut Sampler) {
        for m in &self.machines {
            let b = m.berth();
            let d = (b.at - dvec2(view.x, view.y)) * scale_at(view.x, view.y);
            let centre = glam::vec3(d.x as f32, (b.h - view.h) as f32, -d.y as f32);
            if centre.length_squared() > 2_000. * 2_000. {
                continue;
            }
            if let Machine::Tractor(t) = m {
                t.faces(out, view, s, clip);
            } else if clip.sphere(centre, 9.)
                && let Machine::Motor(v) = m
            {
                match v {
                    Vehicle::Rover(r) => crate::fleet::rover(out, view, r),
                    Vehicle::Flight(f) => crate::fleet::aircraft(out, view, f),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{Land, Store};

    #[test]
    fn unattended_machines_coast_and_only_hard_stops_disable_the_door() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = Sampler::new(&store);
        let go = crate::walker::Intent {
            forward: 1.,
            ..Default::default()
        };
        for cat in [false, true] {
            for (speed, barrier, wreck) in
                [(3., false, false), (3., true, false), (10., true, true)]
            {
                let mut stations = Stations::default();
                let mut yard = Yard::default();
                let p = port::map(-25., -1.);
                let mut driver = Walker::set_down(&mut s, p.x, p.y, -std::f32::consts::FRAC_PI_2)
                    .ok_or("no footing")?;
                let machine = if cat {
                    let mut t = Traverse::roam(&mut driver, &mut s, &stations).ok_or("no cat")?;
                    for _ in 0..120 {
                        t.drive(&mut s, &stations, &mut driver, go, false, 0.1);
                        if driver.speed() >= speed {
                            break;
                        }
                    }
                    Machine::Tractor(Box::new(t))
                } else {
                    let mut r = Rover::new(&mut driver, &mut s, &stations)?;
                    for _ in 0..120 {
                        r.drive(&mut s, &stations, &mut driver, go, false, 0.1);
                        if driver.speed() >= speed {
                            break;
                        }
                    }
                    Machine::Motor(Vehicle::Rover(r))
                };
                assert!(driver.speed() >= speed);
                let start = machine.berth();
                let occupied = barrier.then_some(Berth {
                    at: start.at + heading(start.yaw) * (5. / start.scale()),
                    cab: Cab::Rover,
                    ..start
                });
                yard.park(machine, &mut stations);
                assert!(yard.approach(driver, &stations).is_none());
                for _ in 0..120 {
                    yard.advance(&mut s, &mut stations, &Air::default(), 0.1, occupied);
                }
                let stopped = yard.machines.first().ok_or("missing vehicle")?;
                assert!(stopped.settled());
                let end = stopped.berth();
                let run = start.at.distance(end.at) * start.scale();
                assert!(run > 0.2);
                if let Some(b) = occupied {
                    assert!(run < 2.);
                    assert!(!stations.overlaps(b.cab, b.at.x, b.at.y, b.yaw, b.h));
                } else {
                    assert!(run > 1.);
                }
                assert_eq!(stations.parked.len(), 1);
                assert_eq!(yard.wrecks(), usize::from(wreck));
                let (door, _) = end.exit(&Stations::default()).ok_or("no door")?;
                let mut w = Walker::set_down(&mut s, door.x, door.y, 0.).ok_or("no footing")?;
                w.on.grounded = true;
                assert!(end.reachable(w, &stations));
                assert_eq!(yard.board(&mut w, &mut s, &mut stations).is_some(), !wreck);
                assert_eq!(
                    Built {
                        land: &mut s,
                        stations: &stations
                    }
                    .blocked(end.at.x, end.at.y),
                    wreck
                );
            }
        }
        Ok(())
    }

    #[test]
    fn an_abandoned_aircraft_only_blocks_boots_after_coming_down() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = Sampler::new(&store);
        for kind in [Kind::Plane, Kind::Heli] {
            let mut stations = Stations::default();
            let mut yard = Yard::default();
            let p = port::map(-30., -1.);
            let w = Walker::set_down(&mut s, p.x, p.y, 0.).ok_or("no footing")?;
            let mut f = Flight::new(kind, w, &mut s)?;
            f.h += 35.;
            f.unattended(&mut s, &Air::default(), 0.1);
            assert!(!f.grounded());
            yard.park(Machine::Motor(Vehicle::Flight(f)), &mut stations);
            assert!(
                !Built {
                    land: &mut s,
                    stations: &stations
                }
                .blocked(f.x, f.y)
            );
            assert!(stations.overlaps(kind.cab(), f.x, f.y, f.yaw.into(), f.h - kind.eye()));
            for _ in 0..300 {
                yard.advance(&mut s, &mut stations, &Air::default(), 0.1, None);
            }
            let m = yard.machines.first().ok_or("missing wreck")?;
            assert!(m.settled() && m.wrecked());
            let site = m.berth();
            assert!(
                Built {
                    land: &mut s,
                    stations: &stations
                }
                .blocked(site.at.x, site.at.y)
            );
            assert!(yard.approach(w, &stations).is_none());
        }
        Ok(())
    }

    #[test]
    fn jumping_uses_the_free_door_but_never_goes_through_a_wall() {
        let mut stations = Stations::default();
        let b = Berth {
            at: port::ORIGIN,
            h: 0.,
            yaw: 0.6,
            cab: Cab::Plane,
        };
        let (left, dir) = b.exit(&stations).unwrap();
        stations.parked.push(
            Berth {
                at: left,
                cab: Cab::Rover,
                ..b
            }
            .hull(),
        );
        let (right, other) = b.exit(&stations).unwrap();
        assert!(dir.dot(other) < -0.99);
        stations.parked.push(
            Berth {
                at: right,
                cab: Cab::Rover,
                ..b
            }
            .hull(),
        );
        assert!(b.exit(&stations).is_none());
        assert!(Berth { h: 20., ..b }.exit(&stations).is_some());
    }

    #[test]
    fn the_tail_rotates_with_the_aircraft_and_overhangs_block_cabs_not_boots() {
        for cab in [Cab::Plane, Cab::Heli] {
            for yaw in [0., 0.46, 2.7, 4.8] {
                let b = Berth {
                    cab,
                    yaw,
                    at: port::ORIGIN,
                    h: 0.,
                };
                let mut stations = Stations::default();
                stations.parked.push(b.hull());
                let fore = heading(yaw) / b.scale();
                let solid = |p: DVec2| {
                    stations
                        .solids(p.x, p.y, 1.)
                        .any(|m| m.covers(p.x, p.y, 0.))
                };
                assert!(solid(b.at - fore * 5.8));
                assert!(!solid(b.at + fore * 5.8));
                for sign in [-1., 1.] {
                    if cab == Cab::Plane {
                        assert!(solid(b.at - 5.676 * fore + sign * 1.9 * fore.perp()));
                    }
                    let side = b.at + fore.perp() * (sign * 4.);
                    assert!(!solid(side));
                    assert!(
                        stations
                            .near(side.x, side.y, 1.)
                            .any(|m| m.covers(side.x, side.y, 0.))
                    );
                }
            }
        }
    }

    #[test]
    fn facing_decides_between_two_doors_but_cannot_reach_through_a_wall() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = Sampler::new(&store);
        let mut stations = Stations::default();
        let mut yard = Yard::default();
        let stand = |s: &mut Sampler, x, yaw| {
            let p = port::map(x, 0.);
            Walker::set_down(s, p.x, p.y, yaw).ok_or("no footing")
        };
        let mut w = stand(&mut s, 4., 0.)?;
        let r = Rover::new(&mut w, &mut s, &stations)?;
        yard.park(Machine::Motor(Vehicle::Rover(r)), &mut stations);
        w = stand(&mut s, 0., 0.)?;
        let mut cat = Traverse::roam(&mut w, &mut s, &stations).ok_or("no tractor")?;
        assert!(cat.board_or_leave(&mut w, &mut s, &stations));
        w.on.grounded = true;
        yard.park(Machine::Tractor(Box::new(cat)), &mut stations);
        assert!(
            yard.machines
                .iter()
                .all(|m| m.berth().reachable(w, &stations))
        );
        let mut turned = w;
        turned.set_yaw(std::f32::consts::FRAC_PI_2);
        assert_eq!(
            yard.approach(turned, &stations).ok_or("no truck")?.name,
            "truck"
        );
        assert_eq!(
            yard.approach(w, &stations).ok_or("no door")?.name,
            "snowcat"
        );
        let m = yard
            .board(&mut w, &mut s, &mut stations)
            .ok_or("no entry")?;
        assert_eq!(m.berth().cab, Cab::Cat);
        yard.park(m, &mut stations);

        // Closer, but end-on: beyond reach of the truck's doors.
        let mut driver = stand(&mut s, 5.6, std::f32::consts::FRAC_PI_2)?;
        let end_on = Rover::new(&mut driver, &mut s, &Stations::default())?;
        yard.machines.retain(|m| m.berth().cab != Cab::Rover);
        yard.machines.push(Machine::Motor(Vehicle::Rover(end_on)));
        yard.mark(&mut stations);
        w = stand(&mut s, 3., std::f32::consts::FRAC_PI_2)?;
        w.on.grounded = true;
        let selected = yard.approach(w, &stations).ok_or("no accessible door")?;
        assert!(selected.ready && selected.name == "snowcat");
        let mut barrier = yard.machines.first().ok_or("empty")?.berth().hull();
        barrier.body.x = port::map(2.125, 0.).x;
        barrier.body.w = 0.012;
        stations.parked.push(barrier);
        assert!(yard.board(&mut w, &mut s, &mut stations).is_none());
        Ok(())
    }

    #[test]
    fn exchanging_the_driver_and_the_neighbour_never_changes_clearance() {
        let conflict = |moving: Berth, parked: Berth| {
            let mut st = Stations::default();
            st.parked.push(parked.hull());
            st.overlaps(moving.cab, moving.at.x, moving.at.y, moving.yaw, moving.h)
        };
        let truck = Berth {
            cab: Cab::Rover,
            at: port::ORIGIN,
            yaw: 0.,
            h: 0.,
        };
        // A parallel truck beneath a parked rotor or wing would be trapped.
        // Conversely a tractor can stand nose-on four metres from its side.
        for (cab, yaw, separation, blocked) in [
            (Cab::Heli, 0., 5., true),
            (Cab::Plane, 0., 5., true),
            (Cab::Cat, 0., 3.41, false),
            (Cab::Cat, -std::f64::consts::FRAC_PI_2, 4., false),
            (Cab::Cat, -std::f64::consts::FRAC_PI_2, 3., true),
        ] {
            let other = Berth {
                cab,
                yaw,
                at: truck.at + DVec2::X * separation / truck.scale(),
                h: 0.,
            };
            assert_eq!(conflict(truck, other), blocked);
            assert_eq!(conflict(other, truck), blocked);
        }
        let cabs = [Cab::Cat, Cab::Rover, Cab::Heli, Cab::Plane];
        for left in cabs {
            for right in cabs {
                for heading in [0., 0.37, 2.3, 5.9] {
                    let a = Berth {
                        cab: left,
                        yaw: heading,
                        ..truck
                    };
                    for i in -20..=20 {
                        let b = Berth {
                            cab: right,
                            yaw: 0.47,
                            at: a.at + dvec2(f64::from(i) * 0.6, 1.3),
                            h: 0.,
                        };
                        assert_eq!(conflict(a, b), conflict(b, a));
                        assert!(!conflict(a, Berth { h: 15., ..b }));
                    }
                }
            }
        }
    }

    #[test]
    fn dry_open_runway_and_every_machine_has_a_door_and_a_safe_exit() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = Sampler::new(&store);
        let mut stations = Stations::default();
        stations.port = Some(port::Port::build(&mut s));
        let mut yard = Yard::stock(&mut s, &mut stations)?;
        let berths: Vec<_> = yard.machines.iter().map(Machine::berth).collect();
        for b in berths {
            // Approach from the left while the machine is still a solid.
            // Egress is tested below, when it is no longer in the yard.
            let p = b.at + heading(b.yaw).perp() * (2.4 / b.scale());
            let mut w = Walker::set_down(&mut s, p.x, p.y, 0.).ok_or("no footing by the door")?;
            assert!(
                !stations
                    .solids(p.x, p.y, 1.)
                    .any(|h| h.covers(p.x, p.y, 0.3))
            );
            assert!(!b.reachable(w, &stations), "can't jump aboard");
            w.on.grounded = true;
            let mut m = yard
                .board(&mut w, &mut s, &mut stations)
                .ok_or("cannot board")?;
            assert_eq!(m.berth().cab, b.cab);
            assert!(b.range(w) < 0.01);
            let (parked, outside) = match &mut m {
                Machine::Motor(v) => v.park(&mut s, &stations).ok_or("no exit")?,
                Machine::Tractor(t) => {
                    assert!(t.board_or_leave(&mut w, &mut s, &stations));
                    (m, w)
                }
            };
            yard.park(parked, &mut stations);
            let built = Built {
                land: &mut s,
                stations: &stations,
            };
            assert!(!built.blocked(outside.x(), outside.y()));
            assert!(built.blocked(b.at.x, b.at.y));
            if b.cab == Cab::Plane {
                for i in (15..900).step_by(5) {
                    let p = b.at + heading(b.yaw) * (f64::from(i) / b.scale());
                    assert!(
                        built.obstacle(p.x, p.y, SPAN).is_none(),
                        "runway blocked at {i} m"
                    );
                    for side in [-1., 0., 1.] {
                        let ski = p + heading(b.yaw).perp() * (side * 1.4 / b.scale());
                        assert!(!built.land.ground(ski.x, ski.y, crate::walker::FOOTING).sea);
                    }
                }
            }
        }
        Ok(())
    }
}
