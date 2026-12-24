//! The world: every fact of the game in one struct, and the step that moves
//! it on, a fixed list of stages read top to bottom.
//!
//! Each stage is an arm of `World::step`'s one `match`, calling into the
//! module that owns it (`docs/rewrite-contract.md` says who owns which); a
//! new stage is a new `Stage`, and the compiler asks for its arm and name.

use std::{
    collections::VecDeque,
    sync::Arc,
    time::Duration,
};
use web_time::Instant;

use glam::{Vec2, Vec3};
use voxphys::{Owner, Physics, Rates};

use crate::{
    body::Person,
    content::Content,
    event::Event,
    ids::{Arena, BodyKey, PersonId},
    items::Item,
};

/// Steps a second, and one step's length (s).
pub const STEPS_PER_S: u32 = 60;
pub const STEP_S: f32 = 1.0 / STEPS_PER_S as f32;
/// Standard gravity (m/s²).
pub(crate) const G: f32 = 9.806_65;
/// The engine's solver substeps a step, and its relax passes a substep.
const SUBSTEPS: u32 = 6;
const RELAX: u32 = 2;

pub struct World {
    /// The definitions, loaded once and shared, never changed.
    pub content: Arc<Content>,
    /// Generator provenance is independent of the current life and its goals.
    pub seed: u32,
    pub settlement: crate::map::Settlement,
    pub sky: Option<crate::calendar::Weather>,
    /// The engine: the still matter, every body, their contacts, the air.
    /// Owned here directly; nothing mirrors it.
    pub physics: Physics<BodyKey>,
    pub people: Arena<Person>,
    pub items: Arena<Item>,
    /// The person the player's input drives, while there is one.
    pub player: Option<PersonId>,
    /// An external movement solver supplies the player position and velocity.
    pub external_motion: bool,
    /// Where the still matter changed, for what is derived from it.
    pub changes: Changes,
    /// What happened this step (cleared as each step begins).
    pub events: Vec<Event>,
    /// The rounds in flight.
    pub rounds: Vec<crate::rounds::Round>,
    /// What the matter has taken that has not knocked it out yet, and
    /// what this step's rounds left in it.
    pub strain: crate::matter::Strain,
    /// The bots' minds.
    pub bots: crate::bots::Bots,
    /// The walking grid, read from the still matter.
    pub nav: crate::nav::Nav,
    /// The doors' leaves, hung in the doorways.
    pub doors: Vec<crate::doors::Door>,
    /// Overhead and doorway light fixtures; can be shattered by gunfire or blasts.
    pub lamps: Vec<Lamp>,
    /// Bounded floor patches scattered with broken glass (crunchy footsteps).
    pub glass_patches: Vec<Vec2>,
    /// Bounded blast scorch marks `(centre_m, radius_m)` on the ground.
    pub scorch_marks: Vec<(Vec2, f32)>,
    /// Bounded floor rubble/debris patches `(centre_m, kind)` beneath shot/breached walls
    /// (`0` = concrete/stone, `1` = plaster/drywall, `2` = timber splinters, `3` = red brick).
    pub rubble_marks: Vec<(Vec2, u8)>,
    /// Active tactical smoke grenade clouds obscuring sight and AI LOS.
    pub smokes: Vec<SmokeCloud>,
    /// Bounded detached dynamic debris bodies `(body_id, born_step)` spawned by destruction.
    pub debris: VecDeque<(voxphys::BodyId, u64)>,
    /// The run: its rooms in order, its clock, how it ended.
    pub run: crate::run::Run,
    /// Each person's hands: the task under way, the keys bound.
    pub hands: crate::tasks::Hands,
    /// How much better a place's gear is than its kits' (`loadout::issue`,
    /// the theme's budget): added to the tier each loadout draws by.
    pub gear_tier: f32,
    /// Whether anyone here grows hungry, thirsty or tired: not on a journey
    /// of Ten days out (`campaign::stage`), which is never saved.
    pub metabolism: bool,
    /// Steps taken since the world was made.
    pub steps: u64,
    /// How long each stage of the last step took.
    pub stopwatch: Stopwatch,
}

impl World {
    /// A world over `physics` (its still matter made from the content and
    /// the seed), with nobody and nothing in it yet.
    pub fn new(content: Arc<Content>, mut physics: Physics<BodyKey>) -> Self {
        physics.set_rates(Rates {
            substeps: SUBSTEPS,
            relax: RELAX,
            ..physics.rates()
        });
        Self {
            content,
            seed: 0,
            settlement: Default::default(),
            sky: None,
            physics,
            people: Arena::default(),
            items: Arena::default(),
            player: None,
            external_motion: false,
            changes: Changes::default(),
            events: Vec::new(),
            rounds: Vec::new(),
            strain: crate::matter::Strain::default(),
            bots: crate::bots::Bots::default(),
            nav: crate::nav::Nav::default(),
            doors: Vec::new(),
            lamps: Vec::new(),
            glass_patches: Vec::new(),
            scorch_marks: Vec::new(),
            rubble_marks: Vec::new(),
            smokes: Vec::new(),
            debris: VecDeque::new(),
            run: crate::run::Run::default(),
            hands: crate::tasks::Hands::default(),
            gear_tier: 0.0,
            metabolism: true,
            steps: 0,
            stopwatch: Stopwatch::default(),
        }
    }

    /// One step of `STEP_S`: every stage, in order.
    pub fn step(&mut self) {
        self.events.clear();
        let step = self.steps;
        self.smokes.retain(|s| step < s.born.saturating_add(s.life));
        for stage in Stage::ALL {
            let began = Instant::now();
            match stage {
                Stage::Think => {
                    crate::residents::step(self);
                    crate::bots::think(self);
                }
                Stage::Hands => {
                    crate::utilities::step(self);
                    crate::needs::step(self);
                    crate::tasks::hands(self);
                    crate::body::walk::walk(self);
                    crate::doors::doors(self);
                }
                Stage::Weapons => crate::weapon::weapons(self),
                Stage::Rounds => crate::rounds::rounds(self),
                Stage::Damage => {
                    crate::matter::damage(self);
                    if self.steps.is_multiple_of(12) {
                        self.prune_debris();
                    }
                }
                Stage::Pose => {
                    crate::weapon::hold::settle(self);
                    crate::body::walk::place(self);
                }
                Stage::Physics => self.physics.step(STEP_S),
                Stage::Ragdoll => crate::ragdoll::ragdoll(self),
                Stage::Derive => crate::nav::follow(self),
                Stage::Hearing => crate::hearing::hearing(self),
            }
            self.stopwatch.set(stage, began.elapsed());
        }
        // A result observes the entire step, using the step's original index.
        crate::run::judge(self);
        self.steps += 1;
    }

    /// The person the player's input drives, while there is one.
    pub fn me(&self) -> Option<&Person> {
        self.people.get(self.player?)
    }

    /// Whether `person` is on its feet.
    pub fn up(&self, person: PersonId) -> bool {
        let p = self.people.get(person);
        p.is_some_and(|p| p.condition() == crate::body::Condition::Up)
    }

    /// What `item` is: its definition.
    pub fn def(&self, item: crate::ids::ItemId) -> Option<&crate::content::ItemDef> {
        self.content.item(self.items.get(item)?.def)
    }

    /// Whether every person and body stands somewhere: no place that is
    /// not a number (what the smoke test asks after its fight).
    pub fn places_finite(&self) -> bool {
        self.people.iter().all(|(_, p)| p.at.is_finite())
            && self.physics.bodies().all(|(_, b)| b.pose().at.is_finite())
    }

    /// Populates overhead and doorway lamps from rooms, doors and interior
    /// fixtures if none are placed yet, respecting wall clearance and spacing.
    pub fn populate_lamps(&mut self, default_kind: LampKind) {
        self.populate_lamps_by(|_| default_kind);
    }

    /// Populates overhead and doorway lamps choosing each lamp's colour kind
    /// from its world XY position.
    pub fn populate_lamps_by(&mut self, kind_at: impl Fn(Vec2) -> LampKind) {
        const LAMP_Z: f32 = 2.25;
        const MIN_SEP_M2: f32 = 4.2 * 4.2;
        let Some(still) = self.physics.scene().object(Owner::Still) else {
            return;
        };
        let clear_of_wall = |p: Vec2| -> bool {
            let v = still.voxel_at(Vec3::new(p.x, p.y, 1.9));
            still.get(v).is_none()
        };
        let mut candidates: Vec<(Vec2, LampKind, f32, f32)> = Vec::new();
        for room in &self.run.rooms {
            let size = room.max - room.min;
            if size.x < 2.2 || size.y < 2.2 {
                continue;
            }
            let nx = ((size.x / 6.5).round() as i32).clamp(1, 3);
            let ny = ((size.y / 6.5).round() as i32).clamp(1, 3);
            for iy in 0..ny {
                for ix in 0..nx {
                    let fx = (ix as f32 + 0.5) / nx as f32;
                    let fy = (iy as f32 + 0.5) / ny as f32;
                    let p = room.min + Vec2::new(size.x * fx, size.y * fy);
                    candidates.push((p, kind_at(p), 0.90, 1.0));
                }
            }
        }
        for door in &self.doors {
            let mid = door.hinge + door.shut * (door.length * 0.5);
            let normal = door.shut.perp();
            if clear_of_wall(mid + normal * 1.05) {
                let p = mid + normal * 1.05;
                candidates.push((p, kind_at(p), 0.86, 0.92));
            } else if clear_of_wall(mid - normal * 1.05) {
                let p = mid - normal * 1.05;
                candidates.push((p, kind_at(p), 0.86, 0.92));
            }
        }
        for (place_at, name) in &self.settlement.places {
            let place_at = *place_at;
            if clear_of_wall(place_at) {
                let lamp_kind = if name.contains("Clinic") || name.contains("clinic") {
                    LampKind::Cool
                } else {
                    kind_at(place_at)
                };
                candidates.push((place_at, lamp_kind, 0.94, 1.05));
            }
        }
        for (_, item) in self.items.iter() {
            if let crate::items::Place::Fixture { at, half } = item.place {
                let base = at.truncate();
                let off = half.max_element() + 0.9;
                for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                    let p = base + dir * off;
                    if clear_of_wall(p) {
                        candidates.push((p, kind_at(p), 0.88, 0.95));
                        break;
                    }
                }
            }
        }
        for (p, kind, half_angle, intensity) in candidates {
            if !p.is_finite() || !clear_of_wall(p) {
                continue;
            }
            if self
                .lamps
                .iter()
                .any(|l| l.at.truncate().distance_squared(p) < MIN_SEP_M2)
            {
                continue;
            }
            self.lamps.push(Lamp {
                at: Vec3::new(p.x, p.y, LAMP_Z),
                kind,
                half_angle,
                intensity,
                alive: true,
            });
        }
    }

    /// Checks whether a bullet travelling along `(from, way)` for `length` m
    /// shatters any live lamp fixture, emitting glass `Event::Broke` events.
    pub fn shatter_lamps_on_segment(
        &mut self,
        from: Vec3,
        way: Vec3,
        length: f32,
        impulse: Vec3,
    ) {
        const HIT_RADIUS_M: f32 = 0.28;
        if self.lamps.is_empty() || length <= 1e-4 {
            return;
        }
        let glass = self.content.materials.id("glass");
        let r2 = HIT_RADIUS_M * HIT_RADIUS_M;
        let mut floors = Vec::new();
        for lamp in &mut self.lamps {
            if !lamp.alive {
                continue;
            }
            let rel = lamp.at - from;
            let t = rel.dot(way).clamp(0.0, length);
            let closest = from + way * t;
            if closest.distance_squared(lamp.at) <= r2 {
                lamp.alive = false;
                let floor = lamp.at.truncate();
                if let Some(material) = glass {
                    self.events.push(Event::Broke {
                        at: lamp.at,
                        material,
                        voxels: 6,
                        impulse,
                    });
                }
                if floor.is_finite() {
                    floors.push(floor);
                }
            }
        }
        for floor in floors {
            self.add_glass_patch_inner(floor);
        }
    }

    /// True when solid non-glass still geometry blocks the straight line between `from` and `to`.
    pub fn solid_wall_between(&self, from: Vec3, to: Vec3) -> bool {
        let delta = to - from;
        let dist = delta.length();
        if dist <= 0.28 {
            return false;
        }
        let Some(still) = self.physics.object(Owner::Still) else {
            return false;
        };
        let ray = delta / dist;
        let mut blocked = false;
        still.walk_with(from, ray, (dist - 0.12).max(0.05), |c| {
            if c.t_in > 0.12
                && crate::event::break_kind(self, c.matter.material) != crate::event::BreakKind::Glass
            {
                blocked = true;
                return false;
            }
            true
        });
        blocked
    }

    /// Shatters unobstructed live lamps within `radius_m` of an explosion at `at`.
    pub fn shatter_lamps_in_blast(&mut self, at: Vec3, radius_m: f32) {
        if self.lamps.is_empty() || radius_m <= 0.0 {
            return;
        }
        let glass = self.content.materials.id("glass");
        let r2 = radius_m * radius_m;
        let origin = at + Vec3::Z * 0.45;
        let hit: Vec<(usize, Vec3, Vec3)> = self
            .lamps
            .iter()
            .enumerate()
            .filter_map(|(i, lamp)| {
                if !lamp.alive {
                    return None;
                }
                let delta = lamp.at - at;
                if delta.length_squared() > r2 {
                    return None;
                }
                if self.solid_wall_between(origin, lamp.at) {
                    return None;
                }
                Some((i, lamp.at, delta.normalize_or(Vec3::Z) * 4.0))
            })
            .collect();
        let mut floors = Vec::new();
        for (i, pos, impulse) in hit {
            if let Some(lamp) = self.lamps.get_mut(i) {
                lamp.alive = false;
            }
            if let Some(material) = glass {
                self.events.push(Event::Broke {
                    at: pos,
                    material,
                    voxels: 8,
                    impulse,
                });
            }
            let floor = pos.truncate();
            if floor.is_finite() {
                floors.push(floor);
            }
        }
        for floor in floors {
            self.add_glass_patch_inner(floor);
        }
    }

    fn add_glass_patch_inner(&mut self, at: Vec2) {
        const MOST_GLASS: usize = 64;
        const DEDUP_M2: f32 = 0.85 * 0.85;
        if !at.is_finite()
            || self
                .glass_patches
                .iter()
                .any(|p| p.distance_squared(at) <= DEDUP_M2)
        {
            return;
        }
        if self.glass_patches.len() >= MOST_GLASS {
            self.glass_patches.remove(0);
        }
        self.glass_patches.push(at);
    }

    /// Records a bounded floor patch of shattered glass shards at `at` (m).
    pub fn add_glass_patch(&mut self, at: Vec2) {
        self.add_glass_patch_inner(at);
    }

    /// True when `at` (m) lies over shattered floor glass.
    pub fn on_broken_glass(&self, at: Vec2) -> bool {
        const RADIUS_M2: f32 = 0.95 * 0.95;
        self.glass_patches
            .iter()
            .any(|p| p.distance_squared(at) <= RADIUS_M2)
    }

    /// Records a bounded blast scorch mark on the ground at `at` (m).
    /// Adds a bounded tactical smoke grenade cloud, evicting the oldest past cap.
    pub fn add_smoke(&mut self, at: Vec3, radius_m: f32, life_steps: u64) {
        const MOST_SMOKES: usize = 8;
        if !at.is_finite() || !radius_m.is_finite() || radius_m <= 0.1 || life_steps == 0 {
            return;
        }
        if self.smokes.len() >= MOST_SMOKES {
            self.smokes.remove(0);
        }
        self.smokes.push(SmokeCloud {
            at,
            born: self.steps,
            life: life_steps,
            radius_m,
        });
    }

    pub fn add_scorch_mark(&mut self, at: Vec2, radius_m: f32) {
        const MOST_SCORCH: usize = 32;
        const DEDUP_M2: f32 = 0.75 * 0.75;
        if !at.is_finite() || !radius_m.is_finite() || radius_m <= 0.1 {
            return;
        }
        if let Some(existing) = self
            .scorch_marks
            .iter_mut()
            .find(|(p, _)| p.distance_squared(at) <= DEDUP_M2)
        {
            existing.1 = existing.1.max(radius_m);
            return;
        }
        if self.scorch_marks.len() >= MOST_SCORCH {
            self.scorch_marks.remove(0);
        }
        self.scorch_marks.push((at, radius_m));
    }

    /// Records a bounded floor rubble/debris patch (`kind`: 0 concrete/stone, 1 plaster, 2 timber, 3 brick).
    pub fn add_rubble_mark(&mut self, at: Vec2, kind: u8) {
        const MOST_RUBBLE: usize = 96;
        const DEDUP_M2: f32 = 0.42 * 0.42;
        if !at.is_finite() || kind > 3 {
            return;
        }
        if self
            .rubble_marks
            .iter()
            .any(|(p, k)| *k == kind && p.distance_squared(at) <= DEDUP_M2)
        {
            return;
        }
        if self.rubble_marks.len() >= MOST_RUBBLE {
            self.rubble_marks.remove(0);
        }
        self.rubble_marks.push((at, kind));
    }

    /// True when `at` (m) lies over scattered masonry, plaster, or wood rubble.
    pub fn on_rubble(&self, at: Vec2) -> bool {
        const RADIUS_M2: f32 = 0.72 * 0.72;
        self.rubble_marks
            .iter()
            .any(|(p, _)| p.distance_squared(at) <= RADIUS_M2)
    }

    /// Tracks loose dynamic debris bodies spawned by `physics.knock`, immediately
    /// discarding tiny micro-slivers (`<= 4` voxels) and capping active chunks at 24
    /// so heavy wall/furniture destruction never degrades solver or render frame rate.
    pub(crate) fn track_debris(&mut self, spawned: Vec<voxphys::BodyId>) {
        const MIN_CHUNK_VOXELS: usize = 5;
        const MOST_DEBRIS_BODIES: usize = 24;
        for id in spawned {
            let count = self.physics.object(Owner::Body(id)).map_or(0, |o| o.len());
            if count < MIN_CHUNK_VOXELS {
                self.physics.remove(id);
                continue;
            }
            self.debris.push_back((id, self.steps));
            while self.debris.len() > MOST_DEBRIS_BODIES {
                if let Some((old, _)) = self.debris.pop_front() {
                    self.physics.remove(old);
                }
            }
        }
    }

    /// Retires settled or expired detached debris rigid bodies from `physics`.
    pub(crate) fn prune_debris(&mut self) {
        const MAX_LIFE_STEPS: u64 = 360;
        const SETTLE_AFTER_STEPS: u64 = 90;
        if self.debris.is_empty() {
            return;
        }
        let now = self.steps;
        let mut kept = VecDeque::with_capacity(self.debris.len());
        while let Some((id, born)) = self.debris.pop_front() {
            let age = now.saturating_sub(born);
            let Some(body) = self.physics.body(id) else {
                continue;
            };
            let settled = age >= SETTLE_AFTER_STEPS
                && body.linear().length_squared() < 0.015
                && body.angular().length_squared() < 0.05;
            if age >= MAX_LIFE_STEPS || settled {
                self.physics.remove(id);
            } else {
                kept.push_back((id, born));
            }
        }
        self.debris = kept;
    }
}

/// A persistent tactical smoke plume deployed by a smoke grenade.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmokeCloud {
    pub at: Vec3,
    pub born: u64,
    pub life: u64,
    pub radius_m: f32,
}

impl SmokeCloud {
    /// Current optical radius (m) at `step` (expands rapidly over ~2.5 s, holds,
    /// then thins gently near expiry).
    pub fn active_radius(&self, step: u64, blend: f32) -> f32 {
        let age_s = (step.saturating_sub(self.born) as f32 + blend) * STEP_S;
        let grow = (age_s / 2.4).clamp(0.0, 1.0).sqrt();
        self.radius_m * (0.28 + 0.72 * grow)
    }

    /// Current optical extinction density (0..~0.72) at `step`.
    pub fn density(&self, step: u64, blend: f32) -> f32 {
        let life_s = (self.life as f32 * STEP_S).max(1.0);
        let age_s = (step.saturating_sub(self.born) as f32 + blend) * STEP_S;
        if age_s >= life_s {
            return 0.0;
        }
        let ramp = (age_s / 1.4).clamp(0.0, 1.0);
        let tail = ((life_s - age_s) / 5.0).clamp(0.0, 1.0);
        0.68 * ramp * tail
    }
}

/// Visual and atmospheric character of a world light fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LampKind {
    /// Warm tungsten interior bulb.
    Warm,
    /// Cool clinical fluorescent strip (hospitals, wards, offices).
    Cool,
    /// Red-amber doorway / stairwell / exit beacon.
    Beacon,
}

/// A physical overhead or doorway light fixture that illuminates the voxel
/// world and can be shot out or shattered by blast overpressure.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lamp {
    pub at: Vec3,
    pub kind: LampKind,
    /// Beam cone half-angle (rad).
    pub half_angle: f32,
    /// Relative luminous intensity (1.0 = standard room lamp).
    pub intensity: f32,
    /// False once shattered.
    pub alive: bool,
}

/// The step's stages, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The bots' minds write their intents, each mind at 15 Hz, staggered.
    Think,
    /// Intents become hand tasks (reload, take, use, kick) and movement.
    Hands,
    /// Guns in hand cycle and fire, as their triggers and actions say.
    Weapons,
    /// Rounds and fragments fly and meet matter.
    Rounds,
    /// What the rounds gave the matter knocks voxels out.
    Damage,
    /// The living people's animated bodies are placed for this step.
    Pose,
    /// The engine steps (`Physics::step`).
    Physics,
    /// Ragdolls move their people, and wounds are read from the matter.
    Ragdoll,
    /// The change log brings up to date what is derived from the still
    /// matter (the walking grid).
    Derive,
    /// The step's sounds reach the people who hear them (the sound crate
    /// plays the same events), and the run is judged.
    Hearing,
}

impl Stage {
    pub const ALL: [Stage; 10] = [
        Stage::Think,
        Stage::Hands,
        Stage::Weapons,
        Stage::Rounds,
        Stage::Damage,
        Stage::Pose,
        Stage::Physics,
        Stage::Ragdoll,
        Stage::Derive,
        Stage::Hearing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Think => "think",
            Stage::Hands => "hands",
            Stage::Weapons => "weapons",
            Stage::Rounds => "rounds",
            Stage::Damage => "damage",
            Stage::Pose => "pose",
            Stage::Physics => "physics",
            Stage::Ragdoll => "ragdoll",
            Stage::Derive => "derive",
            Stage::Hearing => "hearing",
        }
    }
}

/// How long each stage of the last step took.
#[derive(Debug, Clone, Default)]
pub struct Stopwatch {
    spent: [Duration; Stage::ALL.len()],
}

impl Stopwatch {
    fn set(&mut self, stage: Stage, spent: Duration) {
        if let Some(slot) = self.spent.get_mut(stage as usize) {
            *slot = spent;
        }
    }

    /// Each stage with its time, in step order.
    pub fn stages(&self) -> impl Iterator<Item = (Stage, Duration)> + '_ {
        Stage::ALL.into_iter().zip(self.spent.iter().copied())
    }
}

/// How many changes of the still matter the log keeps.
const LOG: usize = 1 << 16;

/// Where the still matter changed: a log of boxes on the ground (m, the
/// least and the most corner), each with its generation, the oldest let go
/// past `LOG`. What is derived from the matter keeps the generation it was
/// last brought up to, and asks for what changed since.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Changes {
    log: VecDeque<(u64, Vec2, Vec2)>,
    last: u64,
    forgotten: u64,
}

impl Changes {
    /// The last generation handed out.
    pub fn generation(&self) -> u64 {
        self.last
    }

    /// Logs a change over `lo..hi` (m).
    pub fn log(&mut self, lo: Vec2, hi: Vec2) {
        self.last += 1;
        self.log.push_back((self.last, lo, hi));
        if self.log.len() > LOG
            && let Some((g, ..)) = self.log.pop_front()
        {
            self.forgotten = g;
        }
    }

    /// The boxes changed after `generation`; none if the log no longer
    /// reaches back that far (derive everything again).
    pub fn since(&self, generation: u64) -> Option<impl Iterator<Item = (Vec2, Vec2)> + '_> {
        if self.forgotten > generation {
            return None;
        }
        let first = self.log.partition_point(|&(g, ..)| g <= generation);
        Some(self.log.range(first..).map(|&(_, lo, hi)| (lo, hi)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxphys::matter::Object;

    #[test]
    fn lamp_shatters_on_bullet_segment_and_blast() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Arc::new(Content::load(&data).expect("load content"));
        let glass = content.materials.id("glass").expect("glass");
        let still = Object::new(crate::map::VOXEL_M);
        let physics = Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (Owner::Still, still),
        );
        let mut world = World::new(content, physics);
        world.lamps.push(Lamp {
            at: Vec3::new(2.0, 0.0, 2.25),
            kind: LampKind::Warm,
            half_angle: 0.9,
            intensity: 1.0,
            alive: true,
        });
        world.lamps.push(Lamp {
            at: Vec3::new(0.0, 3.0, 2.25),
            kind: LampKind::Cool,
            half_angle: 0.9,
            intensity: 1.0,
            alive: true,
        });
        world.lamps.push(Lamp {
            at: Vec3::new(12.0, 0.0, 2.25),
            kind: LampKind::Beacon,
            half_angle: 0.8,
            intensity: 0.85,
            alive: true,
        });
        world.shatter_lamps_on_segment(Vec3::new(0.0, 0.0, 2.25), Vec3::X, 5.0, Vec3::X * 2.0);
        assert!(!world.lamps.first().expect("first").alive, "direct hit breaks lamp");
        assert!(world.lamps.get(1).expect("second").alive, "off-axis lamp spared");
        assert_eq!(
            world
                .events
                .iter()
                .filter(|e| matches!(e, Event::Broke { material, .. } if *material == glass))
                .count(),
            1,
            "breaking a lamp emits one glass Event::Broke"
        );
        world.events.clear();
        world.shatter_lamps_on_segment(Vec3::new(0.0, 0.0, 2.25), Vec3::X, 5.0, Vec3::X * 2.0);
        assert!(world.events.is_empty(), "already broken lamp does not re-emit");

        world.shatter_lamps_in_blast(Vec3::new(0.0, 2.5, 0.5), 4.0);
        assert!(!world.lamps.get(1).expect("second").alive, "blast shatters nearby lamp");
        assert!(world.lamps.get(2).expect("third").alive, "distant beacon survives blast");
        assert!(
            world.on_broken_glass(Vec2::new(2.0, 0.0)),
            "shattered lamp leaves broken glass patch on floor"
        );
        assert!(!world.on_broken_glass(Vec2::new(12.0, 0.0)));
    }
}
