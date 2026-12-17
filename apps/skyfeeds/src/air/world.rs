//! The whole world, not just the view: standing questions to the
//! aggregators (every emergency squawk, the military, the FAA's privacy
//! lists, rare types) asked on a schedule, and searches by callsign, hex,
//! registration or type asked on demand.
//!
//! adsb.fi answers callsign, hex, registration, squawk and military
//! queries (no key; one request a second at most, shared with the view's
//! poll through [`adsbfi_turn`]). adsb.lol answers type, LADD and PIA
//! queries from its daily request quota ([`LOL_DAILY`] of it is kept for
//! these).

use crate::aircraft::{self, Aircraft, Origin};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ADSBFI: &str = "https://opendata.adsb.fi/api/v2";
pub const ADSBLOL: &str = "https://api.adsb.lol/v2";
/// adsb.lol requests a day kept for the world's questions (the view's
/// poll gets the rest).
pub const LOL_DAILY: f64 = 100.0;
/// One question asked every this many seconds at most.
pub const EVERY: f64 = 3.0;
/// An on-demand answer is asked again once it is this old (they move).
pub const SEARCH_LIFE: f64 = 60.0;

/// Types worth a look wherever they fly, swept a few times a day.
pub const RARE_TYPES: [&str; 10] = [
    "A388", "B748", "A124", "BLCF", "A3ST", "A337", "B52", "C5M", "E4", "U2",
];

/// One question to the aggregators.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Query {
    Callsign(String),
    Hex(u32),
    Registration(String),
    /// An ICAO type designator ("A388").
    Type(String),
    /// A transponder code ("7700").
    Squawk(String),
    Military,
    /// The FAA's limited aircraft data display list.
    Ladd,
    /// Privacy ICAO addresses.
    Pia,
}

/// Who answers a query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    AdsbFi,
    AdsbLol,
}

impl Query {
    /// Who answers it and the URL.
    pub fn url(&self) -> (Service, String) {
        let up = |s: &str| s.trim().to_uppercase();
        match self {
            Query::Callsign(c) => (Service::AdsbFi, format!("{ADSBFI}/callsign/{}", up(c))),
            Query::Hex(h) => (Service::AdsbFi, format!("{ADSBFI}/hex/{h:06x}")),
            Query::Registration(r) => (Service::AdsbFi, format!("{ADSBFI}/registration/{}", up(r))),
            Query::Squawk(s) => (Service::AdsbFi, format!("{ADSBFI}/sqk/{}", s.trim())),
            Query::Military => (Service::AdsbFi, format!("{ADSBFI}/mil")),
            Query::Type(t) => (Service::AdsbLol, format!("{ADSBLOL}/type/{}", up(t))),
            Query::Ladd => (Service::AdsbLol, format!("{ADSBLOL}/ladd")),
            Query::Pia => (Service::AdsbLol, format!("{ADSBLOL}/pia")),
        }
    }

    pub fn origin(&self) -> Origin {
        match self.url().0 {
            Service::AdsbFi => Origin::AdsbFi,
            Service::AdsbLol => Origin::AdsbLol,
        }
    }

    /// The questions a typed search could mean: a callsign always; also a
    /// hex (six hex digits), a registration (a dash, or N and a digit), a
    /// type designator (a known one) and a squawk (four octal digits).
    pub fn guess(q: &str) -> Vec<Query> {
        let q = q.trim().to_uppercase();
        let ok = !q.is_empty()
            && q.len() <= 10
            && q.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return Vec::new();
        }
        let mut out = Vec::new();
        if q.len() == 4 && q.chars().all(|c| ('0'..='7').contains(&c)) {
            out.push(Query::Squawk(q.clone()));
            return out;
        }
        if !q.contains('-') {
            out.push(Query::Callsign(q.clone()));
        }
        if q.len() == 6
            && let Some(h) = aircraft::parse_hex(&q)
        {
            out.push(Query::Hex(h));
        }
        let n_number = q.starts_with('N') && q.chars().nth(1).is_some_and(|c| c.is_ascii_digit());
        if q.contains('-') || n_number {
            out.push(Query::Registration(q.clone()));
        }
        if q.len() <= 4 && crate::words::type_name(&q).is_some() {
            out.push(Query::Type(q));
        }
        out
    }
}

/// Every standing question and how often it is asked, seconds.
pub fn standing() -> Vec<(Query, f64)> {
    let mut v = vec![
        (Query::Squawk("7700".into()), 60.0),
        (Query::Squawk("7600".into()), 60.0),
        (Query::Squawk("7500".into()), 60.0),
        (Query::Military, 120.0),
        (Query::Ladd, 2.0 * 3600.0),
        (Query::Pia, 2.0 * 3600.0),
    ];
    v.extend(
        RARE_TYPES
            .iter()
            .map(|t| (Query::Type((*t).into()), 6.0 * 3600.0)),
    );
    v
}

/// One question's answer: when, and the aircraft found.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub time: f64,
    pub aircraft: Arc<Vec<Aircraft>>,
}

/// A search's answer so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    /// Some of its questions are still being asked.
    pub pending: bool,
    /// Every aircraft found, once each.
    pub found: Vec<Aircraft>,
}

/// What the standing questions found, the whole world over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    /// Squawking 7500, 7600 or 7700, or declaring an emergency.
    pub emergencies: Vec<Aircraft>,
    pub military: Vec<Aircraft>,
    pub ladd: Vec<Aircraft>,
    pub pia: Vec<Aircraft>,
    /// The rare types found (see [`RARE_TYPES`]).
    pub rare: Vec<Aircraft>,
}

/// The questions and their answers.
#[derive(Debug, Default)]
pub struct World {
    answers: HashMap<Query, Found>,
    /// On-demand questions, newest first.
    queue: VecDeque<Query>,
    /// When each standing question is next due.
    due: HashMap<Query, f64>,
}

impl World {
    /// The next question to ask at `now`: an on-demand one first, else
    /// the most overdue standing one; `allow` says whether its service
    /// may be asked now.
    pub fn next(&mut self, now: f64, allow: impl Fn(Service) -> bool) -> Option<Query> {
        if let Some(i) = self.queue.iter().position(|q| allow(q.url().0)) {
            return self.queue.remove(i);
        }
        standing()
            .into_iter()
            .map(|(q, _)| {
                let due = self.due.get(&q).copied().unwrap_or(0.0);
                (q, due)
            })
            .filter(|(q, due)| *due <= now && allow(q.url().0))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(q, _)| q)
    }

    /// Records `q`'s answer (or that it failed: asked again later).
    /// A search's answers are forgotten an hour after (they are asked
    /// again past [`SEARCH_LIFE`] anyway); the standing ones are kept.
    pub fn answer(&mut self, q: Query, now: f64, found: Option<Vec<Aircraft>>) {
        let standing = standing();
        if let Some((_, every)) = standing.iter().find(|(s, _)| *s == q) {
            self.due.insert(q.clone(), now + every);
        }
        if let Some(list) = found {
            self.answers.insert(
                q,
                Found {
                    time: now,
                    aircraft: Arc::new(list),
                },
            );
        }
        self.answers
            .retain(|q, f| now - f.time < 3600.0 || standing.iter().any(|(s, _)| s == q));
    }

    /// `q`'s answer, asked for when missing or old.
    pub fn ask(&mut self, q: Query, now: f64) -> Option<Found> {
        let have = self.answers.get(&q).cloned();
        if have.as_ref().is_none_or(|f| now - f.time > SEARCH_LIFE) && !self.queue.contains(&q) {
            self.queue.push_front(q);
            self.queue.truncate(32);
        }
        have
    }

    /// What `text` finds (see [`Query::guess`]).
    pub fn search(&mut self, text: &str, now: f64) -> Search {
        let mut s = Search::default();
        for q in Query::guess(text) {
            match self.ask(q, now) {
                Some(f) => {
                    for a in f.aircraft.iter() {
                        if !s.found.iter().any(|b| b.hex == a.hex) {
                            s.found.push(a.clone());
                        }
                    }
                }
                None => s.pending = true,
            }
        }
        s
    }

    /// What the standing questions found.
    pub fn watch(&self) -> Watch {
        let get = |q: &Query| -> Vec<Aircraft> {
            self.answers
                .get(q)
                .map(|f| f.aircraft.to_vec())
                .unwrap_or_default()
        };
        let mut emergencies: Vec<Aircraft> = Vec::new();
        for (q, f) in &self.answers {
            for a in f.aircraft.iter() {
                let squawked =
                    matches!(q, Query::Squawk(s) if s == "7500" || s == "7600" || s == "7700");
                if (squawked || a.emergency.is_some())
                    && !emergencies.iter().any(|b| b.hex == a.hex)
                {
                    emergencies.push(a.clone());
                }
            }
        }
        emergencies.sort_by(|a, b| b.seen.total_cmp(&a.seen));
        let rare = RARE_TYPES
            .iter()
            .flat_map(|t| get(&Query::Type((*t).into())))
            .collect();
        Watch {
            emergencies,
            military: get(&Query::Military),
            ladd: get(&Query::Ladd),
            pia: get(&Query::Pia),
            rare,
        }
    }

    /// How many aircraft the answers hold.
    pub fn len(&self) -> usize {
        self.answers.values().map(|f| f.aircraft.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Parses an aggregator's answer to `q`.
pub fn parse(q: &Query, b: &[u8]) -> Result<(f64, Vec<Aircraft>), String> {
    aircraft::parse_readsb(b, q.origin())
}

static LAST_ADSBFI: Mutex<f64> = Mutex::new(0.0);

/// Waits for adsb.fi's turn: at least 1.1 s after the last request any
/// poller made to it (its limit is one a second).
pub fn adsbfi_turn() {
    loop {
        let wait = match LAST_ADSBFI.lock() {
            Ok(mut last) => {
                let t = crate::net::now();
                let wait = *last + 1.1 - t;
                if wait <= 0.0 {
                    *last = t;
                    return;
                }
                wait
            }
            Err(_) => return,
        };
        std::thread::sleep(Duration::from_secs_f64(wait.min(2.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Searches typed over a day leave only the last hour's answers and
    /// the standing ones.
    #[test]
    fn search_answers_are_forgotten() {
        let mut w = World::default();
        w.answer(Query::Military, 0.0, Some(Vec::new()));
        for i in 0..1000 {
            let t = f64::from(i) * 86.4;
            w.answer(Query::Callsign(format!("X{i}")), t, Some(Vec::new()));
        }
        assert!(w.answers.len() < 50, "{}", w.answers.len());
        assert!(w.answers.contains_key(&Query::Military));
    }

    #[test]
    fn answers_read() {
        let q = Query::Military;
        let (_, mil) = parse(&q, include_bytes!("../../samples/air/adsbfi_mil.json")).unwrap();
        assert_eq!(mil.len(), 3);
        assert!(mil.iter().all(|a| a.flags.military));
        let (_, ladd) = parse(
            &Query::Ladd,
            include_bytes!("../../samples/air/adsblol_ladd.json"),
        )
        .unwrap();
        assert!(ladd.iter().all(|a| a.flags.ladd));
        let (_, big) = parse(
            &Query::Type("A388".into()),
            include_bytes!("../../samples/air/adsblol_type_A388.json"),
        )
        .unwrap();
        assert!(big.iter().all(|a| a.type_code.as_deref() == Some("A388")));
    }

    #[test]
    fn a_search_means_what_it_can() {
        assert_eq!(Query::guess("7700"), [Query::Squawk("7700".into())]);
        assert_eq!(
            Query::guess(" n160an"),
            [
                Query::Callsign("N160AN".into()),
                Query::Registration("N160AN".into())
            ]
        );
        assert_eq!(
            Query::guess("G-XLEA"),
            [Query::Registration("G-XLEA".into())]
        );
        assert!(Query::guess("a0f1bb").contains(&Query::Hex(0xa0f1bb)));
        assert!(Query::guess("A388").contains(&Query::Type("A388".into())));
        assert!(Query::guess("no spaces please").is_empty());
        assert_eq!(
            Query::Type("a388".into()).url().1,
            "https://api.adsb.lol/v2/type/A388"
        );
    }

    /// On-demand questions go first; standing ones when due, most overdue
    /// first; a service that may not be asked waits.
    #[test]
    fn questions_are_asked_in_turn() {
        let mut w = World::default();
        let first = w.next(0.0, |_| true).unwrap();
        w.answer(first.clone(), 0.0, Some(Vec::new()));
        assert_ne!(
            w.next(0.0, |_| true),
            Some(first.clone()),
            "answered: not due again"
        );
        assert!(w.search("UAL1", 1.0).pending);
        assert_eq!(w.next(1.0, |_| true), Some(Query::Callsign("UAL1".into())));
        w.answer(Query::Callsign("UAL1".into()), 1.0, Some(Vec::new()));
        let s = w.search("UAL1", 2.0);
        assert!(!s.pending && s.found.is_empty());
        let only_fi = w.next(2.0, |s| s == Service::AdsbFi).unwrap();
        assert_eq!(only_fi.url().0, Service::AdsbFi);
        let (_, mil) = parse(
            &Query::Military,
            include_bytes!("../../samples/air/adsbfi_mil.json"),
        )
        .unwrap();
        let mut squawking = mil.clone();
        squawking.truncate(1);
        w.answer(Query::Squawk("7700".into()), 3.0, Some(squawking));
        w.answer(Query::Military, 3.0, Some(mil));
        let watch = w.watch();
        assert_eq!((watch.emergencies.len(), watch.military.len()), (1, 3));
    }
}
