//! Liquids (contract §7): films lying on the floors of the still matter
//! and of static bodies (a depth and a temperature a floor surface, kept in
//! the object's `Layers::films`, flowing by virtual pipes), liquid voxels
//! in moving bodies (tanks: they pour where they are open, and a contact
//! that crushes one makes it a drop), drops flying between owners, and
//! the pressure and drag a film puts on the faces of a body in it. Volume
//! is f64 throughout and kept to rounding: `liquid_ledger`.

mod block;
mod drop;
mod film;
mod float;
mod quench;
mod tank;
mod warm;

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};
use voxphys_matter::{Dropped, Film, MaterialId, Materials, Object, Voxel};

use crate::{BodyId, Key, Kind, Owner, Physics, SystemWork};

pub(crate) use drop::DROPS;
pub use drop::Drop;
pub use film::FilmView;
pub(crate) use film::{capacity as film_capacity, flows as film_flows, take_top};

/// Where each liquid's volume is (m³, summed in f64): lying as films
/// (`held`), as liquid voxels (`voxels`), flying as drops (`flying`),
/// soaked into porous matter (`soaked`), gone up as fuel vapour
/// (`vapour`), burned, boiled off, fallen off the world; and all that was
/// poured or added as liquid voxels (`poured`). The first eight sum to
/// the last.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LiquidLedger {
    pub held: f64,
    pub voxels: f64,
    pub flying: f64,
    pub soaked: f64,
    pub vapour: f64,
    pub burned: f64,
    pub boiled: f64,
    pub off_world: f64,
    pub poured: f64,
}

impl LiquidLedger {
    /// What is not accounted for: `poured` less where it all is (m³).
    pub fn imbalance(&self) -> f64 {
        self.poured
            - (self.held
                + self.voxels
                + self.flying
                + self.soaked
                + self.vapour
                + self.burned
                + self.boiled
                + self.off_world)
    }
}

/// The film cells' pipes, by owner and voxel column: each cell's floor z
/// and its pipes.
pub(crate) type Columns = crate::Map<(Owner, [i32; 2]), Vec<(i32, film::Cell)>>;

/// What the liquids keep beside the objects' layers: the awake film cells
/// of each owner, the film cells' pipes (derived: made again where an edit
/// touched them; by voxel column, looked up, never walked), the outflows
/// of pipes past the first on a side, the drops, the tanks, the liquid
/// voxels of still owners to be laid as films, the bodies whose films
/// leave as drops, and the books.
#[derive(Debug, Default)]
pub(crate) struct LiquidState {
    pub(crate) awake: BTreeMap<Owner, BTreeSet<[i32; 3]>>,
    pub(crate) cells: Columns,
    pub(crate) extra: BTreeMap<(Owner, [i32; 3], u8, u8), f32>,
    pub(crate) drops: Vec<Drop>,
    pub(crate) tanks: BTreeMap<BodyId, tank::Tank>,
    pub(crate) pending: BTreeMap<Owner, BTreeSet<[i32; 3]>>,
    pub(crate) shed: BTreeSet<BodyId>,
    /// Per liquid row: poured, soaked, vapour, burned, boiled, off the
    /// world (the rest is read from the state).
    pub(crate) books: BTreeMap<u8, LiquidLedger>,
    /// The steps taken (the film tick falls on them).
    pub(crate) steps: u64,
    /// The liquid rows (a bit each), none until read.
    pub(crate) rows: Option<[u64; 4]>,
    /// Set while the liquids edit an owner themselves (pouring, laying a
    /// still owner's liquid voxels as films): what they knock out is
    /// theirs to book.
    pub(crate) quiet: bool,
    /// The rows changed (`materials_mut`): read again at the next step.
    pub(crate) rewatch: bool,
    /// The owners films were laid on.
    pub(crate) film_owners: BTreeSet<Owner>,
    /// The moving bodies that keep films (`Physics::set_keeps_films`).
    pub(crate) keepers: BTreeSet<Owner>,
    /// The film cells the last heat tick warmed or cooled.
    pub(crate) warm: usize,
    /// The dynamic bodies asleep when last looked, and the film cells they
    /// block (by owner).
    pub(crate) sleepers: Vec<BodyId>,
    pub(crate) blocked: BTreeMap<Owner, BTreeSet<[i32; 3]>>,
}

impl LiquidState {
    pub(crate) fn book(&mut self, row: MaterialId) -> &mut LiquidLedger {
        self.books.entry(row.0).or_default()
    }
}

/// The liquid rows of `materials`, a bit each.
fn liquid_rows(materials: &Materials) -> [u64; 4] {
    let mut rows = [0u64; 4];
    for (id, m) in materials.iter() {
        let r = usize::from(id.0);
        if m.flows.is_some()
            && let Some(w) = rows.get_mut(r / 64)
        {
            *w |= 1 << (r % 64);
        }
    }
    rows
}

/// `material`'s flows, if it is a liquid.
fn flows_of(materials: &Materials, material: MaterialId) -> Option<voxphys_matter::Flows> {
    materials.get(material).and_then(|m| m.flows)
}

/// Whether row bit set `rows` holds `v`'s row.
pub(crate) fn is_liquid(rows: [u64; 4], v: Voxel) -> bool {
    let r = usize::from(v.material.0);
    rows.get(r / 64).is_some_and(|w| w >> (r % 64) & 1 == 1)
}

/// The volume of a voxel of `object` (m³).
fn voxel_volume(object: &Object) -> f64 {
    f64::from(object.voxel_m()).powi(3)
}

impl<K: Key> Physics<K> {
    /// The liquids' counters for the matter stage (awake film cells; drops,
    /// tanks pouring, films to shed and bodies to float; still owners'
    /// liquid voxels), the rows read again first if they changed.
    pub(crate) fn liquid_busy(&mut self) -> (usize, usize, usize) {
        if std::mem::take(&mut self.liquid.rewatch) {
            self.liquid_rows_changed();
        }
        let l = &self.liquid;
        let awake = l.awake.values().map(BTreeSet::len).sum::<usize>();
        let pending = l.pending.values().map(BTreeSet::len).sum::<usize>();
        let mut moving =
            l.drops.len() + l.tanks.values().filter(|t| t.busy()).count() + l.shed.len();
        let wet = l.film_owners.iter().any(|o| {
            self.object(*o)
                .is_some_and(|x| !x.layers().films.is_empty())
        });
        if wet
            && self
                .bodies()
                .any(|(_, b)| b.kind() == Kind::Dynamic && !b.asleep())
        {
            moving += 1;
        }
        // (Bodies come to rest in films, or woken from them.)
        if wet && self.sleepers() != l.sleepers {
            moving += 1;
        }
        // (A body keeping films may tip them off.)
        if wet && l.keepers.iter().any(|o| self.awake(*o)) {
            moving += 1;
        }
        // (Films to warm: some were, or a floor is hot, or the gas is set.)
        let hot = l.warm > 0 || self.busy.hot_bricks > 0 || self.layer.active();
        if wet && (hot || self.heat.surroundings().is_some()) {
            moving += 1;
        }
        (awake, moving, pending)
    }

    /// The liquid rows, read once (again after `materials_mut`).
    pub(crate) fn liquid_rows(&mut self) -> [u64; 4] {
        *self
            .liquid
            .rows
            .get_or_insert_with(|| liquid_rows(self.core.materials()))
    }

    /// The rows were changed: read again, and every object told which to
    /// watch.
    pub(crate) fn liquid_rows_changed(&mut self) {
        self.liquid.rows = None;
        let rows = self.liquid_rows();
        let keys: Vec<K> = std::iter::once(Owner::Still)
            .chain(self.core.bodies().map(|(id, _)| Owner::Body(id)))
            .filter_map(|o| self.core.key(o))
            .collect();
        for k in keys {
            if let Some(o) = self.core.object_mut(k) {
                o.watch(rows);
            }
        }
    }

    /// `object` is to be `owner`'s (new to the physics): its rows watched,
    /// its liquid voxels booked as poured, and kept (a moving owner's as a
    /// tank; a still owner's to be laid as films).
    pub(crate) fn liquid_arrives(&mut self, owner: Owner, kind: Kind) {
        let rows = self.liquid_rows();
        let Some(object) = self.key(owner).and_then(|k| self.core.object_mut(k)) else {
            return;
        };
        object.watch(rows);
        if rows == [0; 4] {
            return;
        }
        let v = voxel_volume(object);
        let found: Vec<(IVec3, MaterialId)> = object
            .voxels()
            .filter(|(_, x)| is_liquid(rows, *x))
            .map(|(p, x)| (p, x.material))
            .collect();
        let films: Vec<Film> = object
            .layers()
            .films
            .bricks()
            .flat_map(|(_, b)| b.to_vec())
            .collect();
        for (_, m) in &found {
            self.liquid.book(*m).poured += v;
        }
        for f in films {
            for (row, vol) in [f.lower, f.upper] {
                if row > 0 {
                    self.liquid.book(MaterialId(row - 1)).poured += vol;
                }
            }
        }
        self.liquid_kept(owner, kind, found.iter().map(|(p, _)| *p));
    }

    /// Liquid voxels `at` of `owner` (of `kind`) kept: a still owner's to
    /// be laid as films, a moving owner's tank to be read again.
    fn liquid_kept(&mut self, owner: Owner, kind: Kind, at: impl Iterator<Item = IVec3>) {
        match (owner, kind) {
            (_, Kind::Static) | (Owner::Still, _) => {
                let pending = self.liquid.pending.entry(owner).or_default();
                pending.extend(at.map(|p| p.to_array()));
                if pending.is_empty() {
                    self.liquid.pending.remove(&owner);
                }
            }
            (Owner::Body(id), _) => {
                let mut at = at.peekable();
                if at.peek().is_some() || self.liquid.tanks.contains_key(&id) {
                    self.liquid.tanks.entry(id).or_default().dirty = true;
                }
            }
        }
    }

    /// A piece let go (`release`) was made body `id`: its tank read, and
    /// its films (a moving owner holds none) to leave as drops.
    pub(crate) fn liquid_piece(&mut self, id: BodyId) {
        let rows = self.liquid_rows();
        let Some(object) = self.object(Owner::Body(id)) else {
            return;
        };
        if rows == [0; 4] {
            return;
        }
        let films = !object.layers().films.is_empty();
        let tank = object.voxels().any(|(_, x)| is_liquid(rows, x));
        let kind = self.body(id).map_or(Kind::Dynamic, |b| b.kind());
        if tank {
            self.liquid_kept(Owner::Body(id), kind, std::iter::once(IVec3::ZERO));
            if kind == Kind::Static {
                // (A static piece's liquid voxels are laid as films: all of
                // them read again.)
                self.liquid.pending.remove(&Owner::Body(id));
                self.liquid_arrives_again(id);
            }
        }
        if films && kind != Kind::Static {
            self.liquid.shed.insert(id);
        }
    }

    fn liquid_arrives_again(&mut self, id: BodyId) {
        let rows = self.liquid_rows();
        let Some(object) = self.object(Owner::Body(id)) else {
            return;
        };
        let at: Vec<IVec3> = object
            .voxels()
            .filter(|(_, x)| is_liquid(rows, *x))
            .map(|(p, _)| p)
            .collect();
        self.liquid_kept(Owner::Body(id), Kind::Static, at.into_iter());
    }

    /// `owner` (body `id`) is taken out with `object`: what liquid it held
    /// leaves the books (as it came in).
    pub(crate) fn liquid_leaves(&mut self, owner: Owner, object: &Object) {
        let rows = self.liquid_rows();
        if let Owner::Body(id) = owner {
            self.liquid.tanks.remove(&id);
            self.liquid.shed.remove(&id);
        }
        self.liquid.pending.remove(&owner);
        self.liquid.awake.remove(&owner);
        self.liquid.cells.retain(|(o, _), _| *o != owner);
        self.liquid.extra.retain(|(o, ..), _| *o != owner);
        if rows == [0; 4] {
            return;
        }
        let v = voxel_volume(object);
        for (_, x) in object.voxels().filter(|(_, x)| is_liquid(rows, *x)) {
            self.liquid.book(x.material).poured -= v;
        }
        for (_, b) in object.layers().films.bricks() {
            for f in b.iter() {
                for (row, vol) in [f.lower, f.upper] {
                    if row > 0 {
                        self.liquid.book(MaterialId(row - 1)).poured -= vol;
                    }
                }
            }
        }
    }

    /// The edit hub's part for the liquids, for `owner`'s voxels `dropped`
    /// (knocked out) and `arrived` (set to or from a liquid row): a liquid
    /// voxel knocked out by anything but the liquids themselves becomes,
    /// in a still owner, film where it was, and in a moving one a drop of
    /// its volume and temperature with its body's velocity there; a film or
    /// soaked liquid its floor took with it leaves as a drop; and liquid
    /// voxels set are booked as poured and kept.
    pub(crate) fn liquid_dropped(
        &mut self,
        owner: Owner,
        (dropped, arrived): (&[Dropped], Vec<(IVec3, Option<Voxel>)>),
    ) {
        if dropped.is_empty() && arrived.is_empty() {
            return;
        }
        let rows = self.liquid_rows();
        let Some(object) = self.object(owner) else {
            return;
        };
        let v = voxel_volume(object);
        let nows: Vec<Option<Voxel>> = arrived.iter().map(|(p, _)| object.get(*p)).collect();
        let mut set = Vec::new();
        for ((p, was), now) in arrived.iter().zip(nows) {
            if let Some(w) = was.filter(|w| is_liquid(rows, *w)) {
                self.liquid.book(w.material).poured -= v;
            }
            if let Some(n) = now.filter(|n| is_liquid(rows, *n)) {
                self.liquid.book(n.material).poured += v;
                set.push(*p);
            }
        }
        let kind = match owner {
            Owner::Still => Kind::Static,
            Owner::Body(id) => self.body(id).map_or(Kind::Dynamic, |b| b.kind()),
        };
        self.liquid_kept(owner, kind, set.into_iter());
        if let Owner::Body(id) = owner
            && let Some(t) = self.liquid.tanks.get_mut(&id)
        {
            t.dirty = true;
        }
        for d in dropped {
            self.liquid_gone(owner, kind, d, rows);
        }
    }

    /// What voxel `d` of `owner` held of liquid when it was knocked out:
    /// itself (a liquid voxel), its film and what it soaked.
    fn liquid_gone(&mut self, owner: Owner, kind: Kind, d: &Dropped, rows: [u64; 4]) {
        let Some(object) = self.object(owner) else {
            return;
        };
        let s = object.voxel_m();
        let ambient = self.air.ambient_c;
        let theta = d.heat.theta;
        let mut parcels: Vec<(MaterialId, f64, f32)> = Vec::new();
        if is_liquid(rows, d.was) && !self.liquid.quiet {
            parcels.push((d.was.material, f64::from(s).powi(3), theta));
        }
        for (row, vol) in [d.film.lower, d.film.upper] {
            if row > 0 && vol > 0.0 {
                parcels.push((MaterialId(row - 1), vol, d.film.theta));
            }
        }
        if let Some(row) = d
            .wet
            .row
            .checked_sub(1)
            .map(MaterialId)
            .filter(|_| d.wet.m3 > 0.0)
        {
            let vol = f64::from(d.wet.m3);
            self.liquid.book(row).soaked -= vol;
            parcels.push((row, vol, theta));
        }
        let still = kind == Kind::Static || owner == Owner::Still;
        for (row, vol, theta) in parcels {
            let liquid_voxel = row == d.was.material && is_liquid(rows, d.was);
            if still && liquid_voxel {
                self.film_add(owner, d.at, (row, vol, theta));
            } else {
                let at = self.world_of(owner, object_centre(s, d.at));
                let velocity = self.velocity_of(owner, at);
                self.drop_new(Drop::new((at, velocity), (row, vol), ambient + theta));
            }
        }
    }

    /// A point of `owner`'s frame in the world.
    pub(crate) fn world_of(&self, owner: Owner, local: Vec3) -> Vec3 {
        self.placed(owner)
            .map_or(local, |(_, pose)| pose.to_world(local))
    }

    /// The velocity of `owner`'s matter at `at` (the world).
    pub(crate) fn velocity_of(&self, owner: Owner, at: Vec3) -> Vec3 {
        match owner {
            Owner::Still => Vec3::ZERO,
            Owner::Body(id) => self.body(id).map_or(Vec3::ZERO, |b| b.velocity_at(at)),
        }
    }

    /// Lays `m3` (m³) of liquid row `material` on `owner`'s floor at or
    /// below `at` (the world), at the ambient temperature: as a film on a
    /// still owner or a static body, as a drop at `at` on a moving one.
    pub fn pour(&mut self, owner: Owner, at: Vec3, material: MaterialId, m3: f64) {
        if m3.is_nan()
            || m3 <= 0.0
            || self
                .core
                .materials()
                .get(material)
                .is_none_or(|m| m.flows.is_none())
        {
            return;
        }
        self.liquid.book(material).poured += m3;
        let Some((object, pose)) = self.placed(owner) else {
            self.liquid.book(material).off_world += m3;
            return;
        };
        let p = object.voxel_at(pose.to_local(at));
        if self.holds_films(owner) {
            self.film_add(owner, p, (material, m3, 0.0));
        } else {
            let ambient = self.air.ambient_c;
            let velocity = self.velocity_of(owner, at);
            self.drop_new(Drop::new((at, velocity), (material, m3), ambient));
        }
    }

    /// Sends `m3` (m³) of liquid row `material` off from `at` at `velocity`
    /// (the world) at `temperature_c`, as a drop: a nozzle's, a hose's.
    pub fn spray(
        &mut self,
        (at, velocity): (Vec3, Vec3),
        material: MaterialId,
        m3: f64,
        temperature_c: f32,
    ) {
        if m3.is_nan() || m3 <= 0.0 || flows_of(self.core.materials(), material).is_none() {
            return;
        }
        self.liquid.book(material).poured += m3;
        let d = Drop::new((at, velocity), (material, m3), temperature_c);
        self.heat.ledger_mut().added += self.drop_heat(&d);
        self.drop_new(d);
    }

    /// Where each liquid's volume is (`LiquidLedger`), by liquid row.
    pub fn liquid_ledger(&self, material: MaterialId) -> LiquidLedger {
        let mut l = self
            .liquid
            .books
            .get(&material.0)
            .copied()
            .unwrap_or_default();
        let row = material.0 + 1;
        let owners =
            std::iter::once(Owner::Still).chain(self.bodies().map(|(id, _)| Owner::Body(id)));
        for owner in owners {
            let Some(object) = self.object(owner) else {
                continue;
            };
            let v = voxel_volume(object);
            let n = object
                .voxels()
                .filter(|(_, x)| x.material == material)
                .count();
            if self
                .core
                .materials()
                .get(material)
                .is_some_and(|m| m.flows.is_some())
            {
                l.voxels += v * n as f64;
            }
            for (_, b) in object.layers().films.bricks() {
                for f in b.iter() {
                    for (r, vol) in [f.lower, f.upper] {
                        if r == row {
                            l.held += vol;
                        }
                    }
                }
            }
        }
        l.flying = self
            .liquid
            .drops
            .iter()
            .filter(|d| d.material == material)
            .map(|d| d.volume_m3)
            .sum();
        l
    }

    /// The liquids' part of a step of `dt` (s): still owners' liquid voxels
    /// laid as films, moving owners' films shed, tanks poured, the films'
    /// tick (every `films_every` steps), drops flown, and bodies in films
    /// pressed and dragged.
    pub(crate) fn liquid_step(&mut self, dt: f32) -> SystemWork {
        let started = std::time::Instant::now();
        let mut items = 0;
        self.liquid.steps += 1;
        items += self.lay_pending();
        items += self.block_step();
        items += self.shed_films();
        items += self.tanks_step(dt);
        let every = self.rates.films_every.max(1);
        if self.liquid.steps.is_multiple_of(u64::from(every)) {
            items += self.films_tick(dt * every as f32);
        }
        let heat_every = self.rates.heat_every.max(1);
        if self.liquid.steps.is_multiple_of(u64::from(heat_every)) {
            items += self.films_heat(dt * heat_every as f32);
        }
        items += self.drops_step(dt);
        items += self.float_step();
        SystemWork {
            time: started.elapsed(),
            items,
            calls: 1,
        }
    }

    /// Each still owner's liquid voxels knocked out and laid as films where
    /// they were. Gives how many.
    fn lay_pending(&mut self) -> usize {
        let pending = std::mem::take(&mut self.liquid.pending);
        let mut n = 0;
        for (owner, at) in pending {
            let changes: Vec<(IVec3, Option<Voxel>)> =
                at.iter().map(|p| (IVec3::from_array(*p), None)).collect();
            n += changes.len();
            // (Knocked out through the hub, which lays a still owner's
            // liquid voxel as film where it was.)
            self.edit(owner, &changes);
        }
        n
    }

    /// Each moving body's films (a floor let go) leave as drops, each with
    /// its body's velocity there. Gives how many.
    fn shed_films(&mut self) -> usize {
        let shed = std::mem::take(&mut self.liquid.shed);
        let ambient = self.air.ambient_c;
        let mut n = 0;
        for id in shed {
            let owner = Owner::Body(id);
            let Some(key) = self.key(owner) else { continue };
            let Some(object) = self.core.object_mut(key) else {
                continue;
            };
            let s = object.voxel_m();
            let films = std::mem::take(&mut object.layers_mut().films);
            for (key, b) in films.bricks() {
                for (i, f) in b.iter().enumerate() {
                    let i = i as i32;
                    let p = IVec3::new(key.x * 8 + i % 8, key.y * 8 + i / 8, key.z + 1);
                    let at = self.world_of(owner, object_centre(s, p));
                    let velocity = self.velocity_of(owner, at);
                    for (row, vol) in [f.lower, f.upper] {
                        if row > 0 && vol > 0.0 {
                            n += 1;
                            let d = Drop::new(
                                (at, velocity),
                                (MaterialId(row - 1), vol),
                                ambient + f.theta,
                            );
                            self.drop_new(d);
                        }
                    }
                }
            }
            self.liquid.awake.remove(&owner);
        }
        n
    }
}

/// The middle of voxel `p` of an object of voxels `s` a side.
pub(crate) fn object_centre(s: f32, p: IVec3) -> Vec3 {
    (p.as_vec3() + Vec3::splat(0.5)) * s
}
