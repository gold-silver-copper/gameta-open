//! Every rule that both forecasts and decides. The world and the desks call
//! the same functions, so what the screen warns of is what happens.

use super::atlas::{By, Power};
use serde::{Deserialize, Serialize};

/// A tick is six hours.
pub const DAY: u32 = 4;
pub const SEASON_DAYS: u32 = 76;
pub const SEASON: u32 = SEASON_DAYS * DAY;
pub const FIRST_YEAR: u16 = 1899;
pub const SEASONS: u32 = 9;
/// Ships this close on the day still count: a settlement takes a week.
pub const IN_TIME: u32 = 8 * DAY;
pub const MAX_STRENGTH: i32 = 9;
pub const START_STANDING: i32 = 50;

/// Switches for the ablations. A campaign always runs with the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Every message arrives the moment it is sent.
    pub instant: bool,
    /// Every paper has its own source, with its own errors.
    pub independent: bool,
    pub fault: Fault,
}

/// Faults put in on purpose, to see that the evidence finds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fault {
    #[default]
    None,
    /// To stand is always rewarded.
    Gift,
    /// "Unless told" does what "unless you see" does.
    Dead,
}

/// Ten knots, slowed or hastened to `percent` of the usual time.
pub fn steam_ticks(nm: u32, percent: u32) -> u32 {
    (nm * percent).div_ceil(60 * 100).max(1)
}

/// Hours in port to coal: quick at home, slow as a guest, slowest at a rival's.
pub fn coal_ticks(me: Power, host: Option<Power>) -> u32 {
    match host {
        Some(h) if h == me => 2,
        None => 5,
        Some(_) => 7,
    }
}

/// A mail steamer at fourteen knots that waits a day for the bags.
pub fn mail_ticks(nm: u32) -> u32 {
    nm.div_ceil(84) + DAY
}

/// A wire is quick, but every office queues, copies and repeats.
pub fn wire_ticks(nm: u32) -> u32 {
    1 + nm / 4000
}

pub fn year(season: u32) -> u16 {
    FIRST_YEAR + season as u16
}

/// What a quarrel moves this year for a power whose interest is 2.
pub fn stake(season: u32) -> i32 {
    knob("stake", 5)
        + season as i32 * knob("slope", 10) / 10
        + (season * season) as i32 * knob("curve", 0) / 100
}

pub fn value(stake: i32, interest: i32) -> i32 {
    (stake * interest + 1) / 2
}

pub mod price {
    pub const SHIP: i32 = 5;
    pub const LISTEN: i32 = 3;
    pub const AGENT: i32 = 2;
    pub const WIRELESS: i32 = 3;
    pub const STORY: i32 = 2;
    pub const SHAM: i32 = 1;
    pub const TRACE: i32 = 1;
    pub const CUT: i32 = 3;
    pub const ALERT: i32 = 1;
    /// What a year's vote brings. Britain has the wires already.
    pub fn vote(p: super::Power) -> i32 {
        match p {
            super::Power::Britain => super::knob("vb", 11),
            super::Power::France => super::knob("vf", 11),
            super::Power::Germany => super::knob("vg", 11),
            super::Power::Russia => super::knob("vr", 11),
        }
    }
    /// A cable of our own along a sea route.
    pub fn cable(nm: u32) -> i32 {
        2 + nm.div_ceil(700) as i32
    }
}

/// A commander's temper: it decides how he weighs what he only hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Temper {
    Bold,
    Steady,
    Careful,
}

impl Temper {
    pub fn name(self) -> &'static str {
        match self {
            Temper::Bold => "bold",
            Temper::Steady => "steady",
            Temper::Careful => "careful",
        }
    }
}

/// The first line of a commander's page: what to do when the day comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resolve {
    /// Stand, whatever is there.
    Stand,
    /// Stand, unless more ships than ours lie in the harbour.
    UnlessSeen,
    /// Stand, unless what lies there and what we have told him is coming is more.
    UnlessTold,
    /// Salute, and leave.
    GiveWay,
}

impl Resolve {
    pub const ALL: [Resolve; 4] = [
        Resolve::Stand,
        Resolve::UnlessSeen,
        Resolve::UnlessTold,
        Resolve::GiveWay,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Resolve::Stand => "Stand, whatever comes.",
            Resolve::UnlessSeen => "Stand, unless you see a stronger squadron.",
            Resolve::UnlessTold => "Stand, unless you see or are told of a stronger one.",
            Resolve::GiveWay => "Give way with good manners.",
        }
    }
}

/// Whether a commander stands. `own` is what he has and expects of ours,
/// `seen` the strongest rival in the harbour, `told` the same rival with the
/// ships our last letter said were coming.
pub fn stands(resolve: Resolve, temper: Temper, own: i32, seen: i32, told: i32) -> bool {
    let extra = (told - seen).max(0);
    let heard = seen
        + match temper {
            Temper::Bold => extra / 2,
            Temper::Steady => extra,
            Temper::Careful => extra + i32::from(extra > 0),
        };
    match resolve {
        Resolve::Stand => true,
        Resolve::UnlessSeen => own >= seen,
        Resolve::UnlessTold => own >= heard,
        Resolve::GiveWay => false,
    }
}

/// Chance in a thousand that `a` beats `b`: Lanchester's square.
pub fn odds(a: i32, b: i32) -> i32 {
    let (a, b) = (a.max(0), b.max(0));
    let (a, b) = (a * a, b * b);
    if a + b == 0 { 500 } else { 1000 * a / (a + b) }
}

/// Ships lost by the winner and by the losing side of a fight.
pub fn losses(winner: i32, loser: i32) -> (i32, i32) {
    (
        (loser * loser / (winner.max(1) * 3)).min(winner / 2),
        (loser + 1) / 2,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// The people of the place kept their own counsel.
    Locals,
    /// One power stood and nobody opposed it.
    Unopposed(Power),
    /// Guns settled it.
    Battle { winner: Power, loser: Power },
}

/// A settlement, once it is known who stands and with what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Settled(Outcome),
    /// `front` alone against everyone else who stands, led by `rest`.
    Fight {
        front: Power,
        rest: Power,
        front_strength: i32,
        rest_strength: i32,
    },
}

/// Who faces whom: the strongest who stands meets all the others together.
pub fn field(standing: By<bool>, strength: By<i32>, locals: i32) -> Field {
    let mut who: Vec<Power> = Power::ALL
        .into_iter()
        .filter(|p| standing[*p] && strength[*p] > 0)
        .collect();
    who.sort_by_key(|p| std::cmp::Reverse(strength[*p]));
    match who.as_slice() {
        [] => Field::Settled(Outcome::Locals),
        [one] => Field::Settled(if strength[*one] >= locals {
            Outcome::Unopposed(*one)
        } else {
            Outcome::Locals
        }),
        [front, rest, ..] => Field::Fight {
            front: *front,
            rest: *rest,
            front_strength: strength[*front],
            rest_strength: who.iter().skip(1).map(|p| strength[*p]).sum(),
        },
    }
}

/// What an outcome does to a power's standing.
pub fn verdict(
    outcome: Outcome,
    me: Power,
    stood: bool,
    present: bool,
    stake: i32,
    interest: i32,
) -> i32 {
    let v = value(stake, interest);
    match outcome {
        Outcome::Unopposed(p) if p == me => v,
        Outcome::Battle { winner, .. } if winner == me => v + 1,
        Outcome::Battle { .. } if stood => -(v * 3).div_euclid(4).max(1),
        Outcome::Locals if stood => -v / 4 - 1,
        _ if present => -v / 5 - 1,
        // A matter of honour, and no flag was there.
        _ if interest >= 3 => -v / 4 - 1,
        _ => 0,
    }
}

/// Expected standing in tenths for `me`, ships lost counted, if `standing` and
/// `strength` are how things are. The hindsight of the ending and the odds shown
/// to a desk both come from here.
pub fn expected(
    me: Power,
    standing: By<bool>,
    strength: By<i32>,
    locals: i32,
    stake: i32,
    interest: i32,
) -> i32 {
    let (stood, present) = (standing[me] && strength[me] > 0, strength[me] > 0);
    let score = |o| 10 * verdict(o, me, stood, present, stake, interest);
    match field(standing, strength, locals) {
        Field::Settled(o) => score(o),
        Field::Fight {
            front,
            rest,
            front_strength,
            rest_strength,
        } => {
            let p = odds(front_strength, rest_strength);
            let won = score(Outcome::Battle {
                winner: front,
                loser: rest,
            });
            let lost = score(Outcome::Battle {
                winner: rest,
                loser: front,
            });
            let ships = |mine_wins: bool| {
                if !stood {
                    return 0;
                }
                let (w, l) = if mine_wins == (me == front) {
                    losses(front_strength, rest_strength)
                } else {
                    losses(rest_strength, front_strength)
                };
                10 * if mine_wins { w } else { l }
            };
            let front_wins = won - ships(me == front);
            let rest_wins = lost - ships(me != front);
            (p * front_wins + (1000 - p) * rest_wins) / 1000
        }
    }
}

/// TUNING
pub fn knob(name: &str, or: i32) -> i32 {
    use std::collections::BTreeMap;
    use std::sync::OnceLock;
    static K: OnceLock<BTreeMap<String, i32>> = OnceLock::new();
    let k = K.get_or_init(|| {
        std::env::var("LAG_TUNE")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| {
                let (a, b) = p.split_once('=')?;
                Some((a.to_owned(), b.parse().ok()?))
            })
            .collect()
    });
    k.get(name).copied().unwrap_or(or)
}
