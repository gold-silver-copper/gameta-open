//! Every aircraft known, merged from all feeds by ICAO address, with its
//! flown trail; where each is now between reports (dead reckoning, eased
//! onto each new report so nothing jumps); what's over home; and what's
//! interesting near a point.

use crate::aircraft::{Aircraft, TrailPoint};
use crate::geo::{self, EARTH_M, FT, LatLon, Look};
use crate::lookup::AircraftInfo;
use std::collections::HashMap;
use std::sync::Arc;

/// How long past its report an aircraft is flown on (seconds): far
/// enough to bridge the slowest poll, short enough that a turn doesn't
/// carry it far off.
pub const MAX_COAST: f64 = 20.0 * 60.0;
/// A plane not heard from for longer than this (seconds) is stale: drawn
/// dimmed, where it would be by now, not where it was seen.
pub const STALE_AFTER: f64 = 60.0;
/// How long a plane is kept after its last position, for a feed polled
/// every `every` seconds: a few minutes for the view's feeds, a poll and a
/// half for the slow world feed (so the world is never empty between its
/// answers).
pub fn hold(every: f64) -> f64 {
    (every * 1.5 + 120.0).max(180.0)
}
/// How long a climb or descent is carried on.
const MAX_CLIMB: f64 = 90.0;
/// How long the easing onto a new report takes, seconds.
pub const EASE: f64 = 6.0;
/// A correction bigger than this is a jump, not an ease (metres).
const MAX_EASE: f64 = 30_000.0;
/// How far a plane may have moved since its report and still be tested
/// by its report's place alone ([`Track::may_be_within`] widens every
/// reach by this much).
const REACH_SLACK_M: f64 = 40_000.0;
/// Trail points kept per aircraft at most.
const MAX_TRAIL: usize = 5000;

/// Where an aircraft is drawn at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub pos: LatLon,
    /// Metres.
    pub alt: f64,
    /// Degrees from north.
    pub track: f64,
    /// Seconds past its last report.
    pub coasting: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ease {
    at: f64,
    north: f64,
    east: f64,
    up: f64,
}

/// One aircraft: its last report merged from every feed, and its trail.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub now: Aircraft,
    /// Where it has been, oldest first.
    pub trail: Vec<TrailPoint>,
    /// When it was first heard of, Unix seconds.
    pub first_seen: f64,
    /// When it is dropped without news.
    pub expires: f64,
    ease: Option<Ease>,
}

/// Dead reckoning: `a` flown on to `t` along its track, at its speed and
/// climb.
pub fn reckon(a: &Aircraft, t: f64) -> Fix {
    let mut dt = (t - a.seen).clamp(0.0, MAX_COAST);
    if a.on_ground {
        dt = dt.min(30.0);
    }
    let track = a.track.unwrap_or(0.0);
    let speed = a.speed.unwrap_or(0.0);
    let pos = if speed > 0.0 && dt > 0.0 {
        geo::travel(a.pos, track, speed * dt)
    } else {
        a.pos
    };
    let climb = a.vertical_rate.unwrap_or(0.0) * dt.min(MAX_CLIMB);
    let alt = if a.on_ground {
        0.0
    } else {
        (a.alt() + climb).max(0.0)
    };
    Fix {
        pos,
        alt,
        track,
        coasting: (t - a.seen).max(0.0),
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Track {
    pub fn new(a: Aircraft, arrival: f64, hold: f64) -> Track {
        Track {
            trail: vec![TrailPoint {
                t: a.seen,
                pos: a.pos,
                alt: a.alt(),
            }],
            first_seen: arrival,
            expires: a.seen.min(arrival) + hold,
            now: a,
            ease: None,
        }
    }

    /// Seconds since its last position at `t`.
    pub fn age(&self, t: f64) -> f64 {
        (t - self.now.seen).max(0.0)
    }

    /// Not heard from for over [`STALE_AFTER`] at `t`.
    pub fn stale(&self, t: f64) -> bool {
        self.age(t) > STALE_AFTER
    }

    /// Where to draw it at `t` (Unix seconds): flown on from its report,
    /// with what's left of the easing from where it was drawn before.
    pub fn at(&self, t: f64) -> Fix {
        let mut f = reckon(&self.now, t);
        if let Some(e) = self.ease {
            let k = 1.0 - smooth((t - e.at) / EASE);
            if k > 0.0 {
                let (n, ea) = (e.north * k, e.east * k);
                f.pos.lat += (n / EARTH_M).to_degrees();
                f.pos.lon = geo::wrap_lon(
                    f.pos.lon
                        + (ea / (EARTH_M * f.pos.lat.to_radians().cos().max(0.01))).to_degrees(),
                );
                f.alt = (f.alt + e.up * k).max(0.0);
            }
        }
        f
    }

    /// How far it may have moved from its last report's place by `t`
    /// (flown on, and eased onto the report).
    fn moved_by(&self, t: f64) -> f64 {
        let mut dt = (t - self.now.seen).clamp(0.0, MAX_COAST);
        if self.now.on_ground {
            dt = dt.min(30.0);
        }
        let mut moved = self.now.speed.unwrap_or(0.0).max(0.0) * dt;
        if let Some(e) = self.ease
            && t - e.at < EASE
        {
            moved += e.north.abs() + e.east.abs();
        }
        moved
    }

    /// A new report, arriving at `arrival`; trails keep `history` seconds.
    fn report(&mut self, r: &Aircraft, arrival: f64, hold: f64, history: f64) {
        // Kept from its last position, not from the last answer that
        // still listed it (a feed may list a plane long unheard).
        self.expires = self.expires.max(r.seen.min(arrival) + hold);
        if r.seen <= self.now.seen {
            self.now.merge(r);
            return;
        }
        let drawn = self.at(arrival);
        self.now.merge(r);
        let fresh = reckon(&self.now, arrival);
        let north = (drawn.pos.lat - fresh.pos.lat).to_radians() * EARTH_M;
        let east = geo::wrap_lon(drawn.pos.lon - fresh.pos.lon).to_radians()
            * EARTH_M
            * fresh.pos.lat.to_radians().cos();
        self.ease = ((north * north + east * east).sqrt() < MAX_EASE).then_some(Ease {
            at: arrival,
            north,
            east,
            up: drawn.alt - fresh.alt,
        });
        self.push(TrailPoint {
            t: r.seen,
            pos: r.pos,
            alt: r.alt(),
        });
        self.trim(history);
    }

    fn push(&mut self, p: TrailPoint) {
        match self.trail.last() {
            Some(l) if p.t <= l.t + 0.5 => {}
            _ => self.trail.push(p),
        }
    }

    fn trim(&mut self, history: f64) {
        let from = self.now.seen - history;
        let drop = self
            .trail
            .iter()
            .take_while(|p| p.t < from)
            .count()
            .max(self.trail.len().saturating_sub(MAX_TRAIL));
        self.trail.drain(..drop);
    }

    /// Where it was at `t` along its trail (for replay): between the two
    /// points round `t`, none outside the trail.
    pub fn was(&self, t: f64) -> Option<(LatLon, f64)> {
        let i = self.trail.iter().position(|p| p.t >= t)?;
        let b = self.trail.get(i)?;
        let Some(a) = i.checked_sub(1).and_then(|j| self.trail.get(j)) else {
            return (b.t == t).then_some((b.pos, b.alt));
        };
        let u = if b.t > a.t {
            (t - a.t) / (b.t - a.t)
        } else {
            1.0
        };
        let lon = a.pos.lon + geo::wrap_lon(b.pos.lon - a.pos.lon) * u;
        Some((
            LatLon::new(a.pos.lat + (b.pos.lat - a.pos.lat) * u, geo::wrap_lon(lon)),
            a.alt + (b.alt - a.alt) * u,
        ))
    }
}

/// The aircraft that may be within a distance of a place at a moment: a
/// few comparisons each on its last report's place, so a pass over every
/// aircraft in the world costs little; never false for one whose
/// [`Track::at`] is within it (true for some just outside).
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub reach: geo::Reach,
    /// The reach widened by [`REACH_SLACK_M`], for the report's place.
    wide: geo::Reach,
    pub t: f64,
}

impl Near {
    pub fn new(centre: LatLon, radius_m: f64, t: f64) -> Near {
        let reach = geo::Reach::new(centre, radius_m);
        Near {
            reach,
            wide: reach.wider(REACH_SLACK_M),
            t,
        }
    }

    pub fn may_hold(&self, tr: &Track) -> bool {
        if tr.moved_by(self.t) <= REACH_SLACK_M {
            self.wide.may_hold(tr.now.pos)
        } else {
            // It may have gone far from its report: tested where it is.
            self.reach.may_hold(tr.at(self.t).pos)
        }
    }
}

/// Everything in the air (and on the ground) the feeds know of.
#[derive(Clone, Debug, Default)]
pub struct Traffic {
    /// Change it through [`Traffic::apply`] and [`Traffic::expire`] (they
    /// keep the index [`Traffic::near`] reads).
    pub tracks: HashMap<u32, Arc<Track>>,
    /// When the last report was merged, Unix seconds.
    pub updated: f64,
    /// Where each aircraft was at the last merge, in one array (a pass over
    /// the world reads it, not every track).
    index: Vec<Spot>,
}

/// An aircraft's place in [`Traffic`]'s index.
#[derive(Clone, Copy, Debug)]
struct Spot {
    hex: u32,
    /// Where it was drawn at `at` (Unix seconds).
    pos: LatLon,
    at: f64,
    /// How fast it moves on from there (0 once it is held still: on the
    /// ground or past its coasting), m/s, and how far its easing can still
    /// carry it, m.
    speed: f64,
    ease_m: f64,
    expires: f64,
}

impl Spot {
    fn of(tr: &Track, at: f64) -> Spot {
        let a = &tr.now;
        let held = at - a.seen >= if a.on_ground { 30.0 } else { MAX_COAST };
        let ease_m = tr
            .ease
            .filter(|e| at - e.at < EASE)
            .map_or(0.0, |e| e.north.abs() + e.east.abs());
        Spot {
            hex: a.hex,
            pos: tr.at(at).pos,
            at,
            speed: if held {
                0.0
            } else {
                a.speed.unwrap_or(0.0).max(0.0)
            },
            ease_m,
            expires: tr.expires,
        }
    }

    /// How far it may be from `pos` at `t`.
    fn moved_by(&self, t: f64) -> f64 {
        self.speed * (t - self.at).abs() + self.ease_m
    }
}

/// One aircraft over home.
#[derive(Clone, Debug, PartialEq)]
pub struct Overhead {
    pub hex: u32,
    pub label: String,
    pub fix: Fix,
    pub look: Look,
}

impl Overhead {
    /// "BA117, 11 km up, NE, 32 degrees above the horizon".
    pub fn describe(&self) -> String {
        let up = if self.fix.alt >= 1000.0 {
            format!("{:.0} km up", self.fix.alt / 1000.0)
        } else {
            format!("{:.0} m up", self.fix.alt)
        };
        format!(
            "{}, {up}, {} km away, {}, {:.0} degrees above the horizon",
            self.label,
            (self.look.ground_m / 1000.0).round(),
            geo::compass(self.look.bearing),
            self.look.elevation.max(0.0)
        )
    }
}

/// Why an aircraft is worth a look.
#[derive(Clone, Debug, PartialEq)]
pub struct Interest {
    pub hex: u32,
    pub label: String,
    pub score: f64,
    pub reasons: Vec<&'static str>,
    pub distance_m: f64,
}

/// Rare or remarkable ICAO types.
const UNUSUAL: &[(&str, &str)] = &[
    ("A388", "Airbus A380"),
    ("A124", "Antonov An-124"),
    ("A225", "Antonov An-225"),
    ("A3ST", "Airbus Beluga"),
    ("A337", "Airbus BelugaXL"),
    ("B74S", "Boeing 747SP"),
    ("B741", "Boeing 747-100"),
    ("B742", "Boeing 747-200"),
    ("B743", "Boeing 747-300"),
    ("BLCF", "Boeing Dreamlifter"),
    ("CONC", "Concorde"),
    ("B52", "B-52 bomber"),
    ("B1", "B-1 bomber"),
    ("B2", "B-2 bomber"),
    ("U2", "U-2"),
    ("C5M", "C-5 Galaxy"),
    ("C17", "C-17 Globemaster"),
    ("A400", "Airbus A400M"),
    ("K35R", "KC-135 tanker"),
    ("KC46", "KC-46 tanker"),
    ("E3TF", "E-3 AWACS"),
    ("E6", "E-6 Mercury"),
    ("V22", "V-22 Osprey"),
    ("DC3", "Douglas DC-3"),
    ("DC6", "Douglas DC-6"),
    ("B17", "B-17 Flying Fortress"),
    ("B29", "B-29 Superfortress"),
    ("SPIT", "Spitfire"),
    ("P51", "P-51 Mustang"),
    ("CONI", "Constellation"),
    ("JU52", "Junkers Ju 52"),
    ("BALL", "balloon"),
    ("GLID", "glider"),
    ("SHIP", "airship"),
    ("ZZZZ", "unlisted type"),
];

/// The name of a type the interest rules count as unusual.
pub fn unusual_type(code: &str) -> Option<&'static str> {
    UNUSUAL.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

const GOVERNMENT: &[&str] = &[
    "AIR FORCE",
    "NAVY",
    "ARMY",
    "MARINE",
    "GOVERNMENT",
    "POLICE",
    "SHERIFF",
    "COAST GUARD",
    "CUSTOMS",
    "BORDER",
    "STATE OF",
    "NASA",
    "FBI",
    "DEPARTMENT OF",
];

/// How interesting one aircraft is, and why (the score adds up its
/// reasons; 0 for an ordinary flight).
pub fn interest(a: &Aircraft, info: Option<&AircraftInfo>) -> (f64, Vec<&'static str>) {
    let mut s = 0.0;
    let mut why = Vec::new();
    let mut add = |n: f64, r: &'static str| {
        s += n;
        why.push(r);
    };
    match a.squawk.as_deref() {
        Some("7500") => add(100.0, "squawking 7500 (unlawful interference)"),
        Some("7600") => add(80.0, "squawking 7600 (radio failure)"),
        Some("7700") => add(90.0, "squawking 7700 (emergency)"),
        Some("7400") => add(60.0, "squawking 7400 (drone lost link)"),
        _ => {}
    }
    if a.emergency.is_some() && !matches!(a.squawk.as_deref(), Some("7500" | "7600" | "7700")) {
        add(85.0, "declaring an emergency");
    }
    if a.flags.military {
        add(40.0, "military");
    }
    let owner = info
        .and_then(|i| i.owner.as_deref())
        .unwrap_or("")
        .to_uppercase();
    if !a.flags.military && GOVERNMENT.iter().any(|g| owner.contains(g)) {
        add(35.0, "government");
    }
    if a.flags.interesting {
        add(25.0, "marked interesting");
    }
    match a.category.as_deref() {
        Some("A7") => add(20.0, "helicopter"),
        Some("B1") => add(25.0, "glider"),
        Some("B2") => add(30.0, "balloon or airship"),
        Some("B6") => add(30.0, "drone"),
        Some("B7") => add(60.0, "spacecraft"),
        Some("A6") => add(20.0, "high performance"),
        _ => {}
    }
    if a.type_code.as_deref().and_then(unusual_type).is_some() {
        add(30.0, "unusual type");
    }
    let alt = a.alt();
    if !a.on_ground && alt > 45_000.0 * FT {
        add(25.0, "very high");
    }
    // Low and level, not climbing out or coming in to land.
    let level = a.vertical_rate.is_some_and(|v| v.abs() < 2.5);
    if !a.on_ground
        && alt > 0.0
        && alt < 300.0 * FT
        && level
        && a.speed.unwrap_or(0.0) > 20.0
        && a.category.as_deref() != Some("A7")
    {
        add(10.0, "very low");
    }
    (s, why)
}

impl Traffic {
    /// Merges `reports` arriving at `arrival`: each stays `hold` seconds
    /// without news, trails keep `history` seconds.
    pub fn apply(&mut self, reports: &[Aircraft], arrival: f64, hold: f64, history: f64) {
        for r in reports {
            match self.tracks.get_mut(&r.hex) {
                Some(t) => Arc::make_mut(t).report(r, arrival, hold, history),
                None => {
                    self.tracks
                        .insert(r.hex, Arc::new(Track::new(r.clone(), arrival, hold)));
                }
            }
        }
        self.updated = arrival;
        self.index = self.tracks.values().map(|t| Spot::of(t, arrival)).collect();
    }

    /// Adds a fetched path (OpenSky's track of one aircraft) to its trail.
    pub fn add_trail(&mut self, hex: u32, path: &[TrailPoint]) {
        if let Some(t) = self.tracks.get_mut(&hex) {
            let t = Arc::make_mut(t);
            t.trail.extend_from_slice(path);
            t.trail.sort_by(|a, b| a.t.total_cmp(&b.t));
            t.trail.dedup_by(|b, a| (b.t - a.t).abs() < 1.0);
        }
    }

    /// Drops what has had no news for its hold.
    pub fn expire(&mut self, now: f64) {
        self.tracks.retain(|_, t| t.expires > now);
        self.index.retain(|s| s.expires > now);
    }

    pub fn get(&self, hex: u32) -> Option<&Arc<Track>> {
        self.tracks.get(&hex)
    }

    /// The aircraft whose callsign, registration, hex or type starts with
    /// `q` (any case), callsigns first.
    pub fn find(&self, q: &str) -> Vec<&Arc<Track>> {
        let q = q.trim().to_uppercase().replace(' ', "");
        if q.is_empty() {
            return Vec::new();
        }
        let rank = |t: &Track| {
            let a = &t.now;
            let m = |s: &Option<String>| {
                s.as_deref().is_some_and(|s| {
                    s.to_uppercase()
                        .replace('-', "")
                        .starts_with(&q.replace('-', ""))
                })
            };
            if m(&a.callsign) {
                Some(0)
            } else if m(&a.registration) {
                Some(1)
            } else if a.hex_str().to_uppercase().starts_with(&q) {
                Some(2)
            } else if m(&a.type_code) {
                Some(3)
            } else {
                None
            }
        };
        let mut v: Vec<(u8, &Arc<Track>)> = self
            .tracks
            .values()
            .filter_map(|t| rank(t).map(|r| (r, t)))
            .collect();
        v.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.now.label().cmp(&b.1.now.label()))
        });
        v.into_iter().map(|x| x.1).collect()
    }

    /// The airborne aircraft within `radius_m` of `home` (along the
    /// ground) at `t`, nearest first.
    pub fn overhead(&self, home: LatLon, radius_m: f64, t: f64) -> Vec<Overhead> {
        let mut v: Vec<Overhead> = self
            .near(home, radius_m, t)
            .filter(|tr| !tr.now.on_ground && tr.now.seen > t - MAX_COAST)
            .filter_map(|tr| {
                let fix = tr.at(t);
                let look = geo::look(home, 0.0, fix.pos, fix.alt);
                (look.ground_m <= radius_m && fix.alt > 0.0).then(|| Overhead {
                    hex: tr.now.hex,
                    label: tr.now.label(),
                    fix,
                    look,
                })
            })
            .collect();
        v.sort_by(|a, b| a.look.slant_m.total_cmp(&b.look.slant_m));
        v
    }

    /// The interesting aircraft within `radius_m` of `centre`, best first:
    /// each one's score falls off with distance (halved at 100 km).
    pub fn interesting(
        &self,
        centre: LatLon,
        radius_m: f64,
        t: f64,
        info: impl Fn(u32) -> Option<Arc<AircraftInfo>>,
    ) -> Vec<Interest> {
        let mut v: Vec<Interest> = self
            .near(centre, radius_m, t)
            .filter_map(|tr| {
                let d = geo::distance(centre, tr.at(t).pos);
                if d > radius_m {
                    return None;
                }
                let i = info(tr.now.hex);
                let (s, reasons) = interest(&tr.now, i.as_deref());
                (s > 0.0).then(|| Interest {
                    hex: tr.now.hex,
                    label: tr.now.label(),
                    score: s / (1.0 + d / 100_000.0),
                    reasons,
                    distance_m: d,
                })
            })
            .collect();
        v.sort_by(|a, b| b.score.total_cmp(&a.score));
        v
    }

    /// The aircraft that may be within `radius_m` of `centre` at `t`
    /// ([`Near`]: measure the ones that matter exactly), from the index:
    /// a few comparisons each on one array, the tracks read only for
    /// those that may be near.
    pub fn near(&self, centre: LatLon, radius_m: f64, t: f64) -> impl Iterator<Item = &Arc<Track>> {
        let n = Near::new(centre, radius_m, t);
        self.index.iter().filter_map(move |s| {
            if s.moved_by(t) <= REACH_SLACK_M {
                if !n.wide.may_hold(s.pos) {
                    return None;
                }
                self.tracks.get(&s.hex)
            } else {
                // It may have gone far from where it was: tested where it is.
                self.tracks.get(&s.hex).filter(|tr| n.may_hold(tr))
            }
        })
    }

    /// Every aircraft squawking or declaring an emergency.
    pub fn emergencies(&self) -> Vec<&Arc<Track>> {
        self.tracks
            .values()
            .filter(|t| {
                t.now.emergency.is_some()
                    || matches!(t.now.squawk.as_deref(), Some("7500" | "7600" | "7700"))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aircraft::{Flags, Origin};
    use crate::geo::SAN_DIEGO;

    fn plane(hex: u32, pos: LatLon, seen: f64) -> Aircraft {
        Aircraft {
            hex,
            callsign: Some("BAW117".into()),
            registration: Some("G-XLEA".into()),
            type_code: Some("A388".into()),
            type_name: None,
            pos,
            alt_baro: Some(11_000.0),
            alt_geom: None,
            on_ground: false,
            speed: Some(250.0),
            track: Some(90.0),
            vertical_rate: Some(0.0),
            squawk: Some("1234".into()),
            category: Some("A5".into()),
            emergency: None,
            flags: Flags::default(),
            seen,
            origin: Origin::AdsbLol,
        }
    }

    /// A plane that has flown far since its report is still found where it
    /// is now; one far away is passed over.
    #[test]
    fn near_finds_planes_where_they_are_now() {
        let mut t = Traffic::default();
        let a = plane(1, SAN_DIEGO, 1000.0);
        let b = plane(2, LatLon::new(51.5, 0.0), 1000.0);
        t.apply(&[a, b], 1000.0, 3600.0, 3600.0);
        // 10 minutes at 250 m/s: 150 km east of its report.
        let later = 1600.0;
        let there = t.get(1).map(|tr| tr.at(later).pos).unwrap_or(SAN_DIEGO);
        assert!(geo::distance(there, SAN_DIEGO) > 140_000.0);
        let found: Vec<u32> = t.near(there, 5_000.0, later).map(|tr| tr.now.hex).collect();
        assert_eq!(found, [1]);
        assert_eq!(t.near(SAN_DIEGO, 5_000.0, 1000.0).count(), 1);
        assert_eq!(t.near(LatLon::new(0.0, 0.0), 500_000.0, 1000.0).count(), 0);
    }

    /// Flown on at 250 m/s for 100 s, it is 25 km east, and holds once
    /// past the coasting limit.
    #[test]
    fn dead_reckoning_flies_on() {
        let a = plane(1, LatLon::new(0.0, 0.0), 1000.0);
        let f = reckon(&a, 1100.0);
        assert!((geo::distance(a.pos, f.pos) - 25_000.0).abs() < 1.0);
        assert!((geo::bearing(a.pos, f.pos) - 90.0).abs() < 0.01);
        let far = reckon(&a, 1000.0 + MAX_COAST);
        assert_eq!(reckon(&a, 1000.0 + MAX_COAST * 3.0).pos, far.pos);
        assert_eq!(reckon(&a, 900.0).pos, a.pos, "not flown backwards");
    }

    /// A new report that disagrees with where the aircraft was drawn is
    /// eased onto: no jump at the moment it arrives, on the report's own
    /// line once the easing is done.
    #[test]
    fn new_reports_ease_in() {
        let mut t = Traffic::default();
        t.apply(
            &[plane(1, LatLon::new(0.0, 0.0), 1000.0)],
            1000.0,
            600.0,
            3600.0,
        );
        let before = t.get(1).unwrap().at(1060.0);
        // The new report puts it 2 km further north than reckoned.
        let mut r = plane(
            1,
            geo::travel(reckon(&t.get(1).unwrap().now, 1060.0).pos, 0.0, 2000.0),
            1060.0,
        );
        r.registration = None;
        t.apply(&[r.clone()], 1060.0, 600.0, 3600.0);
        let tr = t.get(1).unwrap();
        assert!(
            geo::distance(tr.at(1060.0).pos, before.pos) < 1.0,
            "no jump"
        );
        assert!(
            geo::distance(tr.at(1060.0 + EASE).pos, reckon(&r, 1060.0 + EASE).pos) < 1.0,
            "on the new line"
        );
        assert_eq!(
            tr.now.registration.as_deref(),
            Some("G-XLEA"),
            "kept from before"
        );
        assert_eq!(tr.trail.len(), 2);
        assert!(tr.was(1030.0).is_some() && tr.was(990.0).is_none());
        t.expire(1060.0 + 601.0);
        assert!(t.tracks.is_empty());
    }

    /// A plane is stale a minute after its last position and dropped a
    /// few minutes after it, even while a feed keeps listing it with the
    /// old position; the slow world feed's planes outlast one of its polls.
    #[test]
    fn unheard_planes_go_stale_then_go() {
        assert!(hold(4.0) >= 120.0 && hold(4.0) <= 300.0, "a few minutes");
        let world = 1920.0;
        assert!(
            hold(world) > world,
            "the world view is not emptied between polls"
        );
        let mut t = Traffic::default();
        let a = plane(1, SAN_DIEGO, 1000.0);
        t.apply(std::slice::from_ref(&a), 1000.0, hold(4.0), 3600.0);
        let tr = t.get(1).unwrap();
        assert!(!tr.stale(1000.0 + STALE_AFTER - 1.0));
        assert!(tr.stale(1000.0 + STALE_AFTER + 1.0));
        // Listed again and again, never with a newer position.
        for k in 1..100 {
            let at = 1000.0 + f64::from(k) * 4.0;
            t.apply(std::slice::from_ref(&a), at, hold(4.0), 3600.0);
            t.expire(at);
        }
        assert!(t.tracks.is_empty(), "dropped by its last position's age");
    }

    /// Trails keep only their history.
    #[test]
    fn trails_are_bounded() {
        let mut t = Traffic::default();
        for k in 0..100 {
            let s = 1000.0 + f64::from(k) * 60.0;
            t.apply(
                &[plane(7, LatLon::new(0.0, f64::from(k) * 0.1), s)],
                s,
                600.0,
                1800.0,
            );
        }
        let tr = t.get(7).unwrap();
        assert!(tr.trail.len() <= 32 && tr.trail.first().unwrap().t >= tr.now.seen - 1800.0);
    }

    #[test]
    fn overhead_and_interest() {
        let mut t = Traffic::default();
        let near = plane(1, geo::travel(SAN_DIEGO, 45.0, 11_000.0), 1000.0);
        let mut far = plane(2, geo::travel(SAN_DIEGO, 180.0, 60_000.0), 1000.0);
        far.squawk = Some("7700".into());
        far.callsign = Some("SWA1".into());
        t.apply(&[near, far], 1000.0, 600.0, 3600.0);
        let o = t.overhead(SAN_DIEGO, 30_000.0, 1000.0);
        assert_eq!(o.len(), 1);
        assert_eq!(
            o[0].describe(),
            "BAW117, 11 km up, 11 km away, NE, 45 degrees above the horizon"
        );
        let i = t.interesting(SAN_DIEGO, 200_000.0, 1000.0, |_| None);
        assert_eq!(i[0].label, "SWA1", "the emergency first");
        assert!(i[0].reasons.contains(&"squawking 7700 (emergency)"));
        assert!(i[1].reasons.contains(&"unusual type"));
        assert_eq!(t.emergencies().len(), 1);
        assert_eq!(t.find("swa").len(), 1);
        assert_eq!(t.find("G-X").len(), 2);
        assert_eq!(t.find("a38").len(), 2);
    }
}
