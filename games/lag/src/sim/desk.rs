//! What one cable room knows, and what follows from it.
//!
//! A [`Desk`] holds only what has been delivered to it: reports with their
//! age and carrier, news, and copies of its own orders. Everything it says
//! about the world is worked out from those, so it can be wrong, and it can
//! always say why it thinks so.

use super::atlas::{By, Fleet, Kind, Place, Power, atlas};
use super::chart::{Chart, NEVER, Wire, sea_miles};
use super::orders::{Mark, Page};
use super::rules::{
    self, DAY, IN_TIME, Outcome, SEASON, START_STANDING, Temper, coal_ticks, steam_ticks,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Who says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Source {
    /// The naval annual on the first day of the season: public, printed, right.
    Annual,
    /// The harbour officer at a port of ours.
    Officer,
    /// A captain of ours in the same harbour.
    Captain,
    /// Our paid consul.
    Consul,
    /// Read off somebody else's telegram.
    Intercept,
    /// A wireless set heard calling.
    Wireless,
    /// A newspaper.
    Press(u8),
}

pub const PAPERS: [&str; 8] = [
    "Reuter",
    "Agence Havas",
    "Wolff's Bureau",
    "The Times",
    "Le Temps",
    "Kölnische Zeitung",
    "Novoye Vremya",
    "North China Herald",
];

impl Source {
    /// How much one word from this source counts.
    pub fn weight(self) -> i32 {
        match self {
            Source::Annual => 50,
            Source::Officer | Source::Captain => 40,
            Source::Wireless => 45,
            Source::Intercept => 30,
            Source::Consul => 24,
            Source::Press(_) => 12,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::Annual => "The naval annual",
            Source::Officer => "Our harbour officer",
            Source::Captain => "Our captain on the spot",
            Source::Consul => "Our consul",
            Source::Intercept => "Read off the wire",
            Source::Wireless => "Wireless, overheard",
            Source::Press(n) => PAPERS.get(usize::from(n)).copied().unwrap_or("A newspaper"),
        }
    }
}

/// What a report says about a squadron.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sight {
    pub fleet: Fleet,
    pub at: Place,
    pub strength: Option<i32>,
    /// Leaving for there. `None`: lying at `at`, or nothing said.
    pub bound: Option<Place>,
}

/// What an inquiry found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Found {
    /// Somebody saw it, and counted so many ships. Every report with this
    /// number tells of that one sighting.
    Witness(u32, i32),
    /// Nobody at the port saw any such thing. The number names the rumour.
    Nobody(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub id: u32,
    pub source: Source,
    pub from: Place,
    pub sent: u32,
    pub received: u32,
    pub sight: Sight,
    /// Which turn of phrase it uses. Papers that copy each other copy this.
    pub wording: u8,
    pub mark: Mark,
    pub asked: bool,
    pub found: Option<Found>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum News {
    Quarrel {
        quarrel: u8,
    },
    Settled {
        quarrel: u8,
        outcome: Outcome,
        ours: Option<Account>,
    },
    War(Power, Power),
    Peace(Power, Power),
    WireDead(u8),
    WireMended(u8),
    Taken {
        place: Place,
        by: Power,
        from: Power,
    },
    Repelled {
        place: Place,
        by: Power,
    },
    Alerted {
        place: Place,
    },
    Fallen(Power),
    /// One of ours reported.
    Own {
        fleet: Fleet,
        at: Place,
        bound: Option<Place>,
    },
    /// One of ours lost ships.
    Losses {
        fleet: Fleet,
        lost: i32,
        at: Place,
    },
    Answer {
        report: u32,
        found: Found,
    },
    Grant(i32),
    Caught {
        by: Power,
        at: Power,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispatch {
    pub sent: u32,
    pub received: u32,
    pub from: Place,
    pub news: News,
    /// What it did to our own standing.
    pub ours: i32,
}

/// What our captain says he did on the day, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub ours: i32,
    /// The rival that decided him, what he saw of it, and what he had been
    /// told of in all.
    pub rival: Power,
    pub seen: i32,
    pub told: i32,
    pub resolve: rules::Resolve,
    pub stood: bool,
}

/// A quarrel as announced. Public, once the news has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Case {
    pub quarrel: u8,
    pub stake: i32,
    pub deadline: u32,
    pub outcome: Option<Outcome>,
}

/// A stop in a squadron's believed voyage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub place: Place,
    pub arrives: u32,
    pub leaves: u32,
}

/// An order on its way, as the sender must imagine it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    pub number: u32,
    pub sent: u32,
    pub expected: u32,
    /// Where the message should be, and when.
    pub path: Vec<(Place, u32)>,
    pub to: Option<Place>,
    pub quiet: bool,
    pub page: Page,
}

/// A squadron of ours, as last heard of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnFleet {
    pub fleet: Fleet,
    pub strength: i32,
    pub temper: Temper,
    pub wireless: bool,
    /// Where and when he last reported, and the last order he had then.
    pub at: Place,
    pub seen: u32,
    pub obeyed: u32,
    pub page: Page,
    pub voyage: Vec<Stop>,
    pub pending: Option<Sent>,
}

impl OwnFleet {
    pub fn bound(&self) -> Place {
        self.voyage.last().map_or(self.at, |s| s.place)
    }

    /// When he should reach the end of his voyage.
    pub fn arrives(&self) -> u32 {
        self.voyage.last().map_or(self.seen, |s| s.arrives)
    }

    /// The instructions he will act on once everything sent has reached him.
    pub fn last_page(&self) -> Page {
        self.pending.as_ref().map_or(self.page, |s| s.page)
    }
}

/// Where an order will find a squadron.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Courier {
    pub address: Place,
    pub arrives: u32,
    pub path: Vec<(Place, u32)>,
}

/// What this desk believes about a rival squadron.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Belief {
    pub fleet: Fleet,
    pub at: Place,
    pub seen: u32,
    pub bound: Option<Place>,
    pub strength: i32,
    /// Percent.
    pub sure: i32,
    /// Reports this rests on, and reports that cannot be true with it.
    pub because: Vec<u32>,
    pub against: Vec<u32>,
    /// Where the best contrary story puts it.
    pub or: Option<Place>,
}

/// What a rival squadron can do about a place by a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Lying there when last reported.
    There,
    /// Reported on its way, and it can be in time.
    Coming,
    /// Said to be coming, and too far off.
    Late,
    /// Nothing says so, but there is time.
    Could,
    Cannot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threat {
    pub fleet: Fleet,
    pub reach: Reach,
    pub strength: i32,
    /// Percent.
    pub chance: i32,
}

/// One power's weight at a place, as this desk sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weight {
    pub there: i32,
    pub coming: i32,
    pub could: i32,
    /// Strength times chance, in tenths.
    pub expected: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub me: Power,
    pub now: u32,
    pub season: u32,
    pub money: i32,
    pub alarm: u8,
    pub standing: By<i32>,
    pub tension: By<i32>,
    pub war: By<bool>,
    pub fallen: By<bool>,
    pub reports: Vec<Report>,
    pub news: Vec<Dispatch>,
    pub cases: Vec<Case>,
    pub fleets: Vec<OwnFleet>,
    pub agents: Vec<Place>,
    pub listening: Vec<u8>,
    pub wires: Vec<Wire>,
    pub alerted: Vec<(Place, u32)>,
    owners: Vec<Option<Power>>,
    rights: Vec<Option<Power>>,
    beliefs: Vec<Belief>,
    chart: Arc<Chart>,
}

impl Desk {
    pub(super) fn new(me: Power, wires: Vec<Wire>) -> Desk {
        let owners: Vec<_> = atlas().sites.iter().map(|s| s.owner).collect();
        let chart = Arc::new(Chart::new(
            me,
            &|p| owner_in(&owners, p),
            &|_| false,
            &wires,
        ));
        Desk {
            me,
            now: 0,
            season: 0,
            money: 0,
            alarm: 60,
            standing: By([START_STANDING; 4]),
            tension: By([20; 4]),
            war: By([false; 4]),
            fallen: By([false; 4]),
            reports: Vec::new(),
            news: Vec::new(),
            cases: Vec::new(),
            fleets: Vec::new(),
            agents: Vec::new(),
            listening: Vec::new(),
            wires,
            alerted: Vec::new(),
            rights: vec![None; owners.len()],
            owners,
            beliefs: Vec::new(),
            chart,
        }
    }

    pub fn capital(&self) -> Place {
        atlas().capital(self.me)
    }

    pub fn chart(&self) -> &Chart {
        &self.chart
    }

    /// Who holds a port, as far as this desk has heard.
    pub fn owner(&self, p: Place) -> Option<Power> {
        owner_in(&self.owners, p)
    }

    /// Who won the coaling rights at a disputed port.
    pub fn rights(&self, p: Place) -> Option<Power> {
        owner_in(&self.rights, p)
    }

    pub(super) fn set_owner(&mut self, p: Place, to: Option<Power>) {
        if let Some(o) = self.owners.get_mut(usize::from(p.0)) {
            *o = to;
        }
        self.redraw();
    }

    pub(super) fn set_rights(&mut self, p: Place, to: Option<Power>) {
        if let Some(o) = self.rights.get_mut(usize::from(p.0)) {
            *o = to;
        }
        self.redraw();
    }

    /// The new year's list of flags, and everything read afresh.
    pub(super) fn catch_up(&mut self, owners: &[Option<Power>], rights: &[Option<Power>]) {
        self.owners = owners.to_vec();
        self.rights = rights.to_vec();
        self.redraw();
        self.beliefs.clear();
        for f in atlas().fleets() {
            if atlas().squadron(f).owner != self.me {
                self.reconsider(f);
            }
        }
    }

    /// Work the tables out again after the network or a flag changed.
    pub(super) fn redraw(&mut self) {
        let host = |p: Place| owner_in(&self.owners, p).or(owner_in(&self.rights, p));
        let chart = Chart::new(self.me, &host, &|p| self.war[p], &self.wires);
        self.chart = Arc::new(chart);
    }

    /// Work out the message tables again after a wire went dead or came back.
    pub(super) fn rewire(&mut self) {
        self.chart = Arc::new(self.chart.rewired(self.me, &|p| self.war[p], &self.wires));
    }

    pub fn report(&self, id: u32) -> Option<&Report> {
        self.reports.iter().find(|r| r.id == id)
    }

    pub fn own(&self, f: Fleet) -> Option<&OwnFleet> {
        self.fleets.iter().find(|o| o.fleet == f)
    }

    pub(super) fn own_mut(&mut self, f: Fleet) -> Option<&mut OwnFleet> {
        self.fleets.iter_mut().find(|o| o.fleet == f)
    }

    pub fn belief(&self, f: Fleet) -> Option<&Belief> {
        self.beliefs.iter().find(|b| b.fleet == f)
    }

    pub fn beliefs(&self) -> &[Belief] {
        &self.beliefs
    }

    pub fn case(&self, quarrel: u8) -> Option<&Case> {
        self.cases.iter().find(|c| c.quarrel == quarrel)
    }

    /// Quarrels not yet known to be settled.
    pub fn open_cases(&self) -> impl Iterator<Item = &Case> {
        self.cases
            .iter()
            .filter(|c| c.outcome.is_none() && self.now < c.deadline)
    }

    pub fn case_place(case: &Case) -> Place {
        atlas()
            .quarrels
            .get(usize::from(case.quarrel))
            .map_or(Place::default(), |q| q.place)
    }

    pub fn interest(&self, case: &Case, p: Power) -> i32 {
        atlas()
            .quarrels
            .get(usize::from(case.quarrel))
            .map_or(0, |q| q.interest[p])
    }

    /// The voyage from `from`, leaving at `leaves`, by the desk's own tables.
    pub fn voyage(
        &self,
        from: Place,
        arrives: u32,
        leaves: u32,
        to: Place,
        quiet: bool,
    ) -> Vec<Stop> {
        voyage(
            &self.chart,
            self.me,
            &|p| self.host(p),
            from,
            arrives,
            leaves,
            to,
            quiet,
        )
    }

    fn host(&self, p: Place) -> Option<Power> {
        self.owner(p).or(self.rights(p))
    }

    /// Where and when an order sent now would reach a squadron.
    pub fn courier(&self, f: Fleet, own_wires: bool) -> Option<Courier> {
        let own = self.own(f)?;
        let post = self.chart.message(own_wires);
        let home = self.capital();
        let stops = &own.voyage;
        let stop = stops
            .iter()
            .find(|s| s.leaves > self.now && self.now + post.ticks(home, s.place) <= s.leaves)
            .or(stops.last())?;
        let mut t = self.now;
        let mut at = home;
        let mut path = vec![(home, t)];
        for p in post.path(home, stop.place) {
            t += post.ticks(at, p);
            at = p;
            path.push((p, t));
        }
        Some(Courier {
            address: stop.place,
            arrives: t.max(stop.arrives),
            path,
        })
    }

    /// The day after which an order can no longer reach the squadron at or
    /// bound for `place` before `deadline`; ticks of slack from now, negative
    /// when it is already too late.
    pub fn slack(&self, f: Fleet, deadline: u32) -> i32 {
        self.courier(f, false)
            .map_or(i32::MIN / 2, |c| deadline as i32 - c.arrives as i32)
    }

    /// The voyage a squadron would make if ordered now.
    pub fn plan(&self, f: Fleet, to: Place, quiet: bool, own_wires: bool) -> Option<Vec<Stop>> {
        let c = self.courier(f, own_wires)?;
        let own = self.own(f)?;
        let stop = own.voyage.iter().find(|s| s.place == c.address)?;
        let ready = stop.arrives + coal_ticks(self.me, self.host(c.address));
        let leaves = ready.max(c.arrives + 1);
        Some(self.voyage(c.address, stop.arrives, leaves, to, quiet))
    }

    /// Work out a voyage again from the last report and any order on its way.
    pub(super) fn project(&mut self, f: Fleet) {
        let Some(own) = self.own(f) else { return };
        let Some(sent) = own.pending.clone() else {
            return;
        };
        let Some(to) = sent.to else { return };
        let Some(i) = own
            .voyage
            .iter()
            .position(|s| s.leaves > sent.expected.max(s.arrives))
        else {
            return;
        };
        let mut voyage: Vec<Stop> = own.voyage.iter().take(i).copied().collect();
        if let Some(stop) = own.voyage.get(i) {
            let ready = stop.arrives + coal_ticks(self.me, self.host(stop.place));
            let leaves = ready.max(sent.expected.max(stop.arrives) + 1);
            voyage.extend(self.voyage(stop.place, stop.arrives, leaves, to, sent.quiet));
        }
        if let Some(own) = self.own_mut(f) {
            own.voyage = voyage;
        }
    }

    /// Whether somebody of ours watches a port.
    pub fn watched(&self, p: Place) -> bool {
        self.owner(p) == Some(self.me)
            || self.agents.contains(&p)
            || self.fleets.iter().any(|f| {
                f.at == p
                    && f.voyage
                        .first()
                        .is_some_and(|s| s.place == p && s.leaves > self.now)
            })
    }

    /// A report from a port where our own man should have written by now, and has not.
    pub fn our_man_is_silent(&self, r: &Report) -> bool {
        let p = r.sight.at;
        matches!(r.source, Source::Press(_) | Source::Intercept)
            && (self.owner(p) == Some(self.me) || self.agents.contains(&p))
            && self.now > r.sent + self.chart.post.ticks(p, self.capital()) + DAY
            && !self.reports.iter().any(|o| {
                matches!(o.source, Source::Officer | Source::Consul | Source::Captain)
                    && o.sight.fleet == r.sight.fleet
                    && o.sight.at == p
                    && o.sent.abs_diff(r.sent) < 5 * DAY
            })
    }

    /// Reports that repeat this one word for word.
    pub fn echoes<'a>(&'a self, r: &'a Report) -> impl Iterator<Item = &'a Report> {
        self.reports.iter().filter(move |o| {
            o.id != r.id
                && o.wording == r.wording
                && o.sight == r.sight
                && o.sent.abs_diff(r.sent) < 8 * DAY
        })
    }

    fn weigh(&self, r: &Report) -> i32 {
        match (r.mark, r.found) {
            (Mark::Doubted, _) | (_, Some(Found::Nobody(_))) => 0,
            (Mark::Trusted, _) => r.source.weight() * 4,
            (_, Some(Found::Witness(..))) => r.source.weight().max(30),
            _ => r.source.weight(),
        }
    }

    /// Read everything about one squadron again.
    pub(super) fn reconsider(&mut self, f: Fleet) {
        let belief = self.judge(f);
        self.beliefs.retain(|b| b.fleet != f);
        self.beliefs.extend(belief);
        self.beliefs.sort_by_key(|b| b.fleet);
    }

    /// The heaviest story that one squadron could have lived: sightings far
    /// enough apart in time to be steamed between. Reports that say the same
    /// add up, which is how ten copies of a rumour come to look like proof.
    fn judge(&self, f: Fleet) -> Option<Belief> {
        struct Heap {
            sight: Sight,
            sent: u32,
            weight: i32,
            ids: Vec<u32>,
            strength: (i32, i32),
            best: i32,
        }
        let mut told: Vec<&Report> = self
            .reports
            .iter()
            .filter(|r| r.sight.fleet == f && self.weigh(r) > 0)
            .collect();
        told.sort_by_key(|r| (r.sent, r.id));
        let mut witnesses: Vec<u32> = Vec::new();
        let mut heaps: Vec<Heap> = Vec::new();
        for r in told {
            let mut w = self.weigh(r);
            // Known copies of one sighting count once.
            if let Some(Found::Witness(n, _)) = r.found {
                if witnesses.contains(&n) {
                    w = 0;
                }
                witnesses.push(n);
            }
            let (s, n) = r
                .sight
                .strength
                .map_or((0, 0), |s| (s * w.max(1), w.max(1)));
            let same = heaps.iter_mut().find(|h| {
                h.sight.at == r.sight.at
                    && (h.sight.bound == r.sight.bound)
                    && r.sent - h.sent < 6 * DAY
            });
            match same {
                Some(h) => {
                    h.weight += w;
                    h.ids.push(r.id);
                    h.strength.0 += s;
                    h.strength.1 += n;
                }
                None => heaps.push(Heap {
                    sight: r.sight,
                    sent: r.sent,
                    weight: w,
                    ids: vec![r.id],
                    strength: (s, n),
                    best: 0,
                }),
            }
        }
        let fits = |a: &Heap, b: &Heap| {
            let need = self.chart.steam.ticks(a.sight.at, b.sight.at);
            need * 4 / 5 <= b.sent.saturating_sub(a.sent) + 2
        };
        let mut scores: Vec<(i32, Option<usize>)> = Vec::new();
        for (i, h) in heaps.iter().enumerate() {
            let before = heaps
                .iter()
                .zip(&scores)
                .enumerate()
                .take(i)
                .filter(|(_, (a, _))| fits(a, h))
                .max_by_key(|(j, (_, s))| (s.0, *j));
            scores.push(match before {
                Some((j, (_, s))) => (s.0 + h.weight, Some(j)),
                None => (h.weight, None),
            });
        }
        for (h, s) in heaps.iter_mut().zip(&scores) {
            h.best = s.0;
        }
        let end = heaps
            .iter()
            .enumerate()
            .max_by_key(|(i, h)| (h.best, *i))
            .map(|(i, _)| i)?;
        let last = heaps.get(end)?;
        let mut because = last.ids.clone();
        let mut strength = last.strength;
        let mut at = end;
        while let Some(j) = scores.get(at).and_then(|s| s.1) {
            if let Some(h) = heaps.get(j) {
                because.extend(&h.ids);
                if strength.1 == 0 {
                    strength = h.strength;
                }
            }
            at = j;
        }
        let contrary = |h: &&Heap| {
            if h.sent >= last.sent {
                !fits(last, h) && h.sight.at != last.sight.at
            } else {
                !fits(h, last)
            }
        };
        let against: Vec<&Heap> = heaps.iter().filter(contrary).collect();
        let or = against.iter().max_by_key(|h| h.weight);
        let alt = or.map_or(0, |h| h.weight);
        Some(Belief {
            fleet: f,
            at: last.sight.at,
            seen: last.sent,
            bound: last.sight.bound,
            strength: if strength.1 > 0 {
                (strength.0 + strength.1 / 2) / strength.1
            } else {
                atlas().squadron(f).strength
            },
            sure: 100 * last.weight / (last.weight + 10 + alt).max(1),
            because,
            against: against.iter().flat_map(|h| h.ids.iter().copied()).collect(),
            or: or.map(|h| h.sight.at),
        })
    }

    /// Every rival squadron's chance to weigh at `place` by `day`.
    pub fn threats(&self, place: Place, day: u32, interest: By<i32>) -> Vec<Threat> {
        let limit = day + IN_TIME;
        self.beliefs
            .iter()
            .map(|b| {
                let owner = atlas().squadron(b.fleet).owner;
                let least = b.seen + self.chart.steam.ticks(b.at, place);
                let usual = b.seen + self.chart.fast.ticks(b.at, place);
                let age = self.now.saturating_sub(b.seen) / DAY;
                let doubt = 100 - b.sure;
                let (reach, chance) = if b.bound == Some(place) {
                    if usual <= limit {
                        (Reach::Coming, b.sure)
                    } else {
                        (Reach::Late, 5)
                    }
                } else if b.at == place && b.bound.is_none() {
                    (Reach::There, b.sure * (100 - age.min(50) as i32) / 100)
                } else if least <= limit {
                    let idle = if b.bound.is_none() { 7 } else { 3 };
                    (Reach::Could, (idle * interest[owner] + doubt / 6).min(60))
                } else {
                    (Reach::Cannot, doubt / 10)
                };
                Threat {
                    fleet: b.fleet,
                    reach,
                    strength: b.strength,
                    chance,
                }
            })
            .collect()
    }

    /// The same, added up for each rival.
    pub fn weigh_up(&self, case: &Case) -> By<Weight> {
        let place = Desk::case_place(case);
        let interest = By::from_fn(|p| self.interest(case, p));
        let mut out = By([Weight::default(); 4]);
        for t in self.threats(place, case.deadline, interest) {
            let w = &mut out[atlas().squadron(t.fleet).owner];
            w.expected += t.strength * t.chance / 10;
            match t.reach {
                Reach::There => w.there += t.strength,
                Reach::Coming => w.coming += t.strength,
                Reach::Could => w.could += t.strength,
                Reach::Late | Reach::Cannot => {}
            }
        }
        out
    }

    /// Our own strength at a place by a day, as we count on it.
    pub fn ours(&self, place: Place, day: u32) -> i32 {
        self.fleets
            .iter()
            .filter(|f| f.bound() == place && f.arrives() <= day + IN_TIME)
            .map(|f| f.strength)
            .sum()
    }

    /// What our letters tell a commander is on its way to him, by rival. This
    /// is copied for him every day and reaches him as late as any letter.
    pub fn letter(&self, case: &Case) -> Vec<(Fleet, i32)> {
        self.threats(Desk::case_place(case), case.deadline, By([0; 4]))
            .into_iter()
            .filter(|t| t.reach == Reach::Coming && t.chance >= 50)
            .map(|t| (t.fleet, t.strength))
            .collect()
    }

    /// How sure we are, in percent, that somebody is about to fall on a station.
    pub fn suspicion(&self, station: Place) -> (i32, Option<Fleet>) {
        self.beliefs
            .iter()
            .filter(|b| b.strength >= 3)
            .map(|b| {
                let who = atlas().squadron(b.fleet).owner;
                let near = self.chart.steam.ticks(b.at, station) <= 5 * DAY;
                let at_home = self.owner(b.at) == Some(who);
                let hostile = self.war[who] || self.tension[who] >= 40;
                let level = if b.bound == Some(station) {
                    b.sure
                } else if near && !at_home && hostile && b.bound.is_none() {
                    b.sure / 2
                } else if near && hostile {
                    b.sure / 3
                } else {
                    0
                };
                (level, Some(b.fleet))
            })
            .max_by_key(|(level, _)| *level)
            .unwrap_or((0, None))
    }

    /// Stations of ours that could be taken.
    pub fn stations(&self) -> impl Iterator<Item = Place> + '_ {
        atlas()
            .places()
            .filter(|p| self.owner(*p) == Some(self.me) && atlas().site(*p).kind == Kind::Station)
    }

    pub fn is_alerted(&self, p: Place) -> bool {
        self.alerted
            .iter()
            .any(|(q, until)| *q == p && *until > self.now)
    }

    /// Ticks left before the season ends.
    pub fn left(&self) -> u32 {
        SEASON - (self.now % SEASON)
    }

    /// Chance in a thousand to win if `ours` meets `theirs`.
    pub fn odds(ours: i32, theirs: i32) -> i32 {
        rules::odds(ours, theirs)
    }
}

fn owner_in(list: &[Option<Power>], p: Place) -> Option<Power> {
    list.get(usize::from(p.0)).copied().flatten()
}

/// Stops of a voyage at the usual speed. The world sails the same stops with
/// the weather it meets.
#[expect(clippy::too_many_arguments, reason = "one voyage, wholly described")]
pub(super) fn voyage(
    chart: &Chart,
    me: Power,
    host: &dyn Fn(Place) -> Option<Power>,
    from: Place,
    arrives: u32,
    leaves: u32,
    to: Place,
    quiet: bool,
) -> Vec<Stop> {
    let mut stops = vec![Stop {
        place: from,
        arrives,
        leaves: if from == to { NEVER } else { leaves },
    }];
    let (mut at, mut t) = (from, leaves);
    for p in chart.sail(quiet).path(from, to) {
        let Some(nm) = sea_miles(at, p) else { break };
        let arrives = t + steam_ticks(nm, 100);
        t = arrives + coal_ticks(me, host(p));
        stops.push(Stop {
            place: p,
            arrives,
            leaves: if p == to { NEVER } else { t },
        });
        at = p;
    }
    stops
}
