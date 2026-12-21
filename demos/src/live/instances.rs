//! The points the GPU draws, built from the feeds' state: every aircraft
//! (with the report before its latest, to ease from, and when it came or
//! went), every fire, every quake (with when it was first seen), the ISS's
//! track round a moment, and the ISS itself.

use crate::live::feeds::State;
use crate::live::gfx::{self, NEVER, Point};
use crate::live::orbit::Orbit;
use std::collections::HashMap;

/// How the aircraft are built.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// The acts: the latest report alone, no easing or fades.
    Acts,
    /// The live view: eased from the report before, fading in and out;
    /// the snapshot's aircraft held where they were recorded.
    Live,
}

fn never_before() -> f32 {
    -NEVER
}

/// The points of `s`, the ISS's track centred `centre` seconds from the
/// origin.
pub fn build(s: &State, orbit: &Orbit, centre: f64, mode: Mode) -> Vec<Point> {
    let flights = &s.flights.data;
    let mut v = Vec::with_capacity(flights.len() + s.previous.len() + s.fires.data.len() + s.quakes.data.len() + 400);
    let hold = mode == Mode::Live && !s.flights.live;
    let refreshed = s.refreshed.map_or(never_before(), |t| t as f32);
    let ease = mode == Mode::Live;
    let before: HashMap<&str, &crate::live::feeds::Flight> = if ease {
        s.previous.iter().filter(|f| !f.id.is_empty()).map(|f| (f.id.as_str(), f)).collect()
    } else {
        HashMap::new()
    };
    for x in flights {
        let speed = if hold { 0.0 } else { x.speed };
        let a = [x.lat, x.lon, x.alt, gfx::FLIGHT];
        let old = before.get(x.id.as_str());
        let (born, c, d) = match old {
            Some(o) => (never_before(), [o.lat, o.lon, o.alt, NEVER], [o.track, o.speed, o.dt, refreshed]),
            None if ease => (refreshed, [x.lat, x.lon, x.alt, NEVER], [x.track, speed, x.dt, never_before()]),
            None => (never_before(), [x.lat, x.lon, x.alt, NEVER], [x.track, speed, x.dt, never_before()]),
        };
        v.push(Point {
            a,
            b: [x.track, speed, x.dt, born],
            c,
            d,
        });
    }
    if ease {
        // The ones that stopped reporting, flown on from their last report
        // while they fade.
        let now: std::collections::HashSet<&str> = flights.iter().map(|f| f.id.as_str()).collect();
        for o in s.previous.iter().filter(|o| o.id.is_empty() || !now.contains(o.id.as_str())) {
            v.push(Point {
                a: [o.lat, o.lon, o.alt, gfx::FLIGHT],
                b: [o.track, o.speed, o.dt, never_before()],
                c: [o.lat, o.lon, o.alt, refreshed],
                d: [o.track, o.speed, o.dt, never_before()],
            });
        }
    }
    for x in &s.fires.data {
        v.push(Point {
            a: [x.lat, x.lon, 0.0, gfx::FIRE],
            b: [0.0, 0.0, 0.0, x.frp],
            c: [0.0; 4],
            d: [0.0; 4],
        });
    }
    for x in &s.quakes.data {
        let seen = s.seen.get(&x.id).copied().unwrap_or(f64::NEG_INFINITY).max(-1e9) as f32;
        v.push(Point {
            a: [x.lat, x.lon, x.depth_km * 1000.0, gfx::QUAKE],
            b: [0.0, 0.0, x.dt, x.mag],
            c: [0.0; 4],
            d: [0.0, 0.0, 0.0, seen],
        });
    }
    for k in -184..=184 {
        let m = f64::from(k) * 0.25;
        if let Some(fix) = orbit.at(s.origin + centre + m * 60.0) {
            v.push(Point {
                a: [fix.lat as f32, fix.lon as f32, (fix.alt_km * 1000.0) as f32, gfx::TRACK],
                b: [0.0, 0.0, centre as f32, m as f32],
                c: [0.0; 4],
                d: [0.0; 4],
            });
        }
    }
    v.push(Point {
        a: [0.0, 0.0, 0.0, gfx::ISS],
        b: [0.0; 4],
        c: [0.0; 4],
        d: [0.0; 4],
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::feeds::Flight;

    fn plane(id: &str, lat: f32) -> Flight {
        Flight {
            id: id.into(),
            callsign: id.into(),
            lat,
            lon: 0.0,
            alt: 1000.0,
            speed: 200.0,
            track: 90.0,
            dt: 0.0,
        }
    }

    /// Live, an aircraft in both reports eases from the old one; a new one
    /// fades in at the refresh, a gone one fades out from it.
    #[test]
    fn reports_ease_and_fade() {
        let mut s = State::recorded(0.0).unwrap();
        s.set_flights(vec![plane("a", 1.0), plane("b", 2.0)], 100.0);
        s.set_flights(vec![plane("a", 1.5), plane("c", 3.0)], 200.0);
        let o = Orbit::new(&s.tle.data).unwrap();
        let pts = build(&s, &o, 0.0, Mode::Live);
        let fl: Vec<&Point> = pts.iter().filter(|p| p.a[3] == gfx::FLIGHT).collect();
        let a = fl.iter().find(|p| p.a[0] == 1.5).unwrap();
        assert_eq!((a.c[0], a.d[3], a.b[3]), (1.0, 200.0, -NEVER), "a eases from its last report");
        let c = fl.iter().find(|p| p.a[0] == 3.0).unwrap();
        assert_eq!(c.b[3], 200.0, "c fades in");
        let b = fl.iter().find(|p| p.a[0] == 2.0).unwrap();
        assert_eq!(b.c[3], 200.0, "b fades out");
        assert_eq!(fl.len(), 3);
        // The acts draw the latest report alone.
        let acts = build(&s, &o, 0.0, Mode::Acts);
        assert_eq!(acts.iter().filter(|p| p.a[3] == gfx::FLIGHT).count(), 2);
    }

    /// The snapshot's aircraft hold still in the live view.
    #[test]
    fn recorded_aircraft_hold_still_live() {
        let s = State::recorded(0.0).unwrap();
        let o = Orbit::new(&s.tle.data).unwrap();
        let pts = build(&s, &o, 0.0, Mode::Live);
        assert!(pts.iter().filter(|p| p.a[3] == gfx::FLIGHT).all(|p| p.b[1] == 0.0));
    }
}
