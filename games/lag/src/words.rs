//! Every sentence of the game: dates, telegrams, and the reasons for a belief.

use crate::sim::atlas::{By, Fleet, Place, Power, atlas};
use crate::sim::desk::{Account, Belief, Case, Desk, Dispatch, Found, News, Reach, Report, Source};
use crate::sim::rules::{DAY, FIRST_YEAR, Outcome, Resolve, SEASON};

const MONTHS: [(&str, u32); 4] = [("April", 30), ("May", 31), ("June", 30), ("July", 31)];

/// The day of a tick: every season begins on the first of April.
pub fn date(tick: u32) -> String {
    let mut day = tick % SEASON / DAY;
    for (name, days) in MONTHS {
        if day < days {
            return format!("{} {name}", day + 1);
        }
        day -= days;
    }
    "summer".into()
}

pub fn year(tick: u32) -> u16 {
    FIRST_YEAR + (tick / SEASON) as u16
}

/// A length of time as people say it.
pub fn span(ticks: u32) -> String {
    match (ticks / DAY, ticks % DAY) {
        (0, 0) => "at once".into(),
        (0, q) => format!("{} hours", q * 6),
        (1, _) => "1 day".into(),
        (d, _) => format!("{d} days"),
    }
}

pub fn age(then: u32, now: u32) -> String {
    let t = now.saturating_sub(then);
    if t == 0 {
        "just now".into()
    } else {
        format!("{} old", span(t))
    }
}

pub fn port(p: Place) -> &'static str {
    atlas().site(p).name
}

pub fn fleet(f: Fleet) -> &'static str {
    atlas().squadron(f).name
}

pub fn ships(n: i32) -> String {
    if n == 1 {
        "1 ship".into()
    } else {
        format!("{n} ships")
    }
}

/// Phrases a newspaper uses for a squadron leaving and for one lying in port.
/// A copied story keeps its phrase, which is how a reader can tell.
const LEAVING: [&str; 12] = [
    "{N} under the {F} put out from {A} at dusk. The pilot heard {B} named.",
    "Coal was taken on all night at {A}. {N} of the {S} have since left, it is said for {B}.",
    "Our correspondent at {A} counted {N} in line ahead, steering for {B}.",
    "The band played on the mole at {A} as {N} sailed. Officers spoke openly of {B}.",
    "A steamer's master passed {N} under {P} colours outside {A}, course for {B}.",
    "Laundry was left unclaimed at {A}: the {S}, {N}, has gone to {B} in haste.",
    "It is stated on good authority that the {S} has left {A} with {N} for {B}.",
    "The {F} and her consorts, {N} in all, have quitted {A}. Destination, {B}.",
    "Insurance on cargoes for {B} rose today, {N} of the {S} having left {A}.",
    "Fishermen off {A} report {N} without lights, going fast. The town says {B}.",
    "Charts of {B} were bought at {A} before {N} of the {S} weighed anchor.",
    "The {S} has sailed from {A}. {N}. The consul would not deny that {B} is meant.",
];
const LYING: [&str; 12] = [
    "{N} under the {F} came to anchor at {A} this morning.",
    "The {S}, {N}, is coaling at {A}. No one will say for how long.",
    "Our correspondent at {A} counted {N} under {P} colours in the roads.",
    "There was dancing aboard the {F} at {A}. {N} lie in the harbour.",
    "A steamer's master found {N} of the {S} in the anchorage at {A}.",
    "Prices of bread and beef have doubled at {A} since the {S} came in with {N}.",
    "It is stated on good authority that {N} of the {S} are at {A}.",
    "The {F} and her consorts, {N} in all, have reached {A}.",
    "Boatmen at {A} do good business: {N} of the {S} have arrived.",
    "Searchlights were seen over {A}. The {S} is there with {N}.",
    "Officers of the {S} dined ashore at {A}. {N} are in port.",
    "The {S} has arrived at {A}. {N}. The governor returned the salute.",
];

/// What a report says, in its own words.
pub fn wording(r: &Report) -> String {
    let s = r.sight;
    let sq = atlas().squadron(s.fleet);
    let n = s.strength.map_or("Some ships".into(), ships);
    let (a, b) = (port(s.at), s.bound.map_or("", port));
    match r.source {
        Source::Press(_) => {
            let list = if s.bound.is_some() { &LEAVING } else { &LYING };
            let i = usize::from(r.wording.max(1) - 1) % list.len();
            let mut t = String::from("\u{201c}");
            t.push_str(
                &list
                    .get(i)
                    .copied()
                    .unwrap_or("{N} at {A}.")
                    .replace("{N}", &n)
                    .replace("{F}", sq.flag)
                    .replace("{S}", sq.name)
                    .replace("{P}", sq.owner.adjective())
                    .replace("{A}", a)
                    .replace("{B}", b),
            );
            t.push('\u{201d}');
            t
        }
        Source::Intercept => match s.bound {
            Some(_) => format!(
                "Order to {} {}: PROCEED {}",
                sq.owner.adjective(),
                sq.name,
                b.to_uppercase()
            ),
            None => format!(
                "{} {} reports itself at {a}, {n}.",
                sq.owner.adjective(),
                sq.name
            ),
        },
        Source::Annual => format!("{}, {n}, at {a} on the first of April.", sq.name),
        Source::Wireless => format!("The {} called near {a}, {n}{}.", sq.flag, toward(b)),
        _ => match s.bound {
            Some(_) => format!(
                "{} {}, {n}, left {a}{}.",
                sq.owner.adjective(),
                sq.name,
                toward(b)
            ),
            None => format!("{} {}, {n}, lies at {a}.", sq.owner.adjective(), sq.name),
        },
    }
}

fn toward(b: &str) -> String {
    if b.is_empty() {
        String::new()
    } else {
        format!(", for {b}")
    }
}

/// What an inquiry brought back.
pub fn found(f: Found) -> &'static str {
    match f {
        Found::Witness(_) => "Traced: one witness really saw it. All its copies count as one.",
        Found::Nobody(_) => {
            "Traced: nobody at the port saw any such thing. Struck out, with its copies."
        }
    }
}

pub fn outcome(o: Outcome, locals: &str) -> String {
    match o {
        Outcome::Locals => format!("Nobody could impose himself. The place stays with {locals}."),
        Outcome::Unopposed(p) => format!("{} stood alone, and has the coaling rights.", p.name()),
        Outcome::Battle { winner, loser } => {
            format!("Guns. {} beat {}.", winner.name(), loser.name())
        }
    }
}

pub fn quarrel(case: u8) -> (&'static str, &'static str, &'static str) {
    atlas()
        .quarrels
        .get(usize::from(case))
        .map_or(("A quarrel", "", "the town"), |q| {
            (q.title, q.story, q.locals)
        })
}

/// A piece of news as a headline and a line under it.
pub fn news(d: &Dispatch) -> (String, String) {
    match d.news {
        News::Quarrel { quarrel: q } => {
            let place = atlas()
                .quarrels
                .get(usize::from(q))
                .map_or(d.from, |q| q.place);
            (format!("Trouble at {}", port(place)), quarrel(q).0.into())
        }
        News::Settled {
            quarrel: q,
            outcome: o,
        } => {
            let place = atlas()
                .quarrels
                .get(usize::from(q))
                .map_or(d.from, |q| q.place);
            (
                format!("{} is settled", port(place)),
                outcome(o, quarrel(q).2),
            )
        }
        News::War(a, b) => (
            format!("War: {} and {}", a.name(), b.name()),
            "Squadrons that meet will fight. It drains both.".into(),
        ),
        News::Peace(a, b) => (
            format!("Peace: {} and {}", a.name(), b.name()),
            String::new(),
        ),
        News::WireDead(_) => (
            format!("A wire is dead at {}", port(d.from)),
            "Letters go round, or by steamer.".into(),
        ),
        News::WireMended(_) => (format!("Wire mended at {}", port(d.from)), String::new()),
        News::Taken { place, by, from } => (
            format!("{} has fallen", port(place)),
            format!(
                "{} took it from {}. Nobody asked the town.",
                by.name(),
                from.name()
            ),
        ),
        News::Repelled { place, by } => (
            format!("Fighting at {}", port(place)),
            format!("{} had the better of it.", by.name()),
        ),
        News::Alerted { place } => (
            format!("Guns manned at {}", port(place)),
            "For a fortnight.".into(),
        ),
        News::Fallen(p) => (
            format!("The government of {} has fallen", p.name()),
            "Its ships go home.".into(),
        ),
        News::Own {
            fleet: f,
            at,
            bound,
        } => (
            format!("{} reports from {}", fleet(f), port(at)),
            bound.map_or("At anchor.".into(), |b| format!("Sailing for {}.", port(b))),
        ),
        News::Losses { fleet: f, lost, at } => (
            format!("{} has lost {}", fleet(f), ships(lost)),
            format!("At {}.", port(at)),
        ),
        News::Answer { found: f, .. } => ("An inquiry is answered".into(), found(f)),
        News::Grant(n) => (
            "The year's vote".into(),
            format!("The treasury allows us £{n}, in hundred thousands."),
        ),
        News::Caught { by, .. } => (
            format!("{} is caught cutting cables", by.name()),
            "Every capital is angry.".into(),
        ),
    }
}

/// How good a belief is, in a word.
pub fn sureness(sure: i32) -> &'static str {
    match sure {
        80.. => "very likely",
        60..80 => "likely",
        40..60 => "doubtful",
        _ => "a guess",
    }
}

/// Why this desk believes what it believes about a squadron.
pub fn why(desk: &Desk, b: &Belief) -> Vec<String> {
    let mut out = Vec::new();
    let where_ = match b.bound {
        Some(to) => format!("Left {} for {} on {}.", port(b.at), port(to), date(b.seen)),
        None => format!("At {} on {}.", port(b.at), date(b.seen)),
    };
    out.push(format!("{where_} That is {}.", age(b.seen, desk.now)));
    let last: Vec<&Report> = b
        .because
        .iter()
        .filter_map(|i| desk.report(*i))
        .filter(|r| r.sight.at == b.at && r.sight.bound == b.bound)
        .collect();
    let mut names: Vec<&str> = last.iter().map(|r| r.source.name()).collect();
    names.dedup();
    let papers = last
        .iter()
        .filter(|r| matches!(r.source, Source::Press(_)))
        .count();
    out.push(format!(
        "It rests on {}: {}.",
        if last.len() == 1 {
            "one report".into()
        } else {
            format!("{} reports", last.len())
        },
        names.join(", ")
    ));
    let annual = desk
        .reports
        .iter()
        .find(|r| r.source == Source::Annual && r.sight.fleet == b.fleet)
        .and_then(|r| r.sight.strength);
    if let Some(n) = annual.filter(|n| b.strength > *n) {
        out.push(format!("The naval annual gave it only {} in April. Somebody counts wrong, or wants to be feared.", ships(n)));
    }
    if papers > 1 && papers == last.len() {
        out.push("All of them newspapers. They may be one story, copied.".into());
    }
    if last.iter().any(|r| desk.our_man_is_silent(r)) {
        out.push(format!(
            "Our own man at {} has said nothing of it.",
            port(b.at)
        ));
    }
    if let Some(or) = b.or {
        out.push(format!(
            "Other reports, which cannot also be true, put it at {}.",
            port(or)
        ));
    }
    out
}

/// One line for a rival squadron's chance to weigh at a quarrel.
pub fn reach(r: Reach) -> &'static str {
    match r {
        Reach::There => "is there",
        Reach::Coming => "is said to be coming, and can be in time",
        Reach::Late => "is said to be coming, but too late",
        Reach::Could => "could be there in time. Nothing says it will be",
        Reach::Cannot => "cannot be there in time",
    }
}

/// What our captain did on the day, and why.
pub fn account(a: &Account) -> String {
    let who = a.rival.adjective();
    let told = (a.told - a.seen).max(0);
    let view = match (a.seen, told) {
        (0, 0) => "He saw no rival, and knew of none".into(),
        (s, 0) => format!("He saw {} {who}", ships(s)),
        (0, t) => format!(
            "He saw no rival, but we had told him of {} {who} near",
            ships(t)
        ),
        (s, t) => format!("He saw {} {who}, and we had told him of {t} more", ships(s)),
    };
    let did = match (a.resolve, a.stood) {
        (Resolve::GiveWay, _) => "gave way, as you wrote",
        (Resolve::Stand, _) => "stood, as you wrote",
        (_, true) => "stood",
        (_, false) => "gave way",
    };
    format!("Our captain had {}. {view}. He {did}.", ships(a.ours))
}

/// How much a quarrel matters to somebody.
pub fn interest(n: i32) -> &'static str {
    match n {
        3.. => "a matter of honour",
        2 => "a real interest",
        _ => "a slight interest",
    }
}

/// The strongest rival at a quarrel, as we see it.
pub fn main_rival(desk: &Desk, case: &Case) -> (Power, i32) {
    let w = desk.weigh_up(case);
    let score = By::from_fn(|p| w[p].expected);
    desk.me
        .rivals()
        .map(|p| (p, score[p]))
        .max_by_key(|(_, s)| *s)
        .unwrap_or((desk.me, 0))
}
