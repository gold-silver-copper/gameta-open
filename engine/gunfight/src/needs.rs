//! Personal deficits are measured in ticks of ordinary activity. Only the
//! world's needs stage and one-way travel advance them. A meal reserves
//! its item until the last tick; sleep instead pays back debt as each
//! undisturbed tick passes.

use glam::Vec3;

use crate::{
    body::{Condition, Person},
    content::items::{Provision, Serving},
    ids::{DefId, ItemId, PersonId},
    intent::Pace,
    items::{self, Item, Place},
    tasks,
    world::{STEP_S, World},
};

const HOUR: u32 = 3600;
const DAY: u32 = 24 * HOUR;
const SLEEP: u32 = 8 * HOUR;
pub(crate) const WATER: &str = "provision.water";
pub(crate) const CANNED: &str = "provision.canned";
const FOOD: &str = "provision.trail_mix";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Action {
    Drink,
    Eat,
    Rest,
}

impl Action {
    fn serving(self) -> Option<Serving> {
        match self {
            Self::Drink => Some(Serving::Water),
            Self::Eat => Some(Serving::Food),
            Self::Rest => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Activity {
    action: Action,
    item: Option<ItemId>,
    total: u32,
    left: u32,
}

/// Hunger is the short-term cue; energy debt can outlast a meal.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Needs {
    thirst: u32,
    hunger: u32,
    energy: u32,
    fatigue: u32,
    thirsty: bool,
    hungry: bool,
    tired: bool,
    active: Option<Activity>,
    #[serde(skip)]
    notice: Option<(&'static str, u64)>,
}

// Keep the full definition timings in older settlements and scenarios,
// including meals already underway in a checkpoint.
fn meal_ticks(world: &World, provision: Provision) -> u32 {
    let ticks = u32::from(provision.use_ticks.get());
    if crate::residents::outbreak(world) {
        ticks.min(45)
    } else {
        ticks
    }
}

impl Needs {
    pub(crate) fn busy(&self) -> bool {
        self.active.is_some()
    }

    pub(crate) fn valid(&self, world: &World) -> bool {
        self.thirst <= DAY
            && self.hunger <= DAY
            && self.fatigue <= DAY
            && self.energy <= 3 * DAY
            && self.active.is_none_or(|a| {
                a.left > 0
                    && a.left <= a.total
                    && match (a.action.serving(), a.item) {
                        (None, None) => a.total == SLEEP,
                        (Some(kind), Some(id)) => world
                            .def(id)
                            .and_then(|d| d.provision())
                            .is_some_and(|p| p.kind == kind && meal_ticks(world, p) == a.total),
                        _ => false,
                    }
            })
    }

    fn cues(&mut self) {
        // An early warning stays up until safely below the onset threshold.
        self.thirsty = self.thirst >= if self.thirsty { 6 * HOUR } else { 8 * HOUR };
        self.hungry = self.hunger >= if self.hungry { 4 * HOUR } else { 6 * HOUR };
        self.tired = self.fatigue >= if self.tired { 12 * HOUR } else { 15 * HOUR };
    }

    fn water_cue(&self) -> &'static str {
        if self.thirst >= DAY {
            "Dehydrated"
        } else if self.thirst >= 20 * HOUR {
            "Very thirsty"
        } else {
            "Thirsty"
        }
    }

    pub(crate) fn feelings(&self) -> Vec<&'static str> {
        let mut cues = Vec::new();
        if self.thirsty {
            cues.push(self.water_cue());
        }
        if self.energy >= 3 * DAY {
            cues.push("Starving");
        } else if self.energy >= DAY {
            cues.push("Low energy");
        } else if self.hungry {
            cues.push("Hungry");
        }
        if self.tired {
            cues.push(if self.fatigue >= DAY {
                "Exhausted"
            } else {
                "Tired"
            });
        }
        cues
    }

    fn urgent(&self) -> bool {
        self.thirst >= 20 * HOUR || self.energy >= 2 * DAY
    }

    fn severity(&self) -> f32 {
        let ramp = |debt: u32, start: u32, end: u32| {
            (debt.saturating_sub(start) as f32 / (end - start) as f32).min(1.0)
        };
        (ramp(self.thirst, 10 * HOUR, DAY)
            + ramp(self.energy, DAY, 3 * DAY)
            + ramp(self.fatigue, 15 * HOUR, DAY))
        .min(2.0)
    }

    pub(crate) fn pace(&self) -> f32 {
        1.0 - 0.22 * self.severity()
    }

    fn advance(&mut self, cost: u32, asleep: bool) {
        self.thirst = (self.thirst + cost).min(DAY);
        self.hunger = (self.hunger + cost).min(DAY);
        self.energy = (self.energy + cost).min(3 * DAY);
        self.fatigue = if asleep {
            self.fatigue.saturating_sub(2)
        } else {
            (self.fatigue + cost).min(DAY)
        };
        self.cues();
    }

    /// A detour spends ordinary waking time, not health. Reserve one ordinary
    /// activity-hour before a new lethal deficit. Never forgive old debt.
    pub(crate) fn after_detour(&self, hours: u32) -> (Self, u64) {
        let mut next = self.clone();
        let elapsed = hours * HOUR;
        if elapsed != 0 {
            next.advance(elapsed, false);
            next.thirst = next.thirst.min(self.thirst.max(DAY - HOUR));
            next.energy = next.energy.min(self.energy.max(3 * DAY - HOUR));
            next.notice = None;
        }
        (next, u64::from(elapsed))
    }

    fn replenish(&mut self, p: Provision) {
        let credit = u32::from(p.hours.get()) * HOUR;
        match p.kind {
            Serving::Water => self.thirst = self.thirst.saturating_sub(credit),
            Serving::Food => {
                self.hunger = 0;
                self.energy = self.energy.saturating_sub(credit);
            }
        }
        self.cues();
    }

    fn finish(&mut self, now: u64, message: &'static str) {
        self.active = None;
        self.notice = Some((message, now.saturating_add(180)));
    }
}

fn definition(world: &World, name: &str, kind: Serving) -> Result<DefId, String> {
    let valid = |id| {
        let d = world.content.item(id)?;
        let p = d.provision()?;
        (p.kind == kind
            && d.stack.is_none()
            && p.empty_kg > 0.0
            && p.empty_kg < d.mass_kg
            && d.mass_kg.is_finite())
        .then_some(id)
    };
    world
        .content
        .item_id(name)
        .and_then(valid)
        .ok_or_else(|| format!("Invalid provision: {name}"))
}

fn place(world: &mut World, at: Vec3, who: Option<PersonId>) -> Result<(), String> {
    if !at.is_finite() {
        return Err("Invalid supply location".into());
    }
    let water = definition(world, WATER, Serving::Water)?;
    let food = definition(world, FOOD, Serving::Food)?;
    let mut added = Vec::new();
    for (def, offset) in [(water, -0.14), (food, 0.14)] {
        let item = world
            .items
            .insert(Item::new(def, Place::Ground(at + Vec3::Y * offset)));
        added.push(item);
        if who.is_some_and(|id| items::stow(&world.content, &mut world.items, id, item)) {
            continue;
        }
        if let Err(reason) = items::ops::on_ground(world, item) {
            for id in added {
                if let Some(body) = world.items.remove(id).and_then(|i| i.body) {
                    world.physics.remove(body);
                }
            }
            return Err(reason);
        }
    }
    Ok(())
}

/// Issue after the kit. Anything that won't fit is left at the person's feet.
pub fn stock(world: &mut World, who: PersonId) -> Result<(), String> {
    let at = world.people.get(who).ok_or("Missing supply recipient")?.at;
    place(world, at, Some(who))
}

/// One bottle and one bag, side by side on the ground.
pub fn supplies(world: &mut World, at: Vec3) -> Result<(), String> {
    place(world, at, None)
}

/// An inventory move cannot carry away a reserved package, even in a bag.
pub(crate) fn reserved(world: &World, item: ItemId) -> bool {
    world.people.iter().any(|(_, p)| {
        p.needs
            .active
            .and_then(|a| a.item)
            .is_some_and(|id| id == item || items::holds(&world.items, item, id))
    })
}

fn moving_item(world: &World, item: ItemId) -> bool {
    world.hands.of.values().any(|k| {
        k.doing.iter().map(|d| &d.task).chain(&k.next).any(|task| {
            matches!(task, tasks::Task::Move(m) if m.item == item || items::holds(&world.items, m.item, item))
        })
    })
}

#[derive(Clone, Copy)]
struct Source {
    item: ItemId,
    provision: Provision,
    portions: u8,
    carried: bool,
}

/// Never take from another person's kit. Floor supplies, including nested
/// ones, have to be both close and unobstructed, even on the final tick.
fn source(world: &World, who: PersonId, kind: Serving, item: ItemId) -> Option<Source> {
    let i = world.items.get(item)?;
    let provision = world.def(item)?.provision()?;
    if provision.kind != kind {
        return None;
    }
    let portions = i.portions(&world.content)?;
    if portions == 0 {
        return None;
    }
    let root = items::root(&world.items, item);
    let base = world.items.get(root)?;
    let carried = match base.place {
        Place::Worn { person, .. } | Place::Hands(person) if person == who => true,
        Place::Ground(_) => {
            let at = items::ops::position(world, root)?;
            let feet = world.people.get(who)?.at;
            if feet.distance(at) > items::ops::REACH_M {
                return None;
            }
            let from = feet + Vec3::Z * 0.9;
            let to = at + Vec3::Z * 0.06;
            if !crate::sight::clear(world, (from, to), base.body.as_slice()) {
                return None;
            }
            false
        }
        _ => return None,
    };
    Some(Source {
        item,
        provision,
        portions,
        carried,
    })
}

/// Count physical portions, including a drink or meal not yet finished.
/// Only mention floor supplies that could actually be started now.
pub fn provisions(world: &World, who: PersonId, kind: Serving) -> (u64, bool) {
    let mut carried = 0;
    let mut nearby = false;
    for s in world
        .items
        .iter()
        .filter_map(|(id, _)| source(world, who, kind, id))
    {
        if s.carried {
            carried += u64::from(s.portions);
        } else if !nearby && !reserved(world, s.item) && !moving_item(world, s.item) {
            nearby = true;
        }
    }
    (carried, nearby)
}

fn available(world: &World, who: PersonId, kind: Serving) -> Option<Source> {
    world
        .items
        .iter()
        .filter_map(|(id, _)| source(world, who, kind, id))
        .filter(|s| !reserved(world, s.item) && !moving_item(world, s.item))
        // Eat the cooperative's fruit before opening rations. Elsewhere,
        // finish an opened package before opening another of the same kind.
        .min_by_key(|s| {
            (
                !crate::utilities::at_stand(world, s.item),
                !s.carried,
                s.portions,
                s.item,
            )
        })
}

/// The bag an Eat press would start now, not a count of nearby portions.
pub(crate) fn next_meal(world: &World, who: PersonId) -> Option<ItemId> {
    let p = world.people.get(who)?;
    if p.needs.active.is_some()
        || p.needs.energy == 0
        || interrupted(world, who, p, Action::Eat).is_some()
    {
        return None;
    }
    Some(available(world, who, Serving::Food)?.item)
}

fn interrupted(world: &World, who: PersonId, p: &Person, action: Action) -> Option<&'static str> {
    if p.condition() != Condition::Up {
        return Some("Unable to act");
    }
    if p.intent.act.is_some() || p.intent.trigger || p.intent.use_held || tasks::busy(world, who) {
        return Some("Hands busy");
    }
    if p.velocity.length_squared() > 0.01
        || p.intent.walk.length_squared() > 0.01
        || p.intent.vault
        || p.vault.is_some()
        || p.intent.lean.abs() > 0.1
    {
        return Some("Stand still");
    }
    if p.health
        .hit_at
        .is_some_and(|t| t.saturating_add(1) >= world.steps)
    {
        return Some("Interrupted by injury");
    }
    if action == Action::Rest {
        if p.health.bleed_hp_s() > 0.0 {
            return Some("Bleeding - cannot sleep");
        }
        if p.needs.urgent() {
            return Some("Too thirsty or hungry to sleep");
        }
        if world.people.iter().any(|(id, other)| {
            id != who
                && other.condition() == Condition::Up
                && other.velocity.length_squared() > 0.25
                && p.at.distance_squared(other.at) < 9.0
        }) {
            return Some("Movement nearby");
        }
    }
    None
}

/// Start a timed action. Repeating it cancels; moving or using the hands
/// interrupts it. A rejected request doesn't disturb the current activity.
pub fn act(world: &mut World, who: PersonId, action: Action) -> Result<(), String> {
    let p = world.people.get(who).ok_or("Missing person")?;
    if let Some(a) = p.needs.active {
        if a.action != action {
            return Err("Already busy - repeat to cancel".into());
        }
        let p = world.people.get_mut(who).ok_or("Missing person")?;
        p.needs.finish(world.steps, "Cancelled");
        return Ok(());
    }
    if let Some(why) = interrupted(world, who, p, action) {
        return Err(why.into());
    }
    let (item, total) = if let Some(kind) = action.serving() {
        let s = available(world, who, kind).ok_or(match kind {
            Serving::Water => "No water in reach",
            Serving::Food => "No food in reach",
        })?;
        match kind {
            Serving::Water if p.needs.thirst == 0 => return Err("Already hydrated".into()),
            Serving::Food if p.needs.energy == 0 => return Err("Already full".into()),
            _ => {}
        }
        (Some(s.item), meal_ticks(world, s.provision))
    } else {
        (None, SLEEP)
    };
    let n = &mut world.people.get_mut(who).ok_or("Missing person")?.needs;
    n.active = Some(Activity {
        action,
        item,
        total,
        left: total,
    });
    n.notice = None;
    Ok(())
}

/// Also observe injuries incurred *after* this tick's needs stage so the
/// caller can stop acceleration at the first affected tick boundary.
pub fn sleeping(world: &World) -> bool {
    let Some((who, p)) = world.player.zip(world.me()) else {
        return false;
    };
    p.needs.active.is_some_and(|a| a.action == Action::Rest)
        && interrupted(world, who, p, Action::Rest).is_none()
}

fn progress(world: &mut World, who: PersonId, a: Activity, cost: u32) {
    let Some(p) = world.people.get(who) else {
        return;
    };
    let stop = interrupted(world, who, p, a.action);
    let meal = a
        .action
        .serving()
        .and_then(|kind| source(world, who, kind, a.item?));
    let Some(p) = world.people.get_mut(who) else {
        return;
    };
    let n = &mut p.needs;
    if a.action == Action::Rest {
        n.advance(cost, stop.is_none());
    }
    if let Some(reason) = stop {
        n.finish(world.steps, reason);
    } else if a.action == Action::Rest && n.urgent() {
        n.finish(world.steps, "Woke up - need food or water");
    } else if a.action != Action::Rest && meal.is_none() {
        n.finish(world.steps, "Supply no longer in reach");
    } else if a.left > 1 {
        n.active = Some(Activity {
            left: a.left - 1,
            ..a
        });
    } else if let Some(s) = meal {
        let Some(i) = world.items.get_mut(s.item) else {
            n.finish(world.steps, "Supply gone");
            return;
        };
        // source() proved at least one whole portion remains on this item.
        i.consumed += 1;
        n.replenish(s.provision);
        let canned = world.content.item(i.def).is_some_and(|d| d.id == CANNED);
        let message = match (s.provision.kind, s.portions) {
            (Serving::Water, 1) => "Drank - empty bottle",
            (Serving::Food, 1) if canned => "Ate - empty can",
            (Serving::Food, 1) => "Ate - empty bag",
            (Serving::Water, _) => "Drank water",
            (Serving::Food, _) if canned => "Ate canned beans",
            (Serving::Food, _) => "Ate trail mix",
        };
        n.finish(world.steps, message);
    } else {
        n.finish(world.steps, "Woke up");
    }
}

fn propose(world: &mut World, who: PersonId) {
    let Some(p) = world.people.get(who) else {
        return;
    };
    let n = &p.needs;
    let choices = [
        (n.thirsty, Action::Drink),
        (n.hungry || n.energy >= DAY, Action::Eat),
        (n.tired, Action::Rest),
    ];
    for (needed, action) in choices {
        if needed && act(world, who, action).is_ok() {
            break;
        }
    }
}

/// Called once before Hands. No per-tick inventory scans for idle people.
pub fn step(world: &mut World) {
    let (now, grows) = (world.steps, world.metabolism);
    let mut work = Vec::new();
    let wind_step = STEP_S / world.content.people.moves.wind_s;
    for (who, p) in world.people.iter_mut() {
        if crate::residents::former(&world.settlement.residents, who) {
            continue;
        }
        let up = p.condition() == Condition::Up;
        if !up {
            p.needs.active = None;
            if !p.health.alive() {
                continue;
            }
        }
        let n = &mut p.needs;
        let running = p.intent.pace == Pace::Run && p.velocity.length_squared() > 0.25;
        let moving = p.velocity.length_squared() > 0.25;
        let cost = 1 + u32::from(running || (moving && now.is_multiple_of(4)));
        // Sleep credit is applied below, only after validating the tick.
        let resting = n.active.is_some_and(|a| a.action == Action::Rest);
        if !resting && grows {
            n.advance(cost, false);
        }
        if n.notice.is_some_and(|(_, until)| now >= until) {
            n.notice = None;
        }
        if !up {
            continue;
        }
        // Walk adds its normal wind increment after this stage. Withhold
        // part of it when depleted; sprinting instead pays extra wind.
        let strain = n.severity();
        if strain > 0.0 {
            p.wind = (p.wind - wind_step * 0.4 * strain).max(0.0);
        }
        // Sustained depletion feeds the existing health/down rules. There
        // is no parallel life counter and eating never heals a wound.
        if now.is_multiple_of(600) && (n.thirst >= DAY || n.energy >= 3 * DAY) {
            p.health.hp = (p.health.hp - 1.0).max(0.0);
        }
        if n.active.is_some()
            || (world.player != Some(who)
                && now.is_multiple_of(60)
                && (n.thirsty || n.hungry || n.energy >= DAY || n.tired)
                && !moving)
        {
            work.push((who, n.active, cost));
        }
    }
    // Stable arena order decides competing requests, not a hash map.
    for (who, activity, cost) in work {
        if let Some(a) = activity {
            progress(world, who, a, cost);
        } else {
            propose(world, who);
        }
    }
}

fn warning(world: &World, who: PersonId, kind: Serving, cue: &str) -> String {
    if let Some(s) = available(world, who, kind) {
        let location = if s.carried { "carried" } else { "nearby" };
        let what = if kind == Serving::Water {
            "water"
        } else {
            "food"
        };
        format!("{cue} - {what} x{} {location}", s.portions)
    } else {
        let what = if kind == Serving::Water {
            "water"
        } else {
            "food"
        };
        format!("{cue} - no {what} in reach")
    }
}

/// Context only: no ever-present gauges, key bindings or time of day.
pub fn status(world: &World) -> Vec<String> {
    let mut lines = Vec::new();
    let Some((who, p)) = world.player.zip(world.me()) else {
        return lines;
    };
    if p.condition() != Condition::Up {
        return lines;
    }
    let n = &p.needs;
    let action = n.active.map(|a| a.action);
    if let Some(a) = n.active {
        let verb = match a.action {
            Action::Drink => "Drinking",
            Action::Eat => "Eating",
            Action::Rest => "Sleeping",
        };
        let percent = (a.total - a.left) * 100 / a.total;
        if let Some(reason) = interrupted(world, who, p, a.action) {
            lines.push(reason.into());
        } else if let Some(i) = a.item.and_then(|id| world.items.get(id)) {
            let left = i.portions(&world.content).unwrap_or_default();
            let place = if items::carrier(&world.items, i.place) == Some(who) {
                "carried"
            } else {
                "nearby"
            };
            lines.push(format!(
                "{verb} {percent}% - {place} x{left} - repeat to cancel"
            ));
        } else {
            lines.push(format!("{verb} {percent}% - repeat to cancel"));
        }
    } else if let Some((text, _)) = n.notice {
        lines.push(text.into());
    }
    if n.thirsty && action != Some(Action::Drink) {
        let cue = if n.thirst >= DAY {
            "Dehydrated: losing health"
        } else {
            n.water_cue()
        };
        lines.push(warning(world, who, Serving::Water, cue));
    }
    if (n.hungry || n.energy >= DAY) && action != Some(Action::Eat) {
        let cue = if n.energy >= 3 * DAY {
            "Starving: losing health"
        } else if n.energy >= DAY {
            "Low energy"
        } else {
            "Hungry"
        };
        lines.push(warning(world, who, Serving::Food, cue));
    }
    if n.tired && action != Some(Action::Rest) {
        let cue = if n.fatigue >= DAY {
            "Exhausted - sleep"
        } else {
            "Tired - rest"
        };
        lines.push(cue.into());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};

    fn setup() -> (World, PersonId) {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets/data");
        let content = Arc::new(crate::Content::load(&data).unwrap());
        let physics = voxphys::Physics::new(
            content.materials.clone(),
            content.surfaces.clone(),
            (
                voxphys::Owner::Still,
                voxphys_matter::Object::new(crate::map::VOXEL_M),
            ),
        );
        let mut world = World::new(content, physics);
        let who = world.people.insert(Person::default());
        world.player = Some(who);
        (world, who)
    }

    fn ticks(world: &mut World, n: u32) {
        for _ in 0..n {
            step(world);
            world.steps += 1;
        }
    }

    #[test]
    fn return_journey_forecasts_the_actual_thirst_warning() {
        let (mut world, who) = setup();
        let mut n = Needs::default();
        n.advance(12 * HOUR, false);
        let (next, _) = n.after_detour(9);
        world.people.get_mut(who).unwrap().needs = next.clone();
        assert!(
            status(&world)
                .iter()
                .any(|line| line.starts_with("Very thirsty"))
        );
        assert!(next.feelings().contains(&"Very thirsty"));
    }

    #[test]
    fn detours_do_not_push_a_survivor_into_health_loss_or_relieve_old_debt() {
        let mut n = Needs {
            thirst: DAY - 2 * HOUR,
            energy: 3 * DAY - 2 * HOUR,
            ..Needs::default()
        };
        let (arrived, _) = n.after_detour(10);
        assert!((n.thirst..DAY).contains(&arrived.thirst));
        assert!((n.energy..3 * DAY).contains(&arrived.energy));
        n.advance(2 * HOUR, false);
        let (arrived, _) = n.after_detour(10);
        assert_eq!((arrived.thirst, arrived.energy), (n.thirst, n.energy));
    }

    #[test]
    fn warnings_have_hysteresis_and_depletion_costs_health() {
        let (mut world, who) = setup();
        assert!(status(&world).is_empty());
        let p = world.people.get_mut(who).unwrap();
        p.health.hp = 80.0;
        p.needs.thirst = 8 * HOUR - 1;
        ticks(&mut world, 1);
        assert!(!status(&world).is_empty());
        let n = &mut world.people.get_mut(who).unwrap().needs;
        n.thirst = 7 * HOUR;
        n.cues();
        assert!(n.thirsty);
        n.thirst = DAY;
        assert!(n.pace() < Needs::default().pace());
        ticks(&mut world, 600);
        assert!(world.me().unwrap().health.hp < 80.0);
    }

    #[test]
    fn carried_water_loses_mass_but_empty_bottle_keeps_its_place() {
        let (mut world, who) = setup();
        let pack = world.content.item_id("pack.small").unwrap();
        let worn = Place::worn(who, items::Wear::Dressed);
        let bag = world.items.insert(Item::new(pack, worn));
        stock(&mut world, who).unwrap();
        let s = available(&world, who, Serving::Water).unwrap();
        assert!(s.carried);
        let place = world.items.get(s.item).unwrap().place;
        let full = items::ops::load_kg(&world, who);
        let duration = u32::from(s.provision.use_ticks.get());
        for _ in 0..s.portions {
            world.people.get_mut(who).unwrap().needs.thirst = 8 * HOUR;
            act(&mut world, who, Action::Drink).unwrap();
            assert!(reserved(&world, bag));
            ticks(&mut world, duration);
            assert!(world.me().unwrap().needs.thirst < 8 * HOUR);
            assert!(!reserved(&world, bag));
        }
        let empty = world.items.get(s.item).unwrap();
        assert_eq!(empty.place, place);
        assert_eq!(empty.portions(&world.content), Some(0));
        assert!(items::ops::load_kg(&world, who) < full);
        assert!(act(&mut world, who, Action::Drink).is_err());
    }

    #[test]
    fn interruption_releases_ground_food_without_payment_and_ai_can_finish() {
        let (mut world, who) = setup();
        supplies(&mut world, Vec3::ZERO).unwrap();
        let other = world.people.insert(Person::default());
        for id in [who, other] {
            let n = &mut world.people.get_mut(id).unwrap().needs;
            n.energy = 7 * HOUR;
            n.hunger = n.energy;
        }
        let food = available(&world, who, Serving::Food).unwrap();
        assert!(!food.carried);
        act(&mut world, who, Action::Eat).unwrap();
        assert!(act(&mut world, other, Action::Eat).is_err());
        ticks(&mut world, 1);
        world.people.get_mut(who).unwrap().at = Vec3::X * 10.0;
        ticks(&mut world, 1);
        assert!(!reserved(&world, food.item));
        assert_eq!(world.items.get(food.item).unwrap().consumed, 0);
        ticks(&mut world, 60 + u32::from(food.provision.use_ticks.get()));
        assert_eq!(world.items.get(food.item).unwrap().consumed, 1);
        assert!(!world.people.get(other).unwrap().needs.hungry);
        assert!(world.me().unwrap().needs.hungry);
    }

    #[test]
    fn sleep_is_incremental_and_urgent_thirst_wakes_the_sleeper() {
        let (mut world, who) = setup();
        let n = &mut world.people.get_mut(who).unwrap().needs;
        n.fatigue = 16 * HOUR;
        n.thirst = 20 * HOUR - 10;
        act(&mut world, who, Action::Rest).unwrap();
        assert!(sleeping(&world));
        let before = world.me().unwrap().needs.clone();
        let _ = status(&world);
        assert_eq!(&world.me().unwrap().needs, &before);
        ticks(&mut world, 10);
        assert!(!sleeping(&world));
        let after = &world.me().unwrap().needs;
        assert!(after.active.is_none());
        assert!(after.fatigue > 0 && after.fatigue < before.fatigue);
        assert!(after.hunger > before.hunger);
    }
}
