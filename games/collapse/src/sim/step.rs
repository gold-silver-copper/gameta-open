//! One year: orders, rain, harvests, cargoes, hunger, anger, and the people on the road.

use super::{
    Answer, Approach, Band, Books, Clay, Deed, End, Event, Fate, Fault, Good, Goods, HOUSEHOLDS,
    Load, Monument, Order, Pact, Province, RAISE_COST, SOOTHE_COST, Salt, Seat, Seats, Tablet,
    World,
};

/// How an attack ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clash {
    Repelled,
    Plundered,
    Burned,
}

/// What `luck` (0 to 1, even) makes of an attack. The forecast walks the same function over all
/// of luck, so a warning is the rule itself.
pub fn clash(attack: f32, defence: f32, burn: f32, luck: f32) -> Clash {
    let pressed = attack * (0.75 + 0.5 * luck);
    if pressed <= defence {
        Clash::Repelled
    } else if pressed <= defence * burn {
        Clash::Plundered
    } else {
        Clash::Burned
    }
}

/// The chances of being plundered and of being burned.
pub fn odds(attack: f32, defence: f32, burn: f32) -> (f32, f32) {
    let below = |line: f32| ((line / attack.max(1e-6) - 0.75) / 0.5).clamp(0.0, 1.0);
    let (held, plundered) = (below(defence), below(defence * burn));
    (plundered - held, 1.0 - plundered)
}

/// What each palace sends and what arrives, before anyone eats.
struct Cargo {
    tablet: u32,
    writer: bool,
    good: Good,
    due: f32,
    sent: f32,
}

impl World {
    /// Ends the year: everyone's orders are carried out and the year happens. Orders that are not
    /// legal when their turn comes are passed over.
    pub fn step(&mut self, orders: &Seats<Vec<Order>>) {
        if self.done() {
            return;
        }
        // Whose orders come first changes from year to year.
        let first = self.rng(Salt::Order, 0).below(Seat::ALL.len());
        for seat in Seat::ALL
            .into_iter()
            .cycle()
            .skip(first)
            .take(Seat::ALL.len())
        {
            for order in &orders[seat] {
                self.give(seat, order);
            }
        }
        self.sky = super::Regions::from_fn(|region| self.rain(self.year, region));
        self.shake();
        self.sicken();
        self.produce();
        self.ship();
        self.work_metal();
        self.eat();
        self.stir();
        self.march();
        self.roam();
        // What was said for this year holds for this year alone.
        for (_, p) in self.palaces.iter_mut() {
            p.answers.clear();
        }
        for t in &mut self.tablets {
            t.withheld = Default::default();
        }
        self.age();
        self.year += 1;
        self.read_omens();
    }

    /// Carries out one order at once if it is legal. A court's own screen uses it to show what an
    /// order would change; what it costs is taken here.
    pub fn give(&mut self, seat: Seat, order: &Order) -> bool {
        if self.legal(seat, order).is_err() {
            return false;
        }
        let cost = self.cost(order);
        let year = self.year;
        let p = &mut self.palaces[seat];
        p.seals = p.seals.saturating_sub(cost);
        match *order {
            Order::Offer { to, pact } => {
                let id = self.next_id();
                self.tablets.push(Tablet::new(id, seat, to, pact, year));
                self.tell(Event::Offered(seat, to));
            }
            Order::Seal { tablet } => {
                // A brotherhood is a marriage: the writer's child, promised when it was written.
                let writer = self.tablet(tablet).map(|t| (t.from, t.pact));
                if let Some((from, Pact::Brothers)) = writer {
                    let p = &mut self.palaces[from];
                    if p.heirs == 0 {
                        return false;
                    }
                    p.heirs -= 1;
                    self.tell(Event::Married(from, seat));
                }
                if let Some(t) = self.tablet_mut(tablet) {
                    t.clay = Clay::Wet;
                    let from = t.from;
                    self.tell(Event::Sealed(from, seat));
                }
            }
            Order::Amend { tablet, give, take } => {
                let mut other = None;
                if let Some(t) = self.tablet_mut(tablet)
                    && let Pact::Trade { give: g, take: k } = &mut t.pact
                {
                    (g.amount, k.amount) = (give, take);
                    t.asked = Default::default();
                    other = Some(t.other(seat));
                }
                if let Some(other) = other {
                    self.shift_trust(seat, other, -0.03);
                }
            }
            Order::Fire { tablet } => self.fire(seat, tablet),
            Order::Break { tablet } => self.end_by(seat, tablet),
            Order::Withhold { tablet } => {
                if let Some(t) = self.tablet_mut(tablet) {
                    let writer = t.from == seat;
                    *t.withheld.side_mut(writer) = true;
                }
            }
            Order::Skim { tablet } => {
                if let Some(t) = self.tablet_mut(tablet) {
                    t.skim = Some(seat);
                }
            }
            Order::Ask { province } => {
                if let Some(v) = p.provinces.get_mut(usize::from(province)) {
                    v.asked = Some(year);
                }
            }
            Order::Soothe { province } => {
                let mut rng = self.rng(Salt::Soothe, seat.index() * 4 + usize::from(province));
                let p = &mut self.palaces[seat];
                p.store[Good::Finery] -= SOOTHE_COST;
                if let Some(v) = p.provinces.get_mut(usize::from(province)) {
                    soothe(v, year, || rng.below(HOUSEHOLDS));
                }
            }
            Order::Wall { monument } => {
                p.walls += 1;
                if monument {
                    // The newest are the best cut.
                    p.monuments.pop();
                    self.tell(Event::TornDown(seat));
                } else {
                    p.quarry -= 1;
                }
            }
            Order::Raise { deed } => {
                p.quarry -= 1;
                p.store[Good::Finery] -= RAISE_COST;
                let honest = self.is_true(seat, deed);
                self.palaces[seat]
                    .monuments
                    .push(Monument { year, deed, honest });
                for v in &mut self.palaces[seat].provinces {
                    v.grievance = (v.grievance - 0.03).max(0.0);
                }
                self.tell(Event::Raised(seat, deed));
            }
            Order::Answer { band, how } => p.answers.push((band, how)),
            Order::Lead { to, how } => {
                if let Some(b) = self.bands.iter_mut().find(|b| b.lead == Some(seat)) {
                    b.to = to;
                    b.settle = how == Approach::Settle;
                    b.temper = if how == Approach::Seize { 1.0 } else { 0.0 };
                }
            }
            Order::March { to } => {
                p.marching = Some((to, year));
                self.tell(Event::Marched(seat, to));
            }
            Order::Ration(on) => p.rationing = on,
            Order::Shut(on) => p.shut = on,
            Order::HoldWater(on) => p.holds_water = on,
            Order::Planted(Fault::FreeLunch) => {
                p.store[Good::Grain] += 12.0;
                p.store[Good::Finery] += 6.0;
                p.quarry = p.quarry.saturating_add(1);
            }
            Order::Planted(Fault::Nothing) => {}
        }
        true
    }

    /// Whether an inscription would be true.
    pub fn is_true(&self, seat: Seat, deed: Deed) -> bool {
        let p = &self.palaces[seat];
        match deed {
            Deed::Ancestors => true,
            Deed::Victory => p.won,
            Deed::FedTheHungry => p.fed,
            Deed::Endured => p.starved,
            Deed::Brotherhood(other) => self.brothers(seat, other),
        }
    }

    fn tablet_mut(&mut self, id: u32) -> Option<&mut Tablet> {
        self.tablets.iter_mut().find(|t| t.id == id)
    }

    fn shift_trust(&mut self, of: Seat, by: Seat, change: f32) {
        let t = &mut self.trust[of][by];
        *t = (*t + change).clamp(0.0, 1.0);
    }

    fn fire(&mut self, seat: Seat, id: u32) {
        let year = self.year;
        let Some(t) = self.tablet_mut(id) else { return };
        let writer = t.from == seat;
        *t.asked.side_mut(writer) = true;
        if !(t.asked.from && t.asked.to) {
            return;
        }
        // Before the kiln the two copies are laid side by side.
        let caught = t.skim.take();
        let (from, to) = (t.from, t.to);
        t.clay = Clay::Fired(year);
        t.missed = Default::default();
        if let Some(thief) = caught {
            self.caught(thief, from, to);
        }
        self.tell(Event::Fired(from, to));
        self.shift_trust(from, to, 0.1);
        self.shift_trust(to, from, 0.1);
    }

    fn caught(&mut self, thief: Seat, a: Seat, b: Seat) {
        self.tell(Event::SkimFound(thief, a, b));
        for by in Seat::ALL {
            let blow = if by == a || by == b { -0.35 } else { -0.08 };
            self.shift_trust(thief, by, blow);
        }
    }

    fn end_by(&mut self, seat: Seat, id: u32) {
        let Some(t) = self.tablet(id) else { return };
        let (other, end) = (
            t.other(seat),
            if t.fired() {
                End::Broken(seat)
            } else {
                End::Wiped(seat)
            },
        );
        let agreed = t.sealed();
        self.finish(id, end);
        match end {
            End::Broken(_) => self.breach(seat, other),
            _ if agreed => self.shift_trust(seat, other, -0.08),
            _ => {}
        }
    }

    /// Everyone hears of a broken oath, and those who live by the same court's oaths most of all.
    fn breach(&mut self, of: Seat, partner: Seat) {
        let r = &self.rules;
        let (near, far) = (r.breach_partner, r.breach_others);
        for by in Seat::ALL {
            let relies = self
                .tablets
                .iter()
                .any(|t| t.fired() && t.has(of) && t.has(by));
            let blow = if by == partner {
                near
            } else if relies {
                far * 1.6
            } else {
                far
            };
            self.shift_trust(of, by, -blow);
        }
    }

    /// Takes a tablet off the desks; if it was ever sealed the archive keeps it.
    fn finish(&mut self, id: u32, end: End) {
        let Some(at) = self.tablets.iter().position(|t| t.id == id) else {
            return;
        };
        let mut t = self.tablets.remove(at);
        t.end = Some((self.year, end));
        self.tell(Event::Ended(t.from, t.to, end));
        if t.sealed() {
            self.archive.push(t);
        }
    }

    fn shake(&mut self) {
        for region in super::Region::ALL {
            self.strain[region] += 0.04;
        }
        for seat in Seat::ALL {
            let region = seat.site().region;
            // The Nile and the Two Rivers are quieter ground than the rest.
            let ground = match region {
                super::Region::Nile => 0.2,
                super::Region::Rivers => 0.5,
                _ => 1.0,
            };
            let mut rng = self.rng(Salt::Quake, seat.index());
            let (chance, size) = (
                self.rules.quake * ground * (0.4 + self.strain[region]),
                rng.next_u64(),
            );
            if !rng.chance(chance) || !self.palaces[seat].standing() {
                continue;
            }
            self.strain[region] = 0.0;
            let p = &mut self.palaces[seat];
            p.walls = p.walls.saturating_sub(1 + (size % 2) as u8);
            p.monuments.pop();
            p.store[Good::Grain] *= 0.75;
            for v in &mut p.provinces {
                v.grievance += 0.07;
            }
            self.tell(Event::Quake(seat));
        }
    }

    /// Plague starts anywhere and travels with cargoes.
    fn sicken(&mut self) {
        let sick = Seats::from_fn(|s| self.palaces[s].sick > 0);
        for seat in Seat::ALL {
            let mut rng = self.rng(Salt::Plague, seat.index());
            let (starts, catches) = (rng.unit(), rng.unit());
            let p = &self.palaces[seat];
            if !p.standing() || sick[seat] || p.spared > 0 {
                continue;
            }
            let shut = |s: Seat| self.palaces[s].shut;
            let carries = |t: &&Tablet| t.sealed() && sick[t.other(seat)] && !shut(t.other(seat));
            let open = if shut(seat) {
                0
            } else {
                self.desk(seat).filter(carries).count()
            };
            let clean = (0..open).fold(1.0, |k, _| k * (1.0 - self.rules.plague_spread));
            if starts < self.rules.plague * 0.5 || catches > clean {
                self.palaces[seat].sick = 3;
                self.tell(Event::Plague(seat));
            }
        }
    }

    /// The harvest this palace would bring in under this rain.
    pub fn harvest(&self, seat: Seat, rain: f32) -> f32 {
        let (p, site, r) = (&self.palaces[seat], seat.site(), &self.rules);
        let hands = (p.people() / site.people).min(1.2);
        let labour = if hands < 1.0 {
            0.2 + 0.8 * hands
        } else {
            hands
        };
        let tools = 1.0 - r.tools * (1.0 - p.bronze);
        let mut water = 1.0;
        for up in Seat::ALL {
            if self.water_held(up, seat) {
                water -= 0.12;
            }
            if self.water_held(seat, up) {
                water += 0.09;
            }
        }
        let fields = if r.interdependence > 0.0 {
            site.fields
        } else {
            1.08
        };
        site.people * fields * r.fields * rain * labour * tools * water * self.work(seat)
    }

    /// How well a palace works: better the more it relies on others, unless they fail it; worse
    /// for each province that answers to nobody, and in plague.
    pub fn work(&self, seat: Seat) -> f32 {
        let (p, r) = (&self.palaces[seat], &self.rules);
        let lean = 1.0 + p.reliance * (r.rely_gain * p.supplied - r.rely_loss * (1.0 - p.supplied));
        let quiet = p.provinces.iter().map(|v| {
            if v.lost > 0 {
                0.0
            } else {
                1.0 - 0.5 * v.risen(0.0) as f32 / HOUSEHOLDS as f32
            }
        });
        lean * quiet.sum::<f32>() / 3.0 * if p.sick > 0 { 0.85 } else { 1.0 }
    }

    /// What it digs and weaves in a year.
    pub fn yields(&self, seat: Seat) -> Goods<f32> {
        let (p, site) = (&self.palaces[seat], seat.site());
        let hands = (p.people() / site.people).min(1.2);
        let k = hands * self.work(seat);
        Goods::from_fn(|good| match good {
            Good::Copper => site.copper * k,
            Good::Tin => site.tin * k,
            Good::Finery => site.finery * k,
            Good::Grain | Good::Water => 0.0,
        })
    }

    /// What it uses in a year when it lacks nothing.
    pub fn needs(&self, seat: Seat) -> Goods<f32> {
        let (people, r) = (self.palaces[seat].people(), &self.rules);
        let metal = if r.interdependence > 0.0 { 1.0 } else { 0.0 };
        Goods::from_fn(|good| match good {
            Good::Grain => people,
            Good::Copper => people * r.copper_need * metal,
            Good::Tin => people * r.tin_need * metal,
            Good::Finery => people * r.finery_need,
            Good::Water => 0.0,
        })
    }

    fn produce(&mut self) {
        for seat in Seat::ALL {
            if !self.palaces[seat].standing() {
                continue;
            }
            let harvest = self.harvest(seat, self.sky[seat.site().region]);
            let yields = self.yields(seat);
            let p = &mut self.palaces[seat];
            p.books = Books {
                harvest,
                ..Books::default()
            };
            p.store[Good::Grain] += harvest;
            for (good, amount) in yields.iter() {
                p.store[good] += amount;
            }
        }
    }

    /// The share of a cargo that arrives: some is lost at every stop, more where a palace no
    /// longer keeps the harbour or people without bread wait at it.
    pub fn arrives(&self, from: Seat, to: Seat) -> f32 {
        let r = &self.rules;
        from.between(to)
            .into_iter()
            .fold(1.0 - r.way, |share, stop| {
                let ruined = if self.palaces[stop].standing() {
                    0.0
                } else {
                    r.ruin_way
                };
                let robbed = if self.bands.iter().any(|b| b.at == stop) {
                    0.1
                } else {
                    0.0
                };
                share * (1.0 - r.way - ruined - robbed)
            })
    }

    fn ship(&mut self) {
        let mut loads: Vec<Cargo> = Vec::new();
        for seat in Seat::ALL {
            if !self.palaces[seat].standing() {
                continue;
            }
            let needs = self.needs(seat);
            let mut left = self.palaces[seat].store;
            for fired in [true, false] {
                for t in self
                    .tablets
                    .iter()
                    .filter(|t| t.has(seat) && t.sealed() && t.fired() == fired)
                {
                    let Some(Load { good, amount }) = t.gives(seat) else {
                        continue;
                    };
                    let writer = t.from == seat;
                    if amount == 0 || good == Good::Water {
                        continue;
                    }
                    let due = f32::from(amount);
                    // Fired clay is paid while there is anything; wet clay out of what is over.
                    let free = if fired {
                        left[good]
                    } else {
                        left[good] - 0.5 * needs[good]
                    };
                    let shut = self.palaces[seat].shut || self.palaces[t.other(seat)].shut;
                    let sent = if shut || *t.withheld.side(writer) {
                        0.0
                    } else {
                        due.min(free).max(0.0)
                    };
                    left[good] -= sent;
                    loads.push(Cargo {
                        tablet: t.id,
                        writer,
                        good,
                        due,
                        sent,
                    });
                }
            }
        }
        let mut fired_due = Seats::from_fn(|_| (0.0, 0.0));
        for c in &loads {
            let Some(t) = self.tablet(c.tablet) else {
                continue;
            };
            let (giver, taker) = if c.writer {
                (t.from, t.to)
            } else {
                (t.to, t.from)
            };
            let (fired, thief) = (t.fired(), t.skim);
            let stolen = if thief.is_some() {
                self.rules.skim
            } else {
                0.0
            };
            let there = c.sent * self.arrives(giver, taker);
            if let Some(thief) = thief {
                self.palaces[thief].store[c.good] += there * stolen;
            }
            let there = there * (1.0 - stolen);
            let g = &mut self.palaces[giver];
            g.store[c.good] -= c.sent;
            g.books.sent[c.good] += c.sent;
            let k = &mut self.palaces[taker];
            k.store[c.good] += there;
            k.books.got[c.good] += there;
            if fired {
                let (due, came) = &mut fired_due[taker];
                *due += c.due;
                *came += c.sent;
            }
            self.mark(c.tablet, c.writer, c.sent >= 0.9 * c.due);
        }
        self.keep_water();
        self.aid();
        for seat in Seat::ALL {
            let (due, came) = fired_due[seat];
            let worth: f32 = self
                .desk(seat)
                .filter(|t| t.fired())
                .filter_map(|t| t.takes(seat))
                .map(|l| f32::from(l.amount) * super::value::plain(l.good))
                .sum();
            let (people, pace) = (self.palaces[seat].people(), self.rules.rely_pace);
            let p = &mut self.palaces[seat];
            let goal = (worth / (0.9 * people).max(1.0)).min(1.0);
            p.reliance += (goal - p.reliance).clamp(-pace, pace);
            // Fields let go for a partner who is no more stay empty until hands come back to them.
            let alone = if goal < p.reliance {
                (p.reliance - goal) / p.reliance.max(0.01)
            } else {
                0.0
            };
            p.supplied = (if due > 0.0 { came / due } else { 1.0 }) * (1.0 - alone.min(1.0));
        }
        // Someone compares two copies, sooner or later.
        for (i, (id, thief)) in self
            .tablets
            .iter()
            .filter_map(|t| t.skim.map(|s| (t.id, s)))
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            if self.rng(Salt::Skim, i).chance(self.rules.skim_found) {
                let Some(t) = self.tablet_mut(id) else {
                    continue;
                };
                t.skim = None;
                let (a, b) = (t.from, t.to);
                self.caught(thief, a, b);
            }
        }
    }

    /// A promise of water is kept by leaving the river alone.
    fn keep_water(&mut self) {
        let promised: Vec<(u32, bool, bool)> = self
            .tablets
            .iter()
            .filter(|t| t.sealed())
            .flat_map(|t| [(t, t.from), (t, t.to)])
            .filter(|(t, s)| {
                t.gives(*s)
                    .is_some_and(|l| l.good == Good::Water && l.amount > 0)
            })
            .map(|(t, s)| (t.id, t.from == s, !*t.withheld.side(t.from == s)))
            .collect();
        for (id, writer, kept) in promised {
            self.mark(id, writer, kept);
        }
    }

    /// Notes one side's year on a tablet, and what the other side makes of it.
    fn mark(&mut self, id: u32, writer: bool, kept: bool) {
        let gain = self.rules.trust_kept;
        let Some(t) = self.tablet_mut(id) else { return };
        let (giver, taker) = if writer {
            (t.from, t.to)
        } else {
            (t.to, t.from)
        };
        let fired = t.fired();
        if kept {
            let k = t.kept.side_mut(writer);
            *k = k.saturating_add(1);
            *t.missed.side_mut(writer) = 0;
            self.shift_trust(giver, taker, if fired { gain } else { gain * 0.5 });
            return;
        }
        let m = t.missed.side_mut(writer);
        *m = m.saturating_add(1);
        let twice = *m >= 2;
        self.tell(Event::Missed(giver, taker));
        if fired && twice {
            self.finish(id, End::Broken(giver));
            self.breach(giver, taker);
        } else {
            self.shift_trust(giver, taker, if fired { -0.15 } else { -0.05 });
        }
    }

    /// Brothers send grain to those who will not eat otherwise.
    fn aid(&mut self) {
        let pairs: Vec<(u32, Seat, Seat, bool, bool, bool)> = self
            .tablets
            .iter()
            .filter(|t| t.sealed() && t.pact == Pact::Brothers)
            .flat_map(|t| {
                [(true, t.from, t.to), (false, t.to, t.from)].map(|(w, giver, taker)| {
                    (t.id, giver, taker, w, t.fired(), *t.withheld.side(w))
                })
            })
            .collect();
        for (id, giver, taker, writer, fired, withheld) in pairs {
            let need = self.palaces[taker].people();
            let short = need - self.palaces[taker].store[Good::Grain];
            if short <= 0.05 * need || !self.palaces[giver].standing() {
                continue;
            }
            let g = &self.palaces[giver];
            let own = g.people();
            // A fired brotherhood gives a sixth of its own bread; a wet one what is over.
            let bound = if fired {
                (own * 0.16).min(g.store[Good::Grain])
            } else {
                0.0
            };
            let over = (g.store[Good::Grain] - own * 1.1).max(0.0);
            let shut = g.shut || self.palaces[taker].shut;
            let sent = if withheld || shut {
                0.0
            } else {
                short.min(bound.max(over))
            };
            let enough = sent >= 0.9 * short.min(own * 0.16);
            if sent > 0.05 {
                let there = sent * self.arrives(giver, taker);
                let g = &mut self.palaces[giver];
                g.store[Good::Grain] -= sent;
                g.books.sent[Good::Grain] += sent;
                g.fed = true;
                let k = &mut self.palaces[taker];
                k.store[Good::Grain] += there;
                k.books.got[Good::Grain] += there;
                self.shift_trust(giver, taker, 0.08);
                self.tell(Event::Aided(giver, taker, sent));
            }
            self.mark(id, writer, enough);
        }
    }

    fn work_metal(&mut self) {
        for seat in Seat::ALL {
            if !self.palaces[seat].standing() {
                continue;
            }
            let (needs, made, r) = (self.needs(seat), seat.site(), &self.rules);
            let (wear, poor) = (r.bronze_wear, r.poor_anger);
            let p = &mut self.palaces[seat];
            let part = |good: Good| {
                if needs[good] > 0.0 {
                    p.store[good] / needs[good]
                } else {
                    1.0
                }
            };
            let supply = part(Good::Copper).min(part(Good::Tin)).clamp(0.0, 1.0);
            for good in [Good::Copper, Good::Tin] {
                p.store[good] -= needs[good] * supply;
            }
            p.bronze += (supply - p.bronze) * wear;
            for (good, own) in [
                (Good::Copper, made.copper),
                (Good::Tin, made.tin),
                (Good::Finery, made.finery),
            ] {
                p.store[good] = p.store[good].clamp(0.0, 3.0 * needs[good].max(own) + 6.0);
            }
            let short = 1.0 - (p.store[Good::Finery] / needs[Good::Finery].max(0.01)).min(1.0);
            p.store[Good::Finery] -= needs[Good::Finery] * (1.0 - short);
            for v in &mut p.provinces {
                v.grievance += poor * short;
            }
        }
    }

    fn eat(&mut self) {
        for seat in Seat::ALL {
            let r = &self.rules;
            let (die, leave, births, crowd, ration, spoil, granary) = (
                r.die, r.leave, r.births, r.crowd, r.ration, r.spoil, r.granary,
            );
            let (immune, village) = (r.plague_immune as u8, r.village);
            let (starving, on_half) = (r.hunger_anger, r.ration_anger);
            let start = seat.site().people;
            let p = &mut self.palaces[seat];
            let people = p.people();
            if p.fate.is_some() {
                // Villages among the ruins feed themselves, and only themselves.
                let more = births * (1.0 - people / (village * start));
                scale(&mut p.folk, 1.0 + more);
                continue;
            }
            let wanted = people * if p.rationing { 1.0 - ration } else { 1.0 };
            let eaten = p.store[Good::Grain].clamp(0.0, wanted);
            let hunger = 1.0 - eaten / wanted.max(0.01);
            p.store[Good::Grain] =
                ((p.store[Good::Grain] - eaten) * (1.0 - spoil)).clamp(0.0, granary * people);
            let sickness = if p.sick > 0 {
                self.rules.plague_death
            } else {
                0.0
            };
            if p.sick == 1 {
                p.spared = immune;
            }
            p.sick = p.sick.saturating_sub(1);
            p.spared = p.spared.saturating_sub(1);
            let died = people * (hunger * die + sickness);
            let gone = if hunger > 0.06 {
                people * hunger * leave
            } else {
                0.0
            };
            scale(&mut p.folk, 1.0 - hunger * die - sickness);
            if hunger < 0.03 && !p.rationing {
                scale(&mut p.folk, 1.0 + births * (1.0 - people / (crowd * start)));
            }
            (p.books.eaten, p.books.hunger, p.books.died, p.books.left) =
                (eaten, hunger, died, gone);
            p.starved |= hunger > 0.15;
            for v in &mut p.provinces {
                v.grievance += starving * hunger + if p.rationing { on_half } else { 0.0 };
            }
            if hunger > 0.06 {
                self.tell(Event::Hunger(seat, hunger));
            }
            if gone > 0.0 {
                self.leave(seat, gone, 0.35);
            }
        }
    }

    /// People take the road from a palace.
    fn leave(&mut self, seat: Seat, how_many: f32, temper: f32) {
        let p = &mut self.palaces[seat];
        let share = (how_many / p.people().max(0.01)).min(1.0);
        let mut folk = p.folk;
        scale(&mut folk, share);
        scale(&mut p.folk, 1.0 - share);
        let arms = p.bronze * 0.7;
        self.gather(folk, arms, temper, seat, None);
    }

    /// Adds people to the band that waits at a palace, or starts one there.
    fn gather(&mut self, folk: Seats<f32>, arms: f32, temper: f32, at: Seat, lead: Option<Seat>) {
        let many: f32 = folk.iter().map(|(_, n)| *n).sum();
        if many < 0.01 {
            return;
        }
        if lead.is_none()
            && let Some(b) = self
                .bands
                .iter_mut()
                .find(|b| b.at == at && b.lead.is_none())
        {
            let k = many / (many + b.people());
            b.arms += (arms - b.arms) * k;
            b.temper += (temper - b.temper) * k;
            for (seat, n) in folk.iter() {
                b.folk[seat] += n;
            }
            return;
        }
        let id = self.next_id();
        self.bands.push(Band {
            id,
            folk,
            arms,
            temper,
            at,
            to: at,
            years: 0,
            lead,
            settle: false,
        });
    }

    /// Anger, province by province.
    fn stir(&mut self) {
        for seat in Seat::ALL {
            if !self.palaces[seat].standing() {
                continue;
            }
            for k in 0..3 {
                let mut rng = self.rng(Salt::Household, seat.index() * 4 + k);
                let p = &mut self.palaces[seat];
                let Some(v) = p.provinces.get_mut(k) else {
                    continue;
                };
                // One household a year changes its mind about how much it will bear.
                let (which, change) = (rng.below(HOUSEHOLDS), 0.07 * rng.bipolar());
                if let Some(h) = v.households.get_mut(which) {
                    *h = (*h + change).clamp(0.2, 1.2);
                }
                v.households.sort_by(f32::total_cmp);
                v.lost = v.lost.saturating_sub(1);
                let risen = v.risen(0.0);
                if v.lost == 0 && risen >= HOUSEHOLDS / 2 {
                    v.lost = 4;
                    v.grievance *= 0.35;
                    p.store[Good::Grain] *= 0.88;
                    let gone = p.people() * 0.08;
                    self.tell(Event::Rising(seat, k as u8));
                    self.leave(seat, gone, 0.6);
                } else {
                    v.grievance *= 0.84;
                }
            }
            let p = &self.palaces[seat];
            if p.provinces.iter().all(|v| v.lost > 0) || p.people() < 0.25 * seat.site().people {
                self.tell(Event::Abandoned(seat));
                self.fall(seat, Fate::Abandoned);
            }
        }
    }

    /// The spears a palace can put on its walls, without the walls.
    pub fn fighters(&self, seat: Seat) -> f32 {
        let p = &self.palaces[seat];
        p.people()
            * self.rules.fighters
            * (0.35 + 0.65 * p.bronze)
            * if p.sick > 0 { 0.8 } else { 1.0 }
    }

    /// What an attacker must beat: walls, spears, and the brothers who come.
    pub fn defence(&self, seat: Seat) -> f32 {
        let p = &self.palaces[seat];
        let home = if p.marching.is_some() { 0.5 } else { 1.0 };
        let brothers = self
            .desk(seat)
            .filter(|t| t.pact == Pact::Brothers && t.sealed());
        let aid: f32 = brothers
            .filter(|t| t.fired() || self.trust[seat][t.other(seat)] > 0.6)
            .map(|t| self.fighters(t.other(seat)) * self.rules.brother_arms)
            .sum();
        self.fighters(seat) * home * (1.0 + self.rules.wall * f32::from(p.walls)) + aid
    }

    /// The strength of people with nowhere to go back to.
    pub fn onslaught(&self, band: &Band) -> f32 {
        band.people() * self.rules.fighters * self.rules.desperate * (0.35 + 0.65 * band.arms)
    }

    /// Whether people who are refused try the gates: they must be angry enough, and enough.
    pub fn dares(&self, band: &Band, host: Seat) -> bool {
        band.temper >= 0.45 && self.onslaught(band) >= 0.45 * self.defence(host)
    }

    /// The chances that these people, if refused, plunder this palace and that they burn it.
    pub fn danger(&self, band: &Band, host: Seat) -> (f32, f32) {
        if self.dares(band, host) {
            odds(self.onslaught(band), self.defence(host), self.rules.burn)
        } else {
            (0.0, 0.0)
        }
    }

    /// The strength of an army sent to a neighbour.
    pub fn army(&self, seat: Seat) -> f32 {
        self.fighters(seat) * self.rules.army
    }

    fn march(&mut self) {
        for seat in Seat::ALL {
            let Some((to, since)) = self.palaces[seat].marching else {
                continue;
            };
            if self.year == since {
                continue;
            }
            self.palaces[seat].marching = None;
            if !self.palaces[seat].standing() || !self.palaces[to].standing() {
                continue;
            }
            for id in self
                .tablets
                .iter()
                .filter(|t| t.has(seat) && t.has(to))
                .map(|t| t.id)
                .collect::<Vec<_>>()
            {
                self.end_by(seat, id);
            }
            for by in Seat::ALL {
                self.shift_trust(seat, by, if by == to { -1.0 } else { -0.2 });
            }
            let luck = self.rng(Salt::Luck, 50 + seat.index()).unit();
            let mut how = clash(self.army(seat), self.defence(to), self.rules.burn, luck);
            // An army goes home with what it can carry: only an open town burns.
            if how == Clash::Burned && self.palaces[to].walls > 0 {
                how = Clash::Plundered;
            }
            self.palaces[to].raided.push(seat);
            let p = &mut self.palaces[seat];
            p.store[Good::Grain] *= 0.88;
            p.bronze = (p.bronze - 0.08).max(0.0);
            scale(
                &mut p.folk,
                if how == Clash::Repelled { 0.95 } else { 0.98 },
            );
            match how {
                Clash::Repelled => self.tell(Event::Repelled(to, seat)),
                Clash::Plundered => {
                    self.plunder(to, 0.5, Some(seat));
                    self.tell(Event::Plundered(to, seat));
                }
                Clash::Burned => {
                    self.plunder(to, 0.8, Some(seat));
                    self.tell(Event::Burned(to, seat));
                    self.fall(to, Fate::Burned);
                }
            }
            if how == Clash::Repelled {
                self.palaces[to].won = true;
            } else {
                self.palaces[seat].won = true;
            }
        }
    }

    /// Takes a share of every store; an army carries it home.
    fn plunder(&mut self, from: Seat, share: f32, to: Option<Seat>) {
        let p = &mut self.palaces[from];
        let mut taken = p.store;
        for (good, amount) in p.store.iter_mut() {
            taken[good] = *amount * share;
            *amount -= taken[good];
        }
        p.walls = p.walls.saturating_sub(1);
        scale(&mut p.folk, 0.94);
        for v in &mut p.provinces {
            v.grievance += 0.08;
        }
        if let Some(to) = to {
            for (good, amount) in taken.iter() {
                self.palaces[to].store[good] += amount * 0.8;
            }
        }
    }

    /// A palace ends. Some of its people die, some stay in its ruins as villagers, most take the
    /// road, and every court that leaned on it is dropped at once.
    fn fall(&mut self, seat: Seat, fate: Fate) {
        let ids: Vec<u32> = self.desk(seat).map(|t| t.id).collect();
        for id in ids {
            self.finish(id, End::Fell(seat));
        }
        let year = self.year;
        let p = &mut self.palaces[seat];
        p.fate = Some((year, fate));
        let mut road = p.folk;
        scale(&mut road, 0.5);
        scale(&mut p.folk, if fate == Fate::Burned { 0.2 } else { 0.3 });
        let arms = p.bronze;
        p.store = Goods::default();
        p.reliance = 0.0;
        p.shut = false;
        p.holds_water = false;
        self.gather(road, arms, 0.5, seat, Some(seat));
    }

    /// The people on the road arrive, are answered, and choose where to go next.
    fn roam(&mut self) {
        let mut roads = std::mem::take(&mut self.bands);
        for (k, b) in roads.iter_mut().enumerate() {
            if b.years > 0 || b.to != b.at {
                self.arrive(b, k);
            }
        }
        // Those who found a place are gone; those who meet on the road go on together.
        let mut merged: Vec<Band> = Vec::new();
        for b in roads.into_iter().chain(std::mem::take(&mut self.bands)) {
            if b.people() < 0.12 {
                // Too few to be anyone's worry: the nearest villages take them in.
                for (seat, n) in b.folk.iter() {
                    self.palaces[b.at].folk[seat] += n;
                }
                continue;
            }
            match merged
                .iter_mut()
                .find(|m| m.at == b.at && (m.lead.is_none() || b.lead.is_none()))
            {
                Some(m) => {
                    let share = b.people() / (b.people() + m.people());
                    m.arms += (b.arms - m.arms) * share;
                    m.temper += (b.temper - m.temper) * share;
                    for (seat, n) in b.folk.iter() {
                        m.folk[seat] += n;
                    }
                    m.lead = m.lead.or(b.lead);
                }
                None => merged.push(b),
            }
        }
        self.bands = merged;
        for k in 0..self.bands.len() {
            let to = self.bands.get(k).map(|b| self.next_stop(b, k));
            if let (Some(b), Some((to, settle))) = (self.bands.get_mut(k), to) {
                (b.to, b.settle) = (to, settle);
                b.years = b.years.saturating_add(1);
            }
        }
    }

    /// Where people go who nobody leads: to the fullest granary they can hope to reach, or to
    /// empty ruins once they are tired of the road.
    fn next_stop(&self, b: &Band, k: usize) -> (Seat, bool) {
        let mut rng = self.rng(Salt::Wander, k);
        let mut best = (b.at, false, f32::MIN);
        let power = self.onslaught(b);
        for to in b.at.neighbours().iter().chain([&b.at]).copied() {
            let p = &self.palaces[to];
            let luck = 0.25 * rng.unit();
            let (score, settle) = if p.standing() {
                let bread = p.store[Good::Grain] / b.people().max(0.5);
                let hope = power / (power + self.defence(to));
                let been = if to == b.at { 0.45 } else { 0.0 };
                (
                    bread.min(3.0) * 0.25 + hope * (0.5 + b.temper) - been,
                    false,
                )
            } else {
                let room = 1.0 - p.people() / (self.rules.village * to.site().people);
                (room * (0.3 + 0.2 * f32::from(b.years.min(6))), true)
            };
            if score + luck > best.2 {
                best = (to, settle, score + luck);
            }
        }
        (best.0, best.1)
    }

    /// What a court does about people at its gate when it has said nothing.
    pub fn usual_answer(&self, seat: Seat, b: &Band) -> Answer {
        let p = &self.palaces[seat];
        let (plundered, burned) = self.danger(b, seat);
        if plundered + burned > 0.25 && p.store[Good::Grain] > 0.5 * b.people() + 0.5 * p.people() {
            Answer::Feed
        } else {
            Answer::Refuse
        }
    }

    fn arrive(&mut self, b: &mut Band, k: usize) {
        let host = b.to;
        b.at = host;
        let many = b.people();
        let from = b.mostly();
        if !self.palaces[host].standing() {
            let room = self.rules.village * host.site().people - self.palaces[host].people();
            if b.settle && room > 0.0 {
                let share = (room / many).min(1.0);
                for (seat, n) in b.folk.iter_mut() {
                    self.palaces[host].folk[seat] += *n * share;
                    *n *= 1.0 - share;
                }
                self.tell(Event::Settled(host, from, many * share));
            }
            // The road takes its toll of those who go on.
            scale(&mut b.folk, 0.93);
            return;
        }
        let said = self.palaces[host]
            .answers
            .iter()
            .find(|(id, _)| *id == b.id)
            .map(|(_, how)| *how);
        let mut answer = said.unwrap_or_else(|| self.usual_answer(host, b));
        let bread = 0.5 * many;
        if answer == Answer::Feed && self.palaces[host].store[Good::Grain] < bread {
            answer = Answer::Refuse;
        }
        // Those who mean to take it do not wait to be asked in, unless they are asked in.
        match answer {
            Answer::Admit => {
                let p = &mut self.palaces[host];
                let strangers = many / p.people().max(0.1);
                for (seat, n) in b.folk.iter_mut() {
                    p.folk[seat] += *n;
                    *n = 0.0;
                }
                for v in &mut p.provinces {
                    v.grievance += (0.22 * strangers).min(0.25);
                }
                p.fed = true;
                self.tell(Event::Admitted(host, from, many));
                for by in Seat::ALL {
                    self.shift_trust(host, by, if by == from { 0.12 } else { 0.02 });
                }
            }
            Answer::Feed => {
                let p = &mut self.palaces[host];
                p.store[Good::Grain] -= bread;
                p.fed = true;
                b.temper = (b.temper - 0.3).max(0.0);
                self.tell(Event::Fed(host, from, many));
                self.shift_trust(host, from, 0.05);
            }
            Answer::Refuse => {
                let (attack, defence) = (self.onslaught(b), self.defence(host));
                if !self.dares(b, host) {
                    b.temper = (b.temper + 0.35).min(1.0);
                    scale(&mut b.folk, 0.85);
                    self.tell(Event::TurnedAway(host, from, many));
                    return;
                }
                let luck = self.rng(Salt::Luck, k).unit();
                match clash(attack, defence, self.rules.burn, luck) {
                    Clash::Repelled => {
                        scale(&mut b.folk, 0.6);
                        b.temper = 0.4;
                        let p = &mut self.palaces[host];
                        scale(&mut p.folk, 0.985);
                        p.won = true;
                        self.tell(Event::Repelled(host, from));
                    }
                    Clash::Plundered => {
                        scale(&mut b.folk, 0.9);
                        b.arms = (b.arms + 0.15).min(1.0);
                        b.temper = 0.5;
                        self.plunder(host, 0.5, None);
                        self.tell(Event::Plundered(host, from));
                    }
                    Clash::Burned => {
                        scale(&mut b.folk, 0.92);
                        b.arms = (b.arms + 0.25).min(1.0);
                        b.temper = 0.6;
                        self.tell(Event::Burned(host, from));
                        self.fall(host, Fate::Burned);
                    }
                }
            }
        }
    }

    /// Tablets run out, tempers settle, a new year's seals are cut.
    fn age(&mut self) {
        let (year, term) = (self.year, self.rules.term as u16);
        let ended: Vec<(u32, End)> = self
            .tablets
            .iter()
            .filter_map(|t| match t.clay {
                Clay::Offered => (year > t.written).then_some((t.id, End::Unanswered)),
                // A fired tablet runs its years from the kiln.
                Clay::Wet => (year >= t.written + term).then_some((t.id, End::Kept)),
                Clay::Fired(when) => (year >= when + term).then_some((t.id, End::Kept)),
            })
            .collect();
        for (id, end) in ended {
            if let Some(t) = self.tablet(id)
                && t.fired()
            {
                let (a, b) = (t.from, t.to);
                self.shift_trust(a, b, 0.1);
                self.shift_trust(b, a, 0.1);
            }
            self.finish(id, end);
        }
        let (seals, kept) = (self.rules.seals as u8, self.rules.seals_kept as u8);
        for (_, p) in self.palaces.iter_mut() {
            p.seals = (p.seals + seals).min(kept.max(p.seals));
            if year % 22 == 21 {
                p.heirs = (p.heirs + 1).min(3);
            }
        }
        for a in Seat::ALL {
            for b in Seat::ALL {
                let t = &mut self.trust[a][b];
                *t += (0.45 - *t) * 0.012;
            }
        }
    }
}

fn scale(folk: &mut Seats<f32>, k: f32) {
    for (_, n) in folk.iter_mut() {
        *n = (*n * k).max(0.0);
    }
}

/// Gifts to three households. A court that has asked knows which three hold the rest back from
/// rising; one that has not gives to whoever is at the door.
pub fn soothe(v: &mut Province, year: u16, mut door: impl FnMut() -> usize) {
    let knows = v.asked.is_some_and(|y| year <= y + 12);
    v.grievance = (v.grievance - 0.05).max(0.0);
    for k in 0..3 {
        let at = if knows {
            HOUSEHOLDS / 2 - 1 - k
        } else {
            door()
        };
        if let Some(h) = v.households.get_mut(at) {
            *h = (*h + 0.3).min(1.2);
        }
    }
    v.households.sort_by(f32::total_cmp);
}
