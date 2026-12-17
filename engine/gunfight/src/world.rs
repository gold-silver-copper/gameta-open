//! The world: every fact of the game in one struct, and the step that moves
//! it on, a fixed list of stages read top to bottom.
//!
//! Each stage is an arm of `World::step`'s one `match`, calling into the
//! module that owns it (`docs/rewrite-contract.md` says who owns which); a
//! new stage is a new `Stage`, and the compiler asks for its arm and name.

use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::Vec2;
use voxphys::{Physics, Rates};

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
                Stage::Damage => crate::matter::damage(self),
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
