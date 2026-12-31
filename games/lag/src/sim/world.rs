//! The truth. Nothing outside the simulation can read a [`World`]; its only
//! doors are [`World::desk`], which gives beliefs, and [`World::reveal`],
//! which opens when the campaign is over.

use super::atlas::{By, Fleet, Kind, Medium, Place, Power, Quarrel, atlas};
use super::chart::{Chart, Hop, NEVER, Wire, hop, sea_miles};
use super::desk::{
    Account, Case, Desk, Dispatch, Found, News, OwnFleet, PAPERS, Report, Sent, Sight, Source, Stop,
};
use super::orders::{Channel, Mark, Order, Page, Story};
use super::rules::{
    self, DAY, Fault, Field, IN_TIME, MAX_STRENGTH, Outcome, Resolve, Rules, SEASON, SEASONS,
    START_STANDING, Temper, coal_ticks, knob, mail_ticks, price, stake, steam_ticks, wire_ticks,
    year,
};
use seed::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Purposes of random draws: each has its own streams, so one decision never
/// shifts another's luck.
#[derive(Clone, Copy)]
enum Luck {
    Weather,
    Sighting,
    Rumour,
    Fault,
    Season,
    Battle,
    Tap,
    Cut,
    Start,
    Print,
}

#[derive(Clone, Debug)]
struct Leg {
    to: Place,
    left: u32,
    due: u32,
}

#[derive(Clone, Debug)]
struct Ships {
    fleet: Fleet,
    owner: Power,
    strength: i32,
    full: i32,
    temper: Temper,
    wireless: bool,
    at: Place,
    arrived: u32,
    leaves: u32,
    sea: Option<Leg>,
    route: Vec<Place>,
    quiet: bool,
    page: Page,
    obeyed: u32,
}

impl Ships {
    fn goal(&self) -> Place {
        self.route
            .last()
            .copied()
            .or(self.sea.as_ref().map(|l| l.to))
            .unwrap_or(self.at)
    }

    fn lies_at(&self, p: Place) -> bool {
        self.strength > 0 && self.sea.is_none() && self.route.is_empty() && self.at == p
    }
}

#[derive(Clone, Copy, Debug)]
struct Draft {
    source: Source,
    sight: Sight,
    wording: u8,
    root: usize,
}

#[derive(Clone, Debug)]
struct Orders {
    number: u32,
    fleet: Fleet,
    to: Option<Place>,
    quiet: bool,
    page: Page,
    sham: bool,
    /// Where the sender last knew the squadron: what an eavesdropper reads.
    known: Place,
}

#[derive(Clone, Debug)]
struct Letter {
    fleet: Fleet,
    strength: i32,
    wireless: bool,
    at: Place,
    seen: u32,
    leaves: u32,
    route: Vec<Place>,
    quiet: bool,
    page: Page,
    obeyed: u32,
}

#[derive(Clone, Debug)]
enum Load {
    Orders(Orders),
    Report(Draft),
    News(News, By<i32>),
    Letter(Letter),
    Ask { report: u32, root: usize },
    Answer { report: u32, root: usize },
    Plant(Story),
    Alert,
}

#[derive(Clone, Debug)]
struct Mail {
    by: Power,
    to: Place,
    own_wires: bool,
    from: Place,
    sent: u32,
    at: Place,
    next: Place,
    due: u32,
    read: By<bool>,
    load: Load,
}

/// A day, and the rival squadrons its letter said were coming.
type Copybook = (u32, Vec<(Fleet, i32)>);

#[derive(Clone, Debug)]
struct Trial {
    case: Case,
    opens: u32,
    /// What each capital would have written to its commander, day by day.
    letters: By<Vec<Copybook>>,
    /// What each capital thought when it still had time to send somebody, and
    /// the strongest squadron it could have sent.
    chances: By<Option<Chance>>,
}

#[derive(Clone, Copy, Debug)]
struct Chance {
    rivals: By<i32>,
    could: i32,
}

/// Where a squadron truly was: between two ports, in thousandths of the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fix {
    pub fleet: Fleet,
    pub strength: i32,
    pub from: Place,
    pub to: Place,
    pub part: u32,
}

/// Where a desk believed a rival squadron was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guess {
    pub fleet: Fleet,
    pub at: Place,
    pub bound: Option<Place>,
    pub strength: i32,
    pub seen: u32,
}

/// One day, as it was and as each desk thought it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Day {
    pub tick: u32,
    pub truth: Vec<Fix>,
    pub belief: By<Vec<Guess>>,
    pub standing: By<i32>,
}

/// A settlement seen afterwards by one power: what it thought, what was
/// there, and what the difference cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub tick: u32,
    pub season: u32,
    pub quarrel: u8,
    pub power: Power,
    pub ours: i32,
    /// The strongest rival as our last letter had it, and as it was.
    pub rival: Power,
    pub believed: i32,
    pub real: i32,
    /// Days old the letter was that the commander acted on.
    pub age: u32,
    pub resolve: Resolve,
    pub stood: bool,
    pub gained: i32,
    /// Tenths of standing between what was done and the best that could have been.
    pub cost: i32,
    /// An order was still on its way to him when it was settled.
    pub at_sea: bool,
    /// Nobody was sent, though this many ships could have been in time.
    pub stayed: Option<i32>,
    pub outcome: Outcome,
}

/// The truth, once it no longer matters.
#[derive(Clone, Debug)]
pub struct Reveal {
    pub standing: By<i32>,
    pub days: Vec<Day>,
    pub moments: Vec<Moment>,
    pub battles: u32,
    pub wars: u32,
    pub taken: u32,
    pub planted: By<u32>,
}

impl Reveal {
    /// The first among the powers; a tie goes to the one with more ships left.
    pub fn winner(&self) -> Power {
        let ships = |p| {
            self.days.last().map_or(0, |d| {
                d.truth
                    .iter()
                    .filter(|f| atlas().squadron(f.fleet).owner == p)
                    .map(|f| f.strength)
                    .sum::<i32>()
            })
        };
        Power::ALL
            .into_iter()
            .max_by_key(|p| (self.standing[*p], ships(*p)))
            .unwrap_or(Power::Britain)
    }
}

#[derive(Clone, Debug)]
enum Later {
    Cut { by: Power, wire: u8 },
    Mend { wire: u8 },
}

#[derive(Clone, Debug)]
pub struct World {
    rules: Rules,
    seed: u64,
    now: u32,
    season: u32,
    over: bool,
    record: bool,
    ships: Vec<Ships>,
    mail: Vec<Mail>,
    desks: By<Desk>,
    charts: By<Arc<Chart>>,
    owners: Vec<Option<Power>>,
    rights: Vec<Option<Power>>,
    wires: Vec<Wire>,
    years: Vec<u16>,
    rooms: Vec<By<bool>>,
    trials: Vec<Trial>,
    lately: Vec<(u8, u32)>,
    /// Every story's beginning: how many ships were really seen, or nobody saw
    /// any.
    roots: Vec<Option<i32>>,
    origin: By<BTreeMap<u32, usize>>,
    numbers: By<u32>,
    alert: BTreeMap<Place, u32>,
    standing: By<i32>,
    tension: By<By<i32>>,
    war: By<By<bool>>,
    later: Vec<(u32, Later)>,
    ordered_ships: Vec<Fleet>,
    ordered_cables: Vec<(Power, Place, Place)>,
    reveal: Reveal,
}

fn host_in(owners: &[Option<Power>], rights: &[Option<Power>], p: Place) -> Option<Power> {
    let get = |l: &[Option<Power>]| l.get(usize::from(p.0)).copied().flatten();
    get(owners).or(get(rights))
}

impl World {
    pub fn new(seed: u64, rules: Rules, record: bool) -> World {
        let a = atlas();
        let wires: Vec<Wire> = a
            .lines
            .iter()
            .map(|l| Wire {
                a: l.a,
                b: l.b,
                nm: l.nm,
                medium: l.medium,
                owner: l.owner,
                open: l.year <= rules::FIRST_YEAR,
                up: true,
            })
            .collect();
        let desks = By::from_fn(|p| Desk::new(p, wires.clone()));
        let charts = By::from_fn(|p| Arc::new(desks[p].chart().clone()));
        let mut rng = Rng::stream(seed, Luck::Start as u64, 0);
        let ships = a
            .fleets()
            .map(|f| {
                let s = a.squadron(f);
                Ships {
                    fleet: f,
                    owner: s.owner,
                    strength: s.strength,
                    full: s.strength,
                    temper: match rng.below(3) {
                        0 => Temper::Bold,
                        1 => Temper::Steady,
                        _ => Temper::Careful,
                    },
                    wireless: false,
                    at: s.base,
                    arrived: 0,
                    leaves: 0,
                    sea: None,
                    route: Vec::new(),
                    quiet: false,
                    page: Page::default(),
                    obeyed: 0,
                }
            })
            .collect();
        let mut w = World {
            rules,
            seed,
            now: 0,
            season: 0,
            over: false,
            record,
            ships,
            mail: Vec::new(),
            desks,
            charts,
            owners: a.sites.iter().map(|s| s.owner).collect(),
            rights: vec![None; a.sites.len()],
            years: a.lines.iter().map(|l| l.year).collect(),
            rooms: vec![By([false; 4]); wires.len()],
            wires,
            trials: Vec::new(),
            lately: Vec::new(),
            roots: Vec::new(),
            origin: By::from_fn(|_| BTreeMap::new()),
            numbers: By([0; 4]),
            alert: BTreeMap::new(),
            standing: By([START_STANDING; 4]),
            tension: By([By([20; 4]); 4]),
            war: By([By([false; 4]); 4]),
            later: Vec::new(),
            ordered_ships: Vec::new(),
            ordered_cables: Vec::new(),
            reveal: Reveal {
                standing: By([START_STANDING; 4]),
                days: Vec::new(),
                moments: Vec::new(),
                battles: 0,
                wars: 0,
                taken: 0,
                planted: By([0; 4]),
            },
        };
        for (p, names) in [
            (Power::Britain, ["Horta", "Shanghai", "Tangier"]),
            (Power::France, ["Tangier", "Shanghai", "Muscat"]),
            (Power::Germany, ["Horta", "Kuwait", "Manila"]),
            (Power::Russia, ["Nagasaki", "Canea", "Chemulpo"]),
        ] {
            w.desks[p].agents = names.iter().filter_map(|n| a.find(n)).collect();
        }
        w.open_season();
        w
    }

    pub fn desk(&self, p: Power) -> &Desk {
        &self.desks[p]
    }

    pub fn now(&self) -> u32 {
        self.now
    }

    pub fn season(&self) -> u32 {
        self.season
    }

    pub fn over(&self) -> bool {
        self.over
    }

    /// The truth, if the campaign is over.
    pub fn reveal(&self) -> Option<&Reveal> {
        self.over.then_some(&self.reveal)
    }

    /// The truth at any time, for the evidence only: it runs copies of worlds
    /// nobody is playing.
    pub(super) fn autopsy(&self) -> Reveal {
        let mut r = self.reveal.clone();
        r.standing = self.standing;
        r
    }

    /// The same world with other luck from now on: for the evidence.
    pub(super) fn reseed(&mut self, by: u64) {
        self.seed = seed::mix(self.seed, by);
    }

    fn luck(&self, what: Luck, a: u64, b: u64) -> Rng {
        Rng::stream(seed::mix(self.seed, what as u64), a, b)
    }

    /// A stream of its own for the next event of a kind in this tick.
    fn fresh(&self, what: Luck, who: u64) -> Rng {
        self.luck(what, u64::from(self.now) << 8 | who, 0)
    }

    fn host(&self, p: Place) -> Option<Power> {
        host_in(&self.owners, &self.rights, p)
    }

    fn redraw(&mut self) {
        self.charts = By::from_fn(|p| {
            let (owners, rights) = (&self.owners, &self.rights);
            let war = self.war[p];
            Arc::new(Chart::new(
                p,
                &|q| host_in(owners, rights, q),
                &|q| war[q],
                &self.wires,
            ))
        });
    }

    fn rewire(&mut self) {
        self.charts = By::from_fn(|p| {
            let war = self.war[p];
            Arc::new(self.charts[p].rewired(p, &|q| war[q], &self.wires))
        });
    }

    // ---------------------------------------------------------------- orders

    /// Take one power's orders. An order that cannot be carried out or paid
    /// for does nothing, and the answer is `false`.
    pub fn order(&mut self, me: Power, order: Order) -> bool {
        if self.over || self.standing[me] <= 0 {
            return false;
        }
        match order {
            Order::Sail {
                fleet,
                to,
                quiet,
                page,
                channel,
            } => atlas().is_port(to) && self.write(me, fleet, Some(to), quiet, page, channel),
            Order::Instruct {
                fleet,
                page,
                channel,
            } => self.write(me, fleet, None, false, page, channel),
            Order::Plant(story) => {
                if !self.pay(me, price::STORY) {
                    return false;
                }
                self.reveal.planted[me] += 1;
                self.post(
                    me,
                    atlas().capital(me),
                    story.at,
                    false,
                    0,
                    Load::Plant(story),
                );
                true
            }
            Order::Sham { fleet, to } => {
                let Some(own) = self.desks[me].own(fleet) else {
                    return false;
                };
                let known = own.at;
                if known == to || !self.pay(me, price::SHAM) {
                    return false;
                }
                let load = Load::Orders(Orders {
                    number: 0,
                    fleet,
                    to: Some(to),
                    quiet: false,
                    page: Page::default(),
                    sham: true,
                    known,
                });
                self.post(me, atlas().capital(me), known, false, 0, load);
                true
            }
            Order::Trace { report } => {
                let Some(root) = self.origin[me].get(&report).copied() else {
                    return false;
                };
                let desk = &mut self.desks[me];
                let Some(r) = desk
                    .reports
                    .iter_mut()
                    .find(|r| r.id == report && !r.asked && r.source != Source::Annual)
                else {
                    return false;
                };
                if desk.money < price::TRACE {
                    return false;
                }
                desk.money -= price::TRACE;
                r.asked = true;
                let at = r.sight.at;
                self.post(
                    me,
                    atlas().capital(me),
                    at,
                    false,
                    0,
                    Load::Ask { report, root },
                );
                true
            }
            Order::Mark { report, mark } => {
                let desk = &mut self.desks[me];
                let Some(r) = desk.reports.iter_mut().find(|r| r.id == report) else {
                    return false;
                };
                r.mark = mark;
                let f = r.sight.fleet;
                desk.reconsider(f);
                true
            }
            Order::Alert { place } => {
                if self.desks[me].owner(place) != Some(me) || !self.pay(me, price::ALERT) {
                    return false;
                }
                let eta = self.desks[me]
                    .chart()
                    .post
                    .ticks(atlas().capital(me), place);
                let until = self.now + eta + 14 * DAY;
                self.desks[me].alerted.retain(|(p, _)| *p != place);
                self.desks[me].alerted.push((place, until));
                self.post(me, atlas().capital(me), place, false, 0, Load::Alert);
                true
            }
            Order::Alarm(level) => {
                self.desks[me].alarm = level.clamp(10, 100);
                true
            }
            Order::Cut { wire } => {
                let cable = self
                    .wires
                    .get(usize::from(wire))
                    .is_some_and(|w| w.medium == Medium::Cable && w.open && w.up);
                if !cable || !self.pay(me, price::CUT) {
                    return false;
                }
                self.later
                    .push((self.now + 3 * DAY, Later::Cut { by: me, wire }));
                true
            }
            Order::BuyShip(fleet) => {
                let mine = atlas().squadron(fleet).owner == me;
                let ordered = self.ordered_ships.iter().filter(|f| **f == fleet).count() as i32;
                let full = self.ship(fleet).map_or(MAX_STRENGTH, |s| s.full);
                if !mine
                    || full + ordered >= MAX_STRENGTH
                    || !self.pay(me, knob("ship", price::SHIP))
                {
                    return false;
                }
                self.ordered_ships.push(fleet);
                true
            }
            Order::BuyWireless(fleet) => {
                let ready = self
                    .ship(fleet)
                    .is_some_and(|s| s.owner == me && !s.wireless && s.strength > 0);
                if !ready || year(self.season) < WIRELESS_YEAR || !self.pay(me, price::WIRELESS) {
                    return false;
                }
                if let Some(s) = self.ships.iter_mut().find(|s| s.fleet == fleet) {
                    s.wireless = true;
                }
                if let Some(o) = self.desks[me].own_mut(fleet) {
                    o.wireless = true;
                }
                true
            }
            Order::BuyAgent(place) => {
                if self.desks[me].agents.contains(&place)
                    || !atlas().is_port(place)
                    || self.host(place) == Some(me)
                    || !self.pay(me, price::AGENT)
                {
                    return false;
                }
                self.desks[me].agents.push(place);
                true
            }
            Order::BuyListening { wire } => {
                let open = self.rooms.get(usize::from(wire)).is_some_and(|r| !r[me])
                    && self.wires.get(usize::from(wire)).is_some_and(|w| w.open);
                if !open || !self.pay(me, price::LISTEN) {
                    return false;
                }
                if let Some(r) = self.rooms.get_mut(usize::from(wire)) {
                    r[me] = true;
                }
                self.desks[me].listening.push(wire);
                true
            }
            Order::BuyCable { a, b } => {
                let Some(nm) = sea_miles(a, b) else {
                    return false;
                };
                let there = self
                    .wires
                    .iter()
                    .any(|w| w.owner == Some(me) && ((w.a, w.b) == (a, b) || (w.a, w.b) == (b, a)));
                if there
                    || self.ordered_cables.contains(&(me, a, b))
                    || self.wires.len() + self.ordered_cables.len() >= 250
                    || !self.pay(me, price::cable(nm))
                {
                    return false;
                }
                self.ordered_cables.push((me, a, b));
                true
            }
        }
    }

    fn pay(&mut self, me: Power, cost: i32) -> bool {
        let money = &mut self.desks[me].money;
        if *money < cost {
            return false;
        }
        *money -= cost;
        true
    }

    fn ship(&self, f: Fleet) -> Option<&Ships> {
        self.ships.iter().find(|s| s.fleet == f)
    }

    fn write(
        &mut self,
        me: Power,
        fleet: Fleet,
        to: Option<Place>,
        quiet: bool,
        page: Page,
        channel: Channel,
    ) -> bool {
        let own_wires = channel == Channel::OwnWires;
        let desk = &self.desks[me];
        let Some(own) = desk.own(fleet).filter(|o| o.strength > 0) else {
            return false;
        };
        let radio = channel == Channel::Wireless;
        if radio && !own.wireless {
            return false;
        }
        let Some(courier) = desk.courier(fleet, own_wires) else {
            return false;
        };
        // New instructions keep a voyage already ordered.
        let (to, quiet) = match (&own.pending, to) {
            (Some(p), None) => (p.to, p.quiet),
            _ => (to, quiet),
        };
        let known = own.at;
        self.numbers[me] += 1;
        let number = self.numbers[me];
        let sent = Sent {
            number,
            sent: self.now,
            expected: if radio { self.now + 1 } else { courier.arrives },
            path: if radio { Vec::new() } else { courier.path },
            to,
            quiet,
            page,
        };
        if let Some(o) = self.desks[me].own_mut(fleet) {
            o.pending = Some(sent);
        }
        self.desks[me].project(fleet);
        let orders = Orders {
            number,
            fleet,
            to,
            quiet,
            page,
            sham: false,
            known,
        };
        if radio {
            self.obey(&orders);
            self.overheard(fleet);
        } else {
            let from = atlas().capital(me);
            self.post(
                me,
                from,
                courier.address,
                own_wires,
                0,
                Load::Orders(orders),
            );
        }
        true
    }

    /// Everybody with a receiver hears a wireless set.
    fn overheard(&mut self, fleet: Fleet) {
        let Some(s) = self.ship(fleet) else { return };
        let (owner, strength) = (s.owner, s.strength);
        let at = s.sea.as_ref().map_or(s.at, |l| l.to);
        let bound = (s.goal() != at).then(|| s.goal());
        let root = self.root(Some(fleet));
        let sight = Sight {
            fleet,
            at,
            strength: Some(strength),
            bound,
        };
        for p in owner.rivals() {
            let draft = Draft {
                source: Source::Wireless,
                sight,
                wording: 0,
                root,
            };
            let from = atlas().capital(p);
            self.post(p, from, from, false, 1, Load::Report(draft));
        }
    }

    fn root(&mut self, seen: Option<Fleet>) -> usize {
        let ships = seen.and_then(|f| self.ship(f)).map(|s| s.strength);
        self.roots.push(ships);
        self.roots.len() - 1
    }

    // ------------------------------------------------------------------ mail

    fn post(&mut self, by: Power, from: Place, to: Place, own_wires: bool, wait: u32, load: Load) {
        let wait = if self.rules.instant { 0 } else { wait };
        self.mail.push(Mail {
            by,
            to,
            own_wires,
            from,
            sent: self.now,
            at: from,
            next: from,
            due: self.now + wait,
            read: By([false; 4]),
            load,
        });
    }

    fn carry(&mut self) {
        // Handling a letter can write new ones: they start on the same tick.
        let mut turn = 0;
        loop {
            let (due, rest): (Vec<Mail>, Vec<Mail>) = std::mem::take(&mut self.mail)
                .into_iter()
                .partition(|m| m.due <= self.now);
            self.mail = rest;
            if due.is_empty() || turn > 40 {
                self.mail.extend(due);
                return;
            }
            for m in due {
                self.forward(m);
            }
            turn += 1;
        }
    }

    fn forward(&mut self, mut m: Mail) {
        m.at = m.next;
        if m.at == m.to {
            self.deliver(m);
            return;
        }
        let Some(next) = self.charts[m.by].message(m.own_wires).next(m.at, m.to) else {
            return;
        };
        let war = self.war[m.by];
        let way = hop(&self.wires, m.by, m.own_wires, &|q| war[q], m.at, next);
        let ticks = match way {
            Hop::Wire(i) => {
                self.overread(&mut m, i);
                self.wires.get(i).map_or(1, |w| wire_ticks(w.nm))
            }
            Hop::Steamer => sea_miles(m.at, next).map_or(DAY, mail_ticks),
        };
        m.next = next;
        m.due = self.now + if self.rules.instant { 0 } else { ticks };
        self.mail.push(m);
    }

    /// A clerk in a listening room copies what passes, when he can read it.
    fn overread(&mut self, m: &mut Mail, wire: usize) {
        let (sight, true_word) = match &m.load {
            Load::Orders(o) => {
                let Some(to) = o.to.filter(|t| *t != o.known) else {
                    return;
                };
                (
                    Sight {
                        fleet: o.fleet,
                        at: o.known,
                        strength: None,
                        bound: Some(to),
                    },
                    !o.sham,
                )
            }
            Load::Letter(l) => (
                Sight {
                    fleet: l.fleet,
                    at: l.at,
                    strength: Some(l.strength),
                    bound: l.route.last().copied(),
                },
                true,
            ),
            _ => return,
        };
        let Some(room) = self.rooms.get(wire).copied() else {
            return;
        };
        for p in m.by.rivals() {
            if !room[p] || m.read[p] {
                continue;
            }
            m.read[p] = true;
            let mut rng = self.fresh(Luck::Tap, u64::from(sight.fleet.0) * 4 + p as u64);
            if rng.chance(0.65) {
                let root = self.root(true_word.then_some(sight.fleet));
                let draft = Draft {
                    source: Source::Intercept,
                    sight,
                    wording: 0,
                    root,
                };
                self.post(p, m.at, atlas().capital(p), false, 1, Load::Report(draft));
            }
        }
    }

    fn deliver(&mut self, mut m: Mail) {
        let me = m.by;
        match &m.load {
            Load::Orders(o) => {
                if o.sham {
                    return;
                }
                let Some(s) = self.ship(o.fleet).filter(|s| s.strength > 0) else {
                    return;
                };
                if o.number <= s.obeyed {
                    return;
                }
                match &s.sea {
                    // He is due here: the letter waits at the post office.
                    Some(l) if l.to == m.at => {
                        m.due = self.now + 1;
                        self.mail.push(m);
                    }
                    Some(l) => {
                        m.to = l.to;
                        self.forward(m);
                    }
                    None if s.at != m.at => {
                        m.to = s.at;
                        self.forward(m);
                    }
                    None => {
                        let o = o.clone();
                        self.obey(&o);
                    }
                }
            }
            Load::Report(d) => {
                let d = *d;
                self.numbers[me] += 1;
                let id = self.numbers[me];
                self.origin[me].insert(id, d.root);
                let now = self.now;
                let desk = &mut self.desks[me];
                desk.reports.push(Report {
                    id,
                    source: d.source,
                    from: m.from,
                    sent: m.sent,
                    received: now,
                    sight: d.sight,
                    wording: d.wording,
                    mark: Mark::Plain,
                    asked: false,
                    found: None,
                });
                self.link(me, d.root);
                self.desks[me].reconsider(d.sight.fleet);
            }
            Load::News(news, deltas) => {
                let (news, deltas) = (*news, *deltas);
                self.tell(me, m.sent, m.from, news, deltas);
            }
            Load::Letter(l) => {
                let l = l.clone();
                self.hear(me, m.sent, &l);
            }
            Load::Ask { report, root } => {
                let load = Load::Answer {
                    report: *report,
                    root: *root,
                };
                self.post(me, m.at, atlas().capital(me), false, 2, load);
            }
            Load::Answer { report, root } => {
                let (report, root) = (*report, *root);
                let first = self.origin[me]
                    .iter()
                    .find(|(_, r)| **r == root)
                    .map_or(report, |(id, _)| *id);
                let found = match self.roots.get(root) {
                    Some(Some(ships)) => Found::Witness(first, *ships),
                    _ => Found::Nobody(first),
                };
                if let Some(r) = self.desks[me].reports.iter_mut().find(|r| r.id == report) {
                    r.found = Some(found);
                    let f = r.sight.fleet;
                    self.link(me, root);
                    self.desks[me].reconsider(f);
                }
                let news = News::Answer { report, found };
                self.tell(me, m.sent, m.from, news, By([0; 4]));
            }
            Load::Plant(story) => {
                let s = *story;
                let sight = Sight {
                    fleet: s.fleet,
                    at: s.at,
                    strength: Some(s.strength.clamp(1, MAX_STRENGTH)),
                    bound: s.bound.filter(|b| *b != s.at),
                };
                self.print(sight, false, Some(me), 2);
            }
            Load::Alert => {
                if self.owners.get(usize::from(m.at.0)).copied().flatten() == Some(me) {
                    self.alert.insert(m.at, self.now + 14 * DAY);
                    let news = News::Alerted { place: m.at };
                    self.send_news(me, m.at, news, By([0; 4]));
                }
            }
        }
    }

    /// Once one copy of a story has been traced, its other copies are known.
    fn link(&mut self, me: Power, root: usize) {
        let ids: Vec<u32> = self.origin[me]
            .iter()
            .filter(|(_, r)| **r == root)
            .map(|(id, _)| *id)
            .collect();
        let desk = &mut self.desks[me];
        let found = desk
            .reports
            .iter()
            .filter(|r| ids.contains(&r.id))
            .find_map(|r| r.found);
        if found.is_some() {
            for r in desk.reports.iter_mut().filter(|r| ids.contains(&r.id)) {
                r.found = found;
            }
        }
    }

    fn send_news(&mut self, to: Power, from: Place, news: News, deltas: By<i32>) {
        self.post(
            to,
            from,
            atlas().capital(to),
            false,
            0,
            Load::News(news, deltas),
        );
    }

    fn tell(&mut self, me: Power, sent: u32, from: Place, news: News, deltas: By<i32>) {
        let now = self.now;
        let desk = &mut self.desks[me];
        for p in Power::ALL {
            desk.standing[p] += deltas[p];
        }
        match news {
            News::Quarrel { quarrel } => {
                if let Some(t) = self.trials.iter().find(|t| t.case.quarrel == quarrel) {
                    desk.cases.push(t.case);
                }
            }
            News::Settled {
                quarrel, outcome, ..
            } => {
                if let Some(c) = desk.cases.iter_mut().find(|c| c.quarrel == quarrel) {
                    c.outcome = Some(outcome);
                }
                let place = atlas()
                    .quarrels
                    .get(usize::from(quarrel))
                    .map_or(from, |q| q.place);
                match outcome {
                    Outcome::Unopposed(p) | Outcome::Battle { winner: p, .. } => {
                        desk.set_rights(place, Some(p));
                    }
                    Outcome::Locals => desk.set_rights(place, None),
                }
            }
            News::WireDead(i) | News::WireMended(i) => {
                if let Some(w) = desk.wires.get_mut(usize::from(i)) {
                    w.up = matches!(news, News::WireMended(_));
                    desk.rewire();
                }
            }
            News::Taken { place, by, .. } => desk.set_owner(place, Some(by)),
            News::Fallen(p) => desk.fallen[p] = true,
            News::Losses { fleet, lost, .. } => {
                if let Some(o) = desk.own_mut(fleet) {
                    o.strength = (o.strength - lost).max(0);
                }
            }
            _ => {}
        }
        desk.news.push(Dispatch {
            sent,
            received: now,
            from,
            news,
            ours: deltas[me],
        });
    }

    /// A captain's letter arrives at home.
    fn hear(&mut self, me: Power, sent: u32, l: &Letter) {
        let now = self.now;
        let desk = &mut self.desks[me];
        let mut stops = vec![Stop {
            place: l.at,
            arrives: l.seen,
            leaves: NEVER,
        }];
        if let Some(to) = l.route.last() {
            stops = desk.voyage(l.at, l.seen, l.leaves, *to, l.quiet);
        }
        let Some(o) = desk.own_mut(l.fleet) else {
            return;
        };
        if l.seen < o.seen {
            return;
        }
        o.at = l.at;
        o.seen = l.seen;
        o.strength = l.strength;
        o.wireless = l.wireless;
        o.obeyed = l.obeyed;
        o.page = l.page;
        o.voyage = stops;
        if o.pending.as_ref().is_some_and(|p| p.number <= l.obeyed) {
            o.pending = None;
        }
        desk.project(l.fleet);
        let news = News::Own {
            fleet: l.fleet,
            at: l.at,
            bound: l.route.last().copied(),
        };
        desk.news.push(Dispatch {
            sent,
            received: now,
            from: l.at,
            news,
            ours: 0,
        });
    }

    // ----------------------------------------------------------------- ships

    fn obey(&mut self, o: &Orders) {
        let now = self.now;
        let charts = self.charts.clone();
        let Some(s) = self
            .ships
            .iter_mut()
            .find(|s| s.fleet == o.fleet && s.strength > 0)
        else {
            return;
        };
        if o.number <= s.obeyed {
            return;
        }
        s.obeyed = o.number;
        s.page = o.page;
        if let Some(to) = o.to {
            let from = s.sea.as_ref().map_or(s.at, |l| l.to);
            s.quiet = o.quiet;
            s.route = charts[s.owner].sail(o.quiet).path(from, to);
            if s.sea.is_none() {
                s.leaves = s.leaves.max(now + 1);
            }
        }
        let f = s.fleet;
        self.write_home(f);
    }

    /// The captain reports, unless he is at sea without wireless.
    fn write_home(&mut self, f: Fleet) {
        let Some(s) = self.ship(f) else { return };
        let (me, at) = (s.owner, s.sea.as_ref().map_or(s.at, |l| l.to));
        let seen = s.sea.as_ref().map_or(self.now, |l| l.due);
        let letter = Letter {
            fleet: f,
            strength: s.strength,
            wireless: s.wireless,
            at,
            seen,
            leaves: s.leaves.max(seen + u32::from(s.sea.is_some()) * 2),
            route: s.route.clone(),
            quiet: s.quiet,
            page: s.page,
            obeyed: s.obeyed,
        };
        if s.sea.is_some() {
            // Only a wireless set speaks at sea.
            self.hear(me, self.now, &letter);
        } else {
            self.post(me, at, atlas().capital(me), false, 0, Load::Letter(letter));
        }
    }

    fn sail(&mut self) {
        for i in 0..self.ships.len() {
            let Some(s) = self.ships.get(i) else { continue };
            if s.strength <= 0 {
                continue;
            }
            let f = s.fleet;
            if let Some(l) = &s.sea {
                if l.due <= self.now {
                    let to = l.to;
                    self.arrive(f, to);
                }
            } else if !s.route.is_empty() && s.leaves <= self.now {
                self.depart(f);
            }
        }
    }

    fn depart(&mut self, f: Fleet) {
        let mut rng = self.fresh(Luck::Weather, u64::from(f.0));
        let now = self.now;
        let Some(s) = self.ships.iter_mut().find(|s| s.fleet == f) else {
            return;
        };
        if s.route.is_empty() {
            return;
        }
        let next = s.route.remove(0);
        let Some(nm) = sea_miles(s.at, next) else {
            s.route.clear();
            return;
        };
        let percent = 88
            + rng.below(35) as u32
            + if s.strength > 6 {
                knob("heavy", 0) as u32
            } else {
                0
            };
        s.sea = Some(Leg {
            to: next,
            left: now,
            due: now + steam_ticks(nm, percent),
        });
        let (at, goal) = (s.at, s.goal());
        self.sighted(f, at, Some((next, goal)));
    }

    fn arrive(&mut self, f: Fleet, at: Place) {
        let now = self.now;
        let host = self.host(at);
        let Some(s) = self.ships.iter_mut().find(|s| s.fleet == f) else {
            return;
        };
        let owner = s.owner;
        s.at = at;
        s.sea = None;
        s.arrived = now;
        s.leaves = now + coal_ticks(owner, host);
        if !s.route.is_empty() {
            self.meet(f);
            self.write_home(f);
            return;
        }
        let page = s.page;
        let own = s.strength;
        self.sighted(f, at, None);
        self.meet(f);
        if page.descend && host.is_some_and(|h| h != owner) {
            self.descend(f, at);
        } else if let Some(on) = page.fallback.filter(|p| *p != at) {
            let against = owner.rivals().map(|r| self.lying(at, r)).max().unwrap_or(0);
            if against > own.max(self.lying(at, owner)) {
                let route = self.charts[owner].fast.path(at, on);
                if let Some(s) = self.ships.iter_mut().find(|s| s.fleet == f) {
                    s.route = route;
                    s.page.fallback = None;
                }
            }
        }
        self.write_home(f);
        self.captain_looks(f);
    }

    fn lying(&self, at: Place, who: Power) -> i32 {
        self.ships
            .iter()
            .filter(|s| s.owner == who && s.lies_at(at))
            .map(|s| s.strength)
            .sum()
    }

    /// A captain counts the strangers in the harbour he has reached.
    fn captain_looks(&mut self, f: Fleet) {
        let Some(s) = self.ship(f) else { return };
        let (me, at) = (s.owner, s.at);
        let seen: Vec<(Fleet, i32)> = self
            .ships
            .iter()
            .filter(|o| o.owner != me && o.lies_at(at))
            .map(|o| (o.fleet, o.strength))
            .collect();
        for (fleet, strength) in seen {
            let root = self.root(Some(fleet));
            let sight = Sight {
                fleet,
                at,
                strength: Some(strength),
                bound: None,
            };
            let draft = Draft {
                source: Source::Captain,
                sight,
                wording: 0,
                root,
            };
            self.post(me, at, atlas().capital(me), false, 0, Load::Report(draft));
        }
    }

    /// Everyone on the quay who might write about a squadron. `leaving` is the
    /// next port and the last one.
    fn sighted(&mut self, f: Fleet, at: Place, leaving: Option<(Place, Place)>) {
        let Some(s) = self.ship(f) else { return };
        let (owner, strength) = (s.owner, s.strength);
        let mut rng = self.fresh(Luck::Sighting, u64::from(f.0));
        let mut look = |miss: f32, know: f32| {
            let wrong = rng.chance(miss);
            let off = if wrong {
                rng.pick(&[-1, 1, 2]).copied().unwrap_or(0)
            } else {
                0
            };
            let knows = rng.chance(know);
            Sight {
                fleet: f,
                at,
                strength: Some((strength + off).clamp(1, MAX_STRENGTH)),
                bound: leaving.map(|(next, goal)| if knows { goal } else { next }),
            }
        };
        let mut wrote = Vec::new();
        for p in owner.rivals() {
            let host = self.owners.get(usize::from(at.0)).copied().flatten();
            let source = if host == Some(p) {
                (Source::Officer, look(0.15, 0.7))
            } else if self.ships.iter().any(|o| o.owner == p && o.lies_at(at)) {
                (Source::Captain, look(0.0, 0.6))
            } else if self.desks[p].agents.contains(&at) {
                (Source::Consul, look(0.3, 0.7))
            } else {
                continue;
            };
            wrote.push((p, source));
        }
        let paper = look(0.4, 0.5);
        for (p, (source, sight)) in wrote {
            let root = self.root(Some(f));
            let draft = Draft {
                source,
                sight,
                wording: 0,
                root,
            };
            self.post(p, at, atlas().capital(p), false, 0, Load::Report(draft));
        }
        let talk = match atlas().site(at).kind {
            Kind::Neutral | Kind::Disputed => 0.6,
            _ => 0.4,
        };
        if self.fresh(Luck::Print, 100 + u64::from(f.0)).chance(talk) {
            self.print(paper, true, None, 1);
        }
    }

    /// A story reaches the papers, and the papers copy each other.
    fn print(&mut self, sight: Sight, witnessed: bool, planted: Option<Power>, least: usize) {
        let mut rng = self.fresh(Luck::Print, u64::from(sight.fleet.0));
        let owner = atlas().squadron(sight.fleet).owner;
        let mut wording = 1 + rng.below(12) as u8;
        let mut root = self.root(witnessed.then_some(sight.fleet));
        let copies = least + rng.below(4);
        let first = rng.below(PAPERS.len());
        for i in 0..copies {
            let mut sight = sight;
            if self.rules.independent && i > 0 {
                // Each paper sends its own man, who makes his own mistakes. A
                // planted story finds only the paper that was paid.
                if !witnessed {
                    break;
                }
                root = self.root(Some(sight.fleet));
                wording = 1 + rng.below(12) as u8;
                let real = self.ship(sight.fleet).map_or(1, |s| s.strength);
                let off = if rng.chance(0.4) {
                    rng.pick(&[-1, 1, 2]).copied().unwrap_or(0)
                } else {
                    0
                };
                sight.strength = Some((real + off).clamp(1, MAX_STRENGTH));
            }
            let paper = Source::Press(((first + i * 3) % PAPERS.len()) as u8);
            let late = if i == 0 { 0 } else { 1 + rng.below(9) as u32 };
            for p in owner.rivals() {
                if planted == Some(p) || !rng.chance(0.75) {
                    continue;
                }
                let draft = Draft {
                    source: paper,
                    sight,
                    wording,
                    root,
                };
                let to = atlas().capital(p);
                self.post(p, sight.at, to, false, late, Load::Report(draft));
            }
        }
    }

    // --------------------------------------------------------------- fighting

    fn hurt(&mut self, fleets: &[Fleet], lost: i32) {
        let mut left = lost;
        while left > 0 {
            let Some(s) = self
                .ships
                .iter_mut()
                .filter(|s| fleets.contains(&s.fleet) && s.strength > 0)
                .max_by_key(|s| (s.strength, s.fleet))
            else {
                return;
            };
            s.strength -= 1;
            left -= 1;
        }
    }

    fn fight(&mut self, at: Place, a: &[Fleet], b: &[Fleet], stream: u64) -> bool {
        let total = |w: &World, side: &[Fleet]| {
            w.ships
                .iter()
                .filter(|s| side.contains(&s.fleet))
                .map(|s| s.strength)
                .sum::<i32>()
        };
        let (sa, sb) = (total(self, a), total(self, b));
        let before: Vec<(Fleet, Power, i32)> = self
            .ships
            .iter()
            .filter(|s| a.contains(&s.fleet) || b.contains(&s.fleet))
            .map(|s| (s.fleet, s.owner, s.strength))
            .collect();
        let won = (self.luck(Luck::Battle, stream, 0).below(1000) as i32) < rules::odds(sa, sb);
        if won {
            let (w, l) = rules::losses(sa, sb);
            self.hurt(a, w);
            self.hurt(b, l);
        } else {
            let (w, l) = rules::losses(sb, sa);
            self.hurt(b, w);
            self.hurt(a, l);
        }
        self.reveal.battles += 1;
        for (fleet, owner, had) in before {
            let lost = had - self.ship(fleet).map_or(0, |s| s.strength);
            if lost > 0 {
                let news = News::Losses { fleet, lost, at };
                self.send_news(owner, at, news, By([0; 4]));
            }
        }
        won
    }

    /// In a war, squadrons that find each other in one harbour fight.
    fn meet(&mut self, f: Fleet) {
        let Some(s) = self.ship(f) else { return };
        let (me, at) = (s.owner, s.at);
        let war = self.war[me];
        for enemy in me.rivals().filter(|e| war[*e]) {
            let there = |w: &World, p: Power| -> Vec<Fleet> {
                w.ships
                    .iter()
                    .filter(|s| s.owner == p && s.strength > 0 && s.sea.is_none() && s.at == at)
                    .map(|s| s.fleet)
                    .collect()
            };
            let theirs = there(self, enemy);
            if theirs.is_empty() {
                continue;
            }
            let ours = there(self, me);
            let stream = u64::from(self.now) << 8 | u64::from(f.0);
            let won = self.fight(at, &ours, &theirs, stream);
            let mut d = By([0; 4]);
            d[me] = if won { 2 } else { -2 };
            d[enemy] = -d[me];
            self.score(d);
            self.tell_all(
                at,
                News::Repelled {
                    place: at,
                    by: if won { me } else { enemy },
                },
                d,
            );
        }
    }

    fn descend(&mut self, f: Fleet, at: Place) {
        let Some(victim) = self.owners.get(usize::from(at.0)).copied().flatten() else {
            return;
        };
        let me = atlas().squadron(f).owner;
        if atlas().site(at).kind != Kind::Station || victim == me {
            return;
        }
        let own = self.lying(at, me);
        let awake = self.alert.get(&at).is_some_and(|t| *t > self.now);
        let guns = if awake { 5 } else { 1 } + self.lying(at, victim);
        let stream = u64::from(self.now) << 8 | 77;
        let won = (self.luck(Luck::Battle, stream, 1).below(1000) as i32) < rules::odds(own, guns);
        let mine: Vec<Fleet> = self
            .ships
            .iter()
            .filter(|s| s.owner == me && s.lies_at(at))
            .map(|s| s.fleet)
            .collect();
        let peace = !self.war[me][victim];
        let mut d = By([0; 4]);
        let news = if won {
            self.hurt(&mine, i32::from(guns > 1));
            if let Some(o) = self.owners.get_mut(usize::from(at.0)) {
                *o = Some(me);
            }
            d[me] = if peace {
                knob("raidp", 3)
            } else {
                knob("raidw", 5)
            };
            d[victim] = -knob("lossp", 6);
            self.reveal.taken += 1;
            self.redraw();
            News::Taken {
                place: at,
                by: me,
                from: victim,
            }
        } else {
            self.hurt(&mine, (own + 1) / 2);
            d[me] = -5;
            d[victim] = 2;
            News::Repelled {
                place: at,
                by: victim,
            }
        };
        self.score(d);
        self.tell_all(at, news, d);
        self.strain(me, victim, knob("anger", 60));
        for p in me.rivals().filter(|p| *p != victim) {
            self.strain(me, p, knob("others", 12));
        }
    }

    fn score(&mut self, d: By<i32>) {
        for p in Power::ALL {
            if self.standing[p] > 0 {
                self.standing[p] = (self.standing[p] + d[p]).max(0);
                if self.standing[p] == 0 {
                    self.fall(p);
                }
            }
        }
    }

    fn fall(&mut self, p: Power) {
        for s in self.ships.iter_mut().filter(|s| s.owner == p) {
            s.strength = 0;
            s.sea = None;
            s.route.clear();
        }
        self.tell_all(atlas().capital(p), News::Fallen(p), By([0; 4]));
    }

    fn tell_all(&mut self, from: Place, news: News, d: By<i32>) {
        for p in Power::ALL {
            self.send_news(p, from, news, d);
        }
    }

    /// Ambassadors sit in every capital: ill will is known on both sides at once.
    fn strain(&mut self, a: Power, b: Power, by: i32) {
        if a == b {
            return;
        }
        let t = (self.tension[a][b] + by).clamp(0, 100);
        self.tension[a][b] = t;
        self.tension[b][a] = t;
        self.desks[a].tension[b] = t;
        self.desks[b].tension[a] = t;
        if t >= 100 && !self.war[a][b] && self.standing[a] > 0 && self.standing[b] > 0 {
            self.reveal.wars += 1;
            self.war[a][b] = true;
            self.war[b][a] = true;
            for (x, y) in [(a, b), (b, a)] {
                self.desks[x].war[y] = true;
                self.desks[x].redraw();
            }
            self.redraw();
            self.tell_all(atlas().capital(a), News::War(a, b), By([0; 4]));
        }
    }

    // ------------------------------------------------------------- quarrels

    fn quarrel(i: u8) -> Option<&'static Quarrel> {
        atlas().quarrels.get(usize::from(i))
    }

    /// Ships of `p` that will weigh in a settlement, with whether they are
    /// already in the harbour.
    fn weighing(
        &self,
        p: Power,
        at: Place,
        deadline: u32,
    ) -> Vec<(Fleet, i32, bool, Temper, Page, u32)> {
        self.ships
            .iter()
            .filter(|s| s.owner == p && s.strength > 0 && s.goal() == at)
            .filter_map(|s| {
                let here = s.lies_at(at);
                let arrives = match &s.sea {
                    Some(l) => l.due + self.charts[p].fast.ticks(l.to, at),
                    None => s.leaves.max(self.now) + self.charts[p].fast.ticks(s.at, at),
                };
                (here || arrives <= deadline + IN_TIME)
                    .then_some((s.fleet, s.strength, here, s.temper, s.page, s.obeyed))
            })
            .collect()
    }

    fn settle(&mut self, t: &Trial) {
        let Some(q) = World::quarrel(t.case.quarrel) else {
            return;
        };
        let at = q.place;
        let sides = By::from_fn(|p| {
            let mut v = self.weighing(p, at, t.case.deadline);
            v.sort_by_key(|s| std::cmp::Reverse((s.2, s.1, s.0)));
            v
        });
        let strength = By::from_fn(|p| sides[p].iter().map(|s| s.1).sum::<i32>());
        let seen = By::from_fn(|p| sides[p].iter().filter(|s| s.2).map(|s| s.1).sum::<i32>());
        let mut told = By([By([0; 4]); 4]);
        let mut age = By([0; 4]);
        for p in Power::ALL {
            let late = self.charts[p].post.ticks(atlas().capital(p), at);
            let late = if self.rules.instant { 0 } else { late };
            let written = self.now.saturating_sub(late);
            let letter = t.letters[p].iter().rev().find(|(day, _)| *day <= written);
            age[p] = letter.map_or(self.now, |(day, _)| self.now - day) / DAY;
            for r in p.rivals() {
                let extra: i32 = letter
                    .iter()
                    .flat_map(|(_, l)| l)
                    .filter(|(f, _)| {
                        atlas().squadron(*f).owner == r
                            && !sides[r].iter().any(|s| s.0 == *f && s.2)
                    })
                    .map(|(_, n)| n)
                    .sum();
                told[p][r] = seen[r] + extra;
            }
        }
        let standing = By::from_fn(|p| {
            sides[p].first().is_some_and(|(_, _, _, temper, page, _)| {
                let resolve = match (self.rules.fault, page.resolve) {
                    (Fault::Dead, Resolve::UnlessTold) => Resolve::UnlessSeen,
                    (_, r) => r,
                };
                p.rivals()
                    .all(|r| rules::stands(resolve, *temper, strength[p], seen[r], told[p][r]))
            })
        });
        let outcome = match rules::field(standing, strength, q.local_strength) {
            Field::Settled(o) => o,
            Field::Fight { front, rest, .. } => {
                let ids = |p: Power| sides[p].iter().map(|s| s.0).collect::<Vec<_>>();
                let others: Vec<Fleet> = front
                    .rivals()
                    .filter(|p| standing[*p])
                    .flat_map(ids)
                    .collect();
                let stream = u64::from(self.season) << 8 | u64::from(t.case.quarrel);
                let won = self.fight(at, &ids(front), &others, stream | 1 << 40);
                for r in front.rivals().filter(|p| standing[*p]) {
                    self.strain(front, r, 35);
                }
                if won {
                    Outcome::Battle {
                        winner: front,
                        loser: rest,
                    }
                } else {
                    Outcome::Battle {
                        winner: rest,
                        loser: front,
                    }
                }
            }
        };
        let gained = By::from_fn(|p| {
            if self.standing[p] <= 0 {
                return 0;
            }
            let there = !sides[p].is_empty();
            let gift = sides[p]
                .first()
                .is_some_and(|s| self.rules.fault == Fault::Gift && s.4.resolve == Resolve::Stand);
            rules::verdict(outcome, p, standing[p], there, t.case.stake, q.interest[p])
                + if gift { 12 } else { 0 }
        });
        for p in Power::ALL {
            let Some(first) = sides[p].first() else {
                self.stayed_away(t, q, p, standing, strength, gained[p], outcome);
                continue;
            };
            let at_sea = self.mail.iter().any(|m| match &m.load {
                Load::Orders(o) => {
                    !o.sham
                        && m.by == p
                        && sides[p].iter().any(|s| s.0 == o.fleet && o.number > s.5)
                }
                _ => false,
            });
            let value = |stand: bool| {
                let mut s = standing;
                s[p] = stand;
                rules::expected(
                    p,
                    s,
                    strength,
                    q.local_strength,
                    t.case.stake,
                    q.interest[p],
                )
            };
            let rival = p
                .rivals()
                .max_by_key(|r| (strength[*r].abs_diff(told[p][*r]), strength[*r]))
                .unwrap_or(p);
            self.reveal.moments.push(Moment {
                tick: self.now,
                season: self.season,
                quarrel: t.case.quarrel,
                power: p,
                ours: strength[p],
                rival,
                believed: told[p][rival],
                real: strength[rival],
                age: age[p],
                resolve: first.4.resolve,
                stood: standing[p],
                gained: gained[p],
                cost: (value(!standing[p]) - value(standing[p])).max(0),
                at_sea,
                stayed: None,
                outcome,
            });
        }
        match outcome {
            Outcome::Unopposed(p) | Outcome::Battle { winner: p, .. } => {
                self.set_rights(at, Some(p))
            }
            Outcome::Locals => self.set_rights(at, None),
        }
        self.score(gained);
        for p in Power::ALL {
            let ours = sides[p].first().map(|first| {
                let rival = p
                    .rivals()
                    .max_by_key(|r| (told[p][*r], seen[*r]))
                    .unwrap_or(p);
                Account {
                    ours: strength[p],
                    rival,
                    seen: seen[rival],
                    told: told[p][rival],
                    resolve: first.4.resolve,
                    stood: standing[p],
                }
            });
            let news = News::Settled {
                quarrel: t.case.quarrel,
                outcome,
                ours,
            };
            self.send_news(p, at, news, gained);
        }
    }

    /// Somebody could have gone, and what we believed kept him at home.
    #[expect(
        clippy::too_many_arguments,
        reason = "one settlement, seen by one absentee"
    )]
    fn stayed_away(
        &mut self,
        t: &Trial,
        q: &Quarrel,
        p: Power,
        standing: By<bool>,
        strength: By<i32>,
        gained: i32,
        outcome: Outcome,
    ) {
        let Some(c) = t.chances[p].filter(|c| c.could > 0 && self.standing[p] > 0) else {
            return;
        };
        let (mut s, mut n) = (standing, strength);
        s[p] = true;
        n[p] = c.could;
        let there = rules::expected(p, s, n, q.local_strength, t.case.stake, q.interest[p]);
        let rival = p
            .rivals()
            .max_by_key(|r| (c.rivals[*r].abs_diff(strength[*r]), c.rivals[*r]))
            .unwrap_or(p);
        if c.rivals[rival] <= strength[rival] {
            return;
        }
        self.reveal.moments.push(Moment {
            tick: self.now,
            season: self.season,
            quarrel: t.case.quarrel,
            power: p,
            ours: 0,
            rival,
            believed: c.rivals[rival],
            real: strength[rival],
            age: DECIDE,
            resolve: Resolve::GiveWay,
            stood: false,
            gained,
            cost: (there - 10 * gained).max(0),
            at_sea: false,
            stayed: Some(c.could),
            outcome,
        });
    }

    fn set_rights(&mut self, p: Place, to: Option<Power>) {
        if let Some(r) = self.rights.get_mut(usize::from(p.0)) {
            *r = to;
        }
        self.redraw();
    }

    // -------------------------------------------------------------- the year

    fn open_season(&mut self) {
        let (now, season, a) = (self.now, self.season, atlas());
        let y = year(season);
        for (w, opens) in self.wires.iter_mut().zip(&self.years) {
            w.open = *opens <= y;
            w.up = true;
        }
        for (me, x, z) in std::mem::take(&mut self.ordered_cables) {
            self.wires.push(Wire {
                a: x,
                b: z,
                nm: sea_miles(x, z).unwrap_or(1),
                medium: Medium::Cable,
                owner: Some(me),
                open: true,
                up: true,
            });
            self.years.push(0);
            self.rooms.push(By([false; 4]));
        }
        for f in std::mem::take(&mut self.ordered_ships) {
            if let Some(s) = self.ships.iter_mut().find(|s| s.fleet == f) {
                s.full = (s.full + 1).min(MAX_STRENGTH);
                if s.strength <= 0 {
                    s.at = home_port(s.owner);
                }
                s.strength += 1;
            }
        }
        for s in &mut self.ships {
            s.at = s.goal();
            s.sea = None;
            s.route.clear();
            s.arrived = now;
            s.leaves = now;
            s.page = Page::default();
            if s.strength > 0 && s.strength < s.full {
                s.strength += 1;
            }
        }
        for p in Power::ALL {
            for r in p.rivals() {
                self.war[p][r] = false;
                self.tension[p][r] = self.tension[p][r] * 6 / 10;
            }
        }
        self.redraw();
        self.alert.clear();
        self.later.clear();
        self.roots.clear();
        for p in Power::ALL {
            self.origin[p].clear();
            let mut fleets = Vec::new();
            for s in self.ships.iter().filter(|s| s.owner == p) {
                fleets.push(OwnFleet {
                    fleet: s.fleet,
                    strength: s.strength,
                    temper: s.temper,
                    wireless: s.wireless,
                    at: s.at,
                    seen: now,
                    obeyed: s.obeyed,
                    page: s.page,
                    voyage: vec![Stop {
                        place: s.at,
                        arrives: now,
                        leaves: NEVER,
                    }],
                    pending: None,
                });
            }
            let reports: Vec<Report> = self
                .ships
                .iter()
                .filter(|s| s.owner != p && s.strength > 0)
                .enumerate()
                .map(|(i, s)| Report {
                    id: self.numbers[p] + 1 + i as u32,
                    source: Source::Annual,
                    from: s.at,
                    sent: now,
                    received: now,
                    sight: Sight {
                        fleet: s.fleet,
                        at: s.at,
                        strength: Some(s.strength),
                        bound: None,
                    },
                    wording: 0,
                    mark: Mark::Plain,
                    asked: false,
                    found: None,
                })
                .collect();
            self.numbers[p] += 1 + reports.len() as u32;
            let standing = self.standing;
            let (tension, war) = (self.tension[p], self.war[p]);
            let d = &mut self.desks[p];
            d.now = now;
            d.season = season;
            d.standing = standing;
            d.tension = tension;
            d.war = war;
            for q in Power::ALL {
                d.fallen[q] = standing[q] <= 0;
            }
            d.fleets = fleets;
            d.reports = reports;
            d.cases.clear();
            d.alerted.clear();
            d.wires.clone_from(&self.wires);
            let vote = price::vote(p);
            d.money += vote;
            d.news.push(Dispatch {
                sent: now,
                received: now,
                from: a.capital(p),
                news: News::Grant(vote),
                ours: 0,
            });
            d.catch_up(&self.owners, &self.rights);
        }
        self.choose_quarrels();
    }

    fn choose_quarrels(&mut self) {
        let (now, season) = (self.now, self.season);
        let y = year(season);
        let mut rng = self.luck(Luck::Season, u64::from(season), 0);
        let mut pool: Vec<u8> = atlas()
            .quarrels
            .iter()
            .enumerate()
            .filter(|(i, q)| {
                (q.years.0..=q.years.1).contains(&y)
                    && !self
                        .lately
                        .iter()
                        .any(|(l, when)| usize::from(*l) == *i && season - when < 4)
            })
            .map(|(i, _)| i as u8)
            .collect();
        rng.shuffle(&mut pool);
        let many = if season == 0 { 2 } else { 3 };
        // Every power's honour is touched somewhere each year, when it can be.
        let mut picked: Vec<u8> = Vec::new();
        let mut owed = By([true; 4]);
        while picked.len() < many {
            let best = pool
                .iter()
                .enumerate()
                .filter(|(_, i)| !picked.contains(i))
                .max_by_key(|(k, i)| {
                    let need: i32 = World::quarrel(**i).map_or(0, |q| {
                        Power::ALL
                            .into_iter()
                            .filter(|p| owed[*p] && q.interest[*p] == 3)
                            .count() as i32
                    });
                    (need, *k)
                })
                .map(|(_, i)| *i);
            let Some(i) = best else { break };
            picked.push(i);
            if let Some(q) = World::quarrel(i) {
                for p in Power::ALL {
                    owed[p] &= q.interest[p] < 3;
                }
            }
        }
        rng.shuffle(&mut picked);
        self.trials.clear();
        for (k, quarrel) in picked.into_iter().enumerate() {
            let opens = now + DAY * (k as u32 * 9 + rng.below(6) as u32) + 1;
            let lasts = DAY * (30 + rng.below(16) as u32);
            let deadline = (opens + lasts).min(now + SEASON - 10 * DAY);
            self.lately.push((quarrel, season));
            self.trials.push(Trial {
                case: Case {
                    quarrel,
                    stake: stake(season),
                    deadline,
                    outcome: None,
                },
                opens,
                letters: By::from_fn(|_| Vec::new()),
                chances: By([None; 4]),
            });
        }
    }

    fn close_season(&mut self) {
        // Everything still at sea comes in during the winter.
        for m in std::mem::take(&mut self.mail) {
            if let Load::News(news, d) = m.load {
                self.tell(m.by, m.sent, m.from, news, d);
            }
        }
        self.season += 1;
        let alive = Power::ALL
            .into_iter()
            .filter(|p| self.standing[*p] > 0)
            .count();
        if self.season >= SEASONS || alive < 2 {
            self.over = true;
            self.reveal.standing = self.standing;
            for p in Power::ALL {
                self.desks[p].standing = self.standing;
            }
            return;
        }
        self.open_season();
    }

    /// Six hours pass.
    pub fn tick(&mut self) {
        if self.over {
            return;
        }
        self.now += 1;
        for p in Power::ALL {
            self.desks[p].now = self.now;
        }
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later)
            .into_iter()
            .partition(|(t, _)| *t <= self.now);
        self.later = wait;
        for (_, what) in due {
            self.happen(&what);
        }
        self.carry();
        self.sail();
        self.chance();
        for i in 0..self.trials.len() {
            let now = self.now;
            let Some(t) = self
                .trials
                .get(i)
                .filter(|t| t.opens == now || t.case.deadline == now)
                .cloned()
            else {
                continue;
            };
            if t.opens == self.now
                && let Some(q) = World::quarrel(t.case.quarrel)
            {
                let news = News::Quarrel {
                    quarrel: t.case.quarrel,
                };
                self.tell_all(q.place, news, By([0; 4]));
            }
            if t.case.deadline == self.now {
                self.settle(&t);
            }
        }
        self.carry();
        if self.now.is_multiple_of(DAY) {
            self.daily();
        }
        if self.now.is_multiple_of(SEASON) {
            self.close_season();
        }
    }

    fn daily(&mut self) {
        for t in self
            .trials
            .iter_mut()
            .filter(|t| t.case.deadline > self.now)
        {
            for p in Power::ALL {
                if self.desks[p].case(t.case.quarrel).is_some() {
                    let letter = self.desks[p].letter(&t.case);
                    if t.case.deadline - self.now == DECIDE * DAY
                        || (t.chances[p].is_none() && t.case.deadline - self.now < DECIDE * DAY)
                    {
                        t.chances[p] = Some(chance(&self.desks[p], &t.case));
                    }
                    t.letters[p].push((self.now, letter));
                }
            }
        }
        for p in Power::ALL {
            if self.standing[p] <= 0 {
                continue;
            }
            let desk = &self.desks[p];
            let worry: Vec<(Place, Option<Fleet>)> = desk
                .stations()
                .filter(|s| !desk.is_alerted(*s))
                .filter_map(|s| {
                    let (level, who) = desk.suspicion(s);
                    (level >= i32::from(desk.alarm)).then_some((s, who))
                })
                .collect();
            for (place, who) in worry {
                if self.order(p, Order::Alert { place })
                    && let Some(f) = who
                {
                    self.strain(p, atlas().squadron(f).owner, 2);
                }
            }
            for r in p.rivals() {
                if self.war[p][r] && self.now.is_multiple_of(10 * DAY) {
                    let mut d = By([0; 4]);
                    d[p] = -1;
                    self.score(d);
                    self.tell_all(atlas().capital(p), News::War(p, r), d);
                }
            }
        }
        let belief = By::from_fn(|p| {
            if !self.record {
                return Vec::new();
            }
            self.desks[p]
                .beliefs()
                .iter()
                .map(|b| Guess {
                    fleet: b.fleet,
                    at: b.at,
                    bound: b.bound,
                    strength: b.strength,
                    seen: b.seen,
                })
                .collect()
        });
        let truth = self
            .ships
            .iter()
            .filter(|s| s.strength > 0)
            .map(|s| Fix {
                fleet: s.fleet,
                strength: s.strength,
                from: s.at,
                to: s.sea.as_ref().map_or(s.at, |l| l.to),
                part: s
                    .sea
                    .as_ref()
                    .map_or(0, |l| 1000 * (self.now - l.left) / (l.due - l.left).max(1)),
            })
            .collect();
        self.reveal.days.push(Day {
            tick: self.now,
            truth,
            belief,
            standing: self.standing,
        });
    }

    /// Trawlers, coral and rumour.
    fn chance(&mut self) {
        let mut rng = self.fresh(Luck::Fault, 0);
        if rng.chance(2.5 / SEASON as f32) {
            let i = rng.below(self.wires.len());
            let days = 8 + rng.below(16) as u32;
            self.break_wire(i as u8, days);
        }
        let mut rng = self.fresh(Luck::Rumour, 0);
        if rng.chance(12.0 / SEASON as f32) {
            let a = atlas();
            let fleet = Fleet(rng.below(a.squadrons.len()) as u8);
            if self.ship(fleet).is_none_or(|s| s.strength <= 0) {
                return;
            }
            let ports: Vec<Place> = a.places().filter(|p| a.is_port(*p)).collect();
            let hot: Vec<Place> = self
                .trials
                .iter()
                .filter(|t| t.opens < self.now && t.case.deadline > self.now)
                .map(|t| Desk::case_place(&t.case))
                .collect();
            let at = rng.pick(&ports).copied().unwrap_or_default();
            let bound = if rng.chance(0.6) {
                rng.pick(&hot).copied()
            } else {
                rng.pick(&ports).copied()
            };
            let sight = Sight {
                fleet,
                at,
                strength: Some(2 + rng.below(5) as i32),
                bound: bound.filter(|b| *b != at),
            };
            self.print(sight, false, None, 1);
        }
    }

    fn break_wire(&mut self, wire: u8, days: u32) {
        let Some(w) = self
            .wires
            .get_mut(usize::from(wire))
            .filter(|w| w.open && w.up)
        else {
            return;
        };
        w.up = false;
        let end = w.a;
        self.rewire();
        self.later
            .push((self.now + days * DAY, Later::Mend { wire }));
        self.tell_all(end, News::WireDead(wire), By([0; 4]));
    }

    fn happen(&mut self, what: &Later) {
        match what {
            Later::Mend { wire } => {
                if let Some(w) = self.wires.get_mut(usize::from(*wire)) {
                    w.up = true;
                    let end = w.a;
                    self.rewire();
                    self.tell_all(end, News::WireMended(*wire), By([0; 4]));
                }
            }
            Later::Cut { by, wire } => {
                let mut rng = self.fresh(Luck::Cut, u64::from(*wire));
                let Some((at, owner)) = self.wires.get(usize::from(*wire)).map(|w| (w.a, w.owner))
                else {
                    return;
                };
                self.break_wire(*wire, 18 + rng.below(16) as u32);
                if rng.chance(0.35) {
                    let mut d = By([0; 4]);
                    d[*by] = -2;
                    self.score(d);
                    self.tell_all(
                        at,
                        News::Caught {
                            by: *by,
                            at: owner.unwrap_or(*by),
                        },
                        d,
                    );
                    for p in by.rivals() {
                        self.strain(*by, p, if owner == Some(p) { 25 } else { 6 });
                    }
                }
            }
        }
    }
}

/// Days before a settlement at which most squadrons must sail or stay.
const DECIDE: u32 = 24;

fn chance(d: &Desk, case: &Case) -> Chance {
    let w = d.weigh_up(case);
    let place = Desk::case_place(case);
    let in_time = |f: &&OwnFleet| {
        f.strength > 0
            && d.plan(f.fleet, place, false, false)
                .and_then(|v| v.last().map(|s| s.arrives))
                .is_some_and(|t| t <= case.deadline)
    };
    Chance {
        rivals: By::from_fn(|r| w[r].there + w[r].coming),
        could: d
            .fleets
            .iter()
            .filter(in_time)
            .map(|f| f.strength)
            .max()
            .unwrap_or(0),
    }
}

/// The year sets small enough for a cruiser came into use.
pub const WIRELESS_YEAR: u16 = 1903;

fn home_port(p: Power) -> Place {
    atlas()
        .find(match p {
            Power::Britain => "London",
            Power::France => "Brest",
            Power::Germany => "Wilhelmshaven",
            Power::Russia => "St Petersburg",
        })
        .unwrap_or_default()
}
