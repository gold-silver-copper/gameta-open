//! A world being visited: its map, its field on the CPU, and the chunks
//! built round the player on worker threads, each both a mesh to draw and
//! (the finest) a collider to stand on. What is drawn near the player is
//! what is collided with: the same triangles.
//!
//! The game counts in metres from the place's `origin` (a point of the
//! world, which is in metres too); the body counts in Source units from
//! the same origin, and meets the place through [`PlaceSolid`], the
//! kernel's edge.

use crate::sets::fractal_surf::body::{Solid, Trace, U2M};
use crate::sets::fractal_surf::collide::Collider;
use glam::{DVec3, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use world_art::ColoredMesh;
use world_cpu::Cpu;
use world_gen::explore::chunks::COARSEST;
use world_gen::explore::{ChunkKey, Lens, WorldMap, WorldService, spawn_near, wanted};

/// The chunks no longer wanted that are let go in one frame.
const DROPS_A_FRAME: usize = 12;
/// The chunks are planned again when the player has moved this far (m).
const REPLAN: f64 = 6.0;

/// A built chunk.
pub struct Chunk {
    pub key: ChunkKey,
    /// Its mesh, metres from its corner; `None` where no surface crosses.
    pub mesh: Option<ColoredMesh>,
    /// The material family of the region most of it is painted by.
    pub family: world_art::MaterialFamily,
}

#[derive(Default)]
struct State {
    /// Chunks to build, nearest first.
    pending: Vec<ChunkKey>,
    /// Being built now.
    building: Vec<ChunkKey>,
    built: HashMap<ChunkKey, Arc<Chunk>>,
    /// The chunks last planned, and whether those no longer wanted have
    /// yet to be dropped.
    wanted: Vec<ChunkKey>,
    stale: bool,
    /// Those no longer wanted, leaving a few a frame.
    dropping: Vec<ChunkKey>,
    /// Built, and not yet given to the renderer; those built on the spot
    /// for a sweep go first, whatever the renderer's share a frame.
    fresh: Vec<Arc<Chunk>>,
    urgent: Vec<Arc<Chunk>>,
    /// The chunks the renderer has been given: what is drawn. The body
    /// and the hook meet these and nothing else.
    shown: HashSet<ChunkKey>,
    /// Every built chunk's triangles as a collider (none where no surface
    /// crosses it).
    colliders: HashMap<ChunkKey, Arc<Collider>>,
}

struct Shared {
    map: WorldMap,
    cpu: Arc<Cpu>,
    state: Mutex<State>,
    work: Condvar,
    alive: AtomicBool,
}

/// The world as its creatures ask it (`life.rs`).
impl crate::sets::fractal_surf::life::Air for Shared {
    fn room(&self, at: DVec3) -> f32 {
        world_gen::explore::service::Field::probe(&*self.cpu, &self.map, at, crate::sets::fractal_surf::life::ASK).d
    }

    fn nature(&self, at: DVec3) -> crate::sets::fractal_surf::life::Nature {
        let region = self.map.region_at(at);
        let life = region.life();
        // A light's colour: the palette's own, as bright as it goes.
        let colour = |t: f32| {
            let c = region.palette.at(t).map(world_art::field::srgb_to_linear);
            let top = c.iter().copied().fold(1e-3, f32::max);
            c.map(|x| x / top)
        };
        crate::sets::fractal_surf::life::Nature {
            speed: life.speed,
            skittish: life.skittish,
            tight: life.tightness,
            size: life.size,
            body: life.body.code() as u8,
            glow: life.glow,
            colours: [colour(life.hue), colour(1.0 - life.hue)],
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Builds chunk `key`: its mesh, and its triangles as a collider.
    /// A chunk a worker built is handed in: it stands, and waits to be
    /// handed to the renderer (`Place::changes`) or taken by a sweep that
    /// meets it. One built on the spot meanwhile stands: it is already drawn.
    fn hand_in(&self, key: ChunkKey, chunk: Arc<Chunk>, collider: Option<Arc<Collider>>) {
        let mut state = self.state();
        state.building.retain(|k| *k != key);
        if state.shown.contains(&key) {
            return;
        }
        if let Some(c) = collider {
            state.colliders.insert(key, c);
        }
        state.built.insert(key, chunk.clone());
        state.fresh.push(chunk);
    }

    fn build(&self, key: ChunkKey) -> (Arc<Chunk>, Option<Arc<Collider>>) {
        let built = self.cpu.chunk(&self.map, key).ok();
        let family = built
            .as_ref()
            .and_then(|b| b.region.as_ref())
            .map(|r| r.family())
            .unwrap_or_default();
        let mesh = built.and_then(|b| b.mesh);
        let collider = mesh.as_ref().map(|m| Arc::new(Collider::of(m, key.cell())));
        (Arc::new(Chunk { key, mesh, family }), collider)
    }

    /// The drawn chunks' colliders a sweep's box may meet, each with its
    /// corner (units from `origin`). Where no drawn chunk of any level
    /// holds a part of the box and `build` is set, that part's finest
    /// chunk is built on the spot and drawn from the next frame: the body
    /// never waits and never meets a shape that is not the one drawn.
    fn meeting(
        &self,
        origin: DVec3,
        lo: Vec3,
        hi: Vec3,
        build: bool,
    ) -> Vec<(Vec3, Arc<Collider>)> {
        let (lo, hi) = (world_of(origin, lo), world_of(origin, hi));
        let mut out = Vec::new();
        let mut missing = Vec::new();
        {
            let state = self.state();
            for level in 0..=COARSEST {
                // A chunk's mesh reaches a cell before its corner and two
                // past its far face.
                let cell = ChunkKey {
                    level,
                    at: glam::IVec3::ZERO,
                }
                .cell();
                let margin = DVec3::splat(f64::from(cell) * 2.0);
                let (k0, k1) = (
                    ChunkKey::holding(lo - margin, level).at,
                    ChunkKey::holding(hi + margin, level).at,
                );
                for x in k0.x..=k1.x {
                    for y in k0.y..=k1.y {
                        for z in k0.z..=k1.z {
                            let key = ChunkKey {
                                level,
                                at: glam::IVec3::new(x, y, z),
                            };
                            if !state.shown.contains(&key) {
                                continue;
                            }
                            if let Some(c) = state.colliders.get(&key) {
                                out.push((key, c.clone()));
                            }
                        }
                    }
                }
            }
            if build {
                let (k0, k1) = (ChunkKey::holding(lo, 0).at, ChunkKey::holding(hi, 0).at);
                for x in k0.x..=k1.x {
                    for y in k0.y..=k1.y {
                        for z in k0.z..=k1.z {
                            let key = ChunkKey {
                                level: 0,
                                at: glam::IVec3::new(x, y, z),
                            };
                            let drawn = (0..=COARSEST)
                                .any(|level| state.shown.contains(&key.ancestor(level)));
                            if !drawn {
                                missing.push(key);
                            }
                        }
                    }
                }
            }
        }
        for key in missing {
            // A chunk already built for that spot, at any level, and only
            // waiting its turn to be drawn, is drawn now: nothing is built
            // twice, and the frame does not wait on a build.
            {
                let mut state = self.state();
                let waiting = (0..=COARSEST)
                    .map(|level| key.ancestor(level))
                    .find(|k| state.built.contains_key(k) && !state.shown.contains(k));
                if let Some(k) = waiting {
                    if let Some(i) = state.fresh.iter().position(|c| c.key == k) {
                        let chunk = state.fresh.remove(i);
                        state.urgent.push(chunk);
                    }
                    state.shown.insert(k);
                    if let Some(c) = state.colliders.get(&k) {
                        out.push((k, c.clone()));
                    }
                    continue;
                }
            }
            let _t = crate::sets::fractal_surf::prof::span("cpu:chunk built on the spot");
            crate::sets::fractal_surf::prof::add("n:chunks built on the spot", 1.0);
            let (chunk, collider) = self.build(key);
            let mut state = self.state();
            if state.shown.insert(key) {
                state.built.insert(key, chunk.clone());
                state.urgent.push(chunk);
                if let Some(c) = &collider {
                    state.colliders.insert(key, c.clone());
                }
            }
            if let Some(c) = state.colliders.get(&key) {
                out.push((key, c.clone()));
            }
        }
        out.into_iter()
            .map(|(key, c)| (units_from(origin, key.corner()), c))
            .collect()
    }
}

/// A point of the body's (units from `origin`) in the world, metres.
pub fn world_of(origin: DVec3, p: Vec3) -> DVec3 {
    origin + p.as_dvec3() * f64::from(U2M)
}

/// A point of the world (metres) in the body's units from `origin`.
pub fn units_from(origin: DVec3, at: DVec3) -> Vec3 {
    ((at - origin) / f64::from(U2M)).as_vec3()
}

fn worker(shared: &Shared) {
    loop {
        let key = {
            let mut state = shared.state();
            loop {
                if !shared.alive.load(Ordering::Relaxed) {
                    return;
                }
                if !state.pending.is_empty() {
                    break;
                }
                state = shared
                    .work
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            let key = state.pending.remove(0);
            state.building.push(key);
            key
        };
        let (chunk, collider) = shared.build(key);
        shared.hand_in(key, chunk, collider);
    }
}

pub struct Place {
    shared: Arc<Shared>,
    /// Where the game's metres (and the body's units) are counted from,
    /// a point of the world.
    pub origin: DVec3,
    planned: Option<DVec3>,
    /// Its creatures' simulation.
    life: Arc<crate::sets::fractal_surf::life::Link>,
}

impl Drop for Place {
    fn drop(&mut self) {
        // (Under the workers' lock, so none misses the wake between its
        // check and its wait.)
        let state = self.shared.state();
        self.shared.alive.store(false, Ordering::Relaxed);
        self.life.alive.store(false, Ordering::Relaxed);
        self.shared.work.notify_all();
        drop(state);
    }
}

/// Where a visit starts: the feet (metres from the origin) and the way it
/// faces (`view::Eye`'s yaw).
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub pos: Vec3,
    pub yaw: f32,
}

impl Start {
    /// Where `spawn` starts a player, counted from `origin`: the spawn
    /// stands 2 m over its floor, the feet a little over it; it looks
    /// along `(-sin yaw, 0, -cos yaw)` of its yaw, which is the eye's
    /// `-yaw`.
    pub fn of(spawn: &world_gen::explore::Spawn, origin: DVec3) -> Start {
        Start {
            pos: (spawn.at - origin).as_vec3() - Vec3::Y * 1.5,
            yaw: (-spawn.yaw).rem_euclid(std::f32::consts::TAU),
        }
    }
}

impl Place {
    /// The world of `seed`, entered where its search starts a player.
    pub fn enter(seed: u64, lens: Lens) -> Result<(Place, Start), String> {
        let map = WorldMap::new(seed);
        let cpu = Arc::new(Cpu::default());
        let spawn = spawn_near(&mut WorldService::new(cpu.clone()), &map, DVec3::ZERO, lens)?
            .ok_or("There is no place to stand near where this world starts.")?;
        let origin = (spawn.at / 256.0).round() * 256.0;
        let shared = Arc::new(Shared {
            map,
            cpu,
            state: Mutex::new(State::default()),
            work: Condvar::new(),
            alive: AtomicBool::new(true),
        });
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(3).clamp(1, 8));
        for _ in 0..threads {
            let shared = shared.clone();
            std::thread::spawn(move || worker(&shared));
        }
        let life = Arc::new(crate::sets::fractal_surf::life::Link::new(spawn.at));
        {
            let (shared, life) = (shared.clone(), life.clone());
            std::thread::spawn(move || crate::sets::fractal_surf::life::run(seed, &*shared, &life));
        }
        let mut place = Place {
            shared,
            origin,
            planned: None,
            life,
        };
        place.plan(spawn.at);
        Ok((place, Start::of(&spawn, origin)))
    }

    pub fn map(&self) -> &WorldMap {
        &self.shared.map
    }

    /// A point of the game's (metres from the origin) in the world.
    pub fn world(&self, p: Vec3) -> DVec3 {
        self.origin + p.as_dvec3()
    }

    fn plan(&mut self, at: DVec3) {
        self.planned = Some(at);
        let keys = wanted(at);
        let mut state = self.shared.state();
        state.pending = keys
            .iter()
            .filter(|k| !state.built.contains_key(k) && !state.building.contains(k))
            .copied()
            .collect();
        state.wanted = keys;
        state.stale = true;
        drop(state);
        self.shared.work.notify_all();
    }

    /// Follows the player (metres from the origin, metres a second):
    /// plans the chunks again when they have moved.
    pub fn follow(&mut self, pos: Vec3, vel: Vec3) {
        // Planned round where the player will be in a second (60 m ahead
        // at most), so a fast one meets chunks already built.
        let lead = vel.as_dvec3().clamp_length_max(60.0);
        let at = self.world(pos) + lead;
        if self.planned.is_none_or(|p| p.distance(at) > REPLAN) {
            self.plan(at);
        }
    }

    /// A view of the world for the renderer, its table of regions round
    /// `origin`, made on a thread of its own (it reads hundreds of
    /// regions) and sent when it is done.
    pub fn view_round(
        &self,
        origin: DVec3,
    ) -> std::sync::mpsc::Receiver<Result<world_gen::explore::view::View, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let _ = tx.send(world_gen::explore::view::View::new(
                &shared.map,
                origin,
                world_gen::explore::gpu::Table::NEAR,
            ));
        });
        rx
    }

    /// The creatures round a player at `pos` (metres from the origin)
    /// moving at `vel` (metres a second), as last simulated.
    pub fn creatures(&self, pos: Vec3, vel: Vec3) -> Arc<crate::sets::fractal_surf::life::Shot> {
        *self
            .life
            .player
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = (self.world(pos), vel);
        self.life.shot()
    }

    /// What the renderer is to draw from now on: the chunks built since it
    /// last asked (those built for a sweep all at once, at most `most` of
    /// the rest), and those to drop. A chunk is dropped only once every
    /// chunk wanted stands and has been given: what replaces it is drawn
    /// before it goes. What this hands over is, from this moment, what the
    /// body and the hook meet.
    pub fn changes(&self, most: usize) -> (Vec<Arc<Chunk>>, Vec<ChunkKey>) {
        let mut state = self.shared.state();
        let mut fresh = std::mem::take(&mut state.urgent);
        let n = state.fresh.len().min(most);
        fresh.extend(state.fresh.drain(..n));
        for chunk in &fresh {
            state.shown.insert(chunk.key);
        }
        // (Those no longer wanted are looked for once after each plan,
        // not every frame.)
        if state.stale
            && state.pending.is_empty()
            && state.building.is_empty()
            && state.fresh.is_empty()
        {
            state.stale = false;
            let wanted: HashSet<ChunkKey> = state.wanted.iter().copied().collect();
            let unwanted: Vec<ChunkKey> = state
                .built
                .keys()
                .filter(|k| !wanted.contains(k))
                .copied()
                .collect();
            state.dropping = unwanted;
        }
        // A few a frame: all at once, their triangles took 80 to 150 ms to
        // free in one frame. One wanted again since stays.
        let mut gone = Vec::new();
        let mut freed = Vec::new();
        while gone.len() < DROPS_A_FRAME {
            let Some(key) = state.dropping.pop() else {
                break;
            };
            if state.wanted.contains(&key) {
                continue;
            }
            freed.push((state.built.remove(&key), state.colliders.remove(&key)));
            state.shown.remove(&key);
            gone.push(key);
        }
        // (Freed with the lock let go: the workers do not wait on it.)
        drop(state);
        drop(freed);
        (fresh, gone)
    }

    /// Chunks built and not yet handed to the renderer.
    pub fn backlog(&self) -> usize {
        let state = self.shared.state();
        state.fresh.len() + state.urgent.len()
    }

    /// How many of the chunks wanted within `reach` metres of `pos`
    /// (metres from the origin) stand, and how many are wanted.
    pub fn standing(&self, pos: Vec3, reach: f64) -> (usize, usize) {
        let at = self.world(pos);
        let state = self.shared.state();
        let near: Vec<&ChunkKey> = state
            .wanted
            .iter()
            .filter(|k| k.distance(at) <= reach)
            .collect();
        (
            near.iter().filter(|k| state.built.contains_key(k)).count(),
            near.len(),
        )
    }

    /// The name of the region `p` (metres from the origin) is in
    /// ("Mandelbulb by night").
    pub fn name(&self, p: Vec3) -> String {
        self.shared.map.region_at(self.world(p)).name()
    }

    pub fn solid(&self) -> PlaceSolid {
        PlaceSolid {
            shared: self.shared.clone(),
            origin: self.origin,
        }
    }
}

/// The place as the body sweeps through it: the kernel's edge, asked in
/// the body's units from the origin.
#[derive(Clone)]
pub struct PlaceSolid {
    shared: Arc<Shared>,
    origin: DVec3,
}

impl PlaceSolid {
    /// The box swept through the drawn chunks only (nothing is built for
    /// it): the hook's sweep.
    pub fn sweep(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        self.swept(a, delta, mins, maxs, false)
    }

    fn swept(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3, build: bool) -> Trace {
        let b = a + delta;
        let meeting = self.shared.meeting(
            self.origin,
            a.min(b) + mins - Vec3::ONE,
            a.max(b) + maxs + Vec3::ONE,
            build,
        );
        let mut best = Trace::clear(b);
        for (corner, collider) in meeting {
            // The sweep seen from the chunk's corner.
            let t = collider.trace(a - corner, delta, mins, maxs);
            let start_solid = best.start_solid || t.start_solid;
            if t.all_solid || t.fraction < best.fraction {
                best = t;
            }
            best.start_solid = start_solid;
        }
        best.end = a + delta * best.fraction;
        best
    }

    /// A number for the region `p` (units) is in (its song).
    pub fn region_number(&self, p: Vec3) -> usize {
        let at = world_of(self.origin, p);
        let id = self.shared.map.region_at(at).id;
        (id.x.wrapping_mul(31) ^ id.y.wrapping_mul(17) ^ id.z.wrapping_mul(7)).unsigned_abs()
            as usize
    }
}

impl Solid for PlaceSolid {
    fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        self.swept(a, delta, mins, maxs, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets::fractal_surf::body::{Body, Convars, Intent, metres, units};
    use crate::sets::fractal_surf::hook::M;

    /// Chunks left behind leave a few a frame, never all at once (freeing
    /// them in one go was a frame of 80 to 150 ms), and they do leave.
    #[test]
    fn chunks_left_behind_leave_a_few_a_frame() {
        let lens = Lens {
            tall: 1.431_17,
            wide: 16.0 / 9.0,
        };
        let entered = Place::enter(7, lens);
        assert!(entered.is_ok(), "{:?}", entered.as_ref().err());
        let Ok((mut place, start)) = entered else {
            return;
        };
        let settle = |place: &Place| {
            let (mut most, mut left) = (0, 0);
            for _ in 0..12_000 {
                let (_, gone) = place.changes(64);
                most = most.max(gone.len());
                left += gone.len();
                let state = place.shared.state();
                if state.pending.is_empty()
                    && state.building.is_empty()
                    && state.fresh.is_empty()
                    && state.dropping.is_empty()
                    && !state.stale
                {
                    break;
                }
                drop(state);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            (most, left)
        };
        place.follow(start.pos, Vec3::ZERO);
        settle(&place);
        place.follow(start.pos + Vec3::X * 900.0, Vec3::ZERO);
        let (most, left) = settle(&place);
        assert!(left > 2 * DROPS_A_FRAME, "only {left} chunks left");
        assert!(most <= DROPS_A_FRAME, "{most} left in one frame");
    }

    /// A visit starts where world_gen's spawn is and looks the way it
    /// looks: along `(-sin yaw, 0, -cos yaw)` of the spawn's yaw, as the
    /// eye's forward (a wrong sign or a mirror turns it away), its feet
    /// 1.5 m under the spawn's point, counted in metres from the origin.
    #[test]
    fn a_visit_starts_where_the_spawn_is_facing_its_way() {
        let origin = DVec3::new(512.0, -256.0, 1024.0);
        let mut h = 7u32;
        let mut next = || {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (h >> 8) as f32 / 16_777_216.0
        };
        for _ in 0..500 {
            let yaw = (next() - 0.5) * 40.0;
            let at = origin + DVec3::new(next().into(), next().into(), next().into()) * 300.0;
            let spawn = world_gen::explore::Spawn {
                at,
                yaw,
                score: Default::default(),
                first: Default::default(),
            };
            let start = Start::of(&spawn, origin);
            let eye = view::Eye {
                yaw: start.yaw,
                ..view::Eye::default()
            };
            let want = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            assert!(
                eye.forward().distance(want) < 1e-4,
                "spawn yaw {yaw}: the eye looks along {}, the spawn along {want}",
                eye.forward()
            );
            let feet = origin + start.pos.as_dvec3();
            assert!(feet.distance(at - DVec3::Y * 1.5) < 1e-3, "{feet} for {at}");
        }
    }

    /// A real world's motes: swarms are found round where it starts, and
    /// after a minute's drifting, and a player surfing through, hardly one
    /// is in the world (under 1 in 100; none deep in it).
    #[test]
    fn a_worlds_motes_keep_to_its_open_air() {
        use crate::sets::fractal_surf::life::{Air, Life, STEP};
        let lens = Lens {
            tall: 1.431_17,
            wide: 16.0 / 9.0,
        };
        for seed in [7, 21] {
            let entered = Place::enter(seed, lens);
            assert!(entered.is_ok(), "seed {seed}: {:?}", entered.as_ref().err());
            let Ok((place, start)) = entered else {
                continue;
            };
            let air: &dyn Air = &*place.shared;
            let mut at = place.world(start.pos);
            let mut life = Life::new(seed, &crate::sets::fractal_surf::life::KINDS);
            let began = std::time::Instant::now();
            for step in 0..1200 {
                let going = if step > 900 {
                    Vec3::new(18.0, 0.0, 6.0)
                } else {
                    Vec3::ZERO
                };
                life.step(air, at, going);
                at += (going * STEP).as_dvec3();
            }
            let spent = began.elapsed().as_secs_f32() / 1200.0 * 1000.0;
            let rooms: Vec<f32> = life.members(0).map(|(p, _)| air.room(p)).collect();
            let inside = rooms.iter().filter(|d| **d < 0.0).count();
            let deep = rooms.iter().filter(|d| **d < -1.5).count();
            println!(
                "seed {seed}: {} motes, {inside} in the world, {deep} deep, {spent:.2} ms a step",
                rooms.len()
            );
            assert!(rooms.len() > 500, "{} motes", rooms.len());
            assert!(
                inside * 100 < rooms.len() && deep == 0,
                "{inside} in, {deep} deep"
            );
        }
    }

    /// Entering a world puts the body on its ground: it lands within a
    /// second, stands, and can run and hop there, colliding with the same
    /// chunks the renderer is given.
    #[test]
    fn a_world_is_entered_and_stood_in() {
        let lens = Lens {
            tall: 1.431_17,
            wide: 16.0 / 9.0,
        };
        let entered = Place::enter(7, lens);
        assert!(entered.is_ok(), "{:?}", entered.as_ref().err());
        let Ok((mut place, start)) = entered else {
            return;
        };
        let solid = place.solid();
        let cv = Convars::surf();
        let mut b = Body::at(units(start.pos));
        let mut grounded = 0;
        for tick in 0..300 {
            place.follow(metres(b.pos), metres(b.vel));
            let i = Intent {
                yaw: start.yaw,
                fwd: f32::from(u8::from(tick > 150)),
                jump: tick > 200,
                ..Intent::default()
            };
            b.step(&solid, i, &cv);
            grounded += usize::from(b.ground.is_some());
        }
        assert!(
            grounded > 120,
            "on the ground {grounded} of 300 ticks: {b:?}"
        );
        assert!((b.pos - units(start.pos)).length() > 50.0, "{b:?}");
        assert!(!place.name(metres(b.pos)).is_empty());
    }

    /// What the renderer has been given, as the test keeps it: each
    /// delivered chunk's own triangles, to check the body and the hook
    /// against what is drawn and nothing else.
    #[derive(Default)]
    struct Drawn {
        chunks: std::collections::HashMap<ChunkKey, (Vec3, Collider)>,
    }

    impl Drawn {
        fn take(&mut self, place: &Place, most: usize) {
            let (fresh, gone) = place.changes(most);
            for key in gone {
                self.chunks.remove(&key);
            }
            for chunk in fresh {
                if let Some(mesh) = &chunk.mesh {
                    let corner = units_from(place.origin, chunk.key.corner());
                    self.chunks
                        .insert(chunk.key, (corner, Collider::of(mesh, chunk.key.cell())));
                }
            }
        }

        /// The box swept through every drawn chunk.
        fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
            let mut best = Trace::clear(a + delta);
            for (key, (corner, collider)) in &self.chunks {
                let reach = (key.side() as f32 + 3.0 * key.cell()) * M + 200.0 + delta.length();
                if (a - *corner).abs().max_element() > reach {
                    continue;
                }
                let t = collider.trace(a - *corner, delta, mins, maxs);
                if t.start_solid {
                    best.start_solid = true;
                }
                if t.fraction < best.fraction {
                    let solid = best.start_solid;
                    best = t;
                    best.start_solid = solid;
                }
            }
            best.end = a + delta * best.fraction;
            best
        }

        /// Whether a drawn triangle is within `r` units of `p`.
        fn near(&self, p: Vec3, r: f32) -> bool {
            let t = self.trace(p, Vec3::ZERO, Vec3::splat(-r), Vec3::splat(r));
            t.start_solid || t.fraction < 1.0
        }
    }

    impl Solid for Drawn {
        fn trace(&self, a: Vec3, delta: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
            Drawn::trace(self, a, delta, mins, maxs)
        }
    }

    /// Waits until every chunk wanted round `pos` (metres) stands and is
    /// drawn.
    fn settle(place: &mut Place, drawn: &mut Drawn, pos: Vec3) {
        for _ in 0..2400 {
            place.follow(pos, Vec3::ZERO);
            drawn.take(place, usize::MAX);
            let (standing, wanted) = place.standing(pos, 600.0);
            if standing >= wanted {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        drawn.take(place, usize::MAX);
    }

    const LENS: Lens = Lens {
        tall: 1.431_17,
        wide: 16.0 / 9.0,
    };

    /// Throws the hook `n` ways from `eye` and counts the throws whose
    /// bite is not where the drawn world's first surface along the arc is
    /// (a bite in the air, or a drawn surface flown through).
    fn hook_mismatches(place: &Place, drawn: &Drawn, eye: Vec3, n: u32) -> (u32, u32) {
        use crate::sets::fractal_surf::hook::{self, Hook};
        let solid = place.solid();
        let (mut throws, mut wrong) = (0, 0);
        for k in 0..n {
            // A golden spiral of directions, up and down.
            let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).sqrt();
            let a = k as f32 * 2.399_963;
            let aim = Vec3::new(r * a.cos(), y * 0.8, r * a.sin()).normalize();
            let mut hook = Hook::Stowed;
            let mut body = crate::sets::fractal_surf::body::Body::at(eye - Vec3::Y * 64.0);
            hook.throw(eye, aim);
            let mut bite = None;
            for _ in 0..260 {
                if hook.tick(&|a, d, r| solid.sweep(a, d, -r, r), &mut body, 0.01) {
                    bite = hook.claw();
                    break;
                }
            }
            // The drawn world's first surface along the same arc.
            let vel = aim * hook::SPEED;
            let ball = Vec3::splat(hook::RADIUS);
            let mut first = None;
            for step in 0..250 {
                let (t0, t1) = (step as f32 * 0.01, (step + 1) as f32 * 0.01);
                let (p0, p1) = (hook::arc(eye, vel, t0), hook::arc(eye, vel, t1));
                let t = drawn.trace(p0, p1 - p0, -ball, ball);
                if t.fraction < 1.0 || t.start_solid {
                    first = Some(t.end);
                    break;
                }
            }
            throws += 1;
            let ok = match (bite, first) {
                (None, None) => true,
                (Some(b), Some(f)) => b.distance(f) < 0.5 * M,
                _ => false,
            };
            wrong += u32::from(!ok);
        }
        (throws, wrong)
    }

    /// Runs the body through the world while its chunks arrive as they do
    /// in play (a few a frame), and counts the ticks it stands on or is
    /// stopped by something not drawn, or passes through something drawn:
    /// a tick whose straight line from start to end something drawn stands
    /// in, unless the same tick taken against the drawn triangles alone
    /// ends in the same place (a slide round a corner, whose straight line
    /// cuts the corner).
    fn body_mismatches(
        place: &mut Place,
        drawn: &mut Drawn,
        start: Start,
        ticks: u32,
        speed: f32,
        surf_everything: bool,
    ) -> (u32, u32) {
        use crate::sets::fractal_surf::body::{Body, Convars, HULL_MAX, HULL_MIN, Intent};
        let solid = place.solid();
        let cv = Convars {
            surf_everything,
            ..Convars::surf()
        };
        let mut b = Body::at(units(start.pos) + Vec3::Y * 40.0);
        let (f, _) = crate::sets::fractal_surf::body::basis(start.yaw);
        b.vel = f * speed + Vec3::Y * speed * 0.15;
        let (mut sweeps, mut wrong) = (0, 0);
        for tick in 0..ticks {
            place.follow(metres(b.pos), metres(b.vel));
            if tick % 2 == 0 {
                drawn.take(place, 24);
            }
            let before = b;
            let from = b.pos;
            let i = Intent {
                yaw: start.yaw + (tick as f32 * 0.004).sin() * 1.2,
                fwd: f32::from(u8::from(tick < 60)),
                side: if (tick / 90) % 2 == 0 { 1.0 } else { -1.0 },
                jump: true,
                ..Intent::default()
            };
            b.step(&solid, i, &cv);
            // A sweep that meets a chunk built and not yet handed over
            // takes it at once (it is met this tick, and handed over first
            // the next time the renderer asks): the frame after this tick
            // draws it, so what is drawn is checked as that frame has it.
            // (Checked before, the verdict turned on whether the workers
            // had handed that chunk over in time: one in 19200 ticks at
            // box2's load 50.)
            drawn.take(place, 0);
            sweeps += 1;
            // Standing or surfing: on something drawn.
            let touching = b.ground.is_some() || b.surf.is_some();
            let unseen = touching && !drawn.near(b.pos + Vec3::Y * 31.0, 48.0);
            // What it moved through: nothing drawn in the way.
            let t = drawn.trace(from, b.pos - from, HULL_MIN, HULL_MAX);
            let mut through = t.fraction < 0.9 && (b.pos - from).length() > 4.0;
            if through {
                // (With whatever the sweep had built on the spot.)
                drawn.take(place, 0);
                let mut again = before;
                again.step(&*drawn, i, &cv);
                through = again.pos.distance(b.pos) > 0.1;
            }
            wrong += u32::from(unseen || through);
        }
        (sweeps, wrong)
    }

    /// A chunk built and not yet handed over that the body's sweep meets
    /// is handed over the next time the renderer asks, ahead of the rest
    /// and even when it asks for none of them: the frame after the tick
    /// draws what that tick met.
    #[test]
    fn a_chunk_a_sweep_meets_is_drawn_next() {
        let entered = Place::enter(7, LENS);
        assert!(entered.is_ok(), "{:?}", entered.as_ref().err());
        let Ok((place, start)) = entered else {
            return;
        };
        // A chunk 5 km from the start, which no worker plans, built and
        // handed in here as a worker would: no thread and no waiting.
        let far = place.world(start.pos) + DVec3::new(5000.0, 0.0, 0.0);
        let key = ChunkKey::holding(far, 0);
        let (chunk, collider) = place.shared.build(key);
        place.shared.hand_in(key, chunk, collider);
        assert!(
            !place.shared.state().shown.contains(&key),
            "drawn before it is asked for"
        );
        let middle = key.corner() + DVec3::splat(key.side() * 0.5);
        let at = units_from(place.origin, middle);
        let _ = place
            .solid()
            .trace(at, Vec3::X, Vec3::splat(-1.0), Vec3::ONE);
        let (fresh, _) = place.changes(0);
        assert!(
            fresh.iter().any(|c| c.key == key),
            "{key:?} met but not handed over"
        );
    }

    /// One truth: on several seeds, every hook bite is on a drawn surface
    /// and no drawn surface is flown through, and the body is stopped only
    /// by what is drawn and passes through none of it, with every chunk
    /// standing and while they are still arriving, in CS:S's movement
    /// alone and in surf everything (what play starts in).
    #[test]
    fn the_body_and_the_hook_meet_only_what_is_drawn() {
        let (mut throws, mut bad_throws, mut sweeps, mut bad_sweeps) = (0, 0, 0, 0);
        for seed in [7u64, 1, 42, 3] {
            let entered = Place::enter(seed, LENS);
            assert!(entered.is_ok(), "seed {seed}: {:?}", entered.as_ref().err());
            let Ok((mut place, start)) = entered else {
                continue;
            };
            let mut drawn = Drawn::default();
            settle(&mut place, &mut drawn, start.pos);
            let (n, w) = hook_mismatches(&place, &drawn, units(start.pos) + Vec3::Y * 64.0, 60);
            eprintln!("seed {seed}: {n} throws, {w} not on what is drawn");
            throws += n;
            bad_throws += w;
            for (speed, surf_everything) in
                [(0.0, false), (3000.0, false), (0.0, true), (3000.0, true)]
            {
                let (n, w) =
                    body_mismatches(&mut place, &mut drawn, start, 1200, speed, surf_everything);
                eprintln!(
                    "seed {seed}: {n} body ticks from {speed} u/s (surf everything {surf_everything}), {w} against what is drawn"
                );
                sweeps += n;
                bad_sweeps += w;
            }
        }
        eprintln!(
            "{throws} throws, {bad_throws} mismatches; {sweeps} body ticks, {bad_sweeps} mismatches"
        );
        assert_eq!((bad_throws, bad_sweeps), (0, 0));
    }

    /// A stretch of a world's drawn surface that can be surfed: a place on
    /// a face (units), the face's normal there, which way along its level
    /// line (1 or -1) and how far (m) the face goes on that way.
    struct Stretch {
        at: Vec3,
        n: Vec3,
        dir: f32,
        len: f32,
    }

    /// The surfable stretches of the settled world within 150 m of where
    /// it starts: from one triangle in every 4 m of its finest drawn
    /// chunks that is 47 to 64 degrees from level, the drawn surface is
    /// followed along the triangle's level line a metre at a time, for as
    /// long as it is there, within the surf range (46 to 65 degrees) and
    /// within 20 degrees of the first triangle; 30 m of that is a stretch.
    /// The longest first.
    fn surf_stretches(place: &mut Place, start: Start) -> Vec<Stretch> {
        use crate::sets::fractal_surf::body::surfer::level;
        let mut faces: Vec<(Vec3, Vec3)> = Vec::new();
        for _ in 0..2400 {
            place.follow(start.pos, Vec3::ZERO);
            let (fresh, _) = place.changes(usize::MAX);
            for chunk in fresh {
                let (0, Some(mesh)) = (chunk.key.level, &chunk.mesh) else {
                    continue;
                };
                let corner = units_from(place.origin, chunk.key.corner());
                for [a, b, c] in mesh.corners() {
                    let n = (b - a).cross(c - a).normalize_or_zero();
                    let p = corner + (a + b + c) / 3.0 * M;
                    let steep = (64f32.to_radians().cos()..47f32.to_radians().cos()).contains(&n.y);
                    if steep && p.distance(units(start.pos)) < 150.0 * M {
                        faces.push((p, n));
                    }
                }
            }
            let (standing, wanted) = place.standing(start.pos, 600.0);
            if standing >= wanted {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // (In an order that is the same every run, whichever chunk came
        // first.)
        let key = |v: Vec3| v.to_array().map(f32::to_bits);
        faces.sort_by_key(|(p, _)| key(*p));
        let solid = place.solid();
        // The drawn face at `p`, looked for along `n`.
        let face = |p: Vec3, n: Vec3| {
            let ball = Vec3::splat(2.0);
            let t = solid.sweep(p + n * 60.0, -n * 120.0, -ball, ball);
            (t.fraction < 1.0 && !t.start_solid).then_some(t.normal)
        };
        let surf = 65f32.to_radians().cos()..crate::sets::fractal_surf::body::STANDABLE;
        let mut taken = HashSet::new();
        let mut out = Vec::new();
        for (p, n) in faces {
            if !taken.insert((p / (4.0 * M)).floor().as_ivec3()) {
                continue;
            }
            if face(p, n).is_none_or(|m| m.dot(n) < 0.99) {
                continue;
            }
            for dir in [1.0, -1.0] {
                let mut len = 0.0;
                for k in 1..=130 {
                    let q = p + level(n) * dir * (k as f32 * M);
                    if face(q, n).is_none_or(|m| !surf.contains(&m.y) || m.dot(n) < 0.94) {
                        break;
                    }
                    len = k as f32;
                }
                if len >= 30.0 {
                    out.push(Stretch { at: p, n, dir, len });
                }
            }
        }
        out.sort_by(|a, b| b.len.total_cmp(&a.len).then(key(a.at).cmp(&key(b.at))));
        out
    }

    /// Real worlds surf, in CS:S's movement alone and in surf everything:
    /// on five seeds, 24 of the surfable stretches near the start (of all
    /// lengths found, 30 to 81 m) are each ridden from 600 and from
    /// 1000 u/s along the level line, the strafe key held into the face,
    /// to 2 m short of the stretch's end or for five seconds (1.1 to 5 s:
    /// only seed 7 has faces long enough for five seconds at 600 u/s,
    /// three of them). The ride is the drawn world's, as it stands
    /// settled. Of a seed's 48 rides at most 2 are stopped (lose
    /// half their speed along the line), at least 40 keep 97 % of it, the
    /// median ride loses under half a percent of it a second, and four
    /// ticks in five are on the face.
    /// (It failed: on seed 9, 15 of the 48 rides were stopped in CS:S's
    /// movement alone and 7 in surf everything, by facets' edges.)
    /// What still stops a ride (1 of 48 on seed 11, 2 on seed 9, in both
    /// modes) is a facet's edge at a fold of the face, met by a hull more
    /// than a unit behind that facet's plane; and a ride that ends
    /// standing (up to 10 of 48, seed 9) met a part of the face under 45.6
    /// degrees.
    #[test]
    fn a_real_worlds_faces_are_surfed_without_being_stopped() {
        use crate::sets::fractal_surf::body::surfer::{off, ride};
        for seed in [7u64, 1, 3, 11, 9] {
            let entered = Place::enter(seed, LENS);
            assert!(entered.is_ok(), "seed {seed}: {:?}", entered.as_ref().err());
            let Ok((mut place, start)) = entered else {
                continue;
            };
            let stretches = surf_stretches(&mut place, start);
            let longest = stretches.first().map_or(0.0, |s| s.len);
            let of = |m: f32| stretches.iter().filter(|s| s.len >= m).count();
            eprintln!(
                "seed {seed}: {} stretches of 30 m, {} of 45 m, {} of 60 m, {} of 76 m (five seconds at 600 u/s); the longest {longest} m",
                stretches.len(),
                of(45.0),
                of(60.0),
                of(76.0)
            );
            assert!(stretches.len() >= 50, "seed {seed}: {}", stretches.len());
            let solid = place.solid();
            let step = stretches.len() / 24;
            for surf_everything in [false, true] {
                let cv = Convars {
                    surf_everything,
                    ..Convars::surf()
                };
                let (mut rides, mut stopped, mut kept, mut stood) = (0, 0, 0, 0);
                let (mut on, mut ticks) = (0, 0);
                // The share of its speed each ride lost a second.
                let mut losses = Vec::new();
                for s in stretches.iter().step_by(step).take(24) {
                    for speed in [600.0, 1000.0] {
                        let most = ((s.len - 2.0) * M / speed * cv.tickrate.per_second()) as u32;
                        let most = most.min(500);
                        let r = ride(&solid, &cv, off(s.at, s.n, 3.0), s.n, s.dir, speed, most);
                        rides += 1;
                        stopped += u32::from(r.least < 0.5 * speed);
                        kept += u32::from(r.least >= 0.97 * speed);
                        stood += u32::from(r.stood);
                        on += r.on;
                        ticks += r.ticks;
                        losses
                            .push((1.0 - r.end / speed) / (r.ticks.max(1) as f32 * cv.interval()));
                    }
                }
                losses.sort_by(f32::total_cmp);
                let median = losses.get(losses.len() / 2).copied().unwrap_or(1.0);
                let on = on as f32 / ticks.max(1) as f32;
                let secs = ticks as f32 * cv.interval() / rides.max(1) as f32;
                eprintln!(
                    "seed {seed}, surf everything {surf_everything}: {rides} rides of {secs:.2} s on average, {stopped} stopped, {kept} kept 97 % of their speed, {stood} ended standing; the median ride lost {:.2} % a second; on the face {:.0} % of the ticks",
                    median * 100.0,
                    on * 100.0
                );
                assert!(
                    rides == 48 && stopped <= 2 && kept >= 40 && median < 0.005 && on > 0.8,
                    "seed {seed}, surf everything {surf_everything}"
                );
            }
        }
    }
}
