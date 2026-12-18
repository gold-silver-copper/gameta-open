//! Ten days out: a journey of ten maps drawn from one seed, each a day with
//! one plain objective and one way on. The journey is data (`journey`): who
//! reads it needs no world. A day's ground, its objective's things and its
//! ways out are a `Stage` (`stage`), built for the survivor as they arrive.
//!
//! Each day has a pool of scenarios of its own (`scenarios::POOLS`) and the
//! journey is one path through them: the way out it ends at is drawn first,
//! each day is left by the side the next is come to from, and a day is only
//! taken where it may follow those before it (`follows`).
//!
//! The four objectives are the only rules: clear the map, eliminate one
//! named person, recover one item, reach a place. Once a day's objective is
//! met its way out is open, whoever is still standing.

pub mod block;
mod furnishings;
pub mod scenarios;
pub mod stage;

pub use scenarios::{Scenario, Thing, Wake, Way};

use crate::map::{
    dice::Rng,
    frame::{Frame, Heading},
    layout::Shape,
    plot::Side,
};
use block::Building;
use scenarios::{Ask, Ground, POOLS};

/// How many days a journey has.
pub const DAYS: usize = 10;
/// What the survivor sets out with.
pub const KIT: &str = "kit.survivor";

/// Which journey is made: the same days, places, objectives and order
/// either way; the garrison guards supply posts the column has stripped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Route {
    /// Ten days out as it is: the garrison holds every place.
    #[default]
    Garrison,
    /// After the column: most of the garrison has already gone through.
    /// Every count of people the journey puts on
    /// a ground (a site's, a map's most, those who come after, the
    /// block's answer, what a pass takes off) is halved, rounded up.
    Column,
}

impl Route {
    /// `count` people as this route has them.
    pub fn thin(self, count: usize) -> usize {
        match self {
            Self::Garrison => count,
            Self::Column => count.div_ceil(2),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Garrison => "garrison",
            Self::Column => "column",
        }
    }

    /// As a card or a line says it (the default journey needs no name).
    pub fn title(self) -> Option<&'static str> {
        match self {
            Self::Garrison => None,
            Self::Column => Some("After the Column"),
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Garrison => Self::Column,
            Self::Column => Self::Garrison,
        }
    }
}

/// What a day asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Goal {
    /// Everyone hostile out of the fight.
    Clear,
    /// One named person out of the fight.
    Eliminate,
    /// One item in the survivor's keeping.
    Recover,
    /// The way out itself.
    Reach,
}

impl Goal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Eliminate => "eliminate",
            Self::Recover => "recover",
            Self::Reach => "reach",
        }
    }
}

/// The country a day crosses, in the order a journey comes to them (a
/// block of storeys may stand in any).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Region {
    Home,
    City,
    Country,
    Industry,
    Landing,
    Block,
}

/// One day of a journey: a scenario as the journey drew it.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    /// From 1.
    pub number: u8,
    pub scenario: &'static Scenario,
    /// Its sites' themes, in the order they are come to, and how they
    /// stand (none: the ground is a building's storeys).
    pub sites: Vec<&'static str>,
    pub shape: Shape,
    /// The way it is come to, and whether its ground lies mirrored.
    pub frame: Frame,
    /// Storeys gone through and back (1: open ground).
    pub floors: u8,
    pub goal: Goal,
    /// Who is to be eliminated, what recovered, where is to be reached
    /// (empty for a map to clear), and the thing to be recovered.
    pub quarry: &'static str,
    pub item: Option<Thing>,
    /// A line said before it.
    pub brief: String,
    /// The most hostiles on one of its maps, and how far above each
    /// theme's own tier their kits are drawn.
    pub hostiles: u8,
    pub gear: f32,
    pub seed: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Journey {
    pub seed: u32,
    /// What it ends at, known from the first day.
    pub way: Way,
    /// The way it heads, whatever its roads do.
    pub bearing: Heading,
    pub days: Vec<Day>,
}

/// The day's light and cloud supply both the picture's grade and the
/// weather the combatants see through. `daylight` 0 night to
/// 1 noon, `cloud` 0 clear to 1 overcast, `warmth` and `green` -1 to 1 as
/// the calendar's weather has them; `indoors`: no rain or snow is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    pub name: &'static str,
    pub daylight: f32,
    pub cloud: f32,
    pub warmth: f32,
    pub green: f32,
    pub indoors: bool,
}

impl Day {
    /// The building it goes through, if that is its ground.
    pub fn building(&self) -> Option<&'static Building> {
        match self.scenario.ground {
            Ground::Storeys(building) => Some(building),
            Ground::Sites(..) => None,
        }
    }

    /// The way its ground is left: where the next day is come to from.
    pub fn leaves(&self) -> Heading {
        match (self.shape.leaves(), self.frame.mirrored) {
            (Side::North, false) => self.frame.heading.left(),
            (Side::North, true) => self.frame.heading.right(),
            _ => self.frame.heading,
        }
    }

    /// The sky over this day (on storey `floor` of it): by its country, one
    /// of two by the day's own seed; a building by its storey, in its own
    /// low light on the way and a cold white one on the last.
    pub fn sky(&self, floor: u8) -> Sky {
        let sky = |name, daylight, cloud, warmth, green| Sky {
            name,
            daylight,
            cloud,
            warmth,
            green,
            indoors: false,
        };
        if let Some(b) = self.building() {
            let lit = match (floor + 1 == self.floors, b.down) {
                (true, _) => sky(b.light.1, 0.95, 1.0, -0.6, 0.0),
                (false, false) => sky(b.light.0, 0.5, 0.0, 0.8, 0.0),
                (false, true) => sky(b.light.0, 0.42, 0.9, 0.1, 0.1),
            };
            return Sky { indoors: true, ..lit };
        }
        let other = self.seed & 1 == 1;
        match (self.scenario.region, other) {
            (Region::Home, false) => sky("first light", 0.3, 0.1, 0.3, 0.4),
            (Region::Home, true) => sky("a grey dawn", 0.36, 0.8, -0.2, 0.1),
            (Region::City | Region::Block, false) => sky("a grey noon", 0.9, 0.95, -0.1, -0.3),
            (Region::City | Region::Block, true) => sky("late afternoon", 0.68, 0.15, 0.5, -0.2),
            (Region::Country, false) => sky("a clear morning", 0.9, 0.05, 0.4, 0.8),
            (Region::Country, true) => sky("autumn haze", 0.8, 0.5, 0.0, -0.9),
            (Region::Industry, false) => sky("overcast and cold", 0.75, 1.0, -0.7, -0.5),
            (Region::Industry, true) => sky("a low sun", 0.42, 0.1, 0.2, -0.4),
            (Region::Landing, false) => sky("dusk", 0.36, 0.05, 0.4, -0.3),
            (Region::Landing, true) => sky("the last of the light", 0.32, 0.6, -0.2, -0.2),
        }
    }

    /// What the day asks, as an order.
    pub fn order(&self) -> String {
        match self.goal {
            Goal::Clear => "Clear the map".to_owned(),
            Goal::Eliminate => format!("Eliminate {}", self.quarry),
            Goal::Recover => format!("Recover {}", self.quarry),
            Goal::Reach => format!("Reach {}", self.quarry),
        }
    }
}

/// How many hold one map of day `number`, at most, and how far above their
/// own tier they are armed: day one is a packed military base (16 soldiers),
/// every following day brings fewer enemies into tighter tactical fights,
/// and day ten is always a pure 1v1 showdown.
fn strength(number: u8, _goal: Goal, storeys: bool) -> (u8, f32) {
    let most = match number {
        1 => 16,
        2 => 12,
        // A storey is a small map and there are 2-3 storeys per block.
        3 if storeys => 4,
        3 => 10,
        4 if storeys => 4,
        4 => 8,
        5 if storeys => 3,
        5 => 7,
        6 => 6,
        7 => 5,
        8 if storeys => 2,
        8 => 4,
        9 => 3,
        _ => 1,
    };
    let gear = match number {
        1 => 0.0,
        2 => 0.05,
        3 => 0.10,
        4..=9 => 0.15 + 0.06 * f32::from(number - 4),
        _ => 0.60,
    };
    (most, gear)
}

/// The days the road is under way: their jobs vary, and the pass is among
/// them.
const UNDER_WAY: std::ops::RangeInclusive<u8> = 4..=9;

/// The journey of `seed`. Where it ends and the way it heads are drawn
/// first; its days are then the first road found, trying each pool in an
/// order the seed draws and turning back from a day nothing can follow. The
/// search is whole: it finds a road if the pools hold one, whatever the
/// dice. The same seed is the same journey.
pub fn journey(seed: u32) -> Journey {
    let mut dice = Rng::new(seed::mix(u64::from(seed), 0x7e4d_a750));
    let way = dice.pick(&Way::ALL).copied().unwrap_or(Way::River);
    let bearing = dice.pick(&Heading::ALL).copied().unwrap_or_default();
    let mut journey = Journey { seed, way, bearing, days: Vec::new() };
    road(&mut journey, &mut dice);
    journey
}

/// Fills in the days still to come; false, with those there were, if none
/// can be. Days are only ever taken from scenarios on the road to the
/// journey's end.
fn road(journey: &mut Journey, dice: &mut Rng) -> bool {
    let Some(pool) = POOLS.get(journey.days.len()) else {
        // Somewhere there is a map to clear and a person to eliminate.
        return [Goal::Clear, Goal::Eliminate].iter().all(|g| journey.days.iter().any(|d| d.goal == *g));
    };
    let way = journey.way;
    let mut scenarios: Vec<&'static Scenario> = pool
        .iter()
        .filter(|s| s.toward.is_empty() || s.toward.contains(&way))
        .collect();
    dice.shuffle(&mut scenarios);
    for scenario in scenarios {
        let mut asks = scenario.asks.to_vec();
        dice.shuffle(&mut asks);
        for ask in asks {
            let day = draw(journey, scenario, ask, dice);
            if !follows(&journey.days, &day) {
                continue;
            }
            journey.days.push(day);
            if road(journey, dice) {
                return true;
            }
            journey.days.pop();
        }
    }
    false
}

/// Whether `day` may come after `days`: never a second pass (the last
/// picket takes one), a third building of storeys, the same ground two days
/// running or, while the road is under way, the same job.
fn follows(days: &[Day], day: &Day) -> bool {
    let passes = days.iter().filter(|d| d.item == Some(Thing::Pass)).count();
    let buildings = days.iter().filter(|d| d.floors > 1).count();
    let again = days.last().is_some_and(|last| {
        let job = UNDER_WAY.contains(&last.number) && UNDER_WAY.contains(&day.number);
        (job && last.goal == day.goal) || (!day.sites.is_empty() && last.sites == day.sites)
    });
    !again && (passes == 0 || day.item != Some(Thing::Pass)) && (buildings < 2 || day.floors == 1)
}

/// The next day of `journey`, `scenario` asking `ask`: its sites and their
/// shape, come to from where the last day was left. A ground that turns is
/// left to one side, and the next is come to that way: a journey may go
/// across its bearing but never back along it.
fn draw(journey: &Journey, scenario: &'static Scenario, ask: Ask, dice: &mut Rng) -> Day {
    let number = journey.days.len() as u8 + 1;
    let bearing = journey.bearing;
    let heading = journey.days.last().map_or(bearing, Day::leaves);
    let (mut sites, mut shape, mut floors) = (Vec::new(), Shape::Row, 1);
    match scenario.ground {
        Ground::Sites(slots, shapes) => {
            sites.extend(slots.iter().filter_map(|kinds| dice.pick(kinds).copied()));
            shape = dice.pick(shapes).copied().unwrap_or_default();
        }
        Ground::Storeys(b) => {
            floors = b.storeys.0 + dice.below(usize::from(b.storeys.1 - b.storeys.0) + 1) as u8;
        }
    }
    // Across its bearing already, a journey turns back to it or not at all.
    let mirrored = if shape == Shape::Elbow && heading != bearing {
        heading.right() == bearing
    } else {
        dice.chance(0.5)
    };
    let (goal, quarry, item, brief) = match ask {
        Ask::Clear(brief) => (Goal::Clear, "", None, brief),
        Ask::Eliminate(who, brief) => (Goal::Eliminate, who, None, brief),
        Ask::Recover(thing, brief) => (Goal::Recover, thing.name(), Some(thing), brief),
        Ask::Reach(place, brief) => (Goal::Reach, place, None, brief),
    };
    let (hostiles, gear) = strength(number, goal, floors > 1);
    Day {
        number,
        scenario,
        sites,
        shape,
        frame: Frame { heading, mirrored },
        floors,
        goal,
        quarry,
        item,
        brief: brief.replace("{out}", journey.way.name()),
        hostiles,
        gear,
        seed: seed::mix(u64::from(journey.seed), u64::from(number)) as u32,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;

    /// The table keeps its own promises: ten pools with room to choose in,
    /// nothing in two places, every way out with an ending and enough
    /// roads to it, and words that fit what they are said of.
    #[test]
    fn the_pools_are_distinct_sizeable_and_say_what_is_so() {
        assert_eq!(POOLS.len(), DAYS);
        let (mut titles, mut places, mut briefs) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (n, pool) in POOLS.iter().enumerate() {
            assert!(pool.len() >= 7, "day {}: {} scenarios", n + 1, pool.len());
            for way in Way::ALL {
                let open = pool.iter().filter(|s| s.toward.is_empty() || s.toward.contains(&way)).count();
                let least = if n + 1 == DAYS { 2 } else { 4 };
                assert!(open >= least, "day {}: {open} on the way to {}", n + 1, way.name());
            }
            for s in pool.iter() {
                assert!(titles.insert(s.title), "{}: a title twice", s.title);
                assert!(places.insert(s.place) && !s.said.is_empty(), "{}: a place twice", s.place);
                assert!(!s.asks.is_empty(), "{}: asks nothing", s.place);
                assert!(s.title.len() <= 12 && s.place.len() <= 34, "{}: too long for the last card", s.place);
                assert!(s.said.chars().next().is_some_and(char::is_lowercase) || !s.said.starts_with("The "));
                assert_eq!(s.region == Region::Block, matches!(s.ground, Ground::Storeys(_)), "{}", s.place);
                match s.ground {
                    Ground::Sites(sites, shapes) => {
                        assert!((2..=3).contains(&sites.len()) && !shapes.is_empty(), "{}", s.place);
                        assert!(sites.iter().all(|kinds| !kinds.is_empty()));
                    }
                    Ground::Storeys(b) => {
                        assert!(b.storeys.0 >= 2 && b.storeys.0 <= b.storeys.1 && b.storeys.1 <= 3);
                        // A storey below has nobody to eliminate and cannot
                        // be cleared alone: buildings are gone into to fetch.
                        assert!(s.asks.iter().all(|a| matches!(a, Ask::Recover(..))), "{}", s.place);
                    }
                }
                for ask in s.asks {
                    let (about, brief) = match *ask {
                        Ask::Clear(brief) => ("the map", brief),
                        Ask::Eliminate(who, brief) | Ask::Reach(who, brief) => (who, brief),
                        Ask::Recover(thing, brief) => (thing.name(), brief),
                    };
                    assert!(briefs.insert(brief), "said twice: {brief}");
                    assert!(brief.ends_with('.') && brief.len() <= 110, "{}: {brief}", brief.len());
                    assert!(about.chars().next().is_some_and(char::is_lowercase) || about.contains(' '), "{about}");
                    // Grounds are turned and days are drawn: no brief may
                    // name a way, a day, or another journey's way out.
                    let words: Vec<String> = brief
                        .split(|c: char| !c.is_alphanumeric())
                        .map(str::to_lowercase)
                        .collect();
                    for wrong in ["east", "west", "north", "south", "left", "right", "yesterday", "tomorrow"] {
                        let stays = wrong == "left" && !brief.contains("the left");
                        assert!(stays || !words.iter().any(|w| w == wrong), "{wrong:?} in {brief:?}");
                    }
                    for way in Way::ALL {
                        let noun = way.name().trim_start_matches("the ");
                        let own = s.toward == [way];
                        assert!(own || !words.iter().any(|w| w == noun) || (n == 2 && noun == "convoy"),
                            "{noun:?} in {brief:?}");
                    }
                    if n + 1 == DAYS {
                        let [way] = s.toward else { panic!("{}: which way out?", s.place) };
                        assert!(matches!(ask, Ask::Reach(to, _) if *to == way.name()), "{}", s.place);
                    }
                    // The thing every road needs is fetched on day three, and
                    // the pass where there is still a picket to show it to.
                    if let Ask::Recover(thing, _) = ask {
                        assert_eq!(*thing == Thing::Pass, (4..=9).contains(&(n + 1)), "{}", s.place);
                    }
                }
            }
        }
    }

    /// Every journey is a whole one: the same for the same seed, each day
    /// from its own pool, its laws kept, its country in order.
    #[test]
    fn a_journey_is_one_whole_road_through_the_pools() {
        for seed in 0..3000 {
            let j = journey(seed);
            assert_eq!(j.days.len(), DAYS, "seed {seed}: no road");
            if seed < 200 {
                assert_eq!(j, journey(seed), "seed {seed}: the same seed, the same journey");
            }
            for want in [Goal::Clear, Goal::Eliminate, Goal::Recover, Goal::Reach] {
                assert!(j.days.iter().any(|d| d.goal == want), "seed {seed}: no day asks to {}", want.name());
            }
            assert!(j.days.iter().filter(|d| d.item == Some(Thing::Pass)).count() <= 1, "seed {seed}: two passes");
            assert!(j.days.iter().filter(|d| d.floors > 1).count() <= 2, "seed {seed}");
            for w in j.days.windows(2) {
                let varied = UNDER_WAY.contains(&w[0].number) && UNDER_WAY.contains(&w[1].number);
                assert!(!varied || w[0].goal != w[1].goal, "seed {seed} day {}: the same job again", w[1].number);
                assert!(w[0].sites.is_empty() || w[0].sites != w[1].sites, "seed {seed}: the same ground again");
            }
            let mut seeds = BTreeSet::new();
            let mut country = Region::Home;
            let mut worst = f32::NEG_INFINITY;
            for (n, day) in j.days.iter().enumerate() {
                let tag = format!("seed {seed} day {}", n + 1);
                assert_eq!(usize::from(day.number), n + 1);
                assert!(POOLS[n].contains(day.scenario), "{tag}: another day's scenario");
                assert!(seeds.insert(day.seed));
                assert_eq!(day.goal == Goal::Recover, day.item.is_some(), "{tag}");
                assert_eq!(day.goal == Goal::Clear, day.quarry.is_empty(), "{tag}");
                assert!(!day.brief.is_empty() && !day.brief.contains(['{', '}']), "{tag}: {}", day.brief);
                assert_eq!(day.floors > 1, day.sites.is_empty(), "{tag}");
                let here = day.scenario.region;
                if here != Region::Block {
                    assert!(here >= country, "{tag}: back to {here:?} from {country:?}");
                    country = here;
                }
                assert!(day.gear >= worst, "{tag}: an easier day than the last");
                worst = day.gear;
            }
            assert_eq!(j.days[0].scenario.region, Region::Home);
            assert!(j.days[0].sites.iter().all(|&s| s == "base"), "seed {seed}: day 1 must always be a military base");
            assert_eq!(j.days[0].hostiles, 16, "seed {seed}: day 1 military base must be packed with soldiers");
            assert_eq!(j.days[2].goal, Goal::Recover);
            let mut prev_open = u8::MAX;
            for d in &j.days {
                if d.floors == 1 {
                    assert!(d.hostiles < prev_open, "seed {seed} day {}: enemy count must decrease ({} vs {prev_open})", d.number, d.hostiles);
                    prev_open = d.hostiles;
                }
            }
            let last = &j.days[DAYS - 1];
            assert_eq!(last.hostiles, 1, "seed {seed}: day 10 must always be 1v1");
            assert_eq!((last.goal, last.quarry), (Goal::Reach, j.way.name()), "seed {seed}");
            assert_eq!(last.scenario.toward, [j.way]);
        }
    }

    /// No seed can be left without a road, proved and not sampled: from
    /// every scenario of every day, whatever it asks and however many
    /// passes, buildings and jobs lie behind it, some road goes on to every
    /// way out it is on.
    #[test]
    fn there_is_a_road_on_from_everywhere() {
        for way in Way::ALL {
            for (n, pool) in POOLS.iter().enumerate() {
                for s in pool.iter().filter(|s| s.toward.is_empty() || s.toward.contains(&way)) {
                    for &ask in s.asks {
                        // A road that comes to exactly this: every other
                        // scenario of the day is passed over.
                        let found = (0..400u64).any(|roll| {
                            let mut dice = Rng::new(roll);
                            let mut j = Journey { seed: 0, way, bearing: Heading::East, days: Vec::new() };
                            assert!(road(&mut j, &mut dice), "no road to {}", way.name());
                            j.days.truncate(n);
                            let day = draw(&j, s, ask, &mut dice);
                            if !follows(&j.days, &day) {
                                return false;
                            }
                            j.days.push(day);
                            road(&mut j, &mut dice)
                        });
                        assert!(found, "{}: {ask:?} is on no road to {}", s.place, way.name());
                    }
                }
            }
        }
    }

    /// A day is come to from where the one before was left, and no road
    /// ever leads back against the journey's bearing.
    #[test]
    fn each_day_begins_where_the_last_one_led() {
        let mut turns = BTreeSet::new();
        for seed in 0..400 {
            let j = journey(seed);
            for w in j.days.windows(2) {
                assert_eq!(w[0].leaves(), w[1].frame.heading, "seed {seed} day {}", w[1].number);
            }
            for day in &j.days {
                assert_ne!(day.frame.heading, j.bearing.back(), "seed {seed}: doubled back");
                assert_ne!(day.leaves(), j.bearing.back(), "seed {seed}: doubled back");
                assert_eq!(day.leaves() != day.frame.heading, day.shape == Shape::Elbow);
                turns.insert((day.frame.heading, day.leaves()));
            }
        }
        // Straight on, left and right, every way round.
        assert_eq!(turns.len(), 12);
    }

    /// Nothing in the table is dead and no day leans on one entry: every
    /// scenario, everything it may ask, every kind of every site and every
    /// shape is drawn, each way out about as often as the others.
    #[test]
    fn everything_in_the_pools_is_met_on_some_journey() {
        const SEEDS: u32 = 6000;
        let mut met: BTreeMap<(&str, String), usize> = BTreeMap::new();
        let mut ways: BTreeMap<Way, u32> = BTreeMap::new();
        let mut roads = BTreeSet::new();
        for seed in 0..SEEDS {
            let j = journey(seed);
            *ways.entry(j.way).or_default() += 1;
            roads.insert(j.days.iter().map(|d| d.scenario.title).collect::<Vec<_>>());
            for d in &j.days {
                let place = d.scenario.place;
                let mut note = |what: String| *met.entry((place, what)).or_default() += 1;
                note(String::new());
                note(format!("{:?} {}", d.goal, d.quarry));
                note(format!("{:?}", d.shape));
                note(format!("{} storeys", d.floors));
                for (i, site) in d.sites.iter().enumerate() {
                    note(format!("{i} {site}"));
                }
            }
        }
        for pool in POOLS {
            for s in pool {
                let seen = |what: String| met.get(&(s.place, what)).copied().unwrap_or(0);
                assert!(seen(String::new()) >= 100, "{}: {} journeys", s.place, seen(String::new()));
                for ask in s.asks {
                    let key = match ask {
                        Ask::Clear(_) => "Clear ".to_owned(),
                        Ask::Eliminate(who, _) => format!("Eliminate {who}"),
                        Ask::Recover(thing, _) => format!("Recover {}", thing.name()),
                        Ask::Reach(to, _) => format!("Reach {to}"),
                    };
                    assert!(seen(key.clone()) >= 10, "{}: {key} is never asked", s.place);
                }
                match s.ground {
                    Ground::Sites(sites, shapes) => {
                        for shape in shapes {
                            assert!(seen(format!("{shape:?}")) >= 10, "{}: never {shape:?}", s.place);
                        }
                        for (i, kinds) in sites.iter().enumerate() {
                            for kind in kinds.iter() {
                                assert!(seen(format!("{i} {kind}")) >= 10, "{}: never {kind}", s.place);
                            }
                        }
                    }
                    Ground::Storeys(b) => {
                        for n in b.storeys.0..=b.storeys.1 {
                            assert!(seen(format!("{n} storeys")) >= 10, "{}: never {n} storeys", s.place);
                        }
                    }
                }
            }
        }
        for way in Way::ALL {
            assert!(ways.get(&way).is_some_and(|n| *n > SEEDS / 8), "{}: {ways:?}", way.name());
        }
        assert!(roads.len() as u32 > SEEDS * 99 / 100, "{} roads in {SEEDS} seeds", roads.len());
    }

    /// Every day has an hour and a sky within the calendar's ranges; a
    /// building is indoors and its last storey is lit unlike the others;
    /// open ground is never indoors; a journey is not one sky ten times.
    #[test]
    fn every_day_has_its_sky() {
        for seed in 0..200 {
            let j = journey(seed);
            let mut names = BTreeSet::new();
            for day in &j.days {
                for floor in 0..day.floors {
                    let s = day.sky(floor);
                    assert!((0.0..=1.0).contains(&s.daylight) && (0.0..=1.0).contains(&s.cloud));
                    assert!((-1.0..=1.0).contains(&s.warmth) && (-1.0..=1.0).contains(&s.green));
                    assert!(s.daylight >= 0.25, "day {}: too dark to read", day.number);
                    assert_eq!(s.indoors, day.floors > 1, "day {}", day.number);
                    assert!(!s.name.is_empty());
                    names.insert(s.name);
                }
                if day.floors > 1 {
                    let (first, last) = (day.sky(0), day.sky(day.floors - 1));
                    assert!(last.daylight > first.daylight + 0.3 && last.warmth < first.warmth - 0.5);
                }
            }
            assert!(names.len() >= 5, "seed {seed}: {names:?}");
        }
    }
}
