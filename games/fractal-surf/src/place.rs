//! A world being visited: its map, its field on the CPU, and the chunks
//! built round the player on worker threads, each both a mesh to draw and
//! (the finest) a collider to stand on. What is drawn near the player is
//! what is collided with: the same triangles.
//!
//! The game counts in metres from the place's `origin` (a point of the
//! world, which is in metres too); the body counts in Source units from
//! the same origin, and meets the place through [`PlaceSolid`], the
//! kernel's edge.

use crate::body::{Solid, Trace, U2M};
use crate::collide::Collider;
use glam::{DVec3, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use ::world::terrain::chunks::Builds;
use world_gen::art::ColoredMesh;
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
    pub family: world_gen::art::MaterialFamily,
}

#[derive(Default)]
struct State {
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

/// A chunk built: its mesh, and its triangles as a collider.
type Built = (Arc<Chunk>, Option<Arc<Collider>>);

struct Shared {
    map: WorldMap,
    cpu: Arc<Cpu>,
    /// How a chunk is built ([`Shared::build`]; a test's may fail).
    make: fn(&Shared, ChunkKey) -> Built,
    state: Mutex<State>,
}

/// The world as its creatures ask it (`life.rs`).
impl crate::life::Air for Shared {
    fn room(&self, at: DVec3) -> f32 {
        world_gen::explore::service::Field::probe(&*self.cpu, &self.map, at, crate::life::ASK).d
    }

    fn nature(&self, at: DVec3) -> crate::life::Nature {
        let region = self.map.region_at(at);
        let life = region.life();
        // A light's colour: the palette's own, as bright as it goes.
        let colour = |t: f32| {
            let c = region.palette.at(t).map(world_gen::art::field::srgb_to_linear);
            let top = c.iter().copied().fold(1e-3, f32::max);
            c.map(|x| x / top)
        };
        crate::life::Nature {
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
        if state.shown.contains(&key) {
            return;
        }
        if let Some(c) = collider {
            state.colliders.insert(key, c);
        }
        state.built.insert(key, chunk.clone());
        state.fresh.push(chunk);
    }

    fn build(&self, key: ChunkKey) -> Built {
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
                let shown = ChunkKey::spanning(lo - margin, hi + margin, level)
                    .filter(|key| state.shown.contains(key));
                out.extend(shown.filter_map(|key| Some((key, state.colliders.get(&key)?.clone()))));
            }
            if build {
                let drawn = |key: &ChunkKey| {
                    (0..=COARSEST).any(|level| state.shown.contains(&key.ancestor(level)))
                };
                missing.extend(ChunkKey::spanning(lo, hi, 0).filter(|key| !drawn(key)));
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
            let _t = crate::prof::span("cpu:chunk built on the spot");
            crate::prof::add("n:chunks built on the spot", 1.0);
            let (chunk, collider) = (self.make)(self, key);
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

/// A chunk with no surface in it, built at once: for tests of what is
/// done with a place's chunks whatever is in them (meshing the 1600 chunks
/// of a real world takes most of a minute of processor).
#[cfg(test)]
fn hollow(_: &Shared, key: ChunkKey) -> Built {
    let (mesh, family) = (None, world_gen::art::MaterialFamily::default());
    (Arc::new(Chunk { key, mesh, family }), None)
}

/// A point of the body's (units from `origin`) in the world, metres.
pub fn world_of(origin: DVec3, p: Vec3) -> DVec3 {
    origin + p.as_dvec3() * f64::from(U2M)
}

/// A point of the world (metres) in the body's units from `origin`.
pub fn units_from(origin: DVec3, at: DVec3) -> Vec3 {
    ((at - origin) / f64::from(U2M)).as_vec3()
}

/// Builds of one chunk that may fail before it is left out.
const TRIES: u32 = 3;

pub struct Place {
    shared: Arc<Shared>,
    /// The chunks being built on the workers, each handed in as it is
    /// built (a build that fails is built again, until its last try).
    builds: Mutex<Builds<ChunkKey, ()>>,
    /// Where the game's metres (and the body's units) are counted from,
    /// a point of the world.
    pub origin: DVec3,
    planned: Option<DVec3>,
    /// Its creatures' simulation.
    life: Option<Arc<crate::life::Link>>,
}

impl Drop for Place {
    fn drop(&mut self) {
        // (The chunk workers stop when `builds` is dropped, after this,
        // letting the builds under way finish.)
        if let Some(life) = &self.life {
            life.alive.store(false, Ordering::Relaxed);
        }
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
        Self::at(
            spawn.at - origin,
            (-spawn.yaw).rem_euclid(std::f32::consts::TAU),
        )
    }

    fn at(stand: DVec3, yaw: f32) -> Self {
        Start {
            pos: stand.as_vec3() - Vec3::Y * 1.5,
            yaw,
        }
    }
}

impl Place {
    /// The world of `map`, entered where its search starts a player.
    pub fn enter(map: WorldMap, lens: Lens) -> Result<(Place, Start), String> {
        Place::enter_with(map, lens, Shared::build)
    }

    /// [`Place::enter`] with nothing in any chunk, each built at once:
    /// for tests of what a game does round a world whatever its shape.
    #[cfg(test)]
    pub fn enter_hollow(map: WorldMap, lens: Lens) -> Result<(Place, Start), String> {
        Place::enter_with(map, lens, hollow)
    }

    /// [`Place::enter`], its chunks built with `make`.
    fn enter_with(
        map: WorldMap,
        lens: Lens,
        make: fn(&Shared, ChunkKey) -> Built,
    ) -> Result<(Place, Start), String> {
        let seed = map.seed;
        let cpu = Arc::new(Cpu::default());
        let spawn = spawn_near(&mut WorldService::new(cpu.clone()), &map, DVec3::ZERO, lens)?
            .ok_or("There is no place to stand near where this world starts.")?;
        let origin = (spawn.at / 256.0).round() * 256.0;
        let shared = Arc::new(Shared {
            map,
            cpu,
            make,
            state: Mutex::new(State::default()),
        });
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get().saturating_sub(3).clamp(1, 8));
        let pool = {
            let shared = Arc::clone(&shared);
            work::Pool::new(
                "fractal-surf chunks",
                threads,
                work::Budget::process(),
                move |&key: &ChunkKey| {
                    let (chunk, collider) = (shared.make)(&shared, key);
                    shared.hand_in(key, chunk, collider);
                },
            )
        };
        // The planets hang alone: no particle shoals in the void.
        let life =
            (shared.map.chosen.kit != Some(world_gen::content::BiomeKit::Planets)).then(|| {
                let link = Arc::new(crate::life::Link::new(spawn.at));
                let (shared, life) = (shared.clone(), link.clone());
                work::again("life", crate::life::run(seed, shared, life));
                link
            });
        let mut place = Place {
            shared,
            builds: Mutex::new(Builds::new(pool, TRIES)),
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
        // (The builds' lock before the state's, as everywhere.)
        let builds = self.builds();
        let mut state = self.shared.state();
        builds.ask(
            keys.iter()
                .filter(|k| !state.built.contains_key(k))
                .copied(),
        );
        state.wanted = keys;
        state.stale = true;
    }

    fn builds(&self) -> MutexGuard<'_, Builds<ChunkKey, ()>> {
        self.builds.lock().unwrap_or_else(PoisonError::into_inner)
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
        work::again("view", move || {
            let _ = tx.send(world_gen::explore::view::View::new(
                &shared.map,
                origin,
                world_gen::explore::gpu::Table::NEAR,
            ));
            None
        });
        rx
    }

    /// The creatures round a player at `pos` (metres from the origin)
    /// moving at `vel` (metres a second), as last simulated.
    pub fn creatures(&self, pos: Vec3, vel: Vec3) -> Option<Arc<crate::life::Shot>> {
        let life = self.life.as_ref()?;
        *life.player.lock().unwrap_or_else(PoisonError::into_inner) = (self.world(pos), vel);
        Some(life.shot())
    }

    /// What the renderer is to draw from now on: the chunks built since it
    /// last asked (those built for a sweep all at once, at most `most` of
    /// the rest), and those to drop. A chunk is dropped only once every
    /// chunk wanted stands and has been given: what replaces it is drawn
    /// before it goes. What this hands over is, from this moment, what the
    /// body and the hook meet.
    pub fn changes(&self, most: usize) -> (Vec<Arc<Chunk>>, Vec<ChunkKey>) {
        let mut builds = self.builds();
        // (What was built is handed in already.)
        for key in builds.take().given_up {
            eprintln!("fractal-surf: the chunk {key:?} failed to build {TRIES} times; left out");
        }
        let mut state = self.shared.state();
        // With the workers idle, a wanted chunk not there is one whose build
        // failed: asked for again.
        let mut idle = builds.idle();
        if idle {
            let missing: Vec<ChunkKey> = state
                .wanted
                .iter()
                .filter(|k| !state.built.contains_key(k) && !builds.given_up(k))
                .copied()
                .collect();
            if !missing.is_empty() {
                builds.ask(missing);
                idle = false;
            }
        }
        drop(builds);
        let mut fresh = std::mem::take(&mut state.urgent);
        let n = state.fresh.len().min(most);
        fresh.extend(state.fresh.drain(..n));
        for chunk in &fresh {
            state.shown.insert(chunk.key);
        }
        // (Those no longer wanted are looked for once after each plan,
        // not every frame.)
        if state.stale && idle && state.fresh.is_empty() {
            state.stale = false;
            let wanted: HashSet<ChunkKey> = state.wanted.iter().copied().collect();
            // A superseded parent can still catch the claw in front of
            // the fine faces. Don't let hash order decide which side of
            // the rider retains it while the distant skyline retires.
            let (mut splits, mut departures): (Vec<_>, Vec<_>) = state
                .built
                .keys()
                .filter(|k| !wanted.contains(k))
                .copied()
                .partition(|k| k.level > 0 && k.children().all(|c| wanted.contains(&c)));
            splits.sort_unstable_by_key(|k| (std::cmp::Reverse(k.level), k.at.to_array()));
            departures.extend(splits);
            state.dropping = departures;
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
        // A superseded worker result may also be in today's uploads.
        // The renderer applies removals first; don't resurrect it there.
        fresh.retain(|c| !gone.contains(&c.key));
        (fresh, gone)
    }

    /// Only block when entering or relaunching. `changes` clears stale
    /// after the workers finish and the last batch has been handed over.
    /// On a jump, old coarse meshes can overlap the new fine ones. The
    /// hook meets everything shown: don't let it bite a vanishing face.
    pub fn launch_ready(&self) -> Result<bool, String> {
        let state = self.shared.state();
        if state.stale || !state.dropping.is_empty() {
            return Ok(false);
        }
        // The pool can also become idle by exhausting its retries. Check
        // once at handover, not on every play frame or while workers run.
        if let Some(key) = state.wanted.iter().find(|key| !state.shown.contains(key)) {
            return Err(format!(
                "world {:x}: missing launch chunk {key:?} after {TRIES} attempts",
                self.map().seed
            ));
        }
        Ok(true)
    }

    #[cfg(test)]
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

    /// A different start without leaving this atlas. Probe the field
    /// just as at first launch, never the worker's current chunk set.
    pub fn landfall(&self, coast: world_cpu::Coast) -> Result<Start, String> {
        let mut service = WorldService::new(self.shared.cpu.clone());
        let lip = coast.berth(self.map())?;
        let at = world_gen::explore::stand_at(&mut service, self.map(), lip)?
            .ok_or_else(|| format!("{}: no place to stand", coast.name()))?;
        Ok(Start::at(at - self.origin, 0.))
    }

    /// The name of the region `p` (metres from the origin) is in
    /// ("Mandelbulb by night").
    pub fn locality(&self, p: Vec3) -> world_cpu::Locality {
        let at = self.world(p);
        if self.map().chosen.kit.is_some_and(|k| k.is_mixed())
            && let Ok(seen) = self.shared.cpu.seen(self.map(), at)
            && let Some(name) = seen.island((at - seen.view.origin).as_vec3())
        {
            return name;
        }
        world_cpu::Locality {
            name: self.shared.map.region_at(at).name(),
            ..Default::default()
        }
    }

    /// Room on either side of a moving rider, in metres. Two samples
    /// of the local field suffice for a fly-by, even between contacts.
    /// These are clearance estimates, never used for collision.
    pub fn clearance(&self, pos: Vec3, right: Vec3) -> [f32; 2] {
        let at = self.world(pos);
        let Ok(seen) = self.shared.cpu.seen(self.map(), at) else {
            return [f32::INFINITY; 2];
        };
        let p = (at - seen.view.origin).as_vec3();
        let cell = world_gen::explore::chunks::FINEST_CELL;
        [-1.6, 1.6].map(|offset| seen.met(p + offset * right, cell).probe.d)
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
        // The sweep seen from each chunk's corner.
        let hits = meeting
            .into_iter()
            .map(|(corner, collider)| collider.trace(a - corner, delta, mins, maxs));
        let best = hits.fold(Trace::clear(b), Trace::nearer);
        Trace {
            end: a + delta * best.fraction,
            ..best
        }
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
    use crate::body::{Body, Convars, Intent, metres, units};
    use crate::hook::M;

    #[test]
    fn a_gap_between_worker_deliveries_is_not_a_complete_launch() -> Result<(), String> {
        let (place, start) = Place::enter_hollow(WorldMap::new(7), LENS)?;
        place.builds().finish();
        place.changes(usize::MAX);
        assert!(place.launch_ready()?);
        // Model the interval after the renderer took the near batch,
        // before a worker handed in a piece of the arch beyond it.
        let at = place.world(start.pos);
        let key = {
            let mut state = place.shared.state();
            let key = state
                .wanted
                .iter()
                .find(|k| k.distance(at) > 200.)
                .copied()
                .ok_or("no outer chunk")?;
            state.built.remove(&key);
            state.shown.remove(&key);
            state.stale = true;
            key
        };
        assert!(!place.launch_ready()?, "still building the skyline");
        let (chunk, collider) = hollow(&place.shared, key);
        place.shared.hand_in(key, chunk, collider);
        assert!(!place.launch_ready()?, "still waiting for upload");
        place.changes(64);
        assert!(place.launch_ready()?);
        Ok(())
    }

    #[test]
    fn a_missing_deck_chunk_after_the_last_retry_is_not_a_launch() -> Result<(), String> {
        let (place, start) = Place::enter_hollow(WorldMap::new(7), LENS)?;
        let at = place.world(start.pos);
        let mut builds = place.builds();
        builds.finish();
        let mut state = place.shared.state();
        let key = *state
            .wanted
            .iter()
            .find(|k| k.distance(at) == 0.)
            .ok_or("no deck")?;
        state.built.remove(&key);
        state.fresh.retain(|c| c.key != key);
        drop(state);
        for _ in 0..TRIES {
            builds.failed(key);
        }
        drop(builds);
        place.changes(usize::MAX);
        assert!(place.launch_ready().is_err(), "missing deck chunk accepted");
        Ok(())
    }

    /// Once a split has been uploaded, an old low-resolution face at
    /// the same point must not linger behind a backlog of distant keys.
    #[test]
    fn replacements_retire_before_departures() -> Result<(), String> {
        let (place, _) = Place::enter_hollow(WorldMap::new(7), LENS)?;
        place.builds().finish();
        place.changes(usize::MAX);
        let parent = ChunkKey::holding(DVec3::ZERO, 1);
        let mut keys: Vec<_> = (1..=64)
            .map(|i| ChunkKey::holding(DVec3::X * (1000. + 256. * i as f64), 1))
            .collect();
        keys.push(parent);
        for key in keys.into_iter().chain(parent.children()) {
            let (chunk, collider) = hollow(&place.shared, key);
            place.shared.hand_in(key, chunk, collider);
        }
        {
            let mut state = place.shared.state();
            state.wanted = parent.children().collect();
            state.stale = true;
        }
        let (fresh, gone) = place.changes(usize::MAX);
        assert!(gone.contains(&parent), "old parent still hookable");
        assert!(fresh.iter().all(|c| !gone.contains(&c.key)));
        assert!(
            parent
                .children()
                .all(|key| place.shared.state().shown.contains(&key))
        );
        assert!(gone.len() <= DROPS_A_FRAME);
        Ok(())
    }

    /// Chunks left behind leave a few a frame, never all at once (freeing
    /// them in one go was a frame of 80 to 150 ms), and they do leave.
    #[test]
    fn chunks_left_behind_leave_a_few_a_frame() {
        let entered = Place::enter_with(WorldMap::new(7), LENS, hollow);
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
                let idle = place.builds().idle();
                let state = place.shared.state();
                let delivered = idle && state.fresh.is_empty() && !state.stale;
                let retired = state.dropping.is_empty();
                drop(state);
                if delivered {
                    // A released player would still be able to hook
                    // obsolete triangles until the last batch retires.
                    assert_eq!(place.launch_ready(), Ok(retired));
                    if retired {
                        break;
                    }
                }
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

    /// A chunk whose build fails (a bug, an overflow in a debug build) is
    /// built again, and the chunks left behind still leave: the build that
    /// failed holds nothing for good.
    #[test]
    fn a_chunk_whose_build_fails_holds_nothing() {
        static FAILED: Mutex<Option<ChunkKey>> = Mutex::new(None);
        fn fails_once(shared: &Shared, key: ChunkKey) -> Built {
            {
                let mut failed = FAILED.lock().unwrap();
                if failed.is_none() {
                    *failed = Some(key);
                    drop(failed);
                    panic!("a build that fails");
                }
            }
            hollow(shared, key)
        }
        let entered = Place::enter_with(WorldMap::new(7), LENS, fails_once);
        assert!(entered.is_ok(), "{:?}", entered.as_ref().err());
        let Ok((mut place, start)) = entered else {
            return;
        };
        place.follow(start.pos, Vec3::ZERO);
        let began = web_time::Instant::now();
        let mut came = HashSet::new();
        let failed = loop {
            let (fresh, _) = place.changes(64);
            came.extend(fresh.iter().map(|c| c.key));
            if let Some(key) = *FAILED.lock().unwrap()
                && came.contains(&key)
            {
                break key;
            }
            assert!(
                began.elapsed().as_secs() < 60,
                "{:?} failed and was never built; {} others were",
                FAILED.lock().unwrap(),
                came.len()
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        place.follow(start.pos + Vec3::X * 900.0, Vec3::ZERO);
        let began = web_time::Instant::now();
        loop {
            let (_, gone) = place.changes(64);
            if !gone.is_empty() {
                break;
            }
            assert!(
                began.elapsed().as_secs() < 60,
                "after {failed:?} failed, nothing left behind left in a minute"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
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
    /// after `steps` steps of drifting (twenty a second), a player surfing
    /// through for the last quarter of them, hardly one is in the world
    /// (under 1 in 100; none deep in it); in every world of `seeds`. (The
    /// world's air alone is asked: no chunk is built.)
    fn motes_keep_to_the_open_air(seeds: std::ops::RangeInclusive<u64>, steps: u32) {
        use crate::life::{Air, Life, STEP};
        let seeds: Vec<u64> = seeds.collect();
        let failed: Vec<String> = work::par_map(&seeds, &work::Budget::process(), |&seed| {
            let map = WorldMap::new(seed);
            let cpu = Arc::new(Cpu::default());
            let spawn = spawn_near(&mut WorldService::new(cpu.clone()), &map, DVec3::ZERO, LENS)?
                .ok_or("no place to stand")?;
            let (make, state) = (
                Shared::build as fn(&Shared, ChunkKey) -> Built,
                Mutex::default(),
            );
            let air: &dyn Air = &Shared {
                map,
                cpu,
                make,
                state,
            };
            // (The feet, as a visit starts.)
            let mut at = spawn.at - DVec3::Y * 1.5;
            let mut life = Life::new(seed, &crate::life::KINDS);
            let began = web_time::Instant::now();
            for step in 0..steps {
                let going = if step > steps * 3 / 4 {
                    Vec3::new(18.0, 0.0, 6.0)
                } else {
                    Vec3::ZERO
                };
                life.step(air, at, going);
                at += (going * STEP).as_dvec3();
            }
            let spent = began.elapsed().as_secs_f32() / steps as f32 * 1000.0;
            let rooms: Vec<f32> = life.members(0).map(|(p, _)| air.room(p)).collect();
            let inside = rooms.iter().filter(|d| **d < 0.0).count();
            let deep = rooms.iter().filter(|d| **d < -1.5).count();
            println!(
                "seed {seed}: {} motes, {inside} in the world, {deep} deep, {spent:.2} ms a step",
                rooms.len()
            );
            if rooms.len() <= 500 || inside * 100 >= rooms.len() || deep > 0 {
                return Err(format!("{} motes, {inside} in, {deep} deep", rooms.len()));
            }
            Ok(())
        })
        .into_iter()
        .zip(&seeds)
        .filter_map(|(held, seed)| {
            held.expect("a world's check panicked")
                .err()
                .map(|e| format!("seed {seed}: {e}"))
        })
        .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// The worlds of 1 to 3, eight seconds.
    #[test]
    fn a_worlds_motes_keep_to_its_open_air() {
        motes_keep_to_the_open_air(1..=3, 160);
    }

    /// Entering a world puts the body on its ground: it lands within a
    /// second, stands, and can run and hop there, colliding with the same
    /// chunks the renderer is given.
    #[test]
    fn a_world_is_entered_and_stood_in() {
        let entered = Place::enter(WorldMap::new(7), LENS);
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
        assert!(!place.locality(metres(b.pos)).name.is_empty());
    }

    /// A curated opening must be usable with the real hull and the
    /// triangles given to the renderer, not just the analytical field.
    #[test]
    fn every_fractal_opens_on_solid_ground_with_room_to_jump() -> Result<(), String> {
        for kit in world_gen::content::BiomeKit::FRACTALS {
            let map = WorldMap::chosen(
                11,
                world_gen::explore::Chosen {
                    kit: Some(kit),
                    grow: None,
                },
            );
            let (place, start) = Place::enter(map, LENS)?;
            let solid = place.solid();
            let mut b = Body::at(units(start.pos));
            let cv = Convars::surf();
            for _ in 0..100 {
                b.step(&solid, Intent::default(), &cv);
            }
            assert!(b.ground.is_some(), "{kit:?} has no footing: {b:?}");
            let floor = metres(b.pos);
            assert!(
                floor.distance(start.pos) < 2.,
                "{kit:?}: drop from {:?} to {floor:?}",
                start.pos
            );
            let mut rise = 0.0_f32;
            for _ in 0..50 {
                b.step(
                    &solid,
                    Intent {
                        yaw: start.yaw,
                        fwd: 1.,
                        jump: true,
                        ..Intent::default()
                    },
                    &cv,
                );
                rise = rise.max(metres(b.pos).y - floor.y);
            }
            assert!(rise > 1., "{kit:?}: only {rise} m of headroom");
        }
        Ok(())
    }

    /// A missed bank should lead to another chance to steer, not an
    /// uninterrupted kilometre of free fall. Use the live movement and
    /// collision path, with no grapple to rescue a bad opening.
    #[test]
    fn mandelbulb_runaway_hops_find_a_second_surface() -> Result<(), String> {
        for seed in 0..4 {
            let map = WorldMap::chosen(
                seed,
                world_gen::explore::Chosen {
                    kit: Some(world_gen::content::BiomeKit::Bulbs),
                    grow: None,
                },
            );
            let (place, start) = Place::enter(map, LENS)?;
            let solid = place.solid();
            let cv = Convars::surf();
            let mut b = Body::at(units(start.pos));
            let mut last = start.pos.y;
            let mut deepest = last;
            let mut longest = 0_f32;
            for tick in 0..1600 {
                let event = b.step(
                    &solid,
                    Intent {
                        yaw: start.yaw,
                        fwd: if (100..465).contains(&tick) { 1. } else { 0. },
                        jump: tick >= 180,
                        ..Intent::default()
                    },
                    &cv,
                );
                let height = metres(b.pos).y;
                deepest = deepest.min(height);
                longest = longest.max(last - height);
                if b.ground.is_some() || b.surf.is_some() || event == Some(crate::body::Event::Jump)
                {
                    last = height;
                }
            }
            assert!(
                deepest < start.pos.y - 30. && longest < 500.,
                "seed {seed}: low {deepest}, free drop {longest}"
            );
        }
        Ok(())
    }

    /// A run and held jump on each launch deck give repeated hops, then
    /// deliver the unsteered body to a surfable face, not a void or a wall.
    #[test]
    fn launch_decks_lead_into_a_bank() -> Result<(), String> {
        for kit in crate::menu::PRACTICE {
            let map = WorldMap::chosen(
                42,
                world_gen::explore::Chosen {
                    kit: Some(kit),
                    grow: None,
                },
            );
            let (place, start) = Place::enter(map, LENS)?;
            let solid = place.solid();
            let mut b = Body::at(units(start.pos));
            let mut hops = 0;
            let mut bank = false;
            for tick in 0..800 {
                let input = Intent {
                    yaw: start.yaw,
                    fwd: 1.0,
                    jump: tick >= 65,
                    ..Intent::default()
                };
                if b.step(&solid, input, &Convars::surf()) == Some(crate::body::Event::Jump) {
                    hops += 1;
                }
                if metres(b.pos).y < start.pos.y - 5.0
                    && b.surf.is_some_and(|n| (0.4..0.7).contains(&n.y))
                {
                    bank = true;
                    break;
                }
            }
            assert!(
                hops >= 2 && bank,
                "{kit:?}: {hops} hops, bank {bank}, {b:?}"
            );
        }
        Ok(())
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
        use crate::hook::{self, Hook};
        let solid = place.solid();
        let (mut throws, mut wrong) = (0, 0);
        for k in 0..n {
            // A golden spiral of directions, up and down.
            let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).sqrt();
            let a = k as f32 * 2.399_963;
            let aim = Vec3::new(r * a.cos(), y * 0.8, r * a.sin()).normalize();
            let mut hook = Hook::Stowed;
            let mut body = crate::body::Body::at(eye - Vec3::Y * 64.0);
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
        use crate::body::{Body, Convars, HULL_MAX, HULL_MIN, Intent};
        let solid = place.solid();
        let cv = Convars {
            surf_everything,
            ..Convars::surf()
        };
        let mut b = Body::at(units(start.pos) + Vec3::Y * 40.0);
        let (f, _) = crate::body::basis(start.yaw);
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
        let entered = Place::enter(WorldMap::new(7), LENS);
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

    /// One truth: in every map, every hook bite is on a drawn
    /// surface and no drawn surface is flown through, and the body is
    /// stopped only by what is drawn and passes through none of it, over
    /// `ticks` ticks from a stand and from 3000 u/s, in CS:S's movement
    /// alone and in surf everything (what play starts in). `settled`:
    /// every chunk stands before the first throw and the first tick; else
    /// the chunks are still arriving all the while, and the hook is thrown
    /// last, at what has arrived.
    fn only_what_is_drawn_is_met(
        maps: impl IntoIterator<Item = WorldMap>,
        settled: bool,
        ticks: u32,
        hooks: u32,
    ) {
        let (mut throws, mut bad_throws, mut sweeps, mut bad_sweeps) = (0, 0, 0, 0);
        for map in maps {
            let seed = map.seed;
            let kit = map.chosen.kit;
            let entered = Place::enter(map, LENS);
            assert!(
                entered.is_ok(),
                "seed {seed} {kit:?}: {:?}",
                entered.as_ref().err()
            );
            let Ok((mut place, start)) = entered else {
                continue;
            };
            let mut drawn = Drawn::default();
            let eye = units(start.pos) + Vec3::Y * 64.0;
            let mut thrown = |place: &Place, drawn: &Drawn| {
                let (n, w) = hook_mismatches(place, drawn, eye, hooks);
                eprintln!("seed {seed} {kit:?}: {n} throws, {w} not on what is drawn");
                throws += n;
                bad_throws += w;
            };
            if settled {
                settle(&mut place, &mut drawn, start.pos);
                thrown(&place, &drawn);
            }
            for (speed, surf_everything) in
                [(0.0, false), (3000.0, false), (0.0, true), (3000.0, true)]
            {
                let (n, w) =
                    body_mismatches(&mut place, &mut drawn, start, ticks, speed, surf_everything);
                eprintln!(
                    "seed {seed} {kit:?}: {n} body ticks from {speed} u/s (surf everything {surf_everything}), {w} against what is drawn"
                );
                sweeps += n;
                bad_sweeps += w;
            }
            if !settled {
                thrown(&place, &drawn);
            }
        }
        eprintln!(
            "{throws} throws, {bad_throws} mismatches; {sweeps} body ticks, {bad_sweeps} mismatches"
        );
        assert_eq!((bad_throws, bad_sweeps), (0, 0));
    }

    /// The worlds of 7, 1 and 42 as their chunks arrive, a second and a
    /// half each way.
    #[test]
    fn the_body_and_the_hook_meet_only_what_is_drawn() {
        only_what_is_drawn_is_met([7, 1, 42].map(WorldMap::new), false, 150, 12);
    }

    #[test]
    fn the_body_and_the_hook_meet_the_drawn_landscapes() {
        let maps = world_gen::content::BiomeKit::FRACTALS
            .into_iter()
            .chain(crate::menu::PRACTICE)
            .map(|kit| {
                WorldMap::chosen(
                    7,
                    world_gen::explore::Chosen {
                        kit: Some(kit),
                        grow: None,
                    },
                )
            });
        only_what_is_drawn_is_met(maps, false, 150, 12);
    }

    fn settled(
        kit: world_gen::content::BiomeKit,
        seed: u64,
    ) -> Result<(Place, Start, crate::game::Run), String> {
        let map = WorldMap::chosen(
            seed,
            world_gen::explore::Chosen {
                kit: Some(kit),
                grow: None,
            },
        );
        let (place, start) = Place::enter(map, LENS)?;
        place.builds().finish();
        place.changes(usize::MAX);
        assert!(place.launch_ready()?);
        let mut run = crate::game::Run::new();
        run.world = Arc::new(place.solid());
        Ok((place, start, run))
    }

    /// At the default settings the loaded launch supports a real throw
    /// and an independent hook-free descent onto another planet. A name
    /// in the void does not count: check a landing impulse on the mesh.
    #[test]
    fn the_isthmus_leads_to_a_second_surfable_body() -> Result<(), String> {
        let (place, start, mut run) = settled(world_gen::content::BiomeKit::Planets, 43)?;
        run.cv.surf_everything = true;
        let mut caught = false;
        for angle in [5.0_f32, 12.0, 20.0] {
            let yaw = start.yaw - std::f32::consts::FRAC_PI_4;
            run.put_at(start.pos, yaw);
            for tick in 0..320 {
                run.intent = Intent {
                    yaw,
                    pitch: angle.to_radians(),
                    throw: tick == 65,
                    ..Intent::default()
                };
                run.step();
                caught |= run.hook.bitten();
                if caught {
                    break;
                }
            }
            if caught {
                break;
            }
        }
        assert!(caught, "no grapple on the opening bank");
        run.put_at(start.pos, start.yaw);
        let mut bank = 0.;
        for tick in 0..4100 {
            run.intent = Intent {
                yaw: start.yaw,
                fwd: f32::from(u8::from(tick >= 65)),
                jump: tick >= 115,
                ..Intent::default()
            };
            let before = run.vel().y;
            let landings = run.tally.landings;
            run.step();
            if run.body.surf.is_some() && run.pos().y > -280. && run.vel().z < -15. {
                bank += run.cv.interval();
            }
            // Land and the held-key jump are separate movement ticks.
            if run.pos().y < -840.
                && run.pos().z < -1000.
                && before < -50.
                && run.tally.landings > landings
            {
                // Confirm the landing on the lower field independently
                // of the velocity change and the territory label.
                let at = place.world(run.pos());
                let seen = place.shared.cpu.seen(place.map(), at)?;
                let sample = seen.met((at - seen.view.origin).as_vec3(), 2.0);
                assert!(sample.probe.d.abs() < 2.0, "{:?}", sample.probe);
                assert_eq!(place.locality(run.pos()).name, "Sierpinski");
                assert!(bank > 0.5 && run.vel().z < -30.);
                return Ok(());
            }
        }
        Err(format!("did not reach the lower planet: {:?}", run.pos()))
    }

    /// Reach the roof under momentum, not hanging from a grapple. Check
    /// the hull is actually up against a downward-facing surface AND
    /// loses more upward velocity there than gravity alone can explain.
    #[test]
    fn a_westward_throw_can_ride_the_ceiling() -> Result<(), String> {
        let (place, start, mut run) = settled(world_gen::content::BiomeKit::Chasm, 7)?;
        let solid = place.solid();
        run.cv.surf_everything = true;
        let dt = run.cv.interval();
        // Default look sensitivity, 970 mouse units left and 395 up.
        let yaw = start.yaw - 0.8536;
        run.put_at(start.pos, yaw);
        let (mut riding, mut push) = (0., 0.);
        for tick in 0..1000 {
            run.intent = Intent {
                yaw,
                pitch: 0.2476,
                fwd: if (69..277).contains(&tick) { 1. } else { 0. },
                throw: tick == 69,
                jump: tick >= 148,
                let_go: tick == 450,
                ..Intent::default()
            };
            if tick == 450 {
                assert!(run.hook.bitten());
            }
            let before = run.vel();
            run.step();
            if tick <= 450 {
                continue;
            }
            // Independently locate the hull centre in the moving section.
            // Only count the inside of the first interval between windows.
            let p = run.pos() + (run.body.mins() + run.body.maxs()) * (0.5 / M);
            let s = -p.x;
            let angle = (s - 146.) * std::f32::consts::FRAC_PI_2 / 204.;
            let offset =
                glam::Vec2::new(p.y + 14., p.z + 96.) - 18. * glam::Vec2::from_angle(angle);
            let in_bore = (118. ..302.).contains(&s) && (25. ..29.).contains(&offset.length());
            let head = solid.sweep(
                run.body.pos,
                Vec3::Y * (0.5 * M),
                run.body.mins(),
                run.body.maxs(),
            );
            if in_bore && run.vel().x < -20. && head.hit() && head.normal.y < -0.67 {
                assert_eq!(run.hook, crate::hook::Hook::Stowed);
                riding += dt;
                push += before.y - run.vel().y - run.cv.gravity * dt / M;
                if riding >= 0.5 && push > 3. {
                    return Ok(());
                }
            } else {
                (riding, push) = (0., 0.);
            }
        }
        Err("no sustained free ride on the inside of the barrel roof".into())
    }

    /// A first throw can reach the circles before leaving the lip.
    /// A second departure must work without a throw: get into the
    /// suspended vaults and spend time riding, not just falling.
    #[test]
    fn the_chasm_has_both_a_hold_and_a_descent() -> Result<(), String> {
        for seed in 0..2 {
            let (_place, start, mut run) = settled(world_gen::content::BiomeKit::Chasm, seed)?;
            let mut cast = false;
            let mut descent = false;
            for (yaw, throw) in [(0., true), (0., false), (-0.42, false), (0.42, false)] {
                let yaw = start.yaw + yaw;
                run.put_at(start.pos, yaw);
                let mut bank = 0.;
                for tick in 0..1700 {
                    run.intent = Intent {
                        yaw,
                        pitch: 0.19,
                        throw: throw && tick == 65,
                        fwd: if (65..360).contains(&tick) { 1. } else { 0. },
                        jump: tick >= 145,
                        ..Intent::default()
                    };
                    run.step();
                    if throw {
                        cast |= run.hook.bitten();
                        if cast || tick > 220 {
                            break;
                        }
                    } else if run.pos().y < -112.
                        && run.body.surf.is_some()
                        && run.body.hspeed() > 290.
                    {
                        bank += run.cv.interval();
                        if bank >= 0.25 {
                            descent = true;
                            break;
                        }
                    } else {
                        bank = 0.;
                    }
                }
                if descent {
                    break;
                }
            }
            assert!(
                cast && descent,
                "seed {seed}: cast={cast} descent={descent}"
            );
        }
        Ok(())
    }

    /// Running off the lip above a transverse swell used to leave the
    /// rider falling past hook range to the bottom of the next trough.
    /// A catch must give time on a surf face, not just break the fall.
    #[test]
    fn missing_the_first_swell_leads_to_a_ride() -> Result<(), String> {
        let (_place, start, mut run) = settled(world_gen::content::BiomeKit::Atlas, 3902)?;
        run.put_at(start.pos, start.yaw);
        let mut riding = 0.;
        for tick in 0..1065 {
            run.intent = Intent {
                yaw: start.yaw,
                fwd: if (65..220).contains(&tick) { 1. } else { 0. },
                jump: tick >= 135,
                ..Intent::default()
            };
            run.step();
            let drop = start.pos.y - run.pos().y;
            if drop > crate::hook::SPEED * crate::hook::LIFE / M {
                break;
            }
            if drop > 35. && run.body.surf.is_some() {
                riding += run.cv.interval();
                if riding >= 0.25 {
                    return Ok(());
                }
            } else {
                riding = 0.;
            }
        }
        Err("no sustained bank on the way down".into())
    }

    /// Cast for the middle, then either fork. A line only counts after a
    /// bite, a real journey and a change of island on the same layer. Use
    /// the actual hook and movement on the triangles of a settled opening.
    #[test]
    fn the_atlas_offers_more_than_one_departure() -> Result<(), String> {
        for seed in 0..2 {
            let (place, start, mut run) = settled(world_gen::content::BiomeKit::Atlas, seed)?;
            let mut exits = HashSet::new();
            let mut paths = 0;
            let home = place.locality(start.pos).name;
            for (azimuth, elevation) in [
                (-15_f32, 8_f32),
                (0., 11.),
                (20., 18.),
                (40., 19.),
                (55., 22.),
            ] {
                let yaw = start.yaw + azimuth.to_radians();
                run.put_at(start.pos, yaw);
                let mut bitten = false;
                let mut departed = false;
                for tick in 0..730 {
                    run.intent = Intent {
                        yaw,
                        pitch: elevation.to_radians(),
                        throw: tick == 65,
                        jump: tick >= 145,
                        fwd: if (65..220).contains(&tick) { 1. } else { 0. },
                        let_go: tick == 425,
                        ..Default::default()
                    };
                    run.step();
                    bitten |= run.hook.bitten();
                    if bitten
                        && tick % 20 == 0
                        && run.pos().y > -148.
                        && run.pos().distance(start.pos) > 70.
                    {
                        let name = place.locality(run.pos()).name;
                        if name != home {
                            // Two swings through the same opening can
                            // emerge on opposite sides of the next island.
                            exits.insert(name);
                            departed = true;
                        }
                    }
                }
                paths += usize::from(departed);
            }
            assert!(
                paths >= 2 && exits.len() >= 2,
                "seed {seed}: {paths} swings to {exits:?}"
            );
        }
        Ok(())
    }

    /// The same landfall API also serves atlas surveys. Increasing the
    /// pitch must not put a launch in the previous province or in air.
    #[test]
    fn landfall_follows_survey_growth() -> Result<(), String> {
        let map = WorldMap::chosen(
            311,
            world_gen::explore::Chosen {
                kit: Some(world_gen::content::BiomeKit::Atlas),
                grow: Some(3.),
            },
        );
        let (place, _) = Place::enter_hollow(map, LENS)?;
        for coast in world_cpu::Coast::ALL {
            let start = place.landfall(coast)?;
            assert_eq!(place.locality(start.pos).coast, coast);
        }
        assert!(world_cpu::Coast::Grove.berth(&WorldMap::new(311)).is_err());
        Ok(())
    }

    /// Run off each lip without tether assistance: down the centre or
    /// taking either fork. Require a sustained carve on the formation,
    /// not the undertow, and a forward hold for a second way out.
    #[test]
    fn each_landfall_has_a_ride_and_an_overhead_bite() -> Result<(), String> {
        use world_cpu::Coast;
        let (mut place, _, mut run) = settled(world_gen::content::BiomeKit::Atlas, 43)?;
        for coast in Coast::ALL.into_iter().filter(|c| *c != Coast::Lagoon) {
            let start = place.landfall(coast)?;
            place.follow(start.pos, Vec3::ZERO);
            place.builds().finish();
            place.changes(usize::MAX);
            while !place.launch_ready()? {
                let (_, retired) = place.changes(usize::MAX);
                assert!(!retired.is_empty(), "{coast:?} launch stalled");
            }
            let mut longest = 0_f32;
            for yaw in [0., -0.75, 0.75] {
                run.put_at(start.pos, yaw);
                let mut riding = 0.;
                for tick in 0..700 {
                    run.intent = Intent {
                        yaw,
                        fwd: if (65..220).contains(&tick) { 1. } else { 0. },
                        jump: tick >= 145,
                        ..Default::default()
                    };
                    run.step();
                    if tick == 60 && yaw == 0. {
                        assert!(run.body.ground.is_some(), "{coast:?} lacks footing");
                        let eye = run.body.pos + Vec3::Y * run.body.eye;
                        let holds = [11_f32, 16., 21.].into_iter().any(|pitch| {
                            let dir = view::Eye {
                                pitch: pitch.to_radians(),
                                ..Default::default()
                            }
                            .forward();
                            crate::hook::would_bite(&|a, d, r| run.world.hook(a, d, r), eye, dir)
                                .is_some_and(|d| d > 20. * M)
                        });
                        assert!(holds, "{coast:?} lacks a forward hold");
                    }
                    if run.body.surf.is_some()
                        && run.pos().y > -55.
                        && place.locality(run.pos()).name == coast.name()
                    {
                        riding += run.cv.interval();
                        longest = longest.max(riding);
                    } else {
                        riding = 0.;
                    }
                }
            }
            eprintln!("{coast:?}: {longest:.2}s continuous on a bank");
            assert!(longest >= 1.0, "{coast:?}: only {longest}s on a bank");
        }
        Ok(())
    }
}
