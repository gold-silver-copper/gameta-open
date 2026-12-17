//! What the matter does beyond moving (`docs/engine.md` §13-§15), over
//! voxphys's bodies: a physics (`Physics`) that is a `voxphys::Physics`
//! with its systems beside it, told of every body that comes and goes and
//! every voxel that changes (`voxphys::Hooks`), and stepped after the
//! bodies are placed.
//!
//! - **Heat** (`heat`): one temperature per voxel of a row with `thermal`,
//!   conducted across faces and to the gas, booked in one ledger.
//! - **Air** (`air`): the ambient air, burners, plumes and the hot layer
//!   under the still matter's ceilings; the bodies that stand to it as
//!   still matter (`barrier`).
//! - **Liquids** (`liquid`): films on floors, drops in flight, tanks, what
//!   floats, quenching and warming.
//! - **Fire** (`fire`): burning voxels, pools and sprays, their flames.
//! - **Load** (`load`): what the still matter (and a static body, or a big
//!   body landing) carries, and what gives (`give_way`).
//!
//! Its work in a step: `matter_work`, by system; free when idle.
//! Deterministic as voxphys is.

// One lint beyond the workspace's table, as voxphys has: no call is made
// for a default that may not be needed.
#![deny(clippy::or_fun_call)]

mod air;
mod barrier;
mod fire;
mod give;
mod heat;
mod liquid;
mod load;
mod matter_work;

use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};

use glam::{IVec3, Vec3};
use voxphys::{BodyId, Hooks, Key, Kind, Owner, Report, Surfaces};
use voxphys_matter::{Materials, Object, Pose, Voxel};

pub use air::{Air, Burner, Plume, Smoke};
pub use fire::{FireBooks, Flame, FlameKind};
pub use give::{Gave, How};
pub use heat::{Face, Gas, Ledger, Surroundings};
pub use liquid::{Drop, FilmView, LiquidLedger};
pub use load::{Carries, Sag, Stand};
pub use matter_work::{MatterWork, Rates, SystemWork};

/// A hash map keyed by bricks: looked up, never walked for an order.
pub(crate) type Map<K, V> = std::collections::HashMap<K, V, foldhash::fast::FixedState>;
pub(crate) type Set<K> = std::collections::HashSet<K, foldhash::fast::FixedState>;

/// A physics with the matter's systems: the bodies' physics
/// (`voxphys::Physics`, all of whose methods it has) and the heat, air,
/// liquids, fire and load beside it. The flows that change bodies or
/// voxels (`step`, `add_as`, `remove`, `edit`, `release`, `knock`, ...)
/// are its own, telling the systems; the rest are the physics's.
pub struct Physics<K: Key> {
    core: voxphys::Physics<K>,
    /// What gives the matter stage work (`matter_work::Busy`).
    busy: matter_work::Busy,
    /// The air, how often the systems tick, and the heat's state.
    air: Air,
    /// The hot layer under the still matter's ceilings.
    layer: air::AirState,
    rates: Rates,
    heat: heat::HeatState,
    /// What gave way in the last step (`gave`).
    gave: Vec<Gave>,
    load: load::LoadState,
    liquid: liquid::LiquidState,
    fire: fire::FireState,
    /// The bodies that stand to the air and the films as still matter.
    barriers: barrier::Barriers,
    /// What the matter stage did in the last step.
    work: MatterWork,
}

impl<K: Key> Deref for Physics<K> {
    type Target = voxphys::Physics<K>;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl<K: Key> DerefMut for Physics<K> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.core
    }
}

impl<K: Key + From<BodyId>> Physics<K> {
    /// Adds a body of `object` with its frame at `pose`, known by its own
    /// id (`voxphys::Physics::add`).
    pub fn add(&mut self, object: Object, pose: Pose, kind: Kind) -> BodyId {
        let id = self.next_id();
        self.add_as(K::from(id), object, pose, kind)
    }
}

impl<K: Key> Physics<K> {
    /// A physics over `still` (`voxphys::Physics::new`), its systems idle.
    pub fn new(materials: Materials, surfaces: Surfaces, still: (K, Object)) -> Self {
        let core = voxphys::Physics::new(materials, surfaces, still);
        let air = Air::default();
        let mut physics = Self {
            core,
            busy: Default::default(),
            air,
            layer: Default::default(),
            rates: Rates::default(),
            heat: Default::default(),
            gave: Vec::new(),
            load: Default::default(),
            liquid: Default::default(),
            fire: Default::default(),
            barriers: Default::default(),
            work: MatterWork::default(),
        };
        physics.core.set_ambient_c(air.ambient_c);
        physics.liquid_arrives(Owner::Still, Kind::Static);
        physics
    }

    /// The bodies' physics alone.
    pub fn physics(&self) -> &voxphys::Physics<K> {
        &self.core
    }

    /// Its table of materials, to add rows to (`voxphys::Physics::
    /// materials_mut`): the systems read their rows again.
    pub fn materials_mut(&mut self) -> &mut Materials {
        self.heat.forget_rows();
        self.fire.forget_rows();
        self.liquid.rewatch = true;
        self.core.materials_mut()
    }

    /// `voxphys::Physics::set_rates` (its own, so that the rates can be
    /// made of `rates()` in the call, as on the physics).
    pub fn set_rates(&mut self, rates: voxphys::Rates) {
        self.core.set_rates(rates);
    }

    /// `voxphys::Physics::insert`.
    pub fn insert(&mut self, key: K, object: Object, pose: Pose) {
        voxphys::Physics::insert_in(self, key, object, pose);
    }

    /// `voxphys::Physics::take`.
    pub fn take(&mut self, key: K) -> Option<Object> {
        voxphys::Physics::take_in(self, key)
    }

    /// `voxphys::Physics::add_as`: what the object carries brought in.
    pub fn add_as(&mut self, key: K, object: Object, pose: Pose, kind: Kind) -> BodyId {
        voxphys::Physics::add_as_in(self, key, object, pose, kind)
    }

    /// `voxphys::Physics::unmake`.
    pub fn unmake(&mut self, key: K) {
        voxphys::Physics::unmake_in(self, key);
    }

    /// `voxphys::Physics::remove`: what the body carried taken out.
    pub fn remove(&mut self, id: BodyId) -> Option<Object> {
        voxphys::Physics::remove_in(self, id)
    }

    /// `voxphys::Physics::edit`: what the voxels changed held booked.
    pub fn edit(&mut self, owner: Owner, changes: &[(IVec3, Option<Voxel>)]) {
        voxphys::Physics::edit_in(self, owner, changes);
    }

    /// `voxphys::Physics::held`: of a landing, the voxels it pressed on
    /// too.
    pub fn held(&self, owner: Owner) -> impl Fn(IVec3) -> bool + use<K> {
        voxphys::Physics::held_in(self, owner)
    }

    /// `voxphys::Physics::release`.
    pub fn release(
        &mut self,
        owner: Owner,
        from: &[IVec3],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        voxphys::Physics::release_in(self, owner, from, fresh)
    }

    /// `voxphys::Physics::knock`.
    pub fn knock(
        &mut self,
        owner: Owner,
        voxels: &[IVec3],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        voxphys::Physics::knock_in(self, owner, voxels, fresh)
    }

    /// `voxphys::Physics::knock_yields`.
    pub fn knock_yields(
        &mut self,
        of: impl Fn(Owner) -> bool,
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        voxphys::Physics::knock_yields_in(self, of, fresh)
    }

    /// `voxphys::Physics::fold`.
    pub fn fold(
        &mut self,
        owner: Owner,
        crushed: &[(IVec3, Vec3)],
        fresh: impl FnMut(BodyId) -> K,
    ) -> Vec<BodyId> {
        voxphys::Physics::fold_in(self, owner, crushed, fresh)
    }

    /// One step of `dt` (s): the bodies' (`voxphys::Physics::step`), then
    /// the matter stage (`matter_work`).
    pub fn step(&mut self, dt: f32) {
        voxphys::Physics::step_in(self, dt);
    }
}

impl<K: Key> Hooks<K> for Physics<K> {
    fn physics(&self) -> &voxphys::Physics<K> {
        &self.core
    }

    fn physics_mut(&mut self) -> &mut voxphys::Physics<K> {
        &mut self.core
    }

    fn arriving(&mut self, object: &Object) {
        self.heat_moved(object, true);
    }

    fn arrived(&mut self, owner: Owner, kind: Kind) {
        self.liquid_arrives(owner, kind);
    }

    fn removed(&mut self, id: BodyId, object: &Object) {
        self.heat_moved(object, false);
        self.liquid_leaves(Owner::Body(id), object);
        self.load_forget(Owner::Body(id));
        self.barrier_forget(id);
        self.liquid.keepers.remove(&Owner::Body(id));
        self.set_bears_load(id, false);
        self.layer.seen_of.remove(&Owner::Body(id));
    }

    fn synced(&mut self, owner: Owner) {
        self.heat_dropped(owner);
    }

    fn rerowed(&mut self, voxels: Vec<IVec3>) {
        // (A voxel made another row leaves the air's runs as they were.)
        self.layer.rerowed = voxels;
    }

    fn changed(&mut self, owner: Owner, changed: &[IVec3]) {
        // (What the voxels knocked out held is booked by the systems that
        // keep it.)
        self.heat_dropped(owner);
        self.film_touched(owner, changed);
        self.load_touched(owner, changed);
        // (Matter come or gone moves the flames about the burning faces.)
        self.fire.spread_dirty |= changed.len() > self.layer.rerowed.len();
        self.air_touched(owner, changed);
    }

    fn bricks_gone(&mut self, owner: Owner, bricks: &[IVec3]) {
        self.load_bricks(owner, bricks);
    }

    fn piece(&mut self, id: BodyId) {
        self.liquid_piece(id);
    }

    fn split(&mut self, parent: BodyId, piece: BodyId) {
        let owner = Owner::Body(parent);
        if self.barriers.is_barrier(parent) {
            self.set_barrier(piece, true);
        }
        if self.liquid.keepers.contains(&owner) {
            self.set_keeps_films(piece, true);
        }
        if self.bears_load(owner) {
            self.set_bears_load(piece, true);
        }
    }

    fn holds(&self, owner: Owner) -> Option<BTreeSet<[i32; 3]>> {
        self.load_landing_held(owner)
    }

    fn stops_from_kg(&self) -> f32 {
        self.rates.landing_kg as f32
    }

    fn stopped(&mut self, id: BodyId, dv: f32, speeds: (f32, f32), dt: f32) {
        self.note_stop(id, dv, speeds, dt);
    }

    fn stepped(&mut self, dt: f32) {
        self.work = self.matter_step(dt);
    }
}
