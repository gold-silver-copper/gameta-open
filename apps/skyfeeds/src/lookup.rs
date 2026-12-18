//! Who an aircraft is and where it's going: type, registration and owner
//! by ICAO address (adsbdb, else hexdb.io), and the route by callsign
//! (adsbdb). Looked up one at a time in the background, kept in memory and
//! in the cache (`lookups.jsonl`), misses too, so each is asked once.

use crate::geo::LatLon;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const ADSBDB: &str = "https://api.adsbdb.com/v0";
pub const HEXDB: &str = "https://hexdb.io/api/v1";
/// How long a route answer is kept (airlines re-use callsigns).
pub const ROUTE_LIFE: f64 = 7.0 * 86_400.0;
/// How long an aircraft answer is kept.
pub const AIRCRAFT_LIFE: f64 = 60.0 * 86_400.0;
/// How long a miss is kept before asking again.
pub const MISS_LIFE: f64 = 2.0 * 86_400.0;
/// The most answers of each kind kept (in memory and in the cache file);
/// the oldest go first, to be asked again if they come back.
pub const MAX_KEPT: usize = 20_000;

/// Drops the oldest entries of `map` (by their time) until at most `max`
/// are left.
pub(crate) fn keep_newest<K: Clone + Eq + std::hash::Hash, V>(
    map: &mut HashMap<K, (f64, V)>,
    max: usize,
) {
    if map.len() <= max {
        return;
    }
    let mut times: Vec<f64> = map.values().map(|v| v.0).collect();
    let nth = max.saturating_sub(1);
    if nth >= times.len() {
        return;
    }
    let (_, &mut oldest_kept, _) = times.select_nth_unstable_by(nth, |a, b| b.total_cmp(a));
    map.retain(|_, v| v.0 >= oldest_kept);
    // Ties at the boundary: drop any of them.
    let extra = map.len().saturating_sub(max);
    if extra > 0 {
        let drop: Vec<K> = map
            .iter()
            .filter(|(_, v)| v.0 <= oldest_kept)
            .map(|(k, _)| k.clone())
            .take(extra)
            .collect();
        for k in drop {
            map.remove(&k);
        }
    }
}

/// What a database knows of an airframe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AircraftInfo {
    pub registration: Option<String>,
    pub type_code: Option<String>,
    /// "A321 231SL".
    pub type_name: Option<String>,
    pub manufacturer: Option<String>,
    /// The registered owner ("American Airlines").
    pub owner: Option<String>,
    /// The operator's ICAO code ("AAL").
    pub operator: Option<String>,
    pub country: Option<String>,
    pub photo: Option<String>,
}

/// An airport as a route names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub icao: String,
    pub iata: Option<String>,
    pub name: String,
    pub city: Option<String>,
    pub country: Option<String>,
    pub pos: LatLon,
}

/// The route a callsign flies.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub callsign: String,
    /// The IATA flight number ("WN1234").
    pub flight: Option<String>,
    pub airline: Option<String>,
    pub origin: Place,
    pub destination: Place,
}

fn s(v: &Value, p: &str) -> Option<String> {
    let t = v.pointer(p)?.as_str()?.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// adsbdb's `/aircraft/{hex}` answer (none: "unknown aircraft").
pub fn parse_adsbdb_aircraft(v: &Value) -> Option<AircraftInfo> {
    let a = v.pointer("/response/aircraft")?;
    Some(AircraftInfo {
        registration: s(a, "/registration"),
        type_code: s(a, "/icao_type"),
        type_name: s(a, "/type"),
        manufacturer: s(a, "/manufacturer"),
        owner: s(a, "/registered_owner"),
        operator: s(a, "/registered_owner_operator_flag_code"),
        country: s(a, "/registered_owner_country_name"),
        photo: s(a, "/url_photo"),
    })
}

/// hexdb.io's `/aircraft/{hex}` answer.
pub fn parse_hexdb_aircraft(v: &Value) -> Option<AircraftInfo> {
    let info = AircraftInfo {
        registration: s(v, "/Registration"),
        type_code: s(v, "/ICAOTypeCode"),
        type_name: s(v, "/Type"),
        manufacturer: s(v, "/Manufacturer"),
        owner: s(v, "/RegisteredOwners"),
        operator: s(v, "/OperatorFlagCode"),
        country: None,
        photo: None,
    };
    (info.registration.is_some() || info.type_code.is_some()).then_some(info)
}

fn place(v: &Value) -> Option<Place> {
    Some(Place {
        icao: s(v, "/icao_code")?,
        iata: s(v, "/iata_code"),
        name: s(v, "/name")?,
        city: s(v, "/municipality"),
        country: s(v, "/country_name"),
        pos: LatLon::new(v.get("latitude")?.as_f64()?, v.get("longitude")?.as_f64()?),
    })
}

/// adsbdb's `/callsign/{callsign}` answer.
pub fn parse_adsbdb_route(v: &Value) -> Option<Route> {
    let r = v.pointer("/response/flightroute")?;
    Some(Route {
        callsign: s(r, "/callsign")?,
        flight: s(r, "/callsign_iata"),
        airline: s(r, "/airline/name"),
        origin: place(r.get("origin")?)?,
        destination: place(r.get("destination")?)?,
    })
}

/// What a lookup has come to.
#[derive(Debug, PartialEq)]
pub enum Answer<T> {
    /// Asked for; not answered yet.
    Pending,
    /// The databases don't know it.
    Unknown,
    Known(Arc<T>),
}

impl<T> Clone for Answer<T> {
    fn clone(&self) -> Self {
        match self {
            Answer::Pending => Answer::Pending,
            Answer::Unknown => Answer::Unknown,
            Answer::Known(v) => Answer::Known(Arc::clone(v)),
        }
    }
}

impl<T> Answer<T> {
    pub fn known(&self) -> Option<&Arc<T>> {
        match self {
            Answer::Known(t) => Some(t),
            _ => None,
        }
    }
}

/// What to look up.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ask {
    Aircraft(u32),
    Route(String),
}

impl Ask {
    fn key(&self) -> String {
        match self {
            Ask::Aircraft(h) => format!("a:{h:06x}"),
            Ask::Route(c) => format!("r:{c}"),
        }
    }

    fn from_key(k: &str) -> Option<Ask> {
        let (kind, rest) = k.split_once(':')?;
        match kind {
            "a" => crate::aircraft::parse_hex(rest).map(Ask::Aircraft),
            "r" => Some(Ask::Route(rest.to_string())),
            _ => None,
        }
    }
}

/// Answers so far and the queue of questions.
#[derive(Debug, Default)]
pub struct Lookups {
    aircraft: HashMap<u32, (f64, Option<Arc<AircraftInfo>>)>,
    routes: HashMap<String, (f64, Option<Arc<Route>>)>,
    pub queue: VecDeque<Ask>,
}

/// A queue no longer than this; older questions are dropped first.
const MAX_QUEUE: usize = 200;

impl Lookups {
    fn ask(&mut self, a: Ask) {
        if !self.queue.contains(&a) {
            if self.queue.len() >= MAX_QUEUE {
                self.queue.pop_back();
            }
            // Newest first: what was just clicked matters most.
            self.queue.push_front(a);
        }
    }

    /// The airframe `hex`, asked for if not known (or too old).
    pub fn aircraft(&mut self, hex: u32, now: f64) -> Answer<AircraftInfo> {
        match self.aircraft.get(&hex) {
            Some((t, Some(i))) if now - t < AIRCRAFT_LIFE => Answer::Known(i.clone()),
            Some((t, None)) if now - t < MISS_LIFE => Answer::Unknown,
            _ => {
                self.ask(Ask::Aircraft(hex));
                Answer::Pending
            }
        }
    }

    /// The airframe `hex` if already known, never asking.
    pub fn aircraft_known(&self, hex: u32) -> Option<Arc<AircraftInfo>> {
        self.aircraft.get(&hex).and_then(|(_, i)| i.clone())
    }

    /// The route of `callsign`, asked for if not known.
    pub fn route(&mut self, callsign: &str, now: f64) -> Answer<Route> {
        let c = callsign.trim().to_uppercase();
        match self.routes.get(&c) {
            Some((t, Some(r))) if now - t < ROUTE_LIFE => Answer::Known(r.clone()),
            Some((t, None)) if now - t < MISS_LIFE => Answer::Unknown,
            _ => {
                self.ask(Ask::Route(c));
                Answer::Pending
            }
        }
    }

    /// Records the raw answer `v` (null: not found) to `a` at `t`, and
    /// forgets what is past its life or beyond [`MAX_KEPT`].
    pub fn answer(&mut self, a: &Ask, t: f64, v: &Value) {
        match a {
            Ask::Aircraft(h) => {
                let info = parse_adsbdb_aircraft(v)
                    .or_else(|| parse_hexdb_aircraft(v))
                    .map(Arc::new);
                self.aircraft.insert(*h, (t, info));
                keep_newest(&mut self.aircraft, MAX_KEPT);
            }
            Ask::Route(c) => {
                self.routes
                    .insert(c.clone(), (t, parse_adsbdb_route(v).map(Arc::new)));
                keep_newest(&mut self.routes, MAX_KEPT);
            }
        }
    }

    /// Forgets the answers past their life at `now` (they would be asked
    /// again anyway).
    pub fn prune(&mut self, now: f64) {
        let live =
            |life: f64| move |t: f64, known: bool| now - t < if known { life } else { MISS_LIFE };
        let (a, r) = (live(AIRCRAFT_LIFE), live(ROUTE_LIFE));
        self.aircraft.retain(|_, (t, i)| a(*t, i.is_some()));
        self.routes.retain(|_, (t, i)| r(*t, i.is_some()));
    }

    /// How many answers are kept: aircraft, routes.
    pub fn len(&self) -> (usize, usize) {
        (self.aircraft.len(), self.routes.len())
    }

    /// One cache line for an answer.
    pub fn line(a: &Ask, t: f64, v: &Value) -> String {
        format!("{}\n", serde_json::json!({ "k": a.key(), "t": t, "v": v }))
    }

    /// Loads cache lines (later lines win), keeping what is live at `now`;
    /// gives the lines worth keeping when the text holds many more (old,
    /// repeated or beyond [`MAX_KEPT`]), to write back in its place.
    pub fn load_live(&mut self, text: &str, now: f64) -> Option<String> {
        self.load(text);
        self.prune(now);
        let mut keep: HashMap<String, (f64, &str)> = HashMap::new();
        let mut lines = 0;
        for l in text.lines() {
            lines += 1;
            let Ok(j) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            let (Some(a), Some(t)) = (
                j.get("k").and_then(Value::as_str).and_then(Ask::from_key),
                j.get("t").and_then(Value::as_f64),
            ) else {
                continue;
            };
            let kept = match &a {
                Ask::Aircraft(h) => self.aircraft.get(h).is_some_and(|e| e.0 == t),
                Ask::Route(c) => self.routes.get(c).is_some_and(|e| e.0 == t),
            };
            if kept {
                keep.insert(a.key(), (t, l));
            }
        }
        if lines < 2 * keep.len().max(500) {
            return None;
        }
        let mut v: Vec<(f64, &str)> = keep.into_values().collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(v.iter().map(|(_, l)| format!("{l}\n")).collect())
    }

    /// Loads cache lines (later lines win).
    pub fn load(&mut self, text: &str) {
        for l in text.lines() {
            let Ok(j) = serde_json::from_str::<Value>(l) else {
                continue;
            };
            let (Some(a), Some(t)) = (
                j.get("k").and_then(Value::as_str).and_then(Ask::from_key),
                j.get("t").and_then(Value::as_f64),
            ) else {
                continue;
            };
            self.answer(&a, t, j.get("v").unwrap_or(&Value::Null));
        }
    }
}

/// Asks the databases one question: the raw answer, null when they don't
/// know.
pub fn fetch(a: &Ask) -> Result<Value, crate::net::Fail> {
    use crate::net::{Fail, get};
    let json =
        |b: Vec<u8>| serde_json::from_slice::<Value>(&b).map_err(|e| Fail::Parse(e.to_string()));
    match a {
        Ask::Aircraft(h) => {
            match get(&format!("{ADSBDB}/aircraft/{h:06X}"), &[]) {
                Ok(b) => {
                    let v = json(b)?;
                    if parse_adsbdb_aircraft(&v).is_some() {
                        return Ok(v);
                    }
                }
                Err(Fail::Http(404, _)) => {}
                Err(e) => return Err(e),
            }
            match get(&format!("{HEXDB}/aircraft/{h:06X}"), &[]) {
                Ok(b) => json(b),
                Err(Fail::Http(404, _)) => Ok(Value::Null),
                Err(e) => Err(e),
            }
        }
        Ask::Route(c) => match get(&format!("{ADSBDB}/callsign/{c}"), &[]) {
            Ok(b) => json(b),
            // 400: a callsign it can't take (".N918US"): no route either.
            Err(Fail::Http(400 | 404, _)) => Ok(Value::Null),
            Err(e) => Err(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(b: &[u8]) -> Value {
        serde_json::from_slice(b).unwrap()
    }

    #[test]
    fn answers_read() {
        let a =
            parse_adsbdb_aircraft(&j(include_bytes!("../samples/adsbdb_aircraft.json"))).unwrap();
        assert_eq!(
            (
                a.registration.as_deref(),
                a.type_code.as_deref(),
                a.owner.as_deref()
            ),
            (Some("N160AN"), Some("A321"), Some("American Airlines"))
        );
        let h = parse_hexdb_aircraft(&j(include_bytes!("../samples/hexdb_aircraft.json"))).unwrap();
        assert_eq!(
            (h.registration, h.operator.as_deref()),
            (a.registration, Some("AAL"))
        );
        let r = parse_adsbdb_route(&j(include_bytes!("../samples/adsbdb_callsign.json"))).unwrap();
        assert_eq!(
            (
                r.origin.icao.as_str(),
                r.destination.icao.as_str(),
                r.airline.as_deref()
            ),
            ("KLAS", "KSFO", Some("Southwest Airlines"))
        );
        assert!(parse_adsbdb_route(&j(br#"{"response":"unknown callsign"}"#)).is_none());
    }

    /// A question is asked once; its answer, and a miss, come back from
    /// the cache lines.
    #[test]
    fn lookups_queue_and_remember() {
        let mut l = Lookups::default();
        assert_eq!(l.aircraft(0xa0f1bb, 0.0), Answer::Pending);
        assert_eq!(l.aircraft(0xa0f1bb, 0.0), Answer::Pending);
        assert_eq!(l.route("swa1234 ", 0.0), Answer::Pending);
        assert_eq!(
            l.queue,
            VecDeque::from([Ask::Route("SWA1234".into()), Ask::Aircraft(0xa0f1bb)])
        );
        let v = j(include_bytes!("../samples/adsbdb_aircraft.json"));
        let text = Lookups::line(&Ask::Aircraft(0xa0f1bb), 10.0, &v)
            + &Lookups::line(&Ask::Route("SWA1234".into()), 10.0, &Value::Null);
        let mut m = Lookups::default();
        m.load(&text);
        assert!(m.aircraft(0xa0f1bb, 20.0).known().is_some());
        assert_eq!(m.route("SWA1234", 20.0), Answer::Unknown);
        assert_eq!(
            m.route("SWA1234", 20.0 + MISS_LIFE),
            Answer::Pending,
            "asked again once the miss is old"
        );
    }

    /// However long it runs, the answers kept stay within their life and
    /// [`MAX_KEPT`], and the cache file is rewritten without the rest.
    #[test]
    fn lookups_are_bounded() {
        let mut l = Lookups::default();
        let v = j(include_bytes!("../samples/adsbdb_aircraft.json"));
        let mut text = String::new();
        for i in 0..(MAX_KEPT as u32 + 500) {
            let a = Ask::Aircraft(i);
            l.answer(&a, f64::from(i), &v);
            text += &Lookups::line(&a, f64::from(i), &v);
            // A miss for a callsign, asked again later.
            let r = Ask::Route(format!("X{}", i % 100));
            l.answer(&r, f64::from(i), &Value::Null);
            text += &Lookups::line(&r, f64::from(i), &Value::Null);
        }
        assert_eq!(l.len(), (MAX_KEPT, 100));
        assert!(
            l.aircraft_known(MAX_KEPT as u32 + 499).is_some(),
            "the newest stay"
        );
        assert!(l.aircraft_known(0).is_none(), "the oldest went");
        let now = f64::from(MAX_KEPT as u32 + 500);
        let mut m = Lookups::default();
        let compact = m.load_live(&text, now).expect("a long file is compacted");
        assert_eq!(compact.lines().count(), MAX_KEPT + 100);
        assert_eq!(m.len(), (MAX_KEPT, 100));
        let mut n = Lookups::default();
        assert!(n.load_live(&compact, now).is_none(), "nothing more to drop");
        // A day past a miss's life, the misses are forgotten.
        n.prune(now + MISS_LIFE);
        assert_eq!(n.len(), (MAX_KEPT, 0));
    }

    #[test]
    fn keep_newest_keeps_the_newest() {
        let mut m: HashMap<u32, (f64, ())> = (0..10).map(|i| (i, (f64::from(i % 5), ()))).collect();
        keep_newest(&mut m, 3);
        assert_eq!(m.len(), 3);
        assert!(m.values().all(|v| v.0 >= 3.0));
    }
}
