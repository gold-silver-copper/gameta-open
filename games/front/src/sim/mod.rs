//! The simulation: pure, seeded, one day a tick, with no window and no gpu.
//!
//! Every cell has one holder, and the holder's army lies on it as a density.
//! The staff moves the army on its own towards what it sees threatened;
//! strokes on the map ([`Order`]) are what a player, or a bot, adds to that.

pub mod cities;
pub mod field;
mod fight;
mod home;
pub mod intel;
pub mod land;
pub mod orders;
pub mod peace;
pub mod rules;
mod staff;
mod supply;
#[cfg(test)]
mod tests;

pub use field::Field;
pub use land::{Ground, Land, NONE};
pub use orders::{Order, Stroke};
pub use rules::Rules;

use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const WEST: u8 = 0;
pub const HANSA: u8 = 1;
pub const DANUBE: u8 = 2;
pub const EAST: u8 = 3;
pub const ISLES: u8 = 4;
pub const IBERIA: u8 = 5;
pub const NORDEN: u8 = 6;
pub const ANATOLIA: u8 = 7;
/// Great powers come first, then the neutrals.
pub const GREAT: usize = 4;
pub const POWERS: usize = 8;
pub const NAMES: [&str; POWERS] = [
    "Atlantic Republic",
    "Hanseatic Compact",
    "Danubian Crown",
    "Dnieper Directorate",
    "The Isles",
    "Iberia",
    "Norden",
    "Anatolia",
];
pub const SHORT: [&str; POWERS] = ["Atlantic", "Hansa", "Danube", "Dnieper", "Isles", "Iberia", "Norden", "Anatolia"];

/// What the factories make: the five national dials.
pub const DIALS: usize = 5;
pub const SHELLS: usize = 0;
pub const TANKS: usize = 1;
pub const RAIL: usize = 2;
pub const AIR: usize = 3;
pub const BREAD: usize = 4;

#[derive(Clone, Debug)]
pub struct Power {
    /// Shares of the factories asked for; they sum to 1.
    pub dials: [f32; DIALS],
    /// What the factories have come round to making, a season behind.
    pub works: [f32; DIALS],
    pub shells: f32,
    pub fuel: f32,
    /// 0 is fresh, 100 is a country that will not fight on.
    pub tired: f32,
    /// Staff-hours to spend on forecasts and plans.
    pub hours: f32,
    pub fallen: bool,
    /// Divisions lost since the start, and at the start under arms.
    pub lost: f32,
    /// How much of that the country has already grieved for.
    pub mourned: f32,
    pub army: f32,
    /// City points won lately: what frightens the others most.
    pub lately: f32,
    /// City points at the start.
    pub born: f32,
}

/// An offensive: a swept arrow and what has become of it.
#[derive(Clone, Debug)]
pub struct Op {
    pub id: u32,
    pub power: u8,
    pub path: Vec<u16>,
    /// Cells across.
    pub width: u8,
    /// Where along `path` the enemy's land began.
    pub cross: usize,
    /// Every cell of its lane and how far along `path` it lies, by cell.
    pub lane: Vec<(u16, u16)>,
    /// Where its troops come from.
    pub tail: Vec<u16>,
    pub drawn: u32,
    pub start: u32,
    pub need: f32,
    pub phase: Phase,
    /// The furthest reached along `path`.
    pub tip: u16,
    /// Divisions it has cost and destroyed.
    pub cost: f32,
    pub toll: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Gathering,
    Rolling,
    /// Over: arrived, or spent.
    Done { arrived: bool, on: u32 },
}

/// Ground to hold at any price, or to leave.
#[derive(Clone, Debug)]
pub struct Mark {
    pub power: u8,
    pub hold: bool,
    pub cells: Vec<u16>,
}

#[derive(Clone, Debug)]
pub struct Train {
    pub power: u8,
    pub mass: f32,
    pub armour: f32,
    pub ready: f32,
    pub from: u16,
    pub to: u16,
    pub left: u32,
    pub due: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub from: u8,
    pub to: u8,
    pub deal: peace::Deal,
    pub until: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    War,
    Peace,
    Refused,
    City,
    Pocket,
    Launch,
    Spent,
    Fallen,
    Season,
    End,
}

#[derive(Clone, Debug)]
pub struct News {
    pub day: u32,
    pub kind: Kind,
    /// Who it is about, and against whom.
    pub who: u8,
    pub whom: u8,
    pub at: u16,
    pub text: String,
    /// How much it mattered: city points, or divisions.
    pub size: f32,
}

#[derive(Clone)]
pub struct Sim {
    pub land: Arc<Land>,
    pub rules: Arc<Rules>,
    pub seed: u64,
    /// Battle's chance has its own stream, so that a fork can roll it again.
    pub luck: u64,
    pub day: u32,
    pub owner: Field<u8>,
    /// Whose the cell is by treaty.
    pub title: Field<u8>,
    pub mass: Field<f32>,
    pub armour: Field<f32>,
    pub ready: Field<f32>,
    /// Bread and shells carried by the troops there, 0 to 1.
    pub stock: Field<f32>,
    pub dig: Field<f32>,
    /// How firmly the owner has the cell; at 0 it changes hands.
    pub hold: Field<f32>,
    /// How well its railway runs.
    pub track: Field<f32>,
    /// Share of what it needs that comes, by which way, and how much passes.
    pub supply: Field<f32>,
    pub parent: Field<u16>,
    pub load: Field<f32>,
    pub haul: Field<f32>,
    /// Cells of one owner that touch share a number; pockets have their own.
    pub body: Field<u16>,
    /// True for a body with no way home.
    pub cut: Field<bool>,
    /// Steps to the nearest enemy at war, at most `FAR`.
    pub front: Field<u8>,
    /// How hard it is fought over, 0 to 1, fading in days.
    pub fire: Field<f32>,
    /// Divisions the staff wants there.
    pub want: Field<f32>,
    pub powers: Vec<Power>,
    pub war: [[bool; POWERS]; POWERS],
    /// When each war began, or each truce ends.
    pub since: [[u32; POWERS]; POWERS],
    pub truce: [[u32; POWERS]; POWERS],
    /// Cells lately won by one from another, fading.
    pub tide: [[f32; POWERS]; POWERS],
    pub ops: Vec<Op>,
    pub marks: Vec<Mark>,
    pub trains: Vec<Train>,
    pub offers: Vec<Offer>,
    pub news: Vec<News>,
    pub sight: intel::Sight,
    pub quiet: u32,
    pub over: Option<End>,
    pub next_op: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub day: u32,
    /// Great powers from first to last, with their standing.
    pub order: Vec<(u8, f32)>,
}

/// Further from the enemy than this is the rear.
pub const FAR: u8 = 9;

pub fn get<T: Copy + Default>(row: &[T], i: impl Into<usize>) -> T {
    row.get(i.into()).copied().unwrap_or_default()
}

/// The same for what has no default.
pub fn get2<T: Copy>(row: &[T], i: usize, or: T) -> T {
    row.get(i).copied().unwrap_or(or)
}

impl Sim {
    pub fn new(land: Arc<Land>, rules: Arc<Rules>, seed: u64) -> Sim {
        let n = land.len();
        let mut owner = Field::new(n, 0u8);
        for i in 0..n {
            let region = usize::from(land.cell(i).region);
            owner.set(i, land.cities.get(region).map_or(0, |c| c.owner));
        }
        let mut powers = Vec::new();
        for p in 0..POWERS {
            let born: f32 = land.cities.iter().filter(|c| usize::from(c.owner) == p).map(|c| c.points).sum();
            let army = if p < GREAT { rules.army * get(&cities::MIGHT, p) } else { rules.army * born * 0.026 };
            let dials = [0.3, 0.2, 0.15, 0.15, 0.2];
            powers.push(Power {
                dials,
                works: dials.map(|d| d * born),
                shells: born * 5.0,
                fuel: born * 2.0,
                tired: 0.0,
                hours: 10.0,
                fallen: false,
                lost: 0.0,
                mourned: 0.0,
                army,
                lately: 0.0,
                born,
            });
        }
        let mut sim = Sim {
            title: owner.clone(),
            owner,
            mass: Field::new(n, 0.0),
            armour: Field::new(n, 0.0),
            ready: Field::new(n, 0.9),
            stock: Field::new(n, 1.0),
            dig: Field::new(n, 0.5),
            hold: Field::new(n, 1.0),
            track: Field::new(n, 1.0),
            supply: Field::new(n, 1.0),
            parent: Field::new(n, NONE),
            load: Field::new(n, 0.0),
            haul: Field::new(n, 0.0),
            body: Field::new(n, 0),
            cut: Field::new(n, false),
            front: Field::new(n, FAR),
            fire: Field::new(n, 0.0),
            want: Field::new(n, 0.0),
            powers,
            war: [[false; POWERS]; POWERS],
            since: [[0; POWERS]; POWERS],
            truce: [[0; POWERS]; POWERS],
            tide: [[0.0; POWERS]; POWERS],
            ops: Vec::new(),
            marks: Vec::new(),
            trains: Vec::new(),
            offers: Vec::new(),
            news: Vec::new(),
            sight: intel::Sight::default(),
            quiet: 0,
            over: None,
            next_op: 1,
            land,
            rules,
            seed,
            luck: seed,
            day: 0,
        };
        sim.outbreak();
        sim.supply_lines();
        // The armies stand where the staff wants them on the first day.
        for _ in 0..3 {
            sim.wants();
            for i in 0..n {
                sim.mass.set(i, sim.want.at(i));
            }
            sim.look();
        }
        for p in 0..GREAT {
            let total: f32 = (0..n).filter(|i| usize::from(sim.owner.at(*i)) == p).map(|i| sim.mass.at(i)).sum();
            let share = sim.rules.armour / total.max(1.0);
            for i in 0..n {
                if usize::from(sim.owner.at(i)) == p {
                    sim.armour.set(i, sim.mass.at(i) * share);
                }
            }
        }
        sim
    }

    /// Two wars are on when the campaign opens; which two is chance.
    fn outbreak(&mut self) {
        let pairs = [[(WEST, HANSA), (DANUBE, EAST)], [(WEST, DANUBE), (HANSA, EAST)]];
        let mut rng = seed::Rng::stream(self.seed, 0x0f, 0);
        let set = pairs.get(rng.below(2)).copied().unwrap_or_default();
        for (a, b) in set {
            self.set_war(a, b, true);
        }
    }

    pub(crate) fn set_war(&mut self, a: u8, b: u8, on: bool) {
        for (p, q) in [(a, b), (b, a)] {
            if let Some(w) = self.war.get_mut(usize::from(p)).and_then(|r| r.get_mut(usize::from(q))) {
                *w = on;
            }
            if let Some(d) = self.since.get_mut(usize::from(p)).and_then(|r| r.get_mut(usize::from(q))) {
                *d = self.day;
            }
        }
    }

    #[inline]
    pub fn at_war(&self, a: u8, b: u8) -> bool {
        self.war.get(usize::from(a)).is_some_and(|r| get(r, b))
    }

    pub fn truce_until(&self, a: u8, b: u8) -> u32 {
        self.truce.get(usize::from(a)).map_or(0, |r| get(r, b))
    }

    pub fn war_since(&self, a: u8, b: u8) -> u32 {
        self.since.get(usize::from(a)).map_or(0, |r| get(r, b))
    }

    pub fn enemies(&self, p: u8) -> impl Iterator<Item = u8> + '_ {
        (0..POWERS as u8).filter(move |q| self.at_war(p, *q))
    }

    pub fn power(&self, p: u8) -> Option<&Power> {
        self.powers.get(usize::from(p))
    }

    pub(crate) fn power_mut(&mut self, p: u8) -> Option<&mut Power> {
        self.powers.get_mut(usize::from(p))
    }

    pub fn fallen(&self, p: u8) -> bool {
        self.power(p).is_none_or(|w| w.fallen)
    }

    pub(crate) fn tell(&mut self, kind: Kind, who: u8, whom: u8, at: usize, size: f32, text: String) {
        self.news.push(News { day: self.day, kind, who, whom, at: at as u16, text, size });
    }

    /// The city nearest by country to a cell.
    pub fn place(&self, i: usize) -> &'static str {
        self.land.cities.get(usize::from(self.land.cell(i).region)).map_or("the sea", |c| c.name)
    }

    /// All of a power's divisions, tanks and trains too.
    pub fn army(&self, p: u8) -> f32 {
        let stood: f32 = (0..self.land.len()).filter(|i| self.owner.at(*i) == p).map(|i| self.mass.at(i)).sum();
        stood + self.trains.iter().filter(|t| t.power == p).map(|t| t.mass).sum::<f32>()
    }

    pub fn tanks(&self, p: u8) -> f32 {
        let stood: f32 = (0..self.land.len()).filter(|i| self.owner.at(*i) == p).map(|i| self.armour.at(i)).sum();
        stood + self.trains.iter().filter(|t| t.power == p).map(|t| t.armour).sum::<f32>()
    }

    /// City points under a power's boots, whoever's they are by treaty.
    pub fn held(&self, p: u8) -> f32 {
        self.land.cities.iter().filter(|c| self.owner.at(usize::from(c.cell)) == p).map(|c| c.points).sum()
    }

    /// What the end is judged by: land that is yours by treaty counts whole,
    /// land merely occupied half, land of yours under another a quarter; a
    /// worn-out country loses up to a fifth. 100 is where all began.
    pub fn standing(&self, p: u8) -> f32 {
        let Some(power) = self.power(p) else { return 0.0 };
        let mut sum = 0.0;
        for c in &self.land.cities {
            let i = usize::from(c.cell);
            sum += c.points
                * match (self.owner.at(i) == p, self.title.at(i) == p) {
                    (true, true) => 1.0,
                    (true, false) => 0.5,
                    (false, true) => 0.25,
                    (false, false) => 0.0,
                };
        }
        let ruin = if power.fallen { 0.3 } else { 1.0 };
        100.0 * ruin * sum / power.born.max(1.0) - 0.2 * power.tired
    }

    /// How much the others fear a power: 1 is an equal among equals.
    pub fn fear(&self, p: u8) -> f32 {
        let Some(power) = self.power(p) else { return 0.0 };
        if power.fallen {
            return 0.0;
        }
        self.held(p) / 29.0 + 0.02 * power.lately
    }

    pub fn tick(&mut self) {
        if self.over.is_some() {
            return;
        }
        self.day += 1;
        self.arrivals();
        if self.day.is_multiple_of(3) {
            self.supply_lines();
            self.staff();
        }
        if self.day.is_multiple_of(5) {
            self.look();
        }
        self.launches();
        self.flow();
        self.fight();
        self.homefront();
        if self.day.is_multiple_of(5) {
            self.courts();
        }
        self.closing();
    }

    fn closing(&mut self) {
        let wars = (0..GREAT as u8).any(|p| self.enemies(p).next().is_some());
        self.quiet = if wars { 0 } else { self.quiet + 1 };
        let standing = (0..GREAT as u8).filter(|p| !self.fallen(*p)).count();
        if self.day >= self.rules.days as u32 || (self.quiet >= 90 && self.day >= 360) || standing <= 1 {
            let mut order: Vec<(u8, f32)> = (0..GREAT as u8).map(|p| (p, self.standing(p))).collect();
            order.sort_by(|a, b| b.1.total_cmp(&a.1));
            self.over = Some(End { day: self.day, order });
            self.tell(Kind::End, 0, 0, 0, 0.0, "The guns are silent. The conference sits.".into());
        }
    }

    /// 0 to 1 how much winter, and how much mud, there is anywhere today.
    pub fn season(&self) -> (f32, f32) {
        season(self.day)
    }

    /// How well one can move and attack at a cell today, 0.2 to 1.
    pub fn going(&self, i: usize) -> f32 {
        let (cold, mud) = self.season();
        let c = self.land.cell(i);
        (1.0 - 0.6 * cold * c.cold - 0.65 * mud * c.wet).max(0.2)
    }
}

/// The campaign opens on the first of April 1936.
pub fn season(day: u32) -> (f32, f32) {
    const COLD: [f32; 13] = [0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.5, 0.9, 1.0, 0.9, 0.5, 0.1];
    const MUD: [f32; 13] = [0.7, 0.2, 0.0, 0.0, 0.0, 0.1, 0.8, 0.7, 0.1, 0.0, 0.1, 0.8, 0.7];
    let month = (day % 365) as f32 / 30.42;
    let k = month as usize;
    let t = month - k as f32;
    let mix = |row: &[f32]| get(row, k) * (1.0 - t) + get(row, k + 1) * t;
    (mix(&COLD), mix(&MUD))
}

/// The date of a day of the campaign.
pub fn date(day: u32) -> String {
    const MONTHS: [(&str, u32); 12] = [
        ("April", 30),
        ("May", 31),
        ("June", 30),
        ("July", 31),
        ("August", 31),
        ("September", 30),
        ("October", 31),
        ("November", 30),
        ("December", 31),
        ("January", 31),
        ("February", 28),
        ("March", 31),
    ];
    let mut left = day % 365;
    let year = 1936 + (day + 90) / 365;
    for (name, days) in MONTHS {
        if left < days {
            return format!("{} {name} {year}", left + 1);
        }
        left -= days;
    }
    format!("31 March {year}")
}
