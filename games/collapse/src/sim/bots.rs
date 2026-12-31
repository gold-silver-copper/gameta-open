//! Courts that play themselves. Each is given only [`World::seen_by`]'s picture and answers with
//! the same [`Order`]s a player has.
//!
//! The six styles are six ways to live through the century, not six strengths of one way. The
//! planner has no style: it tries its best few ideas in futures of its own and keeps the one that
//! ends best.

use super::{
    Answer, Approach, Deed, Good, Ledger, Order, Pact, RAISE_COST, SOOTHE_COST, Score, Seat, Seats,
    World, value,
};
use seed::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Style {
    /// Full granaries, high walls, few friends.
    Hoarder,
    /// Fires everything, marries its children away, stands or falls with the others.
    Weaver,
    /// Keeps its clay wet, changes its figures, reads other people's letters.
    Fox,
    /// Stone and gold, and inscriptions.
    Builder,
    /// Opens the gates.
    Shepherd,
    /// Takes it.
    Raider,
}

impl Style {
    pub const ALL: [Style; 6] = [
        Style::Hoarder,
        Style::Weaver,
        Style::Fox,
        Style::Builder,
        Style::Shepherd,
        Style::Raider,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Hoarder => "Hoarder",
            Style::Weaver => "Weaver",
            Style::Fox => "Fox",
            Style::Builder => "Builder",
            Style::Shepherd => "Shepherd",
            Style::Raider => "Raider",
        }
    }

    fn traits(self, year: u16) -> Traits {
        let even = Traits {
            trade: 1.0,
            fire: 0.5,
            brothers: 0.5,
            walls: 0.6,
            reserve: 0.25,
            stone: 0.5,
            mercy: 0.4,
            care: 0.6,
            skim: 0.0,
            war: 0.0,
            faith: 0.7,
        };
        match self {
            Style::Hoarder => Traits {
                trade: 0.9,
                // What it is sure of, once it is sure.
                fire: if year < 35 { 0.15 } else { 1.0 },
                brothers: 0.3,
                walls: 1.2,
                reserve: 0.6,
                stone: 0.9,
                mercy: 0.1,
                care: 1.1,
                ..even
            },
            Style::Weaver => Traits {
                trade: 1.2,
                fire: 1.3,
                brothers: 1.2,
                walls: 0.4,
                faith: 1.0,
                ..even
            },
            Style::Fox => Traits {
                trade: 1.3,
                // Free while the world lasts, and on record before it ends.
                fire: if year < 45 { 0.0 } else { 1.2 },
                brothers: 0.5,
                skim: 0.8,
                faith: 0.25,
                stone: 1.0,
                ..even
            },
            Style::Builder => Traits {
                fire: 0.6,
                stone: 1.6,
                walls: 0.3,
                trade: 1.1,
                ..even
            },
            Style::Shepherd => Traits {
                mercy: 1.3,
                brothers: 0.9,
                fire: 0.7,
                care: 1.1,
                reserve: 0.4,
                ..even
            },
            Style::Raider => Traits {
                war: 1.0,
                fire: 0.75,
                brothers: 0.3,
                walls: 0.8,
                stone: 1.2,
                faith: 0.4,
                ..even
            },
        }
    }
}

/// How much a court cares for each kind of thing.
#[derive(Clone, Copy, Debug)]
struct Traits {
    trade: f32,
    fire: f32,
    brothers: f32,
    walls: f32,
    /// Grain it wants over at the end of a year, as a share of what it eats.
    reserve: f32,
    stone: f32,
    mercy: f32,
    care: f32,
    skim: f32,
    war: f32,
    /// Hunger it bears, rather than keep back what it promised.
    faith: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Bot {
    /// Gives no orders at all.
    Idle,
    /// Any legal order.
    Random,
    Style(Style),
    Planner,
}

impl Bot {
    pub fn name(self) -> &'static str {
        match self {
            Bot::Idle => "Idle",
            Bot::Random => "Random",
            Bot::Style(s) => s.name(),
            Bot::Planner => "Planner",
        }
    }

    /// This court's orders for the year. `seen` is what it sees; `luck` decides ties and rolls.
    pub fn orders(self, seen: &World, me: Seat, luck: u64) -> Vec<Order> {
        match self {
            Bot::Idle => Vec::new(),
            Bot::Random => random(seen, me, &mut Rng::stream(luck, 1, me.index() as u64)),
            Bot::Style(style) => {
                if !seen.palaces[me].standing() {
                    return lead(seen, me);
                }
                let l = Ledger::of(seen);
                let mut orders = chores(seen, &l, me, style.traits(seen.year));
                spend(
                    seen,
                    me,
                    ideas(seen, &l, me, style.traits(seen.year)),
                    &mut orders,
                );
                orders
            }
            Bot::Planner => plan(seen, me, luck),
        }
    }
}

/// Runs one year with a bot at every seat, each seeing only its own picture; `except` gives the
/// orders of one seat from outside (a player's, or a probe's).
pub fn year(w: &mut World, bots: &Seats<Bot>, except: Option<(Seat, Vec<Order>)>) {
    let luck = seed::mix(w.seed(), 0x5ea1);
    let orders = Seats::from_fn(|seat| match &except {
        Some((who, orders)) if *who == seat => orders.clone(),
        _ if bots[seat] == Bot::Idle => Vec::new(),
        _ => bots[seat].orders(
            &w.seen_by(seat, seed::mix(luck, seat.index() as u64)),
            seat,
            luck,
        ),
    });
    w.step(&orders);
}

/// A year of a future being imagined: every court is taken to be of its likely style and to know
/// what the dreamer knows, which spares ten pictures a year.
fn dreamt(w: &mut World, styles: &Seats<Style>, except: Option<(Seat, &[Order])>) {
    let l = Ledger::of(w);
    let orders = Seats::from_fn(|seat| match except {
        Some((who, orders)) if who == seat => orders.to_vec(),
        _ if !w.palaces[seat].standing() => lead(w, seat),
        _ => {
            let t = styles[seat].traits(w.year);
            let mut orders = chores(w, &l, seat, t);
            spend(w, seat, ideas(w, &l, seat, t), &mut orders);
            orders
        }
    });
    w.step(&orders);
}

/// Where a fallen court takes its people: to the nearest ruins with room, or to whoever would
/// lose least by letting them in.
fn lead(w: &World, me: Seat) -> Vec<Order> {
    let Some(b) = w.band_of(me) else {
        return Vec::new();
    };
    let mut best: Option<(f32, Order)> = None;
    for to in b.at.neighbours().iter().copied().chain([b.at]) {
        let p = &w.palaces[to];
        let (score, how) = if p.standing() {
            let bread = p.store[Good::Grain] / (b.people() + 0.3 * p.people());
            let hope = w.onslaught(b) / w.defence(to).max(0.1);
            if hope > 1.3 {
                (bread + 0.4, Approach::Seize)
            } else {
                (bread * (0.4 + w.trust[me][to]), Approach::Beg)
            }
        } else {
            let room = w.rules.village * to.site().people - p.people();
            (0.9 * (room / b.people()).clamp(0.0, 1.0), Approach::Settle)
        };
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, Order::Lead { to, how }));
        }
    }
    best.map(|(_, order)| order).into_iter().collect()
}

/// What costs no seal: answers, agreements, what to keep back, when to eat less.
fn chores(w: &World, l: &Ledger, me: Seat, t: Traits) -> Vec<Order> {
    let mut orders = Vec::new();
    let p = &w.palaces[me];
    let f = w.forecast(me);
    let hungry = f.hunger > 0.04 || f.left < 0.4 * t.reserve * f.need;
    if hungry != p.rationing {
        orders.push(Order::Ration(hungry));
    }
    if f.hunger > 0.05 {
        // Bread promised away is kept back, wet promises first, fired ones only in despair.
        let mut short = f.hunger * f.need;
        for fired in [false, true] {
            let bears = if fired {
                0.08 + 0.4 * t.faith
            } else {
                0.04 + 0.1 * t.faith
            };
            for d in w.desk(me).filter(|d| d.sealed() && d.fired() == fired) {
                let Some(g) = d.gives(me).filter(|g| g.good == Good::Grain) else {
                    continue;
                };
                if short / f.need > bears {
                    orders.push(Order::Withhold { tablet: d.id });
                    short -= f32::from(g.amount);
                }
            }
        }
    }
    let near_plague = p.sick == 0
        && w.desk(me)
            .filter(|d| d.sealed() && w.palaces[d.other(me)].sick > 0)
            .count()
            >= 2;
    let shut = near_plague && t.faith < 0.6;
    if shut != p.shut {
        orders.push(Order::Shut(shut));
    }
    if me.upstream_of(Seat::Babylon) {
        let hold = w.omens.now[me.site().region] < 0.85 && t.mercy < 1.0;
        if hold != p.holds_water {
            orders.push(Order::HoldWater(hold));
        }
    }
    let mut desk = w.desk(me).filter(|d| d.sealed()).count();
    let mut l = l.clone();
    // The best offer is sealed first, and the rest are weighed again after it: whoever offers more
    // is not beaten by whoever wrote sooner.
    let mut offers: Vec<&super::Tablet> =
        w.desk(me).filter(|d| !d.sealed() && d.to == me).collect();
    while desk < super::DESK {
        let liking = |d: &super::Tablet| {
            let lean = w.leaning(&l, me, d.from, &d.pact, false);
            match d.pact {
                Pact::Brothers => lean + 0.5 * (t.brothers - 0.5) - 0.05,
                Pact::Trade { .. } => lean * t.trade,
            }
        };
        let best = offers.iter().enumerate().map(|(k, d)| (k, liking(d)));
        let Some((k, _)) = best
            .filter(|(_, v)| *v > 0.15)
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        let d = offers.remove(k);
        orders.push(Order::Seal { tablet: d.id });
        l.enter(d);
        desk += 1;
    }
    for d in w.desk(me) {
        let (other, writer) = (d.other(me), d.from == me);
        if d.sealed() && !d.fired() {
            // An agreed wet tablet is already in the ledger; what counts is losing it.
            let keeps = -w.without(&l, me, d);
            let asked = *d.asked.side(!writer);
            if asked
                && !*d.asked.side(writer)
                && t.fire > 0.05
                && keeps > 0.0
                && w.trust[other][me] > 0.75 - 0.35 * t.fire
            {
                orders.push(Order::Fire { tablet: d.id });
            } else if keeps < -0.8 - t.faith {
                orders.push(Order::Break { tablet: d.id });
            }
        }
    }
    for b in w.bands.iter().filter(|b| b.to == me) {
        orders.push(Order::Answer {
            band: b.id,
            how: welcome(w, me, b, t, f.left),
        });
    }
    orders
}

fn welcome(w: &World, me: Seat, b: &super::Band, t: Traits, left: f32) -> Answer {
    let p = &w.palaces[me];
    let (plundered, burned) = w.danger(b, me);
    let danger = plundered * 0.3 + burned;
    let room = 1.2 * me.site().people - p.people() - b.people();
    let bread = left / b.people().max(0.1);
    let angry = p.provinces.iter().map(|v| v.grievance).fold(0.0, f32::max);
    let admit = t.mercy * 0.8 + 0.5 * bread.min(1.5) + if room > 0.0 { 0.2 } else { -0.5 }
        - 2.0 * angry
        + danger
        - 0.6;
    let feed = t.mercy * 0.4 + 0.4 * bread.min(1.0) + danger - 0.6;
    if admit > 0.0 && admit >= feed {
        Answer::Admit
    } else if feed > 0.0 {
        Answer::Feed
    } else {
        Answer::Refuse
    }
}

/// Everything this court could spend a seal on, with how much it wants to.
fn ideas(w: &World, l: &Ledger, me: Seat, t: Traits) -> Vec<(f32, Order)> {
    // Bread to be put by is not for sale.
    let mut l = l.clone();
    l.needs[me][Good::Grain] *= 1.0 + 0.4 * t.reserve;
    let l = &l;
    let mut ideas: Vec<(f32, Order)> = Vec::new();
    let p = &w.palaces[me];
    let live = w.desk(me).count();
    let left = f32::from(w.rules.last_year().saturating_sub(w.year));
    for other in Seat::ALL
        .into_iter()
        .filter(|o| *o != me && w.palaces[*o].standing())
    {
        if live < super::DESK
            && w.desk(me)
                .filter(|d| d.other(me) == other && !d.sealed())
                .count()
                == 0
        {
            if let Some((pact, gain)) = w.suggest(l, me, other) {
                ideas.push((
                    t.trade * gain.min(4.0) * (left / 12.0).min(1.0),
                    Order::Offer { to: other, pact },
                ));
            }
            if p.heirs > 0 && !w.brothers(me, other) {
                let mine = w.leaning(l, me, other, &Pact::Brothers, true);
                let theirs = w.leaning(l, other, me, &Pact::Brothers, false);
                if theirs > 0.1 && mine > 0.0 {
                    ideas.push((
                        t.brothers * (0.8 + mine),
                        Order::Offer {
                            to: other,
                            pact: Pact::Brothers,
                        },
                    ));
                }
            }
        }
        if t.war > 0.0 && me.neighbours().contains(&other) && p.marching.is_none() && w.year > 14 {
            let (plundered, burned) = super::step::odds(w.army(me), w.defence(other), w.rules.burn);
            let loot = w.palaces[other].store[Good::Grain] / p.people();
            let ties = w
                .desk(me)
                .filter(|d| d.other(me) == other && d.fired())
                .count() as f32;
            let open = w.palaces[other].walls == 0;
            let want =
                1.9 * (plundered + burned) + if open { burned } else { 0.0 } - 0.9 + loot - ties;
            if plundered + burned > 0.55 {
                ideas.push((t.war * want, Order::March { to: other }));
            }
        }
    }
    for d in w.desk(me).filter(|d| d.sealed() && !d.fired()) {
        let (other, writer) = (d.other(me), d.from == me);
        let faith = w.trust[other][me];
        if w.rules.firing > 0.0
            && !*d.asked.side(writer)
            && !*d.asked.side(!writer)
            && faith > 0.7 - 0.3 * t.fire
        {
            let keeps = -w.without(l, me, d);
            ideas.push((
                t.fire * (0.6 + 0.4 * keeps.clamp(0.0, 3.0) + faith),
                Order::Fire { tablet: d.id },
            ));
        }
    }
    if t.skim > 0.0 {
        for d in w.tablets.iter().filter(|d| !d.fired() && !d.has(me)) {
            if let Pact::Trade { give, take } = d.pact {
                let gain = w.rules.skim * (l.worth(me, give, true) + l.worth(me, take, true));
                ideas.push((t.skim * (0.3 + gain), Order::Skim { tablet: d.id }));
            }
        }
    }
    // The strongest people on the road within reach, and what they would meet here.
    let near = |b: &&super::Band| b.to == me || b.at == me || b.at.neighbours().contains(&me);
    let coming = |s: &Seat| w.palaces[*s].marching.is_some_and(|(to, _)| to == me);
    let armies = me
        .neighbours()
        .iter()
        .filter(|s| coming(s))
        .map(|s| w.army(*s));
    let threat = w
        .bands
        .iter()
        .filter(near)
        .map(|b| w.onslaught(b))
        .chain(armies)
        .fold(0.0, f32::max);
    let abroad = if w.year > 30 { 0.35 } else { 0.0 };
    let fear = (threat / w.defence(me).max(0.1)).min(1.6) + abroad;
    if p.walls < super::MOST_WALLS {
        if p.quarry > 0 {
            ideas.push((t.walls * 1.6 * fear, Order::Wall { monument: false }));
        } else if !p.monuments.is_empty() {
            ideas.push((t.walls * (1.6 * fear - 0.8), Order::Wall { monument: true }));
        }
    }
    let gold = p.store[Good::Finery];
    if p.quarry > 0 && gold >= RAISE_COST {
        let deed = deed(w, me);
        let honest = if w.is_true(me, deed) { 0.4 } else { -0.5 };
        let again = p.monuments.iter().filter(|m| m.deed == deed).count() as f32;
        ideas.push((
            t.stone * (0.9 + honest + 0.03 * gold - 0.6 * again),
            Order::Raise { deed },
        ));
    }
    for (k, v) in p.provinces.iter().enumerate() {
        let near = 1.0 - (v.tip() - v.grievance) / 0.35;
        let province = k as u8;
        if v.asked.is_none() && v.grievance > 0.12 {
            ideas.push((t.care * (0.7 + 2.0 * v.grievance), Order::Ask { province }));
        }
        if near > 0.0 && v.lost == 0 && gold >= SOOTHE_COST {
            ideas.push((t.care * 2.6 * near, Order::Soothe { province }));
        }
    }
    ideas
}

/// The best thing to have carved that is true, or the best there is.
pub fn deed(w: &World, me: Seat) -> Deed {
    let p = &w.palaces[me];
    let said = |d: Deed| p.monuments.iter().any(|m| m.deed == d);
    let brother = Seat::ALL
        .into_iter()
        .find(|o| w.brothers(me, *o))
        .map(Deed::Brotherhood);
    let all = [
        Some(Deed::FedTheHungry),
        brother,
        Some(Deed::Victory),
        Some(Deed::Endured),
    ];
    let new = all
        .into_iter()
        .flatten()
        .filter(|d| !said(*d) && w.is_true(me, *d))
        .chain([Deed::Victory]);
    new.into_iter().next().unwrap_or(Deed::Victory)
}

impl World {
    /// What a court would gain by a sealed tablet's end (below 0: what it would lose).
    pub fn without(&self, l: &Ledger, me: Seat, d: &super::Tablet) -> f32 {
        match (d.gives(me), d.takes(me)) {
            (Some(gives), Some(gets)) => {
                let size = (0.05 * l.needs[me][Good::Grain]).max(0.3);
                let back = f32::from(gives.amount)
                    * l.price(me, gives.good, f32::from(gives.amount) * 0.5);
                let gone = f32::from(gets.amount)
                    * 0.9
                    * l.price(me, gets.good, -f32::from(gets.amount) * 0.5);
                let water = |load: super::Load, v: f32| {
                    if load.good == Good::Water {
                        value::plain(Good::Water)
                    } else {
                        v
                    }
                };
                (water(gives, back)
                    - water(gets, gone) * (0.45 + 0.55 * self.trust[d.other(me)][me]))
                    / size
            }
            _ => -self.leaning(l, me, d.other(me), &Pact::Brothers, true),
        }
    }
}

/// Takes ideas from the best down while there are seals for them.
fn spend(w: &World, me: Seat, mut ideas: Vec<(f32, Order)>, orders: &mut Vec<Order>) {
    ideas.sort_by(|a, b| b.0.total_cmp(&a.0));
    let p = &w.palaces[me];
    let (mut seals, mut gold, mut quarry) = (p.seals, p.store[Good::Finery], p.quarry);
    let keep = if w.year < 6 { 0 } else { 1 };
    for (want, order) in ideas {
        let cost = w.cost(&order);
        // The last seal is kept for something pressing.
        let floor = if seals.saturating_sub(cost) < keep {
            1.1
        } else {
            0.55
        };
        if want < floor || cost > seals {
            continue;
        }
        let stone = matches!(order, Order::Raise { .. } | Order::Wall { monument: false });
        let price = match order {
            Order::Raise { .. } => RAISE_COST,
            Order::Soothe { .. } => SOOTHE_COST,
            _ => 0.0,
        };
        if price > gold || (stone && quarry == 0) {
            continue;
        }
        gold -= price;
        quarry -= u8::from(stone);
        seals -= cost;
        orders.push(order);
    }
}

/// Every kind of order this court could give now, one or a few of each: what a probe or a random
/// court chooses among.
pub fn menu(w: &World, me: Seat) -> Vec<Order> {
    let mut all: Vec<Order> = Vec::new();
    if !w.palaces[me].standing() {
        if let Some(b) = w.band_of(me) {
            for to in b.at.neighbours().iter().copied().chain([b.at]) {
                all.extend(
                    [Approach::Beg, Approach::Seize, Approach::Settle]
                        .map(|how| Order::Lead { to, how }),
                );
            }
        }
    } else {
        let l = Ledger::of(w);
        for other in Seat::ALL
            .into_iter()
            .filter(|o| *o != me && w.palaces[*o].standing())
        {
            all.extend(
                w.suggest(&l, me, other)
                    .map(|(pact, _)| Order::Offer { to: other, pact }),
            );
            all.push(Order::Offer {
                to: other,
                pact: Pact::Brothers,
            });
            all.push(Order::March { to: other });
        }
        for t in &w.tablets {
            let tablet = t.id;
            all.extend([
                Order::Seal { tablet },
                Order::Fire { tablet },
                Order::Break { tablet },
            ]);
            all.extend([Order::Withhold { tablet }, Order::Skim { tablet }]);
        }
        for province in 0..3 {
            all.extend([Order::Ask { province }, Order::Soothe { province }]);
        }
        for b in w.bands.iter().filter(|b| b.to == me) {
            all.extend(
                [Answer::Admit, Answer::Feed, Answer::Refuse]
                    .map(|how| Order::Answer { band: b.id, how }),
            );
        }
        let p = &w.palaces[me];
        all.extend([
            Order::Wall { monument: false },
            Order::Wall { monument: true },
            Order::Raise { deed: deed(w, me) },
        ]);
        all.extend([
            Order::Ration(!p.rationing),
            Order::Shut(!p.shut),
            Order::HoldWater(!p.holds_water),
        ]);
        all.extend([super::Fault::FreeLunch, super::Fault::Nothing].map(Order::Planted));
    }
    all.retain(|o| w.legal(me, o).is_ok());
    all
}

fn random(w: &World, me: Seat, rng: &mut Rng) -> Vec<Order> {
    let mut w = w.clone();
    let mut orders = Vec::new();
    for _ in 0..rng.below(4) {
        let menu = menu(&w, me);
        let Some(order) = rng.pick(&menu).copied() else {
            break;
        };
        w.give(me, &order);
        orders.push(order);
    }
    orders
}

/// Years a plan is followed, and how many ideas and futures are tried. The futures are the same
/// for every idea.
const AHEAD: u16 = 30;
const IDEAS: usize = 7;
const FUTURES: u64 = 4;

/// What a court hopes for, in the middle of a century: its result were it to end now, and
/// something for what is not yet in the ground or already lost.
pub fn hopes(w: &World, me: Seat) -> f32 {
    let Score { lived, remembered } = w.score(me);
    let p = &w.palaces[me];
    let base = Score {
        lived,
        remembered: remembered + 4.0,
    }
    .legacy();
    if !p.standing() || w.done() {
        return base;
    }
    let f = w.forecast(me);
    base + 3.0 * p.bronze + 4.0 * (f.left / f.need.max(1.0)).min(1.0)
        - 12.0 * f.hunger
        - 6.0 * f.burned
        + 0.5 * f32::from(p.quarry)
        + 0.1 * p.store[Good::Finery].min(20.0)
}

/// Asks first which way of living ends best from here, then whether one order would better it.
fn plan(seen: &World, me: Seat, luck: u64) -> Vec<Order> {
    let year = seen.year;
    let l = Ledger::of(seen);
    let whole_year = |style: Style| {
        if !seen.palaces[me].standing() {
            return lead(seen, me);
        }
        let mut orders = chores(seen, &l, me, style.traits(year));
        spend(
            seen,
            me,
            ideas(seen, &l, me, style.traits(year)),
            &mut orders,
        );
        orders
    };
    let ways = Style::ALL.map(|style| (style, whole_year(style))).to_vec();
    let (style, best) = best_of(seen, me, luck, ways);
    if !seen.palaces[me].standing() {
        let others = menu(seen, me).into_iter().map(|o| (style, vec![o]));
        return best_of(seen, me, luck, others.chain([(style, best)]).collect()).1;
    }
    let paid = |o: &Order| seen.cost(o) > 0;
    let free: Vec<Order> = best.iter().copied().filter(|o| !paid(o)).collect();
    let first = best.iter().copied().find(paid);
    let mut tries = vec![(style, best.clone()), (style, free.clone())];
    let open = Traits {
        war: 0.6,
        skim: 0.5,
        stone: 1.1,
        fire: 1.0,
        brothers: 1.0,
        ..Style::Shepherd.traits(year)
    };
    let mut wide = ideas(seen, &l, me, open);
    wide.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, idea) in wide
        .into_iter()
        .filter(|(_, o)| !best.contains(o))
        .take(IDEAS)
    {
        let mut with = free.clone();
        with.push(idea);
        with.extend(first);
        tries.push((style, with));
    }
    best_of(seen, me, luck, tries).1
}

/// The way of living and first year that end best on average over the same few futures.
fn best_of(
    seen: &World,
    me: Seat,
    luck: u64,
    tries: Vec<(Style, Vec<Order>)>,
) -> (Style, Vec<Order>) {
    let mut best: Option<(f32, Style, Vec<Order>)> = None;
    for (style, orders) in tries {
        let mut sum = 0.0;
        for future in 0..FUTURES {
            let mut w = seen.with_future(seed::mix(luck, future));
            // Nobody tells a court what the others are like: a new mix in each future.
            let mut rng = Rng::stream(luck, 9, future);
            let mut styles =
                Seats::from_fn(|_| rng.pick(&Style::ALL).copied().unwrap_or(Style::Hoarder));
            styles[me] = style;
            dreamt(&mut w, &styles, Some((me, &orders)));
            for _ in 1..AHEAD {
                if w.done() {
                    break;
                }
                dreamt(&mut w, &styles, None);
            }
            sum += hopes(&w, me);
        }
        if best.as_ref().is_none_or(|(s, _, _)| sum > *s) {
            best = Some((sum, style, orders));
        }
    }
    best.map_or((Style::Builder, Vec::new()), |(_, style, orders)| {
        (style, orders)
    })
}
