//! An airport's board, from what the feeds can see now: the aircraft whose
//! route (adsbdb, by callsign) ends there (arrivals) or starts there
//! (departures), with distance, altitude and an estimated time to go, and
//! the aircraft on the ground at it; plus its weather.
//!
//! Routes come from a callsign database, not the flight plan: a callsign
//! an airline re-uses can carry last season's route. Arrivals flying away
//! from the airport get no estimate rather than a wrong one.

use crate::geo::{self, LatLon};
use crate::lookup::{Answer, Route};
use crate::reference::Airport;
use crate::traffic::Traffic;
use crate::wx::{Metar, Taf};
use std::sync::Arc;

/// Aircraft on the ground within this of the airport (metres) are at it.
pub const AT_AIRPORT: f64 = 5_000.0;
/// Slower than this (m/s) gives no time estimate.
const MIN_SPEED: f64 = 20.0;

/// One aircraft on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Movement {
    pub hex: u32,
    /// Its callsign (else registration or hex).
    pub label: String,
    /// Where it flies from and to, when known.
    pub route: Option<Arc<Route>>,
    /// From the airport, metres, now (dead reckoned).
    pub distance_m: f64,
    /// Metres.
    pub alt_m: f64,
    /// Ground speed, m/s.
    pub speed: Option<f64>,
    pub on_ground: bool,
    /// Arrivals only: seconds until it gets there, AN ESTIMATE from the
    /// straight-line distance at its ground speed now (no approach path,
    /// no slowing down); none when it is slow or flying away.
    pub eta_estimate_s: Option<f64>,
}

/// What an airport can see now.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// ICAO code (else the OurAirports ident).
    pub code: String,
    pub name: String,
    pub pos: LatLon,
    /// Coming here, soonest first (those without an estimate last,
    /// nearest first).
    pub arrivals: Vec<Movement>,
    /// Left from here, nearest first.
    pub departures: Vec<Movement>,
    /// On the ground at the airport, with their routes where known.
    pub on_ground: Vec<Movement>,
    /// Aircraft in range whose route is still being looked up.
    pub pending: usize,
    pub metar: Option<Metar>,
    pub taf: Option<Taf>,
}

/// The board of `airport` from `traffic` at `t`, for aircraft within
/// `radius_m`. `route` answers a callsign (asking for it if unknown); it is
/// called nearest aircraft last, so a queue that puts the newest question
/// first looks up the nearest first.
pub fn board(
    airport: &Airport,
    traffic: &Traffic,
    t: f64,
    radius_m: f64,
    mut route: impl FnMut(&str) -> Answer<Route>,
) -> Board {
    let here = airport.pos;
    let codes: Vec<&str> = airport
        .icao
        .iter()
        .map(String::as_str)
        .chain([airport.ident.as_str()])
        .collect();
    let is_here = |p: &crate::lookup::Place| codes.iter().any(|c| p.icao.eq_ignore_ascii_case(c));
    let mut near: Vec<_> = traffic
        .tracks
        .values()
        .map(|tr| (tr, tr.at(t)))
        .map(|(tr, f)| (tr, f, geo::distance(here, f.pos)))
        .filter(|(_, _, d)| *d <= radius_m)
        .collect();
    near.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut b = Board {
        code: airport
            .icao
            .clone()
            .unwrap_or_else(|| airport.ident.clone()),
        name: airport.name.clone(),
        pos: here,
        arrivals: Vec::new(),
        departures: Vec::new(),
        on_ground: Vec::new(),
        pending: 0,
        metar: None,
        taf: None,
    };
    for (tr, fix, d) in near {
        let a = &tr.now;
        let r = match a.callsign.as_deref() {
            Some(c) => match route(c) {
                Answer::Known(r) => Some(r),
                Answer::Pending => {
                    b.pending += 1;
                    None
                }
                Answer::Unknown => None,
            },
            None => None,
        };
        let m = |eta| Movement {
            hex: a.hex,
            label: a.label(),
            route: r.clone(),
            distance_m: d,
            alt_m: fix.alt,
            speed: a.speed,
            on_ground: a.on_ground,
            eta_estimate_s: eta,
        };
        if a.on_ground {
            if d <= AT_AIRPORT {
                b.on_ground.push(m(None));
            }
            continue;
        }
        let Some(rt) = &r else { continue };
        if is_here(&rt.destination) {
            let towards = geo::bearing(fix.pos, here);
            let off = (towards - fix.track + 540.0).rem_euclid(360.0) - 180.0;
            let eta = a
                .speed
                .filter(|s| *s >= MIN_SPEED && off.abs() < 90.0)
                .map(|s| d / s);
            b.arrivals.push(m(eta));
        } else if is_here(&rt.origin) {
            b.departures.push(m(None));
        }
    }
    b.arrivals.sort_by(|x, y| {
        let k = |m: &Movement| {
            (
                m.eta_estimate_s.is_none(),
                m.eta_estimate_s.unwrap_or(m.distance_m),
            )
        };
        let (a, b) = (k(x), k(y));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    b.departures
        .sort_by(|x, y| x.distance_m.total_cmp(&y.distance_m));
    b.on_ground
        .sort_by(|x, y| x.distance_m.total_cmp(&y.distance_m));
    b
}

/// "about 12 minutes (estimate)".
pub fn describe_eta(secs: f64) -> String {
    let min = (secs / 60.0).round();
    if min < 1.0 {
        "under a minute (estimate)".into()
    } else if min < 90.0 {
        format!(
            "about {min:.0} minute{} (estimate)",
            if min == 1.0 { "" } else { "s" }
        )
    } else {
        format!("about {:.1} hours (estimate)", secs / 3600.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aircraft::{Aircraft, Flags, Origin};
    use crate::lookup::Place;
    use std::collections::HashMap;

    fn plane(hex: u32, call: &str, pos: LatLon, track: f64, ground: bool) -> Aircraft {
        Aircraft {
            hex,
            callsign: Some(call.into()),
            registration: None,
            type_code: None,
            type_name: None,
            pos,
            alt_baro: Some(if ground { 0.0 } else { 3000.0 }),
            alt_geom: None,
            on_ground: ground,
            speed: Some(if ground { 5.0 } else { 120.0 }),
            track: Some(track),
            vertical_rate: None,
            squawk: None,
            category: None,
            emergency: None,
            flags: Flags::default(),
            seen: 1000.0,
            origin: Origin::AdsbFi,
        }
    }

    fn place(icao: &str, pos: LatLon) -> Place {
        Place {
            icao: icao.into(),
            iata: None,
            name: icao.into(),
            city: None,
            country: None,
            pos,
        }
    }

    #[test]
    fn arrivals_departures_and_the_ground() {
        let airports = crate::reference::parse_airports(
            include_bytes!("../samples/airports.csv"),
            include_bytes!("../samples/runways.csv"),
        )
        .unwrap();
        let san = airports.get("KSAN").unwrap();
        let lax = airports.get("KLAX").unwrap().pos;
        // 60 km north of KSAN, flying south towards it; 30 km north
        // flying north (left KSAN); 100 km north but flying away (its
        // route says KSAN: no estimate); one on the ground at KSAN; one
        // with no route yet.
        let north = |km: f64| geo::travel(san.pos, 0.0, km * 1000.0);
        let reports = vec![
            plane(1, "IN1", north(60.0), 180.0, false),
            plane(2, "OUT1", north(30.0), 0.0, false),
            plane(3, "AWAY1", north(100.0), 0.0, false),
            plane(4, "GND1", geo::travel(san.pos, 90.0, 800.0), 90.0, true),
            plane(5, "WHO1", north(10.0), 0.0, false),
            plane(6, "FAR1", north(900.0), 180.0, false),
        ];
        let mut traffic = Traffic::default();
        traffic.apply(&reports, 1000.0, 600.0, 3600.0);
        let to_san = Arc::new(Route {
            callsign: String::new(),
            flight: None,
            airline: None,
            origin: place("KLAX", lax),
            destination: place("KSAN", san.pos),
        });
        let from_san = Arc::new(Route {
            origin: place("KSAN", san.pos),
            destination: place("KLAX", lax),
            ..(*to_san).clone()
        });
        let routes: HashMap<&str, Arc<Route>> = [
            ("IN1", to_san.clone()),
            ("AWAY1", to_san.clone()),
            ("OUT1", from_san.clone()),
            ("GND1", from_san.clone()),
            ("FAR1", to_san.clone()),
        ]
        .into_iter()
        .collect();
        let mut asked = Vec::new();
        let b = board(san, &traffic, 1000.0, 300_000.0, |c| {
            asked.push(c.to_string());
            match routes.get(c) {
                Some(r) => Answer::Known(r.clone()),
                None => Answer::Pending,
            }
        });
        assert_eq!(b.code, "KSAN");
        let labels = |v: &[Movement]| v.iter().map(|m| m.label.clone()).collect::<Vec<_>>();
        assert_eq!(
            labels(&b.arrivals),
            ["IN1", "AWAY1"],
            "soonest first; none past the radius"
        );
        let eta = b.arrivals[0].eta_estimate_s.unwrap();
        assert!((eta - 500.0).abs() < 5.0, "60 km at 120 m/s: {eta}");
        assert_eq!(
            b.arrivals[1].eta_estimate_s, None,
            "flying away: no estimate"
        );
        assert_eq!(labels(&b.departures), ["OUT1"]);
        assert_eq!(labels(&b.on_ground), ["GND1"]);
        assert!(b.on_ground[0].route.is_some());
        assert_eq!(b.pending, 1);
        assert_eq!(
            asked.last().map(String::as_str),
            Some("GND1"),
            "nearest asked last"
        );
        assert_eq!(describe_eta(eta), "about 8 minutes (estimate)");
    }
}
