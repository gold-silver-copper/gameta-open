//! The game: a court's desk over the map. It holds the true world but shows, and decides by, only
//! what [`World::seen_by`] gives its court; what the player orders waits in a list until the year
//! ends, and the screen shows the world as if those orders were already given.

mod screen;

use crate::dig::Dig;
use crate::evidence::company;
use crate::sim::bots::{self, Bot};
use crate::sim::{
    Answer, Approach, Clay, End, Event as News, Good, Ledger, Load, Order, Pact, Rules, Seat, Seats,
    World,
};
use crate::sound::Sound;
use crate::words;
use board::{
    Board, Borders, Cx, Event, Map, Now, Region, RegionMap, Regions, Setup, Style, Theme, Ui,
    earth, shown,
};
use engine::geo::{Feed, Projection, Side, lines::Line};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use window::{Button, KeyCode, MouseButton, data};

/// Fixed ticks a second.
pub const TICKS: u32 = 20;
/// Seconds a year takes at each speed; the first is a stop.
const YEAR: [f32; 4] = [0.0, 14.0, 7.0, 2.5];
/// The part of the world played in: north, south, west, east.
pub const BOUNDS: [f64; 4] = [43.5, 27.0, 17.0, 49.5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Pick(Seat),
    Start,
    Continue,
    Save,
    Load,
    Title,
    Help,
    Speed(usize),
    Court(Seat),
    Close,
    Tablet(u32),
    Give(Order),
    Undo,
    Compose(Seat),
    Change(u32),
    /// Which side of the draft (true: what we give), and the next good.
    Kind(bool),
    More(bool, i8),
    Send,
    Music,
    SkipLessons,
    NextLesson,
    Onward,
    Find(usize),
    DigAll,
    Judge,
    Nothing,
}

/// A tablet being written, or a wet one being changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub to: Seat,
    pub give: Load,
    pub take: Load,
    pub changes: Option<u32>,
}

/// Something that waits for an answer.
#[derive(Clone, Debug)]
pub struct Matter {
    pub text: String,
    /// Worth stopping the clock for.
    pub urgent: bool,
    pub ways: Vec<(String, Act)>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    world: World,
    me: Seat,
    bots: Seats<Bot>,
    lesson: usize,
}

pub struct Campaign {
    pub world: World,
    pub me: Seat,
    bots: Seats<Bot>,
    /// This year's orders, not yet carried out.
    pub orders: Vec<Order>,
    /// The world as this court sees it, with those orders given.
    pub seen: World,
    pub books: Ledger,
    pub matters: Vec<Matter>,
    /// How much of the year has run, 0..1.
    pub clock: f32,
    pub speed: usize,
    /// The speed to go on at after a stop.
    last_speed: usize,
    pub court: Option<Seat>,
    pub tablet: Option<u32>,
    pub draft: Option<Draft>,
    pub lesson: usize,
    pub notice: String,
    /// When each tablet went through the kiln, on the window's clock.
    pub kiln: BTreeMap<u32, f64>,
    /// The palaces lost and when, for the smoke.
    pub smoke: Vec<(Seat, f64)>,
}

/// How far the scribe wants the other court to lean before he calls figures fair.
const SAFE: f32 = 1.1;

/// One past the last lesson.
pub const LESSONS: usize = 7;

impl Campaign {
    pub fn new(seed: u64, me: Seat) -> Campaign {
        Campaign::of(World::new(seed, Rules::default()), me, company(seed), 0)
    }

    fn of(world: World, me: Seat, bots: Seats<Bot>, lesson: usize) -> Campaign {
        let seen = world.seen_by(me, 1);
        let books = Ledger::of(&seen);
        let mut c = Campaign {
            world,
            me,
            bots,
            orders: Vec::new(),
            seen,
            books,
            matters: Vec::new(),
            clock: 0.0,
            speed: 0,
            last_speed: 1,
            court: None,
            tablet: None,
            draft: None,
            lesson,
            notice: String::new(),
            kiln: BTreeMap::new(),
            smoke: Vec::new(),
        };
        c.refresh();
        c
    }

    /// Looks at the world again, with this year's orders given.
    fn refresh(&mut self) {
        let mut seen = self.world.seen_by(self.me, 1);
        let me = self.me;
        self.orders.retain(|o| seen.give(me, o));
        self.books = Ledger::of(&seen);
        self.seen = seen;
        if self.tablet.is_some_and(|id| self.seen.tablet(id).is_none()) {
            self.tablet = None;
        }
        self.matters = self.what_waits();
        self.learn();
    }

    /// Gives an order, or takes it back if it was given already.
    pub fn give(&mut self, order: Order) {
        self.notice.clear();
        if let Some(at) = self.orders.iter().position(|o| *o == order) {
            self.orders.remove(at);
            self.refresh();
            return;
        }
        // A second answer to one question replaces the first.
        let same = |o: &Order| match (o, &order) {
            (Order::Answer { band: a, .. }, Order::Answer { band: b, .. }) => a == b,
            (Order::Lead { .. }, Order::Lead { .. })
            | (Order::Ration(_), Order::Ration(_))
            | (Order::Shut(_), Order::Shut(_))
            | (Order::HoldWater(_), Order::HoldWater(_)) => true,
            (Order::Amend { tablet: a, .. }, Order::Amend { tablet: b, .. }) => a == b,
            _ => false,
        };
        let before = self.orders.len();
        self.orders.retain(|o| !same(o));
        let toggled = matches!(
            order,
            Order::Ration(_) | Order::Shut(_) | Order::HoldWater(_)
        );
        if self.orders.len() != before {
            self.refresh();
            if toggled {
                return;
            }
        }
        match self.seen.legal(self.me, &order) {
            Ok(()) => self.orders.push(order),
            Err(no) => self.notice = no.text().into(),
        }
        self.refresh();
    }

    pub fn gave(&self, order: &Order) -> bool {
        self.orders.contains(order)
    }

    pub fn standing(&self) -> bool {
        self.world.palaces[self.me].standing()
    }

    /// Nothing is left for this court to decide.
    pub fn over(&self) -> bool {
        !self.standing() && self.world.band_of(self.me).is_none()
    }

    /// Ends the year. What happened, for this court's ears.
    fn end_year(&mut self, now: f64) -> Vec<News> {
        let told = self.world.log.len();
        let orders = std::mem::take(&mut self.orders);
        bots::year(&mut self.world, &self.bots, Some((self.me, orders)));
        self.clock = 0.0;
        self.notice.clear();
        let news: Vec<News> = self.world.log.iter().skip(told).map(|(_, e)| *e).collect();
        for t in &self.world.tablets {
            if t.clay == Clay::Fired(self.world.year.saturating_sub(1)) {
                self.kiln.insert(t.id, now);
            }
        }
        for e in &news {
            if let News::Burned(at, _) | News::Abandoned(at) = e {
                self.smoke.push((*at, now));
            }
        }
        self.draft = None;
        self.refresh();
        for e in &news {
            if let News::Ended(from, to, End::Unanswered) = e
                && *from == self.me
            {
                self.notice = format!(
                    "{} did not seal your tablet. Somebody offered better, or it needs less than your scribe thought.",
                    to.name()
                );
            }
        }
        news
    }

    /// Whether the clock should stop, now that a year has ended.
    fn stops(&self, news: &[News]) -> bool {
        let mine = |e: &&News| e.about().contains(&Some(self.me));
        let grave = news.iter().any(|e| {
            words::grave(e, self.me)
                && (mine(&e) || matches!(e, News::Burned(..) | News::Abandoned(_)))
        });
        grave || self.matters.iter().any(|m| m.urgent)
    }

    /// Everything on the desk that asks for an answer, the most pressing first.
    fn what_waits(&self) -> Vec<Matter> {
        let (w, me) = (&self.seen, self.me);
        let mut all = Vec::new();
        let way = |words: &str, order: Order| (words.to_string(), Act::Give(order));
        if !w.palaces[me].standing() {
            if let Some(b) = w.band_of(me) {
                for to in [b.at].into_iter().chain(b.at.neighbours().iter().copied()) {
                    let p = &w.palaces[to];
                    let here = if to == b.at { "Here, at" } else { "To" };
                    if p.standing() {
                        let (plundered, burned) = w.danger(
                            &crate::sim::Band {
                                temper: 1.0,
                                ..b.clone()
                            },
                            to,
                        );
                        let odds = 100.0 * (plundered + burned);
                        all.push(Matter {
                            text: format!("{here} {}: {} people, and grain for {:.0} months. An attack would succeed {odds:.0} times in 100.", to.name(), words::people(p.people()), 12.0 * p.store[Good::Grain] / p.people().max(0.1)),
                            urgent: false,
                            ways: vec![way("Ask for bread", Order::Lead { to, how: Approach::Beg }), way("Take it", Order::Lead { to, how: Approach::Seize })],
                        });
                    } else {
                        let room = w.rules.village * to.site().people - p.people();
                        all.push(Matter {
                            text: format!(
                                "{here} the ruins of {}: empty fields for about {}.",
                                to.name(),
                                words::people(room.max(0.0))
                            ),
                            urgent: false,
                            ways: vec![way(
                                "Settle there",
                                Order::Lead {
                                    to,
                                    how: Approach::Settle,
                                },
                            )],
                        });
                    }
                }
            }
            return all;
        }
        for b in w.bands.iter().filter(|b| b.to == me) {
            let (plundered, burned) = w.danger(b, me);
            let who = format!(
                "{} people of {}",
                words::people(b.people()),
                b.mostly().name()
            );
            let risk = if plundered + burned > 0.0 {
                format!(
                    "If you refuse them they will attack: {:.0} in 100 that they plunder you, {:.0} that they burn you.",
                    plundered * 100.0,
                    burned * 100.0
                )
            } else {
                "They are too tired to fight.".into()
            };
            let bread = 0.5 * b.people();
            all.push(Matter {
                text: format!("{who} are coming to your gate. {risk}"),
                urgent: true,
                ways: vec![
                    way(
                        "Give land",
                        Order::Answer {
                            band: b.id,
                            how: Answer::Admit,
                        },
                    ),
                    way(
                        &format!("Feed ({bread:.0})"),
                        Order::Answer {
                            band: b.id,
                            how: Answer::Feed,
                        },
                    ),
                    way(
                        "Refuse",
                        Order::Answer {
                            band: b.id,
                            how: Answer::Refuse,
                        },
                    ),
                ],
            });
        }
        for from in me.neighbours() {
            if w.palaces[*from].marching.is_some_and(|(to, _)| to == me) {
                all.push(Matter {
                    text: format!("{} has sent an army against you. It arrives within the year: {:.1} strong against your {:.1}.", from.name(), w.army(*from), w.defence(me)),
                    urgent: true,
                    ways: vec![way("Build a wall", Order::Wall { monument: false }), way("Tear down a monument", Order::Wall { monument: true })],
                });
            }
        }
        let f = w.forecast(me);
        if f.hunger > 0.04 {
            let mut ways = vec![way(
                if w.palaces[me].rationing {
                    "Full rations"
                } else {
                    "Half rations"
                },
                Order::Ration(!self.world.palaces[me].rationing),
            )];
            let owed = w
                .desk(me)
                .filter(|t| t.sealed())
                .filter_map(|t| Some((t, t.gives(me)?)));
            for (t, l) in owed
                .filter(|(_, l)| l.good == Good::Grain && l.amount > 0)
                .take(2)
            {
                ways.push(way(
                    &format!("Keep {}'s {}", t.other(me).name(), l.amount),
                    Order::Withhold { tablet: t.id },
                ));
            }
            all.push(Matter {
                text: format!(
                    "By the omens, {:.0} in 100 of your people will find no bread this year.",
                    f.hunger * 100.0
                ),
                urgent: true,
                ways,
            });
        }
        for t in w
            .desk(me)
            .filter(|t| t.to == me && !self.world.tablet(t.id).is_some_and(|t| t.sealed()))
        {
            let order = Order::Seal { tablet: t.id };
            all.push(Matter {
                text: format!("{} offers: {}.", t.from.name(), words::pact(t, me)),
                urgent: true,
                ways: vec![
                    way("Press your seal", order),
                    ("Read it".into(), Act::Tablet(t.id)),
                ],
            });
        }
        for t in w.desk(me).filter(|t| t.sealed() && !t.fired()) {
            let writer = t.from == me;
            if *t.asked.side(!writer) {
                all.push(Matter {
                    text: format!(
                        "{} asks to fire your tablet: {}.",
                        t.other(me).name(),
                        words::pact(t, me)
                    ),
                    urgent: true,
                    ways: vec![
                        way("Fire it", Order::Fire { tablet: t.id }),
                        ("Read it".into(), Act::Tablet(t.id)),
                    ],
                });
            }
        }
        for (k, v) in w.palaces[me].provinces.iter().enumerate() {
            let province = k as u8;
            if v.lost == 0 && v.asked.is_some() && v.tip() - v.grievance < 0.08 {
                all.push(Matter {
                    text: format!(
                        "The {} province is one bad year from rising.",
                        PROVINCES.get(k).unwrap_or(&"far")
                    ),
                    urgent: true,
                    ways: vec![way("Send gifts (2 finery)", Order::Soothe { province })],
                });
            }
        }
        for t in w
            .tablets
            .iter()
            .filter(|t| !t.has(me) && !t.fired() && t.from.between(t.to).contains(&me))
            .take(2)
        {
            if let Pact::Trade { give, take } = t.pact {
                all.push(Matter {
                    text: format!("A courier sleeps in your house with a wet tablet: {} gives {} to {} for {}.", t.from.name(), words::load(give), t.to.name(), words::load(take)),
                    urgent: false,
                    ways: vec![way("Change the figures", Order::Skim { tablet: t.id })],
                });
            }
        }
        all
    }

    /// Moves the lesson on when the player has done what it asks.
    fn learn(&mut self) {
        let tablets = || self.seen.desk(self.me);
        let done = match self.lesson {
            0 => self.court.is_some(),
            1 => self.draft.is_some() || self.wrote(),
            2 => self.wrote(),
            3 => self.world.year > 0,
            4 => self.tablet.is_some(),
            5 => {
                self.orders.iter().any(|o| matches!(o, Order::Fire { .. }))
                    || tablets().any(|t| t.fired())
            }
            _ => false,
        };
        if done {
            self.lesson += 1;
        }
    }

    fn wrote(&self) -> bool {
        self.world.year > 0 || self.orders.iter().any(|o| matches!(o, Order::Offer { .. }))
    }

    /// The court the first lesson points at: who can best give what this one lacks.
    pub fn teacher(&self) -> Seat {
        let gain = |s: &Seat| {
            let at = |margin| {
                let found = self.seen.suggest_for(&self.books, self.me, *s, margin);
                found.map_or(0.0, |(_, v)| v)
            };
            at(SAFE) + 0.001 * at(0.35)
        };
        let others = Seat::ALL.into_iter().filter(|s| *s != self.me);
        others
            .max_by(|a, b| gain(a).total_cmp(&gain(b)))
            .unwrap_or(Seat::Enkomi)
    }

    /// What the scribe would write: figures the other court will almost surely take, or, where
    /// there are none, any it might.
    pub fn offer(&self, to: Seat) -> Option<Pact> {
        let at = |margin| self.seen.suggest_for(&self.books, self.me, to, margin);
        at(SAFE).or_else(|| at(0.35)).map(|(pact, _)| pact)
    }

    fn compose(&mut self, to: Seat) {
        let fair = self.offer(to);
        let (give, take) = match fair {
            Some(Pact::Trade { give, take }) => (give, take),
            _ => (
                Load {
                    good: Good::Finery,
                    amount: 1,
                },
                Load {
                    good: Good::Grain,
                    amount: 1,
                },
            ),
        };
        self.draft = Some(Draft {
            to,
            give,
            take,
            changes: None,
        });
        self.learn();
    }

    fn change(&mut self, id: u32) {
        if let Some(t) = self.seen.tablet(id)
            && let (Some(give), Some(take)) = (t.gives(self.me), t.takes(self.me))
        {
            self.draft = Some(Draft {
                to: t.other(self.me),
                give,
                take,
                changes: Some(id),
            });
        }
    }

    fn send(&mut self) {
        let Some(d) = self.draft.take() else { return };
        let order = match d.changes {
            None => Order::Offer {
                to: d.to,
                pact: Pact::Trade {
                    give: d.give,
                    take: d.take,
                },
            },
            Some(tablet) => {
                let mine = self.seen.tablet(tablet).is_some_and(|t| t.from == self.me);
                let (give, take) = if mine {
                    (d.give.amount, d.take.amount)
                } else {
                    (d.take.amount, d.give.amount)
                };
                Order::Amend { tablet, give, take }
            }
        };
        self.give(order);
        if !self.notice.is_empty() {
            self.draft = Some(d);
        }
    }

    fn next_kind(&mut self, ours: bool) {
        let me = self.me;
        let Some(d) = &mut self.draft else { return };
        let (from, to, other) = if ours {
            (me, d.to, d.take.good)
        } else {
            (d.to, me, d.give.good)
        };
        let load = if ours { &mut d.give } else { &mut d.take };
        let fits = |g: Good| g != other && (g != Good::Water || from.upstream_of(to));
        let next = Good::ALL
            .into_iter()
            .cycle()
            .skip(load.good.index() + 1)
            .take(5)
            .find(|g| fits(*g));
        load.good = next.unwrap_or(load.good);
        if load.good == Good::Water {
            load.amount = 1;
        }
    }

    fn more(&mut self, ours: bool, by: i8) {
        let Some(d) = &mut self.draft else { return };
        let load = if ours { &mut d.give } else { &mut d.take };
        let most = if load.good == Good::Water { 1 } else { 30 };
        load.amount = load.amount.saturating_add_signed(by).min(most);
    }
}

pub const PROVINCES: [&str; 3] = ["near", "coast", "hill"];

pub enum Stage {
    Title,
    Play,
    Dig(Box<Dig>),
}

pub struct Game {
    pub stage: Stage,
    pub pick: Seat,
    pub c: Campaign,
    seed: u64,
    help: bool,
    realms: RegionMap,
    sound: Option<Sound>,
    /// The mouse button is down.
    held: bool,
    /// The lines on the map are out of date.
    stale: bool,
    can_continue: bool,
    now: f64,
    dug: usize,
    /// What the whole world hears of: two lines, and when.
    banner: Option<(String, String, f64)>,
    /// The chosen palace is behind a page: the camera should bring it out.
    hidden: Option<Seat>,
    /// The court the camera has already made room for.
    looked: Option<Seat>,
}

/// Each court's colour on the map.
pub fn colour(s: Seat) -> u32 {
    match s {
        Seat::Hattusa => 0x9a3b2e,
        Seat::Ugarit => 0x7a3f86,
        Seat::PiRamesses => 0xd9a32b,
        Seat::Mycenae => 0x2f6b8a,
        Seat::Pylos => 0x5d8f4a,
        Seat::Troy => 0x8a6a3a,
        Seat::Enkomi => 0xc8643a,
        Seat::Ashur => 0x4a5560,
        Seat::Babylon => 0x1f4e8c,
        Seat::Knossos => 0xb5476a,
    }
}

/// Where the camera looks under the title (all ten palaces beside the page), and in play.
const TITLE: (f64, f64, f64) = (34.5, 26.5, 3.4);
const PLAY: (f64, f64, f64) = (34.0, 33.6, 3.5);

/// The window, the camera and the clay it is all pressed in.
pub fn setup(tour: &'static str) -> Setup {
    let mut view = Side::new(Projection::Lambert, TITLE.0, TITLE.1);
    view.zoom = TITLE.2;
    Setup {
        view,
        zoom: [2.8, 6.0],
        bounds: Some([42.0, 26.0, 15.0, 48.0]),
        close: Some([46.0, 24.0, 12.0, 54.0]),
        ticks: TICKS,
        style: Style::CLAY,
        theme: Theme::CLAY,
        tour,
        ..Setup::new("collapse", "COLLAPSE")
    }
}

/// Land within reach of each palace, as the crow flies: a picture, not a border anybody drew.
fn realms() -> RegionMap {
    RegionMap::of(BOUNDS, [640, 330], |lat, lon| {
        if !earth::is_land(lat, lon) {
            return 0;
        }
        // Hills and the lie of the land bend the edge; nobody ever drew one.
        let (a, b) = (lat as f32, lon as f32);
        let bend = 0.14 * ((a * 1.9).sin() + (b * 1.6 + a).sin() + (b * 3.1 - a * 2.3).cos());
        let high = f64::from(earth::elevation(lat, lon).max(0)) / 6000.0;
        let far = |s: Seat| {
            let site = s.site();
            let km = earth::distance_km((lat, lon), (site.lat, site.lon));
            km / (165.0 + 11.0 * f64::from(site.people)) * (1.0 + f64::from(bend)) + high
        };
        let nearest = Seat::ALL
            .into_iter()
            .map(|s| (far(s), s))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        nearest
            .filter(|(d, _)| *d < 1.0)
            .map_or(0, |(_, s)| s.index() as u16 + 1)
    })
}

fn slots() -> data::Slots {
    data::Slots::at(data::data_dir("collapse"), "campaign")
}

impl Game {
    pub fn new(seed: u64) -> Game {
        let sound = (!window::scripted()).then(|| Sound::new(seed));
        Game {
            stage: Stage::Title,
            pick: Seat::Ugarit,
            c: Campaign::new(seed, Seat::Ugarit),
            seed,
            help: false,
            realms: realms(),
            sound,
            held: false,
            stale: true,
            can_continue: Game::autosave().is_some_and(|p| p.exists())
                || !slots().list().is_empty(),
            now: 0.0,
            dug: 0,
            banner: None,
            hidden: None,
            looked: None,
        }
    }

    fn autosave() -> Option<std::path::PathBuf> {
        Some(data::data_dir("collapse")?.join("autosave.json"))
    }

    fn saved(&self) -> Result<Vec<u8>, String> {
        let saved = Saved {
            world: self.c.world.clone(),
            me: self.c.me,
            bots: self.c.bots,
            lesson: self.c.lesson,
        };
        serde_json::to_vec(&saved).map_err(|e| e.to_string())
    }

    fn save(&mut self) {
        let name = format!("{} {} BC", self.c.me.name(), self.c.world.year_bc());
        let done = self.saved().and_then(|bytes| {
            slots().save(
                |n| {
                    if n == 1 {
                        name.clone()
                    } else {
                        format!("{name} {n}")
                    }
                },
                &bytes,
            )
        });
        self.c.notice = match done {
            Ok(slot) => format!("Saved as {}.", slot.name),
            Err(e) => e,
        };
    }

    /// The last save made by hand, or (`auto`) the last year that ended.
    fn load(&mut self, auto: bool) {
        let by_hand = || slots().list().first().and_then(|s| s.read().ok());
        let by_year = || std::fs::read_to_string(Game::autosave()?).ok();
        let text = if auto {
            by_year().or_else(by_hand)
        } else {
            by_hand()
        };
        let read = text
            .ok_or("There is no save.".to_string())
            .and_then(|t| serde_json::from_str::<Saved>(&t).map_err(|e| e.to_string()));
        match read {
            Ok(s) => {
                self.c = Campaign::of(s.world, s.me, s.bots, s.lesson);
                self.stage = Stage::Play;
                self.stale = true;
                if self.c.world.done() {
                    self.dig();
                }
            }
            Err(e) => self.c.notice = e,
        }
    }

    fn dig(&mut self) {
        self.stage = Stage::Dig(Box::new(Dig::new(&self.c.world, self.c.me)));
        self.dug = 0;
    }

    fn end_year(&mut self) {
        let news = self.c.end_year(self.now);
        self.stale = true;
        let year = self.c.world.year_bc() + 1;
        let me = self.c.me;
        self.banner = news
            .iter()
            .filter_map(|e| {
                let at = if let News::Burned(at, _) | News::Abandoned(at) = e {
                    *at
                } else {
                    return None;
                };
                let name = if at == me {
                    "Your palace".to_string()
                } else {
                    at.name().to_string()
                };
                let (what, why) = match e {
                    News::Burned(_, by) => (
                        "burned",
                        format!("{year} BC. The people of {} were at the gate.", by.name()),
                    ),
                    _ => (
                        "was left empty",
                        format!("{year} BC. Those who could still walk have gone."),
                    ),
                };
                Some((format!("{name} {what}"), why, self.now))
            })
            .next_back()
            .or(self.banner.take());
        if let Some(s) = &mut self.sound {
            if news
                .iter()
                .any(|e| matches!(e, News::Burned(..) | News::Abandoned(_)))
            {
                s.fall();
            } else if news
                .iter()
                .any(|e| matches!(e, News::Fired(..) if e.about().contains(&Some(self.c.me))))
            {
                s.kiln();
            }
        }
        if let (Some(path), Ok(bytes)) = (Game::autosave(), self.saved())
            && let Err(e) = data::write_whole(&path, &bytes)
        {
            self.c.notice = format!("The year could not be saved: {e}");
        }
        if self.c.world.done() {
            self.dig();
        } else if self.c.stops(&news) && self.c.speed > 0 {
            self.c.last_speed = self.c.speed;
            self.c.speed = 0;
        }
    }

    fn press(&mut self, act: Act, cx: &mut Cx<'_>) {
        let c = &mut self.c;
        match act {
            Act::Pick(s) => self.pick = s,
            Act::Start => {
                self.c = Campaign::new(self.seed, self.pick);
                self.stage = Stage::Play;
                cx.fly(PLAY.0, PLAY.1, PLAY.2);
            }
            Act::Continue => {
                self.load(true);
                cx.fly(PLAY.0, PLAY.1, PLAY.2);
            }
            Act::Save => self.save(),
            Act::Load => self.load(false),
            Act::Title => {
                self.seed = seed::next_seed(self.seed);
                self.stage = Stage::Title;
                self.can_continue = false;
                cx.fly(TITLE.0, TITLE.1, TITLE.2);
            }
            Act::Help => self.help = !self.help,
            Act::Speed(s) => {
                c.speed = s;
                if s > 0 {
                    c.last_speed = s;
                }
            }
            Act::Court(s) => {
                c.court = (c.court != Some(s)).then_some(s);
                c.tablet = None;
                c.draft = None;
                c.learn();
            }
            Act::Close => {
                self.looked = None;
                (c.court, c.tablet, c.draft) = (None, None, None);
            }
            Act::Tablet(id) => {
                c.tablet = (c.tablet != Some(id)).then_some(id);
                c.court = None;
                c.draft = None;
                c.learn();
            }
            Act::Give(order) => {
                c.give(order);
                if let (Some(s), true) = (&self.sound, c.gave(&order)) {
                    s.seal();
                }
            }
            Act::Undo => {
                c.orders.pop();
                c.refresh();
            }
            Act::Compose(s) => c.compose(s),
            Act::Change(id) => c.change(id),
            Act::Kind(ours) => c.next_kind(ours),
            Act::More(ours, by) => c.more(ours, by),
            Act::Send => {
                c.send();
                if c.draft.is_none() {
                    c.court = None;
                }
                if let (Some(s), true) = (&self.sound, c.draft.is_none()) {
                    s.seal();
                }
            }
            Act::Music => {
                if let Some(s) = &mut self.sound {
                    s.toggle();
                }
            }
            Act::SkipLessons => c.lesson = LESSONS,
            Act::NextLesson => c.lesson += 1,
            Act::Onward => {
                while !self.c.world.done() {
                    self.c.end_year(self.now);
                }
                self.dig();
            }
            Act::Find(k) => {
                if let Stage::Dig(d) = &mut self.stage {
                    d.shown = Some(k);
                }
            }
            Act::DigAll => {
                if let Stage::Dig(d) = &mut self.stage {
                    d.dig_all();
                }
            }
            Act::Judge => {
                if let Stage::Dig(d) = &mut self.stage {
                    d.ended = !d.ended;
                }
            }
            Act::Nothing => {}
        }
        self.stale = true;
    }

    /// Promises as lines on the map: dashes for wet clay, a solid cord for fired.
    fn lines(&self) -> Vec<Line> {
        let (w, me) = (&self.c.seen, self.c.me);
        let mut lines = Vec::new();
        for t in &w.tablets {
            let stops = [t.from]
                .into_iter()
                .chain(t.from.between(t.to))
                .chain([t.to]);
            let points = stops
                .map(|s| [s.site().lat as f32, s.site().lon as f32, 0.0])
                .collect();
            let mine = t.has(me);
            let chosen = self.c.tablet == Some(t.id);
            let (colour, width) = match (t.fired(), mine) {
                (true, true) => (shown(0xe08a3a, 0.95), 4.5),
                (true, false) => (shown(0x9a5a34, 0.35), 2.0),
                (false, true) => (shown(0xf4e2c4, 0.85), 3.0),
                (false, false) => (shown(0xf4e2c4, 0.25), 1.5),
            };
            let mut line = Line::new(points, colour, if chosen { width * 1.9 } else { width });
            if !t.fired() {
                line.dash_km = 60.0;
                line.flow_kmps = if t.sealed() { 0.0 } else { 45.0 };
            }
            lines.push(line);
        }
        lines
    }
}

impl Board for Game {
    type Act = Act;

    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        map.rivers(5, 4, shown(0x2f5f86, 0.8), 2.4);
        map.regions(
            "realms",
            10,
            &self.realms,
            Borders {
                ink: shown(0x3a2010, 0.7),
                px: 2.0,
                ..Borders::default()
            },
        );
        map.lines("tablets", 30);
        Ok(())
    }

    fn event(&mut self, event: Event<Act>, cx: &mut Cx<'_>) {
        match event {
            Event::Press(act) => self.press(act, cx),
            Event::Key(key, _) => {
                let playing = matches!(self.stage, Stage::Play);
                match key {
                    KeyCode::Escape if self.help => self.help = false,
                    KeyCode::Escape
                        if playing
                            && (self.c.court.is_some()
                                || self.c.tablet.is_some()
                                || self.c.draft.is_some()) =>
                    {
                        self.press(Act::Close, cx)
                    }
                    KeyCode::Escape if !playing => cx.quit(),
                    KeyCode::Escape | KeyCode::KeyH => self.help = true,
                    KeyCode::Space if playing => {
                        let to = if self.c.speed == 0 {
                            self.c.last_speed
                        } else {
                            0
                        };
                        self.press(Act::Speed(to), cx);
                    }
                    KeyCode::Digit1 if playing => self.press(Act::Speed(1), cx),
                    KeyCode::Digit2 if playing => self.press(Act::Speed(2), cx),
                    KeyCode::Digit3 if playing => self.press(Act::Speed(3), cx),
                    // The year at once, for the impatient.
                    KeyCode::Enter if playing && !self.help => self.end_year(),
                    KeyCode::KeyZ if playing => self.press(Act::Undo, cx),
                    KeyCode::KeyM => self.press(Act::Music, cx),
                    _ => {}
                }
            }
            Event::Click { .. } if matches!(self.stage, Stage::Play) => self.press(Act::Close, cx),
            _ => {}
        }
    }

    fn tick(&mut self, _cx: &mut Cx<'_>) {
        if !matches!(self.stage, Stage::Play) || self.help {
            return;
        }
        let long = YEAR.get(self.c.speed).copied().unwrap_or(0.0);
        if long > 0.0 {
            self.c.clock += 1.0 / (TICKS as f32 * long);
            if self.c.clock >= 1.0 {
                self.end_year();
            }
        }
    }

    fn frame(&mut self, cx: &mut Cx<'_>, dt: f32) {
        self.now = cx.time;
        if let Some(s) = self.hidden.take() {
            let site = s.site();
            cx.fly(site.lat - 4.2, site.lon + 0.8, PLAY.2);
        }
        self.held = cx.input.held(Button::Mouse(MouseButton::Left));
        if std::mem::take(&mut self.stale) {
            cx.feed("tablets", Feed::Lines(Arc::new(self.lines())));
        }
        let w = &self.c.seen;
        let chosen = self.c.court;
        let me = if matches!(self.stage, Stage::Title) {
            self.pick
        } else {
            self.c.me
        };
        if let Some(r) = cx.layer::<Regions>("realms") {
            let looks: Vec<Region> = [Region::default()]
                .into_iter()
                .chain(Seat::ALL.map(|s| {
                    let p = &w.palaces[s];
                    let alive = p.standing();
                    Region {
                        colour: if alive {
                            shown(colour(s), if s == me { 0.55 } else { 0.34 })
                        } else {
                            shown(0x3c3632, 0.5)
                        },
                        stripe: shown(
                            0x2a120a,
                            if alive && p.store[Good::Grain] < 0.1 * p.people() {
                                0.35
                            } else {
                                0.0
                            },
                        ),
                        owner: s.index() as u32 + 1,
                        light: if chosen == Some(s) { 0.25 } else { 0.0 },
                        ..Region::default()
                    }
                }))
                .collect();
            r.set(&looks);
        }
        if let Some(s) = &mut self.sound {
            let gone = Seat::ALL
                .iter()
                .filter(|s| !self.c.world.palaces[**s].standing())
                .count() as f32
                / 10.0;
            let dread = match &self.stage {
                Stage::Title => 0.1,
                Stage::Play => (0.2
                    + 0.9 * gone
                    + if self.c.matters.iter().any(|m| m.urgent) {
                        0.15
                    } else {
                        0.0
                    })
                .min(1.0),
                Stage::Dig(_) => 0.0,
            };
            s.frame(dread, gone, dt);
        }
    }

    fn draw(&mut self, ui: &mut Ui<Act>, now: &Now) {
        self.screen(ui, now);
        if let Stage::Dig(d) = &self.stage
            && d.found() != self.dug
        {
            self.dug = d.found();
            if let Some(s) = &self.sound {
                s.brush();
            }
        }
    }

    fn status(&self) -> String {
        let c = &self.c;
        let stage = match &self.stage {
            Stage::Title => "title".to_string(),
            Stage::Play => "play".to_string(),
            Stage::Dig(d) => format!(
                "dig found={} of={} ended={}",
                d.found(),
                d.finds.len(),
                d.ended
            ),
        };
        format!(
            "{stage} me={} year={} speed={} orders={} tablets={} matters={} lesson={} standing={} notice={:?}",
            c.me.name(),
            c.world.year_bc(),
            c.speed,
            c.orders.len(),
            c.world.desk(c.me).count(),
            c.matters.len(),
            c.lesson,
            c.standing(),
            c.notice
        )
    }
}
