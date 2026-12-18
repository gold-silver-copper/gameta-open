//! What an aircraft is doing, read from its trail (pure computation):
//! on the ground, taking off, climbing, cruising, descending, on approach,
//! landing; and the moments worth a word: a go-around, circling or holding,
//! heading away from its destination (a diversion). And which runways an
//! airport is using, from the last landings and take-offs, else the wind.

use crate::aircraft::TrailPoint;
use crate::geo::{self, FT, KT, LatLon};
use crate::reference::{Airport, Runway};
use crate::traffic::{Track, Traffic};

/// What it is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ground,
    Takeoff,
    Climb,
    Cruise,
    /// Level, but low (below 10,000 feet) and not near an airport.
    Level,
    Descent,
    Approach,
    Landing,
}

impl Phase {
    pub fn plain(self) -> &'static str {
        match self {
            Phase::Ground => "on the ground",
            Phase::Takeoff => "taking off",
            Phase::Climb => "climbing",
            Phase::Cruise => "cruising",
            Phase::Level => "flying level",
            Phase::Descent => "descending",
            Phase::Approach => "on approach",
            Phase::Landing => "landing",
        }
    }
}

/// What the trail says.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub phase: Phase,
    /// The airport it is near (within 30 km), and how high above it
    /// (metres).
    pub near: Option<(String, f64)>,
    /// It came down low near an airport and climbed away without landing,
    /// in the last ten minutes.
    pub go_around: bool,
    /// Full turns in the last fifteen minutes (circling or holding);
    /// signed: positive clockwise.
    pub turns: f64,
    /// Why it seems to be diverting, if it does.
    pub diverting: Option<String>,
}

impl Reading {
    /// "on approach to KSAN, after a go-around".
    pub fn plain(&self) -> String {
        let mut s = self.phase.plain().to_string();
        if let Some((a, _)) = &self.near {
            let to = match self.phase {
                Phase::Approach => " to",
                Phase::Landing => " at",
                Phase::Takeoff => " from",
                _ => " near",
            };
            if !matches!(self.phase, Phase::Cruise) {
                s = format!("{s}{to} {a}");
            }
        }
        if self.go_around {
            s += ", after a go-around";
        }
        if self.turns.abs() >= 0.9 {
            let n = self.turns.abs().round();
            let what = if n >= 2.0 {
                format!("{n:.0} circles")
            } else {
                "a circle".into()
            };
            s += &format!(", holding ({what} in 15 minutes)");
        }
        if let Some(d) = &self.diverting {
            s += &format!("; {d}");
        }
        s
    }
}

/// Height above `elev_m` of a trail point (ground points are 0).
fn height(p: &TrailPoint, elev_m: f64) -> f64 {
    if p.alt <= 0.0 {
        0.0
    } else {
        (p.alt - elev_m).max(0.0)
    }
}

/// The trail points since `t0`, with the aircraft's report last.
fn recent(track: &Track, t0: f64) -> Vec<TrailPoint> {
    let mut v: Vec<TrailPoint> = track.trail.iter().filter(|p| p.t >= t0).copied().collect();
    let now = TrailPoint {
        t: track.now.seen,
        pos: track.now.pos,
        alt: track.now.alt(),
    };
    if v.last().is_none_or(|l| l.t < now.t) {
        v.push(now);
    }
    v
}

/// The signed turning (degrees, clockwise positive) along `pts`, over
/// segments at least 300 m long.
pub fn turning(pts: &[TrailPoint]) -> f64 {
    let mut total = 0.0;
    let mut prev_bearing: Option<f64> = None;
    let mut from: Option<LatLon> = None;
    for p in pts {
        match from {
            None => from = Some(p.pos),
            Some(f) if geo::distance(f, p.pos) >= 300.0 => {
                let b = geo::bearing(f, p.pos);
                if let Some(a) = prev_bearing {
                    total += (b - a + 540.0).rem_euclid(360.0) - 180.0;
                }
                prev_bearing = Some(b);
                from = Some(p.pos);
            }
            _ => {}
        }
    }
    total
}

/// The airports `a` could be using, nearest six: big aircraft (ADS-B
/// categories A3 to A5, or faster than 150 knots) only large and medium
/// airports; helicopters any; the rest any with runways, heliports aside.
pub fn candidates<'a>(
    airports: &'a crate::reference::Airports,
    a: &crate::aircraft::Aircraft,
) -> Vec<&'a Airport> {
    use crate::reference::AirportKind as K;
    let cat = a.category.as_deref().unwrap_or("");
    let big = matches!(cat, "A3" | "A4" | "A5") || a.speed.unwrap_or(0.0) > 150.0 * KT;
    let rotor = cat == "A7";
    airports
        .nearest(a.pos, 6, |x| {
            if big {
                matches!(x.kind, K::Large | K::Medium) && !x.runways.is_empty()
            } else if rotor {
                true
            } else {
                !x.runways.is_empty() && x.kind != K::Heliport
            }
        })
        .into_iter()
        .map(|(x, _)| x)
        .collect()
}

/// The nearest of `airports` within 30 km.
fn nearest<'a>(airports: &'a [&'a Airport], p: LatLon) -> Option<(&'a Airport, f64)> {
    airports
        .iter()
        .map(|a| (*a, geo::distance(p, a.pos)))
        .filter(|(_, d)| *d < 30_000.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The airport as the app names it: its IATA code ("SAN"), else ICAO.
fn code(a: &Airport) -> String {
    a.iata
        .clone()
        .or_else(|| a.icao.clone())
        .unwrap_or_else(|| a.ident.clone())
}

/// Reads `track` at `t`. `airports` are those round it (with runways);
/// `destination` the airport its route says it flies to.
pub fn analyse(
    track: &Track,
    airports: &[&Airport],
    destination: Option<&Airport>,
    t: f64,
) -> Reading {
    let a = &track.now;
    let pts = recent(track, t - 15.0 * 60.0);
    let speed = a.speed.unwrap_or(0.0);
    // Vertical speed: reported, else from the last two minutes of trail.
    let vs = a.vertical_rate.unwrap_or_else(|| {
        let mut back = pts.iter().filter(|p| p.t >= a.seen - 120.0);
        match (back.next(), back.next_back()) {
            (Some(f), Some(l)) if l.t - f.t > 20.0 => (l.alt - f.alt) / (l.t - f.t),
            _ => 0.0,
        }
    });
    let near = nearest(airports, a.pos);
    let elev = near.map_or(0.0, |(ap, _)| ap.elevation_ft.unwrap_or(0.0) * FT);
    let h = if a.on_ground {
        0.0
    } else {
        (a.alt() - elev).max(0.0)
    };
    let dist = near.map_or(f64::INFINITY, |n| n.1);
    let was_low = pts
        .iter()
        .filter(|p| p.t >= a.seen - 180.0)
        .any(|p| height(p, elev) < 30.0);
    let phase = if a.on_ground || (h < 15.0 && speed < 25.0) {
        if speed > 30.0
            && vs <= 0.5
            && was_low
            && pts
                .iter()
                .any(|p| p.t >= a.seen - 120.0 && height(p, elev) > 30.0)
        {
            Phase::Landing
        } else {
            Phase::Ground
        }
    } else if dist < 6_000.0 && h < 450.0 && vs > 2.0 && was_low {
        Phase::Takeoff
    } else if dist < 8_000.0 && h < 120.0 && vs < 0.5 {
        Phase::Landing
    } else if dist < 30_000.0 && h < 1_300.0 && vs < 1.0 {
        Phase::Approach
    } else if vs > 2.5 {
        Phase::Climb
    } else if vs < -2.5 {
        Phase::Descent
    } else if a.alt() > 10_000.0 * FT {
        Phase::Cruise
    } else {
        Phase::Level
    };
    // A go-around: down from 500 feet higher to under 1,000 feet near an
    // airport without touching down, then 500 feet up again (a take-off
    // first seen in the air climbs, but never came down).
    let start10 = pts.partition_point(|p| p.t < t - 600.0);
    let last10 = pts.get(start10..).unwrap_or(&[]);
    let go_around = !last10.iter().any(|p| p.alt <= 0.0)
        && last10
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                nearest(airports, p.pos).is_some_and(|(ap, d)| {
                    d < 8_000.0 && height(p, ap.elevation_ft.unwrap_or(0.0) * FT) < 1_000.0 * FT
                })
            })
            .min_by(|x, y| x.1.alt.total_cmp(&y.1.alt))
            .is_some_and(|(i, low)| {
                let above = |p: &TrailPoint| p.alt > low.alt + 500.0 * FT;
                last10.iter().take(i).any(above) && last10.iter().skip(i).any(above)
            });
    let turns = turning(&pts) / 360.0;
    let diverting = destination.and_then(|d| {
        let to_dest = geo::distance(a.pos, d.pos);
        if let Some((ap, _)) = near
            && matches!(phase, Phase::Approach | Phase::Landing)
            && ap.ident != d.ident
            && to_dest > 100_000.0
        {
            return Some(format!("landing at {} instead of {}", code(ap), code(d)));
        }
        let back = track.trail.get(track.trail.partition_point(|p| p.t < t - 600.0))?;
        let then = geo::distance(back.pos, d.pos);
        (a.seen - back.t > 400.0
            && to_dest - then > 40_000.0
            && a.alt() > 10_000.0 * FT
            && speed > 100.0 * KT)
            .then(|| {
                format!(
                    "heading away from {} ({:.0} km further in ten minutes)",
                    code(d),
                    (to_dest - then) / 1000.0
                )
            })
    });
    Reading {
        phase,
        near: near.map(|(ap, _)| (code(ap), h)),
        go_around,
        turns,
        diverting,
    }
}

/// One runway end in use.
#[derive(Clone, Debug, PartialEq)]
pub struct RunwayUse {
    /// The end landed on or taken off towards ("27", "28L").
    pub runway: String,
    pub landings: usize,
    pub takeoffs: usize,
    /// Chosen from the wind alone (nothing seen using it yet).
    pub by_wind: bool,
}

/// Both ends of a runway with their true headings (from the data, else
/// from the ends' positions).
fn ends(r: &Runway) -> Vec<(String, f64)> {
    let pair = [(&r.low, &r.high), (&r.high, &r.low)];
    pair.iter()
        .filter_map(|(e, other)| {
            let hdg = e
                .heading
                .or_else(|| Some(geo::bearing(e.pos?, other.pos?)))?;
            (!e.ident.is_empty()).then(|| (e.ident.clone(), hdg))
        })
        .collect()
}

fn angle(a: f64, b: f64) -> f64 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

/// The runways `airport` is using: each landing or take-off in the last
/// 30 minutes matched to the runway end it flew along; with none seen,
/// the end facing the wind (`wind`: from degrees true, knots; 3 knots at
/// least). Busiest first.
pub fn active_runways(
    airport: &Airport,
    traffic: &Traffic,
    t: f64,
    wind: Option<(f64, f64)>,
) -> Vec<RunwayUse> {
    let elev = airport.elevation_ft.unwrap_or(0.0) * FT;
    let reach = geo::Reach::new(airport.pos, 6_000.0);
    let all: Vec<(String, f64)> = airport.runways.iter().flat_map(ends).collect();
    let mut out: Vec<RunwayUse> = Vec::new();
    let since = t - 1800.0;
    for track in traffic.tracks.values() {
        let start = track.trail.partition_point(|p| p.t < since);
        let tail = track.trail.get(start..).unwrap_or(&[]);
        let now_pt = TrailPoint {
            t: track.now.seen,
            pos: track.now.pos,
            alt: track.now.alt(),
        };
        let extra = tail.last().is_none_or(|l| l.t < now_pt.t).then_some(now_pt);
        // The trail's stretch low (under 1,500 feet) within 6 km and airborne.
        let mut first: Option<TrailPoint> = None;
        let mut last: Option<TrailPoint> = None;
        for p in tail.iter().copied().chain(extra) {
            if p.alt > 0.0
                && height(&p, elev) < 1_500.0 * FT
                && reach.may_hold(p.pos)
                && geo::distance(p.pos, airport.pos) < 6_000.0
            {
                if first.is_none() {
                    first = Some(p);
                }
                last = Some(p);
            }
        }
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        if geo::distance(first.pos, last.pos) < 1_500.0 {
            continue;
        }
        let course = geo::bearing(first.pos, last.pos);
        let landing = height(&last, elev) < height(&first, elev);
        let Some((rw, _)) = all
            .iter()
            .map(|(id, h)| (id, angle(*h, course)))
            .filter(|(_, d)| *d < 25.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        let i = match out.iter().position(|u| &u.runway == rw) {
            Some(i) => i,
            None => {
                out.push(RunwayUse {
                    runway: rw.clone(),
                    landings: 0,
                    takeoffs: 0,
                    by_wind: false,
                });
                out.len() - 1
            }
        };
        if let Some(u) = out.get_mut(i) {
            if landing {
                u.landings += 1;
            } else {
                u.takeoffs += 1;
            }
        }
    }
    if out.is_empty()
        && let Some((dir, kt)) = wind.filter(|w| w.1 >= 3.0)
        && let Some((rw, _)) = all
            .iter()
            .map(|(id, h)| (id, angle(*h, dir)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        let _ = kt;
        out.push(RunwayUse {
            runway: rw.clone(),
            landings: 0,
            takeoffs: 0,
            by_wind: true,
        });
    }
    out.sort_by_key(|u| std::cmp::Reverse(u.landings + u.takeoffs));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aircraft::{Aircraft, Flags, Origin};
    use crate::reference::{AirportKind, RunwayEnd};
    use std::sync::Arc;

    fn airport() -> Airport {
        // A sea-level field with one runway, 09/27, east to west.
        let c = LatLon::new(32.7336, -117.1897);
        let w = geo::travel(c, 270.0, 1400.0);
        let e = geo::travel(c, 90.0, 1400.0);
        Airport {
            ident: "KSAN".into(),
            icao: Some("KSAN".into()),
            iata: Some("SAN".into()),
            kind: AirportKind::Large,
            name: "San Diego".into(),
            city: None,
            country: "US".into(),
            pos: c,
            elevation_ft: Some(17.0),
            scheduled: true,
            runways: vec![Runway {
                length_ft: Some(9400.0),
                width_ft: Some(200.0),
                surface: "ASP".into(),
                lighted: true,
                low: RunwayEnd {
                    ident: "09".into(),
                    pos: Some(w),
                    heading: Some(90.0),
                    elevation_ft: Some(15.0),
                },
                high: RunwayEnd {
                    ident: "27".into(),
                    pos: Some(e),
                    heading: Some(270.0),
                    elevation_ft: Some(17.0),
                },
            }],
        }
    }

    fn plane(pos: LatLon, alt_ft: f64, track: f64, kt: f64, fpm: f64, seen: f64) -> Aircraft {
        Aircraft {
            hex: 0xabc123,
            callsign: Some("SWA1".into()),
            registration: None,
            type_code: Some("B738".into()),
            type_name: None,
            pos,
            alt_baro: (alt_ft > 0.0).then_some(alt_ft * FT),
            alt_geom: None,
            on_ground: alt_ft <= 0.0,
            speed: Some(kt * KT),
            track: Some(track),
            vertical_rate: Some(fpm * FT / 60.0),
            squawk: None,
            category: None,
            emergency: None,
            flags: Flags::default(),
            seen,
            origin: Origin::AdsbFi,
        }
    }

    /// A track from (seconds, metres east of the field, feet) points,
    /// flying west, its last report the last point.
    fn track(points: &[(f64, f64, f64)], kt: f64) -> Track {
        let c = airport().pos;
        let at = |east: f64| geo::travel(c, 90.0, east);
        let mut it = points.iter();
        let &(t0, e0, a0) = it.next().unwrap();
        let mut tr = Track::new(plane(at(e0), a0, 270.0, kt, 0.0, t0), t0, 3600.0);
        let mut last = (t0, e0, a0);
        let mut traffic = Traffic::default();
        traffic.tracks.insert(0xabc123, Arc::new(tr.clone()));
        for &(t, e, a) in it {
            let fpm = (a - last.2) / (t - last.0) * 60.0;
            let r = plane(at(e), a, 270.0, kt, fpm, t);
            traffic.apply(&[r], t, 3600.0, 3600.0);
            last = (t, e, a);
        }
        if let Some(t) = traffic.get(0xabc123) {
            tr = (**t).clone();
        }
        tr
    }

    #[test]
    fn approach_landing_and_the_runway() {
        let ap = airport();
        let aps = [&ap];
        // Coming in from the east down a 3-degree slope.
        let pts: Vec<(f64, f64, f64)> = (0..40)
            .map(|i| {
                let t = f64::from(i) * 5.0;
                let east = 14_000.0 - f64::from(i) * 350.0;
                (t, east, (east.max(0.0) * 0.0524 / FT).max(50.0))
            })
            .collect();
        let tr = track(&pts, 140.0);
        let r = analyse(&tr, &aps, Some(&ap), 195.0);
        assert!(matches!(r.phase, Phase::Approach | Phase::Landing), "{r:?}");
        assert!(!r.go_around && r.diverting.is_none());
        let mut traffic = Traffic::default();
        traffic.tracks.insert(1, Arc::new(tr));
        let used = active_runways(&ap, &traffic, 195.0, None);
        assert_eq!(
            used.first().map(|u| (u.runway.as_str(), u.landings)),
            Some(("27", 1))
        );
        // Nothing seen: the wind decides (from 250 degrees: runway 27).
        let none = active_runways(&ap, &Traffic::default(), 195.0, Some((250.0, 12.0)));
        assert_eq!(
            none.first().map(|u| (u.runway.as_str(), u.by_wind)),
            Some(("27", true))
        );
    }

    #[test]
    fn a_go_around_and_circles() {
        let ap = airport();
        let aps = [&ap];
        // Down to 200 feet over the field, then back up to 2,000.
        let mut pts = Vec::new();
        for i in 0..30 {
            let t = f64::from(i) * 5.0;
            let east = 9_000.0 - f64::from(i) * 350.0;
            let alt = if i < 20 {
                2000.0 - f64::from(i) * 90.0
            } else {
                200.0 + f64::from(i - 20) * 200.0
            };
            pts.push((t, east, alt));
        }
        let tr = track(&pts, 140.0);
        let r = analyse(&tr, &aps, Some(&ap), 145.0);
        assert!(r.go_around, "{r:?}");
        // A take-off first heard just off the runway is no go-around.
        let up: Vec<(f64, f64, f64)> = (0..20)
            .map(|i| {
                (
                    f64::from(i) * 5.0,
                    -f64::from(i) * 400.0,
                    150.0 + f64::from(i) * 150.0,
                )
            })
            .collect();
        let off = analyse(&track(&up, 160.0), &aps, None, 95.0);
        assert!(!off.go_around, "{off:?}");
        assert!(r.plain().contains("after a go-around"));
        // Two clockwise circles of 2 km radius.
        let c = geo::travel(ap.pos, 0.0, 40_000.0);
        let trail: Vec<TrailPoint> = (0..48)
            .map(|i| {
                let b = f64::from(i) * 15.0;
                TrailPoint {
                    t: f64::from(i) * 15.0,
                    pos: geo::travel(c, b, 2000.0),
                    alt: 3000.0,
                }
            })
            .collect();
        let turns = turning(&trail) / 360.0;
        assert!((turns - 2.0).abs() < 0.2, "{turns}");
    }
}
