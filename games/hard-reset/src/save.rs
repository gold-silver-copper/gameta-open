use crate::api::{Body, Kind, Light, Prop};
use crate::content::{self, Library, Look};
use crate::items::{Loadout, PARCEL, valid_avatar};
use crate::maps::Map;
use crate::settings::Settings;
use crate::sim::replay::Lines;
use crate::sim::{MAX_RECORD, Route, Sim, World};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use surf::body::{self as surf_body, metres, units};

mod disk;
use disk::Locked;

const INDEX: &str = "maps/index.ron";

fn point(p: Vec3) -> bool {
    p.is_finite() && p.abs().max_element() < 10000.0
}
fn unit(v: f32) -> bool {
    (0.0..=1.0).contains(&v)
}
fn body(b: &Body) -> bool {
    point(b.feet)
        && point(b.vel)
        && b.yaw.is_finite()
        && b.stride.is_finite()
        && b.lean.abs() <= 1.0
        && (0.45..=2.12).contains(&b.height)
        && unit(b.kick)
        && unit(b.focus)
        && b.gait.into_iter().all(unit)
        && b.hand.is_none_or(point)
}

pub fn valid_layout(props: &[Prop], lights: &[Light]) -> bool {
    let mut ids = HashSet::new();
    props.len() <= 2048
        && lights.len() <= 512
        && props.iter().map(|p| p.parts.len()).sum::<usize>() <= 24000
        && props.iter().all(|p| {
            p.id > 0
                && ids.insert(p.id)
                && p.name.len() < 128
                && p.yaw.is_finite()
                && point(p.pos)
                && point(p.vel)
                && unit(p.open)
                && (0.0..=100000.0).contains(&p.mass)
                && match p.kind {
                    Kind::Swing(a) => a.abs() < 50.0,
                    Kind::Lift(v) | Kind::Slide(v) => point(v),
                    _ => true,
                }
                && p.parts.iter().all(|b| {
                    point(b.center)
                        && b.rot.is_normalized()
                        && point(b.half)
                        && b.half.min_element() > 0.0
                        && b.half.max_element() < 150.0
                })
        })
        && lights.iter().all(|l| {
            point(l.pos) && (0.0..=500.0).contains(&l.radius) && (0.0..=10000.0).contains(&l.power)
        })
}

pub fn valid(w: &World) -> bool {
    valid_layout(&w.props, &w.lights)
        && w.rules.valid()
        && w.bag.valid()
        && valid_avatar(&w.avatar)
        && w.props.iter().all(|p| p.id < PARCEL || w.parcel(p.id))
        && w.combo <= 390
        && w.hurt <= 240
        && w.dash <= 105
        && w.cooldown <= 114
        && w.float <= 1500
        && w.prism <= 1000
        && w.bag.items.iter().all(|it| match it.place {
            crate::items::Place::Floor(id) => w.props.iter().any(|p| {
                p.id == id
                    && matches!(p.kind, Kind::Loose)
                    && !p.broken
                    && p.parts.iter().any(|b| b.solid)
            }),
            _ => true,
        })
        && body(&w.body)
        && w.traversal_valid()
        && w.pitch.abs() <= 1.58
        && unit(w.sync)
        && unit(w.prone)
        && point(w.start)
        && w.chain <= 99
        && w.bots.len() <= 24
        && w.bots.iter().enumerate().all(|(i, b)| {
            point(b.feet)
                && point(b.vel)
                && b.yaw.is_finite()
                && b.phase.is_finite()
                && unit(b.hp)
                && unit(b.flash)
                && unit(b.charge)
                && b.valid_collapse(i)
        })
        && w.orbs.len() <= 80
        && w.orbs
            .iter()
            .all(|o| point(o.p) && point(o.v) && (0.0..=5.0).contains(&o.life))
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub settings: Settings,
    pub looks: Vec<Look>,
    pub loadouts: [Option<Loadout>; 4],
}

// The visible stance alone can't distinguish ducking from standing up.
// Serde's remote derive keeps the surf kernel independent of persistence.
#[derive(Serialize, Deserialize)]
#[serde(remote = "surf_body::Body")]
struct Movement {
    pos: Vec3,
    vel: Vec3,
    ground: Option<Vec3>,
    surf: Option<Vec3>,
    ducked: bool,
    ducking: bool,
    duck_ms: f32,
    eye: f32,
    surface_friction: f32,
    stamina_ms: f32,
    fall: f32,
    old_jump: bool,
    old_duck: bool,
    assist: Option<(f32, f32)>,
}

fn motion_valid(m: &surf_body::Body, w: &World) -> bool {
    let height = w.avatar.height * (m.eye / surf_body::EYE - 0.37 * w.prone).clamp(0.36, 1.0);
    (height - w.body.height).abs() < 0.001
        && metres(m.pos).distance(w.body.feet) < 0.001
        && metres(m.vel).distance(w.body.vel) < 0.001
        && w.body.ground == m.ground.is_some()
        && m.ground
            .is_none_or(|n| n.is_normalized() && n.y >= surf_body::STANDABLE)
        && m.surf.is_none_or(|n| n.is_normalized())
        && (0.0..=1000.0).contains(&m.duck_ms)
        && (surf_body::DUCK_EYE..=surf_body::EYE).contains(&m.eye)
        && unit(m.surface_friction)
        && m.stamina_ms == 0.0
        && m.fall.is_finite()
        && m.assist.is_none_or(|(g, dt)| g.is_finite() && dt == 0.01)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session {
    map: Map,
    #[serde(skip_serializing_if = "Option::is_none")]
    reservation: Option<u64>,
    profile: Profile,
    world: World,
    route: Route,
    #[serde(default)]
    lines: Lines,
    #[serde(with = "Movement")]
    mover: surf_body::Body,
    #[serde(default)]
    head: f32,
    held: Option<u32>,
    reach: f32,
}
fn valid_line(r: &Route) -> bool {
    let regular = r.best.div_ceil(5) as usize;
    let extra = r.exact_finish && r.best % 5 != 1;
    r.ghost.len() <= MAX_RECORD
        && r.ghost.len() == regular + usize::from(extra)
        && (!r.exact_finish || r.best > 0)
        && r.ghost.iter().all(body)
        && ((!r.exact_finish && r.controls.is_empty()) || r.controls.len() == r.ghost.len())
        && r.controls.iter().all(|c| c.valid())
        && (!r.practice || r.best != 0)
        && (r.best == 0 || r.finish.is_some())
        && (r.finish.is_none() || r.start.is_some())
        && r.start.is_none_or(point)
        && r.finish.is_none_or(point)
        && r.top.is_finite()
        && r.top >= 0.0
        && r.yaw.is_finite()
        && r.pitch.abs() <= 1.58
}

impl Session {
    fn valid(&self) -> bool {
        self.profile.settings.valid()
            && self.profile.looks.len() <= 12
            && self.profile.looks.iter().all(|l| l.valid())
            && valid(&self.world)
            && motion_valid(&self.mover, &self.world)
            && !self
                .world
                .bag
                .items
                .iter()
                .any(|it| it.place == crate::items::Place::Away(self.map))
            && self
                .profile
                .loadouts
                .iter()
                .flatten()
                .all(|preset| preset.valid(&self.world.bag))
            && self.head.abs() <= 1.52
            && (0.9..=4.6).contains(&self.reach)
            && self.held.is_none_or(|id| {
                self.world.props.iter().any(|p| {
                    p.id == id && !p.broken && matches!(p.kind, Kind::Loose | Kind::Breakable)
                })
            })
            && matches!(self.lines.parked.get(self.lines.active), Some(None))
            && self
                .lines
                .parked
                .iter()
                .flatten()
                .all(|r| r.start.is_some() && valid_line(r))
            && valid_line(&self.route)
            && self.route.ghost.len() + self.lines.parked_frames() <= MAX_RECORD
    }
}

fn capture(sim: &Sim, profile: &Profile, manual: bool) -> Result<Session, String> {
    let mut world = sim.w.clone();
    let mut mover = sim.mover;
    let mut held = sim.held;
    let mut head = sim.head;
    if !manual && !world.rules.persistent {
        let feet = world.reset_layout(&sim.room)?;
        world.orbs.clear();
        world.bots.clear();
        world.body = Body {
            height: world.avatar.height,
            feet,
            yaw: sim.room.yaw,
            ..Body::default()
        };
        mover = surf_body::Body::at(units(feet));
        held = None;
        head = 0.0;
        world.pitch = 0.0;
        world.start = sim.room.spawn;
        world.prone = 0.0;
    } else {
        sim.space.check_parcels(&world.props)?;
        if !sim.space.clear(world.body.feet, world.hull_height(&mover)) {
            return Err("Position blocked; move clear before saving".into());
        }
    }
    let save = Session {
        map: sim.map,
        reservation: None,
        profile: profile.clone(),
        world,
        route: sim.route.clone(),
        lines: sim.lines.clone(),
        mover,
        head,
        held,
        reach: sim.reach,
    };
    if !save.valid() {
        return Err("Save validation failed; previous file kept".into());
    }
    Ok(save)
}

fn install(sim: &mut Sim, session: Session) -> Result<Profile, String> {
    if session.map != sim.map || !session.valid() {
        return Err("Invalid or mismatched session".into());
    }
    sim.replace(session.world, session.mover, session.held, session.reach)?;
    sim.head = session.head;
    sim.route = session.route;
    sim.lines = session.lines;
    Ok(session.profile)
}

pub fn manual_save(sim: &Sim, profile: &Profile) -> Result<(), String> {
    content::save(&sim.map.manual(), &capture(sim, profile, true)?)
}

pub fn manual_load(sim: &mut Sim) -> Result<Profile, String> {
    let session: Session = content::load(&sim.map.manual())?;
    if !session.valid() || session.map != sim.map {
        return Err("Invalid or mismatched manual slot".into());
    }
    if !sim.w.bag.same_parcels(&session.world.bag, true) {
        return Err("Manual slot conflicts with items left on other maps".into());
    }
    install(sim, session)
}

// The last committed world owns the player's current inventory and profile.
// Each map keeps its own position, rules, environment and route. Write into
// the inactive slot first: the small index is the single commit point.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    serial: u64,
    last: Option<Map>,
    slots: BTreeMap<Map, bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pending: Option<Map>,
}

impl Index {
    fn next(&self, map: Map) -> Result<Self, String> {
        let mut next = self.clone();
        next.serial = self
            .serial
            .checked_add(1)
            .ok_or("Archive serial exhausted")?;
        next.last = Some(map);
        next.slots
            .insert(map, !self.slots.get(&map).copied().unwrap_or(true));
        Ok(next)
    }
    fn accepts(&self, map: Map, session: &Session) -> bool {
        session.map == map
            && session.valid()
            && session.world.bag.items.iter().all(|item| match item.place {
                crate::items::Place::Away(other) => self.slots.contains_key(&other),
                _ => true,
            })
    }
}

#[derive(Default)]
pub struct Archive {
    index: Index,
    root: Option<PathBuf>,
    // Scripted runs without a data root can still leave and revisit a map.
    memory: BTreeMap<Map, Session>,
}

impl Archive {
    pub fn open() -> Result<Self, String> {
        let Some(root) = content::directory() else {
            if window::scripted() {
                return Ok(Self::default());
            }
            return Err("No writable archive directory".into());
        };
        Self::at(root)
    }
    fn at(root: PathBuf) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let index = Locked::acquire(&root)?.open()?;
        Ok(Self {
            index,
            root: Some(root),
            memory: BTreeMap::new(),
        })
    }
    fn read(&self, map: Map) -> Result<Option<Session>, String> {
        let disk = self.root.as_deref().map(Locked::acquire).transpose()?;
        if let Some(lock) = &disk {
            lock.verify(&self.index)?;
        }
        let Some(&slot) = self.index.slots.get(&map) else {
            return Ok(None);
        };
        let session = if let Some(lock) = disk {
            lock.load(map, slot)?
        } else {
            self.memory.get(&map).cloned().ok_or("Missing cached map")?
        };
        if !self.index.accepts(map, &session) {
            return Err(format!("Invalid {} save", map.label()));
        }
        Ok(Some(session))
    }

    pub fn commit(&mut self, sim: &Sim, profile: &Profile) -> Result<(), String> {
        let session = capture(sim, profile, false)?;
        if let Some(root) = &self.root {
            return Locked::acquire(root)?.commit(&mut self.index, session);
        }
        self.index = self.index.next(sim.map)?;
        self.memory.insert(sim.map, session);
        Ok(())
    }

    fn destination(&self, map: Map, lib: Library) -> Result<(Sim, Profile), String> {
        let saved = self.read(map)?;
        let mut sim = Sim::new(map, map.build(), lib)?;
        let profile = match saved {
            Some(session) => install(&mut sim, session)?,
            None => Profile::default(),
        };
        Ok((sim, profile))
    }

    pub fn start(&self, requested: Option<Map>, lib: Library) -> Result<(Sim, Profile), String> {
        let map = requested.or(self.index.last).unwrap_or_default();
        let (mut sim, mut profile) = self.destination(map, lib)?;
        if let Some(source) = self.index.last.filter(|&last| last != map) {
            let current = self.read(source)?.ok_or("Missing traveler")?;
            arrive(source, &current.world, &mut sim)?;
            profile = current.profile;
        }
        Ok((sim, profile))
    }

    pub fn switch(&mut self, sim: &mut Sim, profile: &Profile, map: Map) -> Result<(), String> {
        if map == sim.map {
            return Ok(());
        }
        let (mut next, _) = self.destination(map, sim.lib.clone())?;
        arrive(sim.map, &sim.w, &mut next)?;
        self.commit(sim, profile)?;
        *sim = next;
        Ok(())
    }
}

fn arrive(source: Map, current: &World, next: &mut Sim) -> Result<(), String> {
    let bag = current.bag.cross(source, next.map);
    if !bag.valid() || !bag.same_parcels(&next.w.bag, false) {
        return Err(format!(
            "Parcel mismatch in {}; travel cancelled",
            next.map.label()
        ));
    }
    next.w.bag = bag;
    next.w.seed = current.seed;
    next.w.body.height *= current.avatar.height / next.w.avatar.height;
    next.w.avatar = current.avatar;
    // Do not wedge a taller visitor in a previously saved low passage.
    if !next
        .space
        .clear(next.w.body.feet, next.w.hull_height(&next.mover))
        && !next.home()
    {
        return Err("No clear position for this character".into());
    }
    next.previous = next.w.body;
    if !valid(&next.w) || !motion_valid(&next.mover, &next.w) {
        return Err("Invalid arrival state".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Cmd;

    #[test]
    fn mismatched_destination_cannot_replace_live_world_or_advance_index() {
        let mut archive = Archive::default();
        let mut sim = crate::tests::arena();
        let profile = Profile::default();
        archive.commit(&sim, &profile).unwrap();
        let wrong = archive.memory[&Map::Block].clone();
        archive.memory.insert(Map::Foundry, wrong);
        archive.index.slots.insert(Map::Foundry, false);
        let index = archive.index.clone();
        sim.w.points += 1;
        assert!(archive.switch(&mut sim, &profile, Map::Foundry).is_err());
        assert_eq!(sim.map, Map::Block);
        assert_ne!(sim.w.points, archive.memory[&Map::Block].world.points);
        assert!(archive.index == index);
    }

    #[test]
    fn carried_target_survives_checkpoint_and_session_round_trip() -> Result<(), String> {
        let mut sim = crate::tests::arena();
        let pos = sim.eye() - Vec3::Z;
        sim.w.props.push(Prop {
            id: 1,
            pos,
            mass: 1.0,
            parts: vec![crate::api::Block {
                half: Vec3::splat(0.15),
                solid: true,
                ..Default::default()
            }],
            ..Default::default()
        });
        sim.space.sync(&sim.w.props);
        sim.interact(false);
        assert!(sim.held.is_some());
        sim.head = 1.1;
        let aim = sim.aim();
        let saved = capture(&sim, &Profile::default(), true)?;
        let text = ron::ser::to_string(&saved).map_err(|e| e.to_string())?;
        sim.tick(Cmd {
            mark: true,
            ..Cmd::default()
        });
        sim.head = 0.0;
        sim.tick(Cmd {
            recall: true,
            ..Cmd::default()
        });
        assert_eq!(sim.aim(), aim);
        let mut restored = crate::tests::arena();
        let session = ron::from_str(&text).map_err(|e| e.to_string())?;
        install(&mut restored, session)?;
        assert_eq!(restored.aim(), aim);
        sim.physics(0);
        restored.physics(0);
        let pose = |p: &Prop| (p.pos, p.yaw, p.vel);
        assert_eq!(
            sim.w.props.first().map(pose),
            restored.w.props.first().map(pose)
        );
        Ok(())
    }

    #[test]
    fn finish_pose_and_controls_cover_every_final_interval() {
        for end in 101..=105 {
            let mut sim = crate::tests::arena();
            let walk = Cmd {
                fwd: 1.0,
                sprint: true,
                ..Cmd::default()
            };
            sim.route_key();
            for _ in 1..end {
                sim.tick(walk);
            }
            sim.route_key();
            sim.head = 0.5;
            sim.tick(walk);
            let r = &sim.route;
            assert_eq!(r.best, end);
            assert!(valid_line(r));
            let finish = sim.w.body.feet;
            let mut review = crate::sim::replay::Review::new(r);
            review.ticks = end as f32;
            let runner = r.pose(review.ticks).unwrap();
            assert_eq!(runner.feet, finish);
            let (_, yaw, _, _) = review.camera(&sim, runner);
            assert!((yaw - runner.yaw - sim.head).abs() < 0.001);
            if end > 101 {
                let start = r.pose(101.0).unwrap().feet;
                let mid = r.pose((101 + end) as f32 * 0.5).unwrap().feet;
                assert!(start.distance(finish) > 0.0);
                assert!(mid.distance(start.lerp(finish, 0.5)) < 0.001);
                let mut truncated = r.clone();
                truncated.ghost.pop();
                truncated.controls.pop();
                assert!(!valid_line(&truncated));
                truncated.exact_finish = false;
                assert!(valid_line(&truncated));
            }
        }
    }

    #[test]
    fn setup_is_replayable_but_only_retries_compete_for_best() {
        let mut sim = crate::tests::arena();
        let walk = Cmd {
            fwd: 1.0,
            ..Cmd::default()
        };
        sim.route_key();
        for _ in 0..100 {
            sim.tick(walk);
        }
        sim.route_key();
        sim.tick(walk);
        assert!(sim.route.practice && sim.route.pose(0.0).is_some());
        let mut fastest = u32::MAX;
        for delay in [150, 0, 150] {
            sim.retry();
            for _ in 0..delay {
                sim.tick(Cmd::default());
            }
            for _ in 0..200 {
                if !sim.running {
                    break;
                }
                sim.tick(walk);
            }
            assert!(!sim.running && !sim.route.practice);
            assert!(valid_line(&sim.route));
            fastest = fastest.min(sim.elapsed);
            assert_eq!(sim.route.best, fastest);
        }
    }

    #[test]
    fn slots_round_trip_without_duplicate_active_or_invalid_parked_frames() -> Result<(), String> {
        let mut sim = crate::tests::arena();
        sim.route_key();
        let cmd = Cmd {
            fwd: 1.0,
            ..Cmd::default()
        };
        for _ in 0..100 {
            sim.tick(cmd);
        }
        sim.route_key();
        sim.tick(cmd);
        let first = sim.route.best;
        assert!(first > 0);
        sim.route_key();
        assert_ne!(sim.lines.active, 0);
        let second = sim.route.start;
        let session = capture(&sim, &Profile::default(), true)?;
        let text = ron::ser::to_string(&session).map_err(|e| e.to_string())?;
        let mut saved: Session = ron::from_str(&text).map_err(|e| e.to_string())?;
        assert!(saved.valid());
        install(&mut sim, saved.clone())?;
        assert_eq!(sim.route.start, second);
        sim.select_line(0);
        assert_eq!(sim.route.best, first);
        assert_eq!(sim.route.controls.len(), sim.route.ghost.len());
        sim.retry();
        for _ in 0..60 {
            sim.tick(Cmd::default());
        }
        assert!(sim.running && sim.ghost().is_some());
        saved.lines.active = usize::MAX;
        assert!(!saved.valid());
        saved.lines.active = 0;
        assert!(!saved.valid());
        saved.lines.active = 1;
        let mut full = saved.clone();
        full.route.finish = full.lines.parked.iter().flatten().find_map(|r| r.start);
        full.route.best = (MAX_RECORD * 5) as u32;
        full.route.ghost.resize(MAX_RECORD, full.world.body);
        assert!(valid_line(&full.route));
        assert!(!full.valid());
        if let Some(r) = saved.lines.parked.iter_mut().flatten().next() {
            r.controls.pop();
        }
        assert!(!saved.valid());
        Ok(())
    }

    #[test]
    fn mid_duck_round_trip_continues_same_motion() {
        let mut sim = crate::tests::arena();
        sim.tick(Cmd::default());
        let input = Cmd {
            crouch: true,
            fwd: 1.0,
            ..Cmd::default()
        };
        for _ in 0..20 {
            sim.tick(input);
        }
        assert!(sim.mover.ducking);
        let mut session = Session {
            map: sim.map,
            reservation: None,
            profile: Profile::default(),
            world: sim.w.clone(),
            route: sim.route.clone(),
            lines: sim.lines.clone(),
            mover: sim.mover,
            head: sim.head,
            held: None,
            reach: sim.reach,
        };
        session.profile.loadouts = std::array::from_fn(|_| Some(Loadout::capture(&sim.w.bag)));
        let text = ron::ser::to_string(&session).unwrap();
        let mut saved: Session = ron::from_str(&text).unwrap();
        assert!(saved.valid());
        let mut bad = saved.world.body;
        bad.gait = [0.0, f32::NAN, 1.0];
        assert!(!body(&bad));
        saved.held = Some(77);
        assert!(!saved.valid());
        let mut restored = crate::tests::arena();
        restored
            .replace(saved.world, saved.mover, None, saved.reach)
            .unwrap();
        for _ in 0..35 {
            sim.tick(input);
            restored.tick(input);
        }
        assert_eq!(sim.mover, restored.mover);
    }
}
