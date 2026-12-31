//! The simulation: pure, seeded, with no window and no gpu.
//!
//! A [`World`] is a plain value. One year passes with [`World::step`], given every palace's
//! [`Order`]s; the same seed and orders give the same century on every machine (only `+ - * /`
//! and whole-number draws are used). A court never reads the world itself but what
//! [`World::seen_by`] shows it, player and bot alike.

pub mod bots;
mod keys;
pub mod remains;
mod rules;
mod step;
#[cfg(test)]
mod tests;
mod value;

pub use keys::{Good, Goods, Region, Regions, Seat, Seats, Site};
pub use remains::Score;
pub use rules::Rules;
pub use step::{Clash, clash, odds};
pub use value::Ledger;

use seed::Rng;
use serde::{Deserialize, Serialize};

/// The first year of a campaign, BC.
pub const FIRST_YEAR: u16 = 1250;
/// Households a province is asked by: each has its own breaking point.
pub const HOUSEHOLDS: usize = 10;
/// How much one risen household adds to the anger of the next, when all ten stand for 1.
pub const SPARK: f32 = 0.6;
/// Live tablets one court can keep.
pub const DESK: usize = 9;

/// What each kind of draw is for: a draw never shifts another, so two worlds that differ in one
/// order still meet the same weather and the same luck.
#[derive(Clone, Copy)]
pub(crate) enum Salt {
    Start = 1,
    Spells,
    Weather,
    Omen,
    Quake,
    Plague,
    Household,
    Luck,
    Wander,
    Skim,
    Veil,
    Order,
    Soothe,
}

/// One promise, as the clay has it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Pact {
    /// Every year the writer gives the one and takes the other. An amount of 0 is a gift.
    Trade { give: Load, take: Load },
    /// Each sends grain when the other starves and spears when the other is attacked.
    Brothers,
}

/// So much of a good a year.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Load {
    pub good: Good,
    pub amount: u8,
}

/// One value for the writer of a tablet and one for the other party.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pair<T> {
    pub from: T,
    pub to: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Clay {
    /// On its way to the other court, unsealed.
    Offered,
    /// Agreed and still soft: either may change it, and so may whoever handles it.
    Wet,
    /// Through the kiln in this year: exact, trusted, and not to be undone.
    Fired(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum End {
    /// Never sealed.
    Unanswered,
    /// Ran its years.
    Kept,
    /// Wiped smooth by this court while it was wet.
    Wiped(Seat),
    /// Fired, and broken by this court.
    Broken(Seat),
    /// This court is no more.
    Fell(Seat),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tablet {
    pub id: u32,
    pub pact: Pact,
    pub from: Seat,
    pub to: Seat,
    pub written: u16,
    pub clay: Clay,
    /// Who has asked for it to be fired.
    pub asked: Pair<bool>,
    /// The palace on the road that changed the figures and keeps the difference.
    pub skim: Option<Seat>,
    /// Kept back this year.
    pub withheld: Pair<bool>,
    /// Years each side delivered in full, and years in a row it did not.
    pub kept: Pair<u8>,
    pub missed: Pair<u8>,
    pub end: Option<(u16, End)>,
}

impl<T> Pair<T> {
    pub fn side(&self, writer: bool) -> &T {
        if writer { &self.from } else { &self.to }
    }

    pub fn side_mut(&mut self, writer: bool) -> &mut T {
        if writer { &mut self.from } else { &mut self.to }
    }
}

impl Tablet {
    pub fn has(&self, seat: Seat) -> bool {
        self.from == seat || self.to == seat
    }

    pub fn other(&self, seat: Seat) -> Seat {
        if self.from == seat {
            self.to
        } else {
            self.from
        }
    }

    /// What `seat` gives by it every year (none for brothers).
    pub fn gives(&self, seat: Seat) -> Option<Load> {
        match self.pact {
            Pact::Trade { give, take } => Some(if self.from == seat { give } else { take }),
            Pact::Brothers => None,
        }
    }

    pub fn takes(&self, seat: Seat) -> Option<Load> {
        self.gives(self.other(seat))
    }

    pub fn fired(&self) -> bool {
        matches!(self.clay, Clay::Fired(_))
    }

    /// Agreed, wet or fired.
    pub fn sealed(&self) -> bool {
        self.clay != Clay::Offered
    }
}

/// A third of a realm. Its people rise one household after another: a household joins when its
/// own breaking point is passed by the province's grievance and the example of those risen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Province {
    pub grievance: f32,
    /// The breaking points, lowest first.
    pub households: [f32; HOUSEHOLDS],
    /// The year someone last went and asked.
    pub asked: Option<u16>,
    /// Years it still answers to nobody.
    pub lost: u8,
}

impl Province {
    /// How many households rise at this grievance and `more`.
    pub fn risen(&self, more: f32) -> usize {
        let mut risen = 0;
        for point in &self.households {
            if self.grievance + more + SPARK * risen as f32 / HOUSEHOLDS as f32 >= *point {
                risen += 1;
            } else {
                break;
            }
        }
        risen
    }

    /// The grievance at which half of it rises, and with it the rest.
    pub fn tip(&self) -> f32 {
        let half = self.households.iter().take(HOUSEHOLDS / 2).enumerate();
        half.map(|(k, point)| point - SPARK * k as f32 / HOUSEHOLDS as f32)
            .fold(0.0, f32::max)
    }

    /// What a court sees without asking: 1 is content, 0 is open anger.
    pub fn loyalty(&self) -> f32 {
        let mean = self.households.iter().sum::<f32>() / HOUSEHOLDS as f32;
        (mean - self.grievance).clamp(0.0, 1.0)
    }
}

/// What a monument says. The mason writes what he is told to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    /// It stood before the campaign began.
    Ancestors,
    Victory,
    FedTheHungry,
    Brotherhood(Seat),
    Endured,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Monument {
    pub year: u16,
    pub deed: Deed,
    /// True when it had happened.
    pub honest: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fate {
    /// Taken and burned by this many people; the archive baked.
    Burned,
    /// Its provinces or its people left it.
    Abandoned,
}

/// A year's accounts of one palace, for the court's own eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Books {
    pub harvest: f32,
    pub eaten: f32,
    pub sent: Goods<f32>,
    pub got: Goods<f32>,
    /// Share of the people who found no food.
    pub hunger: f32,
    pub died: f32,
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palace {
    /// People here, by the palace whose people they were when the campaign began.
    pub folk: Seats<f32>,
    pub store: Goods<f32>,
    /// Tools and weapons in good order, 0 to 1.
    pub bronze: f32,
    pub provinces: [Province; 3],
    pub walls: u8,
    pub monuments: Vec<Monument>,
    /// Blocks still in the hill. There are no others.
    pub quarry: u8,
    /// Sons and daughters who can still seal a brotherhood.
    pub heirs: u8,
    pub seals: u8,
    /// How far its people have given up doing for themselves what fired tablets bring.
    pub reliance: f32,
    /// How much of what fired tablets promised came last year.
    pub supplied: f32,
    /// Years of plague left.
    pub sick: u8,
    /// Years in which those who came through it do not catch it again.
    pub spared: u8,
    pub fate: Option<(u16, Fate)>,
    pub rationing: bool,
    pub shut: bool,
    pub holds_water: bool,
    /// Whether deeds were done, for honest inscriptions.
    pub won: bool,
    pub fed: bool,
    pub starved: bool,
    pub answers: Vec<(u32, Answer)>,
    /// Where its army is going, and the year it set out: it arrives the year after.
    pub marching: Option<(Seat, u16)>,
    /// The courts whose armies came here.
    pub raided: Vec<Seat>,
    pub books: Books,
}

impl Palace {
    pub fn people(&self) -> f32 {
        self.folk.iter().map(|(_, n)| *n).sum()
    }

    pub fn standing(&self) -> bool {
        self.fate.is_none()
    }
}

/// People on the road. Every one of them came from a palace that could not keep them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub id: u32,
    pub folk: Seats<f32>,
    pub arms: f32,
    /// 0 asks for bread, 1 takes it.
    pub temper: f32,
    pub at: Seat,
    /// Where it arrives this year.
    pub to: Seat,
    pub years: u8,
    /// The fallen court that still leads it.
    pub lead: Option<Seat>,
    /// Its leader wants the ruins it is heading for.
    pub settle: bool,
}

impl Band {
    pub fn people(&self) -> f32 {
        self.folk.iter().map(|(_, n)| *n).sum()
    }

    /// The palace most of them came from.
    pub fn mostly(&self) -> Seat {
        let most = self.folk.iter().max_by(|a, b| a.1.total_cmp(b.1));
        most.map_or(self.at, |(seat, _)| seat)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Answer {
    /// Fields and a roof: they become your people.
    Admit,
    /// Bread for half a year, and the road.
    Feed,
    /// Shut gates. Those who are desperate enough try them.
    Refuse,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Approach {
    Beg,
    Seize,
    Settle,
}

/// Two orders that exist only to test the test (see `evidence`): one always worth giving, one that
/// does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fault {
    FreeLunch,
    Nothing,
}

/// Everything a court can do. Player and bots have no other way to touch the world.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    Offer {
        to: Seat,
        pact: Pact,
    },
    /// Press the seal on an offer another court sent.
    Seal {
        tablet: u32,
    },
    /// New figures on wet clay: what the writer gives and takes.
    Amend {
        tablet: u32,
        give: u8,
        take: u8,
    },
    /// To the kiln, if the other side agrees within the year.
    Fire {
        tablet: u32,
    },
    /// Wet clay is wiped; fired clay is broken, and everyone hears of it.
    Break {
        tablet: u32,
    },
    /// Keep this year's share at home.
    Withhold {
        tablet: u32,
    },
    /// Change the figures of a tablet that rests at your palace on its way.
    Skim {
        tablet: u32,
    },
    Ask {
        province: u8,
    },
    Soothe {
        province: u8,
    },
    /// One course of wall, from the quarry or from a monument.
    Wall {
        monument: bool,
    },
    Raise {
        deed: Deed,
    },
    Answer {
        band: u32,
        how: Answer,
    },
    /// Where a fallen court takes its people.
    Lead {
        to: Seat,
        how: Approach,
    },
    March {
        to: Seat,
    },
    Ration(bool),
    Shut(bool),
    HoldWater(bool),
    Planted(Fault),
}

/// Why an order cannot be given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Fallen,
    NoSeals,
    NoSuchThing,
    NotYours,
    TooManyTablets,
    NoStone,
    NoFinery,
    NoHeir,
    TooFar,
    NotNow,
    /// Fired clay does not take a new figure.
    AlreadyFired,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Fallen => "There is no palace here any more.",
            Refusal::NoSeals => "The court has no more seals to give this year.",
            Refusal::NoSuchThing => "That is gone.",
            Refusal::NotYours => "That is not yours to decide.",
            Refusal::TooManyTablets => "The archive shelves of one of the two courts are full.",
            Refusal::NoStone => "There is no stone left for it.",
            Refusal::NoFinery => "The storeroom has not enough finery.",
            Refusal::NoHeir => "No son or daughter is left to marry.",
            Refusal::TooFar => "That is too far.",
            Refusal::NotNow => "Not now.",
            Refusal::AlreadyFired => "Fired clay takes no new figure.",
        }
    }
}

/// Something worth telling, of any court.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Offered(Seat, Seat),
    Sealed(Seat, Seat),
    Fired(Seat, Seat),
    Married(Seat, Seat),
    Missed(Seat, Seat),
    Ended(Seat, Seat, End),
    /// Someone on the road was caught: who, and whose tablet it was.
    SkimFound(Seat, Seat, Seat),
    Quake(Seat),
    Plague(Seat),
    Hunger(Seat, f32),
    Rising(Seat, u8),
    Admitted(Seat, Seat, f32),
    Fed(Seat, Seat, f32),
    TurnedAway(Seat, Seat, f32),
    Repelled(Seat, Seat),
    Plundered(Seat, Seat),
    /// A palace burned, and by whom.
    Burned(Seat, Seat),
    Abandoned(Seat),
    Settled(Seat, Seat, f32),
    Aided(Seat, Seat, f32),
    /// An army has set out, and against whom.
    Marched(Seat, Seat),
    Raised(Seat, Deed),
    TornDown(Seat),
}

impl Event {
    /// The courts it is about.
    pub fn about(&self) -> [Option<Seat>; 2] {
        match *self {
            Event::Offered(a, b)
            | Event::Sealed(a, b)
            | Event::Fired(a, b)
            | Event::Married(a, b)
            | Event::Missed(a, b)
            | Event::Ended(a, b, _)
            | Event::SkimFound(a, b, _)
            | Event::Admitted(a, b, _)
            | Event::Fed(a, b, _)
            | Event::TurnedAway(a, b, _)
            | Event::Repelled(a, b)
            | Event::Plundered(a, b)
            | Event::Burned(a, b)
            | Event::Settled(a, b, _)
            | Event::Marched(a, b)
            | Event::Aided(a, b, _) => [Some(a), Some(b)],
            Event::Quake(a)
            | Event::Plague(a)
            | Event::Hunger(a, _)
            | Event::Rising(a, _)
            | Event::Abandoned(a)
            | Event::Raised(a, _)
            | Event::TornDown(a) => [Some(a), None],
        }
    }
}

/// Years of drought under one sky.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spell {
    pub region: Region,
    pub start: u16,
    pub years: u16,
    pub depth: f32,
}

/// What the sky-readers say of this year and the two after it, less surely each time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Omens {
    pub now: Regions<f32>,
    pub next: Regions<f32>,
    pub after: Regions<f32>,
}

/// Whose picture of the world this is, and what the omens said when it was drawn: in it, they
/// come true.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub by: Seat,
    pub year: u16,
    pub omens: Omens,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rules: Rules,
    seed: u64,
    /// Years since 1250 BC. Orders are given in it; [`World::step`] ends it.
    pub year: u16,
    pub palaces: Seats<Palace>,
    /// `trust[a][b]`: how far `b` believes a promise of `a`, 0 to 1.
    pub trust: Seats<Seats<f32>>,
    pub tablets: Vec<Tablet>,
    /// Every sealed tablet that has ended.
    pub archive: Vec<Tablet>,
    pub bands: Vec<Band>,
    /// Last year's rain, 1 is ordinary.
    pub sky: Regions<f32>,
    pub omens: Omens,
    spells: Vec<Spell>,
    /// Strain in the ground.
    strain: Regions<f32>,
    /// Set in a court's own picture of the world.
    pub sight: Option<Sight>,
    next_id: u32,
    pub log: Vec<(u16, Event)>,
    /// A forked future writes no chronicle.
    pub quiet: bool,
}

impl World {
    pub fn new(seed: u64, rules: Rules) -> World {
        let palaces = Seats::from_fn(|seat| {
            let site = seat.site();
            let mut rng = Rng::stream(seed, Salt::Start as u64, seat.index() as u64);
            let people = site.people;
            let mut store = Goods::from_fn(|_| 0.0);
            store[Good::Grain] = people * rng.range(0.55, 0.85);
            store[Good::Copper] = people * rules.copper_need * 2.5;
            store[Good::Tin] = people * rules.tin_need * 2.5;
            store[Good::Finery] = site.finery * 1.5;
            let provinces = [0; 3].map(|_| Province {
                grievance: rng.range(0.05, 0.16),
                households: households(&mut rng),
                asked: None,
                lost: 0,
            });
            Palace {
                folk: Seats::from_fn(|s| if s == seat { people } else { 0.0 }),
                store,
                bronze: 0.9,
                provinces,
                walls: site.walls,
                monuments: vec![
                    Monument {
                        year: 0,
                        deed: Deed::Ancestors,
                        honest: true
                    };
                    usize::from(site.monuments)
                ],
                quarry: site.quarry,
                heirs: 1,
                seals: 3,
                reliance: 0.0,
                supplied: 1.0,
                sick: 0,
                spared: 0,
                fate: None,
                rationing: false,
                shut: false,
                holds_water: false,
                won: false,
                fed: false,
                starved: false,
                answers: Vec::new(),
                marching: None,
                raided: Vec::new(),
                books: Books::default(),
            }
        });
        let trust = Seats::from_fn(|a| {
            let mut rng = Rng::stream(seed, Salt::Start as u64, 100 + a.index() as u64);
            Seats::from_fn(|_| rng.range(0.35, 0.55))
        });
        let spells = spells(seed, &rules, 0);
        let even = Regions::from_fn(|_| 1.0);
        let mut world = World {
            rules,
            seed,
            year: 0,
            palaces,
            trust,
            tablets: Vec::new(),
            archive: Vec::new(),
            bands: Vec::new(),
            sky: even,
            omens: Omens {
                now: even,
                next: even,
                after: even,
            },
            spells,
            strain: Regions::from_fn(|_| 0.0),
            sight: None,
            next_id: 1,
            log: Vec::new(),
            quiet: false,
        };
        world.old_friends();
        world.read_omens();
        world
    }

    /// The tablets of the fathers: a world already leaning on itself in its first year.
    fn old_friends(&mut self) {
        let trade = |give: (Good, u8), take: (Good, u8)| Pact::Trade {
            give: Load {
                good: give.0,
                amount: give.1,
            },
            take: Load {
                good: take.0,
                amount: take.1,
            },
        };
        let old = [
            (
                Seat::PiRamesses,
                Seat::Enkomi,
                trade((Good::Finery, 5), (Good::Copper, 9)),
            ),
            (
                Seat::Ugarit,
                Seat::Ashur,
                trade((Good::Finery, 3), (Good::Tin, 3)),
            ),
            (
                Seat::Hattusa,
                Seat::Ashur,
                trade((Good::Copper, 3), (Good::Tin, 3)),
            ),
            (
                Seat::Mycenae,
                Seat::Enkomi,
                trade((Good::Finery, 3), (Good::Copper, 5)),
            ),
            (
                Seat::Babylon,
                Seat::Ashur,
                trade((Good::Grain, 4), (Good::Tin, 2)),
            ),
        ];
        for (from, to, pact) in old {
            let id = self.next_id();
            // Their years are half run: the first of them end while the player is still learning.
            self.tablets.push(Tablet {
                clay: Clay::Wet,
                ..Tablet::new(id, from, to, pact, 0)
            });
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn done(&self) -> bool {
        self.year >= self.rules.last_year()
    }

    /// The year as people who count backwards write it.
    pub fn year_bc(&self) -> u16 {
        FIRST_YEAR.saturating_sub(self.year)
    }

    pub(crate) fn rng(&self, salt: Salt, a: usize) -> Rng {
        Rng::stream(
            self.seed,
            (salt as u64) << 32 | u64::from(self.year),
            a as u64,
        )
    }

    fn next_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub(crate) fn tell(&mut self, event: Event) {
        if !self.quiet {
            self.log.push((self.year, event));
        }
    }

    pub fn tablet(&self, id: u32) -> Option<&Tablet> {
        self.tablets.iter().find(|t| t.id == id)
    }

    /// The live tablets of one court, sealed or not.
    pub fn desk(&self, seat: Seat) -> impl Iterator<Item = &Tablet> {
        self.tablets.iter().filter(move |t| t.has(seat))
    }

    pub fn band_of(&self, seat: Seat) -> Option<&Band> {
        self.bands.iter().find(|b| b.lead == Some(seat))
    }

    /// The rain of a year still to come, from the seed: 1 is ordinary.
    fn rain(&self, year: u16, region: Region) -> f32 {
        if let Some(s) = &self.sight {
            match year.checked_sub(s.year) {
                Some(0) => return s.omens.now[region],
                Some(1) => return s.omens.next[region],
                Some(2) => return s.omens.after[region],
                _ => {}
            }
        }
        let draw = |y: u16| {
            let mut rng = Rng::stream(
                self.seed,
                (Salt::Weather as u64) << 32 | u64::from(y),
                region.index() as u64,
            );
            rng.bipolar() + rng.bipolar()
        };
        let r = &self.rules;
        let t = (f32::from(year) / r.years.max(1.0) * 1.3).min(1.0);
        let before = if year == 0 { 0.0 } else { draw(year - 1) };
        let mut rain = 1.05 - r.drying * t + r.weather * (0.7 * draw(year) + 0.4 * before);
        for s in &self.spells {
            if s.region == region && (s.start..s.start + s.years).contains(&year) {
                rain -= s.depth;
            }
        }
        rain.clamp(0.3, 1.4)
    }

    fn read_omens(&mut self) {
        let read = |ahead: u16| {
            Regions::from_fn(|region| {
                let mut rng = self.rng(Salt::Omen, usize::from(ahead) * 8 + region.index());
                let blur = 0.05 + 0.07 * f32::from(ahead);
                (self.rain(self.year + ahead, region) + blur * (rng.bipolar() + rng.bipolar()))
                    .clamp(0.3, 1.4)
            })
        };
        self.omens = Omens {
            now: read(0),
            next: read(1),
            after: read(2),
        };
    }

    /// The world as one court knows it: its own rooms exactly, its partners' stores roughly, the
    /// others' hardly, no province's temper that nobody asked about, no tablet it could not have
    /// read, and a future drawn afresh from `luck` that agrees only with the omens. Player and bots
    /// are given nothing else.
    pub fn seen_by(&self, me: Seat, luck: u64) -> World {
        let mut w = World {
            log: Vec::new(),
            archive: self
                .archive
                .iter()
                .filter(|t| t.fired() || t.has(me))
                .cloned()
                .collect(),
            quiet: true,
            ..self.clone_without_log()
        };
        w.tablets.retain(|t| {
            t.fired()
                || t.has(me)
                || (t.clay == Clay::Offered && t.from.between(t.to).contains(&me))
        });
        for t in &mut w.tablets {
            if t.skim != Some(me) {
                t.skim = None;
            }
        }
        for (seat, p) in w.palaces.iter_mut() {
            if seat == me {
                for v in &mut p.provinces {
                    if v.asked.is_none_or(|y| self.year > y + 12) {
                        v.asked = None;
                        v.households = usual();
                    }
                }
                continue;
            }
            let close = self
                .tablets
                .iter()
                .any(|t| t.sealed() && t.has(me) && t.has(seat));
            let blur = if close { 0.08 } else { 0.3 };
            // (The same guess for three years: rumours do not flicker.)
            let mut rng = Rng::stream(
                self.seed,
                (Salt::Veil as u64) << 32 | u64::from(self.year / 3),
                (me.index() * 16 + seat.index()) as u64,
            );
            for (_, amount) in p.store.iter_mut() {
                *amount *= 1.0 + blur * rng.bipolar();
            }
            p.bronze = (p.bronze + blur * 0.5 * rng.bipolar()).clamp(0.0, 1.0);
            for v in &mut p.provinces {
                v.households = usual();
                v.asked = None;
            }
            p.answers.clear();
        }
        w.seed = seed::mix(luck, u64::from(self.year));
        w.spells = spells(w.seed, &w.rules, self.year + 1);
        w.strain = Regions::from_fn(|_| 0.3);
        w.sight = Some(Sight {
            by: me,
            year: self.year,
            omens: self.omens,
        });
        w
    }

    /// The same moment with another future: for asking what a decision was worth.
    pub fn with_future(&self, luck: u64) -> World {
        let mut w = self.clone_without_log();
        w.quiet = true;
        let old = self.spells.iter().filter(|s| s.start <= self.year).copied();
        w.seed = seed::mix(seed::mix(self.seed, 77), luck);
        w.spells = spells(w.seed, &w.rules, self.year + 1)
            .into_iter()
            .chain(old)
            .collect();
        w
    }

    fn clone_without_log(&self) -> World {
        World {
            log: Vec::new(),
            rules: self.rules.clone(),
            palaces: self.palaces.clone(),
            tablets: self.tablets.clone(),
            archive: self.archive.clone(),
            bands: self.bands.clone(),
            spells: self.spells.clone(),
            ..*self
        }
    }

    /// What it costs in seals.
    pub fn cost(&self, order: &Order) -> u8 {
        match order {
            Order::Offer { .. }
            | Order::Amend { .. }
            | Order::Ask { .. }
            | Order::Soothe { .. }
            | Order::Skim { .. }
            | Order::Wall { .. } => 1,
            Order::Fire { tablet } => {
                // Agreeing to the kiln is free: the one who asked paid.
                let asked = self
                    .tablet(*tablet)
                    .is_some_and(|t| t.asked.from || t.asked.to);
                u8::from(!asked)
            }
            Order::Raise { .. } | Order::March { .. } => 2,
            Order::Seal { .. }
            | Order::Break { .. }
            | Order::Withhold { .. }
            | Order::Answer { .. }
            | Order::Lead { .. }
            | Order::Ration(_)
            | Order::Shut(_)
            | Order::HoldWater(_)
            | Order::Planted(_) => 0,
        }
    }

    /// Whether `seat` may give this order now.
    pub fn legal(&self, seat: Seat, order: &Order) -> Result<(), Refusal> {
        let p = &self.palaces[seat];
        if let Order::Lead { to, how } = order {
            let band = self.band_of(seat).ok_or(Refusal::NoSuchThing)?;
            let near = band.at == *to || band.at.neighbours().contains(to);
            let there = self.palaces[*to].standing();
            return match how {
                _ if !near => Err(Refusal::TooFar),
                Approach::Settle if there => Err(Refusal::NotYours),
                Approach::Beg | Approach::Seize if !there => Err(Refusal::NoSuchThing),
                _ => Ok(()),
            };
        }
        if !p.standing() {
            return Err(Refusal::Fallen);
        }
        if self.cost(order) > p.seals {
            return Err(Refusal::NoSeals);
        }
        let mine = |id: &u32| {
            let t = self.tablet(*id).ok_or(Refusal::NoSuchThing)?;
            if t.has(seat) {
                Ok(t)
            } else {
                Err(Refusal::NotYours)
            }
        };
        let when = |ok: bool, no: Refusal| if ok { Ok(()) } else { Err(no) };
        match order {
            Order::Offer { to, pact } => {
                when(
                    *to != seat && self.palaces[*to].standing(),
                    Refusal::NoSuchThing,
                )?;
                when(self.desk(seat).count() < DESK, Refusal::TooManyTablets)?;
                match pact {
                    Pact::Brothers => {
                        when(p.heirs > 0, Refusal::NoHeir)?;
                        when(!self.brothers(seat, *to), Refusal::NotNow)
                    }
                    Pact::Trade { give, take } => {
                        let water = |l: &Load, giver: Seat, taker: Seat| {
                            l.good != Good::Water || giver.upstream_of(taker)
                        };
                        when(
                            water(give, seat, *to) && water(take, *to, seat),
                            Refusal::TooFar,
                        )?;
                        when(
                            give.good != take.good && give.amount as u16 + take.amount as u16 > 0,
                            Refusal::NotNow,
                        )
                    }
                }
            }
            Order::Seal { tablet } => {
                let t = mine(tablet)?;
                when(t.to == seat && t.clay == Clay::Offered, Refusal::NotNow)
            }
            Order::Amend { tablet, .. } => {
                let t = mine(tablet)?;
                when(!t.fired(), Refusal::AlreadyFired)?;
                when(t.sealed() && t.pact != Pact::Brothers, Refusal::NotNow)
            }
            Order::Fire { tablet } => {
                let t = mine(tablet)?;
                when(self.rules.firing > 0.0, Refusal::NotNow)?;
                when(!t.fired(), Refusal::AlreadyFired)?;
                when(t.sealed() && !t.asked.side(t.from == seat), Refusal::NotNow)
            }
            Order::Break { tablet } | Order::Withhold { tablet } => mine(tablet).map(|_| ()),
            Order::Skim { tablet } => {
                let t = self.tablet(*tablet).ok_or(Refusal::NoSuchThing)?;
                when(
                    !t.has(seat) && t.from.between(t.to).contains(&seat),
                    Refusal::NotYours,
                )?;
                when(
                    !t.fired() && t.skim.is_none() && t.pact != Pact::Brothers,
                    Refusal::NotNow,
                )
            }
            Order::Ask { province } => when(
                usize::from(*province) < p.provinces.len(),
                Refusal::NoSuchThing,
            ),
            Order::Soothe { province } => {
                when(
                    usize::from(*province) < p.provinces.len(),
                    Refusal::NoSuchThing,
                )?;
                when(p.store[Good::Finery] >= SOOTHE_COST, Refusal::NoFinery)
            }
            Order::Wall { monument } => {
                when(p.walls < MOST_WALLS, Refusal::NotNow)?;
                when(
                    if *monument {
                        !p.monuments.is_empty()
                    } else {
                        p.quarry > 0
                    },
                    Refusal::NoStone,
                )
            }
            Order::Raise { .. } => {
                when(p.quarry > 0, Refusal::NoStone)?;
                when(p.store[Good::Finery] >= RAISE_COST, Refusal::NoFinery)
            }
            Order::Answer { band, .. } => {
                let b = self
                    .bands
                    .iter()
                    .find(|b| b.id == *band)
                    .ok_or(Refusal::NoSuchThing)?;
                when(b.to == seat, Refusal::NotYours)
            }
            Order::March { to } => {
                when(seat.neighbours().contains(to), Refusal::TooFar)?;
                when(self.palaces[*to].standing(), Refusal::NoSuchThing)?;
                when(p.marching.is_none(), Refusal::NotNow)
            }
            Order::HoldWater(_) => when(seat.upstream_of(Seat::Babylon), Refusal::TooFar),
            Order::Planted(_) => when(self.rules.planted > 0.0, Refusal::NotNow),
            Order::Ration(_) | Order::Shut(_) | Order::Lead { .. } => Ok(()),
        }
    }

    /// Whether two courts have sealed a brotherhood.
    pub fn brothers(&self, a: Seat, b: Seat) -> bool {
        a != b
            && self
                .tablets
                .iter()
                .any(|t| t.pact == Pact::Brothers && t.has(a) && t.has(b))
    }

    /// Whether the river reaches `down` past this palace, this year.
    pub fn water_held(&self, up: Seat, down: Seat) -> bool {
        let p = &self.palaces[up];
        if !p.standing() || !up.upstream_of(down) {
            return false;
        }
        let promised = self.tablets.iter().find(|t| {
            t.sealed()
                && t.other(up) == down
                && t.gives(up)
                    .is_some_and(|l| l.good == Good::Water && l.amount > 0)
        });
        match promised {
            Some(t) => *t.withheld.side(t.from == up),
            None => p.holds_water,
        }
    }
}

/// Finery spent on calming a province, and on a monument.
pub const SOOTHE_COST: f32 = 2.0;
pub const RAISE_COST: f32 = 6.0;
pub const MOST_WALLS: u8 = 9;

impl Tablet {
    pub fn new(id: u32, from: Seat, to: Seat, pact: Pact, written: u16) -> Tablet {
        Tablet {
            id,
            pact,
            from,
            to,
            written,
            clay: Clay::Offered,
            asked: Pair::default(),
            skim: None,
            withheld: Pair::default(),
            kept: Pair::default(),
            missed: Pair::default(),
            end: None,
        }
    }
}

/// Ten breaking points with the same mean (0.62): either a ladder, where each who rises brings
/// the next, or a gap that stops the few who always rise.
fn households(rng: &mut Rng) -> [f32; HOUSEHOLDS] {
    let ladder = rng.unit();
    let mut k = 0.0;
    let mut made = [0.0; HOUSEHOLDS].map(|_: f32| {
        let step = 0.35 + 0.06 * k;
        let gap = if k < 3.0 { 0.42 } else { 0.72 };
        k += 1.0;
        step * ladder + gap * (1.0 - ladder) + 0.03 * rng.bipolar()
    });
    made.sort_by(f32::total_cmp);
    made
}

/// What a court takes a province for when it has not asked.
fn usual() -> [f32; HOUSEHOLDS] {
    let mut k = 0.0;
    [0.0; HOUSEHOLDS].map(|_: f32| {
        let v = (0.35 + 0.06 * k + if k < 3.0 { 0.42 } else { 0.72 }) * 0.5;
        k += 1.0;
        v
    })
}

/// The droughts from `after` on. The worst comes in the middle of the century and lies on several
/// skies at once; none is promised to any one of them.
fn spells(seed: u64, rules: &Rules, after: u16) -> Vec<Spell> {
    let mut rng = Rng::stream(seed, Salt::Spells as u64, 0);
    let mut made = Vec::new();
    let at = |rng: &mut Rng, lo: f32, hi: f32| (rng.range(lo, hi) * rules.years / 100.0) as u16;
    for _ in 0..rules.spells.max(0.0) as usize {
        let region = rng.pick(&Region::ALL).copied().unwrap_or(Region::Nile);
        let start = at(&mut rng, 16.0, 94.0);
        made.push(Spell {
            region,
            start,
            years: 2 + rng.below(3) as u16,
            depth: rules.spell_depth * rng.range(0.5, 0.95),
        });
    }
    let start = at(&mut rng, 42.0, 74.0);
    let mut skies = Region::ALL;
    rng.shuffle(&mut skies);
    for region in skies.into_iter().take(3) {
        let late = rng.below(3) as u16;
        made.push(Spell {
            region,
            start: start + late,
            years: 3 + rng.below(3) as u16,
            depth: rules.spell_depth,
        });
    }
    made.retain(|s| s.start >= after);
    made
}

impl Order {
    /// What kind of thing it is, in a word or two.
    pub fn kind(&self) -> &'static str {
        match self {
            Order::Offer {
                pact: Pact::Brothers,
                ..
            } => "marry",
            Order::Offer { .. } => "offer trade",
            Order::Seal { .. } => "seal",
            Order::Amend { .. } => "amend",
            Order::Fire { .. } => "fire",
            Order::Break { .. } => "break",
            Order::Withhold { .. } => "withhold",
            Order::Skim { .. } => "skim",
            Order::Ask { .. } => "ask",
            Order::Soothe { .. } => "soothe",
            Order::Wall { monument: false } => "wall (quarry)",
            Order::Wall { monument: true } => "wall (monument)",
            Order::Raise { .. } => "raise stone",
            Order::Answer {
                how: Answer::Admit, ..
            } => "admit",
            Order::Answer {
                how: Answer::Feed, ..
            } => "feed",
            Order::Answer {
                how: Answer::Refuse,
                ..
            } => "refuse",
            Order::Lead { .. } => "lead",
            Order::March { .. } => "march",
            Order::Ration(_) => "ration",
            Order::Shut(_) => "shut gates",
            Order::HoldWater(_) => "hold water",
            Order::Planted(Fault::FreeLunch) => "PLANTED free lunch",
            Order::Planted(Fault::Nothing) => "PLANTED nothing",
        }
    }
}
