//! Lantern Orchard, a roadside cooperative. The power switch is a policy, not
//! a task queue. Rain can do the pump's job. The same three bags can feed a
//! visitor, be taken away, or sit out through an entire winter.

use super::*;

const CISTERN: u16 = 16 * HOUR;
const BUNCH: u16 = 7 * HOUR;
const KEEP: u16 = 12 * HOUR * 4;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Orchard {
    source: Solar,
    water: u16,
    fruit: u16,
    litter: u16,
    // One exchange on each watch, even if the resident leaves and returns.
    visit: Option<(u64, Gift)>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Gift {
    Left,
    Took,
    Neither,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Feed {
    None,
    Rain,
    Pump,
}

impl Orchard {
    fn feed(self, dormant: bool, daylight: f32, rain: u16) -> Feed {
        if dormant || daylight < 0.5 || self.fruit >= BUNCH {
            Feed::None
        } else if rain > 0 {
            Feed::Rain
        } else if !self.source.enabled && self.source.charge > 0 && self.water > 0 {
            Feed::Pump
        } else {
            Feed::None
        }
    }

    pub(super) fn label(self) -> String {
        let mode = if self.source.running() {
            "Cold"
        } else if self.source.enabled {
            "Blackout"
        } else {
            "Grow"
        };
        format!("Lantern Orchard / {mode}")
    }

    pub(super) fn prompt(self) -> &'static str {
        if self.source.enabled {
            "T pump"
        } else {
            "T chill"
        }
    }

    pub(super) fn switch(&mut self) -> String {
        self.source.enabled = !self.source.enabled;
        if self.source.enabled {
            "Cooler connected. Rain still feeds the vines.".into()
        } else {
            "Grow on stored rain and sunlight. Fruit warms on the shelf.".into()
        }
    }

    pub(super) fn advance(
        &mut self,
        weather: calendar::Weather,
        dormant: bool,
        solar: u16,
        rain: u16,
    ) -> bool {
        self.water = self.water.saturating_add(rain / 2).min(CISTERN);
        self.litter = self.litter.saturating_sub(1 + rain / 4);
        let cold = self.source.advance(solar);
        match self.feed(dormant, weather.daylight, rain) {
            Feed::None => (),
            Feed::Rain => self.fruit += 1,
            Feed::Pump => {
                self.source.charge -= 1;
                self.water -= 1;
                self.fruit += 1;
            }
        }
        cold
    }
}

pub(super) fn install(world: &mut World, utilities: &mut Utilities) -> Result<(), String> {
    // Clear apron inside the western road, before the first parcel. Leave
    // bags along the front edge where the new arrival can actually eat.
    let at = world.settlement.arrival + Vec2::splat(0.875);
    let def = world
        .content
        .item_id("provision.trail_mix")
        .ok_or("No orchard bags")?;
    for i in -1..=1 {
        let base = at + Vec2::new(i as f32 * 0.32, -0.32);
        let mut bag = items::Item::new(def, Place::Ground(base.extend(0.0)));
        if i != -1 {
            bag.consumed = bag.portions(&world.content).ok_or("Invalid orchard bag")?;
        }
        let id = world.items.insert(bag);
        ops::on_ground(world, id)?;
        if i == -1 {
            utilities.life.insert(id, KEEP / 2);
        }
    }
    utilities.stations.push(Station {
        at,
        fixture: Fixture::Orchard(Orchard {
            source: Solar {
                enabled: true,
                charge: BATTERY / 2,
            },
            water: CISTERN / 2,
            fruit: BUNCH * 2 / 3,
            litter: 0,
            visit: None,
        }),
    });
    Ok(())
}

fn find(world: &World) -> Option<(Vec2, Orchard)> {
    world
        .settlement
        .utilities
        .stations
        .iter()
        .rev()
        .find_map(|s| match s.fixture {
            Fixture::Orchard(o) => Some((s.at, o)),
            _ => None,
        })
}

fn stand_mut(world: &mut World) -> Option<&mut Orchard> {
    world
        .settlement
        .utilities
        .stations
        .iter_mut()
        .find_map(|s| match &mut s.fixture {
            Fixture::Orchard(o) => Some(o),
            _ => None,
        })
}

pub(crate) fn counter(world: &World) -> Option<Vec2> {
    Some(find(world)?.0 + Vec2::new(0.84, -0.42))
}

fn in_bins(at: Vec2, pos: Vec3) -> bool {
    pos.distance_squared(at.extend(0.1)) < 0.8 * 0.8
}

/// Only loose food bags in the bins are communal. A dropped backpack is not.
pub fn at_stand(world: &World, id: ItemId) -> bool {
    let Some(pos) = ops::position(world, id) else {
        return false;
    };
    let Some((at, _)) = find(world) else {
        return false;
    };
    in_bins(at, pos)
        && world
            .def(id)
            .and_then(|d| d.provision())
            .is_some_and(|p| p.kind == Serving::Food)
        && world
            .items
            .get(id)
            .is_some_and(|item| sight::clear(world, (at.extend(0.7), pos), item.body.as_slice()))
}

fn bags(world: &World) -> impl Iterator<Item = (ItemId, u8)> + '_ {
    world.items.iter().filter_map(|(id, item)| {
        let left = item.portions(&world.content)?;
        at_stand(world, id).then_some((id, left))
    })
}

pub(super) fn harvest(world: &mut World, rot: u16) {
    let Some(o) = stand_mut(world) else { return };
    if rot > 0 {
        o.litter = 2 * 24 * HOUR;
    }
    if o.fruit < BUNCH {
        return;
    }
    let empty = bags(world).find(|&(id, left)| left == 0 && !reserved(world, id));
    // Ripe clusters wait on the vine for a free bag. A full stall doesn't
    // bank another day's growth, nor does removing every bag conjure one.
    if let Some((id, _)) = empty
        && let Some(item) = world.items.get_mut(id)
    {
        item.consumed = 0;
        world.settlement.utilities.life.insert(id, KEEP);
        if let Some(o) = stand_mut(world) {
            o.fruit = 0;
        }
    }
}

fn freshness(world: &World, id: ItemId) -> u16 {
    world
        .settlement
        .utilities
        .life
        .get(&id)
        .copied()
        .unwrap_or(PANTRY)
}

fn watch(steps: u64) -> u64 {
    steps / (8 * 3600)
}

/// A household with more than two full bags to spare brings a bag; one
/// down to its last day's food comes to collect. Decant into a compatible
/// empty bag. The fruit's remaining life moves with it, including heat loss.
pub(crate) fn visit(world: &mut World, who: PersonId) {
    let Some((at, o)) = find(world) else { return };
    let now = watch(world.steps);
    // A successful exchange closes the watch. If hands or the shelf
    // were blocked, retry at most once every two calendar minutes.
    if o.visit.is_some_and(|(w, gift)| {
        w == now && (!matches!(gift, Gift::Neither) || !world.steps.is_multiple_of(120))
    }) || !world.up(who)
        || tasks::busy(world, who)
        || !world
            .people
            .get(who)
            .is_some_and(|p| p.at.truncate().distance(at) < 1.35)
    {
        return;
    }
    // A reserved bag isn't missing. Choose the direction from actual
    // stocks, then limit the exchange to free, reachable packages.
    let mut portions = 0u32;
    let mut stock = Vec::new();
    for (id, item) in items::stowed(&world.items, who) {
        if world
            .def(id)
            .and_then(|d| d.provision())
            .is_some_and(|p| p.kind == Serving::Food)
        {
            let left = item.portions(&world.content).unwrap_or(0);
            portions += u32::from(left);
            if !reserved(world, id) {
                stock.push((id, left));
            }
        }
    }
    let mut served = 0u32;
    let mut shelf = Vec::new();
    for (id, left) in bags(world) {
        served += u32::from(left);
        if !reserved(world, id) && accessible(world, who, id) == Some(false) {
            shelf.push((id, left));
        }
    }
    let gift = if portions > 12 && served <= 4 {
        pour(world, &stock, &shelf).then_some(Gift::Left)
    } else if portions <= 4 {
        pour(world, &shelf, &stock).then_some(Gift::Took)
    } else {
        None
    };
    if (gift.is_some() || o.visit.is_none_or(|(w, _)| w != now))
        && let Some(o) = stand_mut(world)
    {
        o.visit = Some((now, gift.unwrap_or(Gift::Neither)));
    }
}

fn pour(world: &mut World, from: &[(ItemId, u8)], to: &[(ItemId, u8)]) -> bool {
    let pair = from
        .iter()
        .filter(|&&(_, n)| n > 0)
        .filter_map(|&(id, n)| {
            let src = world.items.get(id)?;
            let &(dest, _) = to.iter().find(|&&(d, left)| {
                left == 0 && world.items.get(d).is_some_and(|i| i.def == src.def)
            })?;
            Some((freshness(world, id), id, dest, n))
        })
        .min();
    let Some((life, src, dest, n)) = pair else {
        return false;
    };
    for (id, item) in world.items.iter_mut() {
        if id == src {
            item.consumed = item.consumed.saturating_add(n);
        }
        if id == dest {
            item.consumed = item.consumed.saturating_sub(n);
        }
    }
    let table = &mut world.settlement.utilities.life;
    table.remove(&src);
    table.insert(dest, life);
    true
}

/// Live, read-only projection for drawing, interaction and scripted play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrchardView {
    pub at: Vec2,
    pub mode: &'static str,
    pub charge: u16,
    pub tank: u16,
    pub growth: u16,
    pub food: u32,
    /// Portions with at most two warm hours left, displayed first.
    pub spoiling: u32,
    /// Pump demand under current conditions, not just the switch position.
    pub pumping: bool,
    pub empty: usize,
    pub litter: bool,
    pub visitor: &'static str,
    pub warm_hours: u16,
}

pub fn orchard(world: &World) -> Option<OrchardView> {
    let (at, o) = find(world)?;
    let weather = calendar::weather(world);
    let rain = (weather.rain * 20.0).round() as u16;
    let mut food = 0u32;
    let mut spoiling = 0u32;
    let mut empty = 0;
    let mut soonest = None;
    for (id, left) in bags(world) {
        if left == 0 {
            empty += 1;
        } else {
            food = food.saturating_add(u32::from(left));
            let life = freshness(world, id);
            if life <= 2 * HOUR * 4 {
                spoiling = spoiling.saturating_add(u32::from(left));
            }
            soonest = Some(soonest.map_or(life, |old: u16| old.min(life)));
        }
    }
    Some(OrchardView {
        at,
        mode: if !o.source.enabled {
            "pump"
        } else if o.source.running() {
            "cold"
        } else {
            "blackout"
        },
        charge: o.source.percent(),
        tank: 100 * o.water.min(CISTERN) / CISTERN,
        growth: 100 * o.fruit.min(BUNCH) / BUNCH,
        food,
        spoiling,
        pumping: o.feed(winter(world.steps), weather.daylight, rain) == Feed::Pump,
        empty,
        litter: o.litter > 0,
        visitor: match o.visit.map(|(_, gift)| gift) {
            Some(Gift::Left) => "shared",
            Some(Gift::Took) => "collected",
            Some(Gift::Neither) => "visited",
            None => "due",
        },
        warm_hours: soonest.unwrap_or(0).div_ceil(HOUR * 4),
    })
}

impl OrchardView {
    fn can_drop(self, world: &World, who: PersonId) -> bool {
        let Some(p) = world.people.get(who) else {
            return false;
        };
        let from = ops::release_point(p);
        let landing = from.with_z(0.06);
        in_bins(self.at, p.at)
            && in_bins(self.at, landing)
            && sight::clear(world, (from, landing), &[])
            && sight::clear(world, (self.at.extend(0.7), landing), &[])
    }

    pub(super) fn hint(self, world: &World, who: PersonId) -> String {
        let action = if self.food > 0 {
            if needs::next_meal(world, who).is_some_and(|id| at_stand(world, id)) {
                format!("K eat | Shelf {}", self.food)
            } else {
                format!("Shelf {}", self.food)
            }
        } else if self.empty == 0 {
            if self.can_drop(world, who) {
                "Drop empty food bag".into()
            } else {
                "Move close and face bins".into()
            }
        } else {
            "Shelf empty".into()
        };
        format!(
            "{action} | Battery {}%  Rain {}%  Fruit {}%",
            self.charge, self.tank, self.growth
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_only_supplies_growing_vines_that_need_it() {
        let mut stand = Orchard {
            source: Solar {
                enabled: false,
                charge: 1,
            },
            water: 1,
            fruit: BUNCH - 1,
            litter: 0,
            visit: None,
        };
        assert_eq!(stand.feed(false, 0.5, 0), Feed::Pump);
        assert_eq!(stand.feed(false, 0.5, 1), Feed::Rain);
        assert_eq!(stand.feed(true, 1.0, 0), Feed::None);
        assert_eq!(stand.feed(false, 0.49, 0), Feed::None);
        stand.source.enabled = true;
        assert_eq!(stand.feed(false, 1.0, 0), Feed::None);
        stand.source.enabled = false;
        stand.source.charge = 0;
        assert_eq!(stand.feed(false, 1.0, 0), Feed::None);
        stand.source.charge = 1;
        stand.water = 0;
        assert_eq!(stand.feed(false, 1.0, 0), Feed::None);
        stand.water = 1;
        stand.fruit = BUNCH;
        assert_eq!(stand.feed(false, 1.0, 0), Feed::None);
    }
}
