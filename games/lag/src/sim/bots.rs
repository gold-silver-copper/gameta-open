//! Cable rooms that play themselves. A bot is given its [`Desk`] and nothing
//! else, so it is as late, and as easily lied to, as a player.

use super::atlas::{Fleet, Kind, Place, Power, atlas};
use super::desk::{Case, Desk, Found, Reach, Source};
use super::orders::{Channel, Mark, Order, Page, Story};
use super::rules::{DAY, IN_TIME, MAX_STRENGTH, Resolve, SEASON, odds, price, value, year};
use super::world::WIRELESS_YEAR;
use seed::Rng;
use serde::{Deserialize, Serialize};

/// A way of running a cable room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    /// Buys ships, sails them together, stands where it is strongest.
    Mahan,
    /// Buys wires and ears, moves late, and decides from home on the last day.
    Wire,
    /// Goes everywhere thinly and lets the newspapers bring the rest.
    Fox,
    /// Goes early and wide, and leaves it to the man on the spot.
    Nelson,
    /// Traces what it reads, believes little, and calls bluffs.
    Sceptic,
    /// Falls on stations nobody is watching.
    Raider,
    /// Legal orders at random.
    Random,
    /// Nothing at all.
    Idle,
}

impl Style {
    pub const ALL: [Style; 8] = [
        Style::Mahan,
        Style::Wire,
        Style::Fox,
        Style::Nelson,
        Style::Sceptic,
        Style::Raider,
        Style::Random,
        Style::Idle,
    ];
    /// The ones that try.
    pub const PLANNERS: [Style; 6] = [
        Style::Mahan,
        Style::Wire,
        Style::Fox,
        Style::Nelson,
        Style::Sceptic,
        Style::Raider,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Mahan => "Mahan",
            Style::Wire => "Wire",
            Style::Fox => "Fox",
            Style::Nelson => "Nelson",
            Style::Sceptic => "Sceptic",
            Style::Raider => "Raider",
            Style::Random => "Random",
            Style::Idle => "Idle",
        }
    }

    fn nature(self) -> Nature {
        let even = Nature {
            margin: 10,
            spread: 0,
            early: 40,
            sail_with: Resolve::UnlessTold,
            decide: true,
            lies: 50,
            turns: false,
            keep: 3,
        };
        match self {
            Style::Mahan => Nature {
                margin: 14,
                spread: -2,
                lies: 30,
                keep: 1,
                ..even
            },
            Style::Wire => Nature {
                spread: 1,
                early: 200,
                turns: true,
                keep: 1,
                ..even
            },
            Style::Fox => Nature {
                margin: 6,
                spread: 2,
                early: 200,
                lies: 100,
                turns: true,
                keep: 6,
                ..even
            },
            Style::Nelson => Nature {
                spread: 1,
                early: 200,
                sail_with: Resolve::UnlessSeen,
                decide: false,
                lies: 0,
                keep: 1,
                ..even
            },
            Style::Sceptic => Nature {
                early: 200,
                lies: 30,
                turns: true,
                keep: 2,
                ..even
            },
            _ => even,
        }
    }
}

struct Nature {
    /// Strength wanted for each ten expected against it.
    margin: i32,
    /// Added worth of a quarrel where we have nobody yet.
    spread: i32,
    /// Days of slack before a deadline at which it is willing to sail.
    early: i32,
    sail_with: Resolve,
    /// Whether the capital sends a last word before the day.
    decide: bool,
    /// Percent of the quarrels it lies about.
    lies: i32,
    /// Whether it calls a squadron away from a quarrel it thinks lost.
    turns: bool,
    /// Money kept back for the season's small expenses.
    keep: i32,
}

/// A bot and what it remembers doing.
#[derive(Clone, Debug)]
pub struct Bot {
    pub style: Style,
    planted: Vec<(u32, u8)>,
    /// Last words already sent: season, quarrel, squadron.
    pub(super) last: Vec<(u32, u8, Fleet)>,
}

impl Bot {
    pub fn new(style: Style) -> Bot {
        Bot {
            style,
            planted: Vec::new(),
            last: Vec::new(),
        }
    }

    /// What it orders now. `rng` is its own.
    pub fn act(&mut self, desk: &Desk, rng: &mut Rng) -> Vec<Order> {
        let mut out = Vec::new();
        if desk.standing[desk.me] <= 0 {
            return out;
        }
        match self.style {
            Style::Idle => return out,
            Style::Random => {
                random(desk, rng, &mut out);
                return out;
            }
            _ => {}
        }
        if desk.now % SEASON == 1 {
            self.spend(desk, &mut out);
        }
        if desk.now % 2 != 0 {
            return out;
        }
        if self.style == Style::Sceptic {
            doubt(desk, &mut out);
        }
        self.settle(desk, &mut out);
        self.allot(desk, &mut out);
        if self.style == Style::Raider {
            raid(desk, &mut out);
        }
        self.lie(desk, rng, &mut out);
        out
    }

    /// The year's money.
    fn spend(&mut self, desk: &Desk, out: &mut Vec<Order>) {
        let keep = self.style.nature().keep;
        let mut money = desk.money;
        let mut buy = |cost: i32, order: Order| {
            if money >= cost {
                money -= if matches!(order, Order::BuyShip(_)) {
                    cost - keep
                } else {
                    cost
                };
                out.push(order);
                true
            } else {
                false
            }
        };
        if self.style == Style::Wire {
            for wire in ears(desk).into_iter().take(1) {
                buy(price::LISTEN, Order::BuyListening { wire });
            }
            if year(desk.season) >= WIRELESS_YEAR
                && let Some(f) = desk.fleets.iter().find(|f| !f.wireless && f.strength > 2)
            {
                buy(price::WIRELESS, Order::BuyWireless(f.fleet));
            }
        }
        if self.style == Style::Sceptic
            && let Some(p) = blind_spot(desk)
        {
            buy(price::AGENT, Order::BuyAgent(p));
        }
        let mut fleets: Vec<_> = desk.fleets.iter().filter(|f| f.strength > 0).collect();
        fleets.sort_by_key(|f| (f.strength, f.fleet));
        if self.style == Style::Mahan {
            fleets.reverse();
        }
        for f in fleets.iter().filter(|f| f.strength < MAX_STRENGTH - 1) {
            if !buy(price::SHIP + keep, Order::BuyShip(f.fleet)) {
                break;
            }
        }
    }

    /// Last words to commanders, on the last day a word can arrive.
    fn settle(&mut self, desk: &Desk, out: &mut Vec<Order>) {
        if !self.style.nature().decide {
            return;
        }
        for case in desk.open_cases() {
            let place = Desk::case_place(case);
            let ours = desk.ours(place, case.deadline);
            let w = desk.weigh_up(case);
            let most = desk.me.rivals().map(|r| w[r].expected).max().unwrap_or(0);
            for f in desk.fleets.iter().filter(|f| f.bound() == place) {
                let slack = desk.slack(f.fleet, case.deadline);
                if !(0..4).contains(&slack)
                    || self.last.contains(&(desk.season, case.quarrel, f.fleet))
                {
                    continue;
                }
                self.last.push((desk.season, case.quarrel, f.fleet));
                let resolve = self.word(desk, case, ours, most);
                if resolve != f.last_page().resolve {
                    let page = Page {
                        resolve,
                        ..f.last_page()
                    };
                    out.push(Order::Instruct {
                        fleet: f.fleet,
                        page,
                        channel: Channel::Fastest,
                    });
                }
            }
        }
    }

    fn word(&self, desk: &Desk, case: &Case, ours: i32, most: i32) -> Resolve {
        let known: i32 = desk
            .me
            .rivals()
            .map(|r| desk.weigh_up(case)[r].there)
            .max()
            .unwrap_or(0);
        let p = odds(ours * 10, most);
        match self.style {
            // His letters are clean of rumour, so he may trust what they say.
            Style::Sceptic if ours >= known && p > 550 => Resolve::Stand,
            Style::Wire if p > 560 => Resolve::Stand,
            Style::Wire if p < 300 => Resolve::GiveWay,
            Style::Mahan if p > 600 => Resolve::Stand,
            _ => Resolve::UnlessTold,
        }
    }

    /// Where the squadrons go.
    fn allot(&mut self, desk: &Desk, out: &mut Vec<Order>) {
        let n = self.style.nature();
        let cases: Vec<Case> = desk.open_cases().copied().collect();
        let mut sent: Vec<(Place, i32)> = Vec::new();
        for f in &desk.fleets {
            let here = f.bound();
            let busy = cases.iter().find(|c| Desk::case_place(c) == here);
            // One who reads the wires turns round when a quarrel is lost.
            let lost = busy.is_some_and(|c| {
                let w = desk.weigh_up(c);
                let most = desk.me.rivals().map(|r| w[r].expected).max().unwrap_or(0);
                n.turns && odds(desk.ours(here, c.deadline) * 10, most) < 300
            });
            if f.strength <= 0
                || (busy.is_some() && !lost)
                || f.pending.is_some()
                || f.last_page().descend
            {
                continue;
            }
            let mut best: Option<(i32, &Case)> = None;
            for case in &cases {
                let place = Desk::case_place(case);
                if place == here {
                    continue;
                }
                let Some(plan) = desk.plan(f.fleet, place, false, false) else {
                    continue;
                };
                let arrives = plan.last().map_or(u32::MAX, |s| s.arrives);
                let spare = case.deadline as i32 - arrives as i32;
                if arrives > case.deadline + IN_TIME / 2 || spare > n.early * DAY as i32 {
                    continue;
                }
                let already = desk.ours(place, case.deadline)
                    + sent
                        .iter()
                        .filter(|s| s.0 == place)
                        .map(|s| s.1)
                        .sum::<i32>();
                let w = desk.weigh_up(case);
                let most = desk.me.rivals().map(|r| w[r].expected).max().unwrap_or(0);
                let need = (most * n.margin / 10).max(20);
                let v = value(case.stake, desk.interest(case, desk.me));
                // Worth of the chance this squadron adds, in thousandths.
                let chance = |s: i32| if s == 0 { 0 } else { odds(s * 10, need) };
                let mut gain = v * (chance(already + f.strength) - chance(already));
                if already == 0 {
                    gain += n.spread * 400;
                }
                gain -= (arrives - desk.now) as i32 * 4;
                if gain > best.map_or(500, |b| b.0) {
                    best = Some((gain, case));
                }
            }
            if let Some((_, case)) = best {
                let place = Desk::case_place(case);
                sent.push((place, f.strength));
                let fallback = (self.style == Style::Nelson)
                    .then(|| {
                        cases
                            .iter()
                            .map(Desk::case_place)
                            .filter(|p| *p != place)
                            .min_by_key(|p| desk.chart().fast.ticks(place, *p))
                    })
                    .flatten();
                out.push(Order::Sail {
                    fleet: f.fleet,
                    to: place,
                    quiet: false,
                    page: Page {
                        resolve: n.sail_with,
                        fallback,
                        descend: false,
                    },
                    channel: Channel::Fastest,
                });
            }
        }
    }

    /// One good story for each quarrel where we are weaker than we would like.
    fn lie(&mut self, desk: &Desk, rng: &mut Rng, out: &mut Vec<Order>) {
        let mut money = desk.money;
        for case in desk.open_cases() {
            let place = Desk::case_place(case);
            let left = case.deadline.saturating_sub(desk.now);
            let ours = desk.ours(place, case.deadline);
            if !(7 * DAY..=16 * DAY).contains(&left)
                || ours == 0
                || money < price::STORY
                || self.planted.contains(&(desk.season, case.quarrel))
            {
                continue;
            }
            // Name a big squadron of ours that really could be on its way.
            let ghost = desk
                .fleets
                .iter()
                .filter(|f| f.bound() != place && f.strength > 0)
                .max_by_key(|f| f.strength);
            let Some(g) = ghost else { continue };
            if rng.below(100) as i32 >= self.style.nature().lies {
                self.planted.push((desk.season, case.quarrel));
                continue;
            }
            let from = atlas()
                .seas
                .iter()
                .filter_map(|s| match (s.a == place, s.b == place) {
                    (true, _) => Some((s.b, s.nm)),
                    (_, true) => Some((s.a, s.nm)),
                    _ => None,
                })
                .filter(|(p, _)| {
                    let home = desk.capital();
                    let told = desk.now + desk.chart().post.ticks(home, *p);
                    g.at == *p || desk.chart().steam.ticks(g.at, *p) + g.seen <= told + 2 * DAY
                })
                .max_by_key(|(p, nm)| {
                    let rooms = desk.chart().post.ticks(desk.capital(), *p);
                    (std::cmp::Reverse(rooms), *nm)
                })
                .map(|(p, _)| p);
            let Some(at) = from else { continue };
            self.planted.push((desk.season, case.quarrel));
            money -= price::STORY;
            out.push(Order::Plant(Story {
                fleet: g.fleet,
                at,
                strength: (g.strength + 2).min(MAX_STRENGTH),
                bound: Some(place),
            }));
        }
    }
}

/// Foreign wires worth a listening room: those our rivals' orders must use.
fn ears(desk: &Desk) -> Vec<u8> {
    let mut count: Vec<(i32, u8)> = Vec::new();
    for (i, w) in desk.wires.iter().enumerate() {
        let i = i as u8;
        if !w.open || desk.listening.contains(&i) {
            continue;
        }
        let used: i32 = desk
            .me
            .rivals()
            .flat_map(|r| {
                let home = atlas().capital(r);
                atlas()
                    .quarrels
                    .iter()
                    .filter(move |q| q.interest[r] >= 2)
                    .map(move |q| (home, q.place))
            })
            .filter(|(home, to)| {
                let mut at = *home;
                desk.chart().post.path(*home, *to).into_iter().any(|p| {
                    let on = (at == w.a && p == w.b) || (at == w.b && p == w.a);
                    at = p;
                    on
                })
            })
            .count() as i32;
        if used > 0 {
            count.push((-used, i));
        }
    }
    count.sort_unstable();
    count.into_iter().map(|(_, i)| i).collect()
}

/// A disputed port where nobody writes to us.
fn blind_spot(desk: &Desk) -> Option<Place> {
    let y = year(desk.season);
    atlas()
        .quarrels
        .iter()
        .filter(|q| (q.years.0..=q.years.1).contains(&y) && !desk.watched(q.place))
        .max_by_key(|q| q.interest[desk.me])
        .map(|q| q.place)
}

/// Ask about the reports that matter, and strike out copies.
fn doubt(desk: &Desk, out: &mut Vec<Order>) {
    let mut money = desk.money;
    let hot: Vec<Place> = desk.open_cases().map(Desk::case_place).collect();
    for r in &desk.reports {
        let Source::Press(_) = r.source else { continue };
        if r.mark == Mark::Doubted {
            continue;
        }
        let copy = desk
            .echoes(r)
            .any(|o| o.id < r.id && o.mark != Mark::Doubted);
        let false_story = matches!(r.found, Some(Found::Nobody(_)));
        if copy || false_story || desk.our_man_is_silent(r) {
            out.push(Order::Mark {
                report: r.id,
                mark: Mark::Doubted,
            });
            continue;
        }
        let matters = r.sight.bound.is_some_and(|b| hot.contains(&b)) || hot.contains(&r.sight.at);
        let relied_on = desk
            .belief(r.sight.fleet)
            .is_some_and(|b| b.because.first() == Some(&r.id));
        if matters && relied_on && !r.asked && money > 1 {
            money -= price::TRACE;
            out.push(Order::Trace { report: r.id });
        }
    }
}

/// Fall on a rival's station that looks asleep, when somebody strong is free.
fn raid(desk: &Desk, out: &mut Vec<Order>) {
    if desk.season == 0
        || desk.fleets.iter().any(|f| f.last_page().descend)
        || desk.left() < 20 * DAY
        || desk.fleets.iter().filter(|f| f.strength > 0).count() < 2
    {
        return;
    }
    let taken: Vec<Fleet> = out
        .iter()
        .filter_map(|o| match o {
            Order::Sail { fleet, .. } => Some(*fleet),
            _ => None,
        })
        .collect();
    let cases: Vec<Place> = desk.open_cases().map(Desk::case_place).collect();
    let mut best: Option<(u32, Fleet, Place)> = None;
    for f in &desk.fleets {
        if f.strength < 3
            || f.pending.is_some()
            || taken.contains(&f.fleet)
            || cases.contains(&f.bound())
        {
            continue;
        }
        for p in atlas().places() {
            let owner = desk.owner(p);
            if atlas().site(p).kind != Kind::Station || owner.is_none_or(|o| o == desk.me) {
                continue;
            }
            let Some(at) = desk
                .plan(f.fleet, p, true, false)
                .and_then(|v| v.last().map(|s| s.arrives))
            else {
                continue;
            };
            let guarded = desk
                .threats(p, at, super::atlas::By([1; 4]))
                .iter()
                .any(|t| {
                    Some(atlas().squadron(t.fleet).owner) == owner
                        && matches!(t.reach, Reach::There | Reach::Coming)
                });
            if !guarded && at < desk.now + 25 * DAY && best.is_none_or(|b| at < b.0) {
                best = Some((at, f.fleet, p));
            }
        }
    }
    if let Some((_, fleet, to)) = best {
        out.push(Order::Sail {
            fleet,
            to,
            quiet: true,
            page: Page {
                descend: true,
                ..Page::default()
            },
            channel: Channel::OwnWires,
        });
    }
}

fn random(desk: &Desk, rng: &mut Rng, out: &mut Vec<Order>) {
    if !rng.chance(0.08) {
        return;
    }
    let Some(f) = rng.pick(&desk.fleets).filter(|f| f.strength > 0) else {
        return;
    };
    let ports: Vec<Place> = atlas().places().filter(|p| atlas().is_port(*p)).collect();
    let hot: Vec<Place> = desk.open_cases().map(Desk::case_place).collect();
    let resolve = rng
        .pick(&Resolve::ALL)
        .copied()
        .unwrap_or(Resolve::UnlessTold);
    let to = if rng.chance(0.6) {
        rng.pick(&hot).or(rng.pick(&ports))
    } else {
        rng.pick(&ports)
    };
    let Some(to) = to.copied() else { return };
    out.push(match rng.below(6) {
        0 => Order::BuyShip(f.fleet),
        1 => Order::Instruct {
            fleet: f.fleet,
            page: Page {
                resolve,
                ..Page::default()
            },
            channel: Channel::Fastest,
        },
        _ => Order::Sail {
            fleet: f.fleet,
            to,
            quiet: rng.chance(0.3),
            page: Page {
                resolve,
                ..Page::default()
            },
            channel: Channel::Fastest,
        },
    });
}

/// The rival cabinets of a campaign: who runs which, from its seed.
pub fn cabinets(seed: u64, player: Power) -> Vec<(Power, Style)> {
    let mut styles = Style::PLANNERS.to_vec();
    Rng::stream(seed, 0xCAB1, 0).shuffle(&mut styles);
    player.rivals().zip(styles).collect()
}
