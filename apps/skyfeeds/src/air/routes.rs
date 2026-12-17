//! Who flies where: OpenFlights' route list (ODbL; a 2014 snapshot, so
//! a sanity check, not a timetable: "this airline flew X to Y"), and
//! hexdb.io's route of a callsign as a second opinion to adsbdb's.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const ROUTES: &str =
    "https://raw.githubusercontent.com/jpatokal/openflights/master/data/routes.dat";
pub const HEXDB: &str = "https://hexdb.io/api/v1/route/icao";
pub const EVERY: f64 = 30.0 * 86_400.0;

/// The route list: airline (IATA or ICAO code, as written) to airport
/// pairs (IATA or ICAO codes, as written).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routes {
    by_airline: HashMap<String, HashSet<(String, String)>>,
    pairs: HashMap<(String, String), HashSet<String>>,
}

pub fn parse_routes(bytes: &[u8]) -> Result<Routes, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut r = Routes::default();
    for l in text.lines() {
        let f: Vec<&str> = l.split(',').collect();
        let (Some(airline), Some(from), Some(to)) = (f.first(), f.get(2), f.get(4)) else {
            continue;
        };
        let (a, from, to) = (airline.trim(), from.trim(), to.trim());
        if a.is_empty() || from.is_empty() || to.is_empty() {
            continue;
        }
        r.by_airline
            .entry(a.to_string())
            .or_default()
            .insert((from.to_string(), to.to_string()));
        r.pairs
            .entry((from.to_string(), to.to_string()))
            .or_default()
            .insert(a.to_string());
    }
    if r.by_airline.is_empty() {
        return Err("routes: none".into());
    }
    Ok(r)
}

impl Routes {
    /// Whether one of `airline`'s codes flew any of `from`'s codes to any
    /// of `to`'s (each a list: IATA and ICAO).
    pub fn flies(&self, airline: &[&str], from: &[&str], to: &[&str]) -> bool {
        airline.iter().any(|a| {
            self.by_airline.get(*a).is_some_and(|set| {
                from.iter().any(|f| {
                    to.iter()
                        .any(|t| set.contains(&((*f).to_string(), (*t).to_string())))
                })
            })
        })
    }

    /// The airlines that flew `from` to `to` (codes as written).
    pub fn airlines_between(&self, from: &str, to: &str) -> Vec<String> {
        let mut v: Vec<String> = self
            .pairs
            .get(&(from.to_string(), to.to_string()))
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    /// Where `airline` flew from `from`.
    pub fn destinations(&self, airline: &str, from: &str) -> Vec<String> {
        let mut v: Vec<String> = self
            .by_airline
            .get(airline)
            .map(|s| {
                s.iter()
                    .filter(|(f, _)| f == from)
                    .map(|(_, t)| t.clone())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    pub fn len(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }
}

/// hexdb.io's route: (origin ICAO, destination ICAO, when hexdb last saw
/// it, Unix seconds); none when it doesn't know.
pub fn parse_hexdb(bytes: &[u8]) -> Result<Option<(String, String, Option<f64>)>, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("hexdb route: {e}"))?;
    let Some(route) = v.get("route").and_then(Value::as_str) else {
        return Ok(None);
    };
    let mut legs = route.split('-');
    let (Some(a), Some(b)) = (legs.next(), legs.next_back()) else {
        return Ok(None);
    };
    Ok(Some((
        a.trim().to_string(),
        b.trim().to_string(),
        v.get("updatetime").and_then(Value::as_f64),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_and_hexdb_read() {
        let r = parse_routes(include_bytes!("../../samples/air/routes.dat")).unwrap();
        assert!(r.flies(&["WN", "SWA"], &["SAN"], &["OAK"]));
        assert!(!r.flies(&["WN"], &["SAN"], &["LHR"]));
        assert!(r.airlines_between("SAN", "OAK").contains(&"WN".to_string()));
        assert!(r.destinations("WN", "SAN").len() >= 3);
        let h =
            parse_hexdb(br#"{"flight": "UAL1", "route": "KSFO-WSSS", "updatetime": 1561902735}"#)
                .unwrap()
                .unwrap();
        assert_eq!((h.0.as_str(), h.1.as_str()), ("KSFO", "WSSS"));
        assert_eq!(
            parse_hexdb(br#"{"status":"404","error":"Route not found."}"#).unwrap(),
            None
        );
    }
}
