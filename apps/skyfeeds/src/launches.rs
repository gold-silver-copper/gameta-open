//! Rocket launches from The Space Devs' Launch Library 2 (LL2): what is
//! going up next, from where, when, and whether it might be seen from
//! home.
//!
//! Terms: LL2's data is free to everyone; without a key it allows 15
//! requests an hour per address (`/api-throttle/` says how many are
//! left; more needs a Patreon key). Poll [`UPCOMING`] at most every 30
//! minutes (hourly is plenty: launch times rarely move faster), and
//! credit [`CREDIT`]. LL2 gives no trajectories; nor does anything free
//! (Flight Club's trajectory API needs a key from its author), so
//! [`Launch::ascent`] draws a rough path from the pad's latitude and the
//! orbit, clearly an estimate.

use crate::astro;
use crate::geo::{self, LatLon};

/// The next launches, with webcasts (the detailed mode; 25 is about
/// 800 kB).
pub const UPCOMING: &str =
    "https://ll.thespacedevs.com/2.3.0/launches/upcoming/?limit=25&mode=detailed";
/// How many requests are left this hour.
pub const THROTTLE: &str = "https://ll.thespacedevs.com/2.3.0/api-throttle/";
pub const CREDIT: &str = "The Space Devs Launch Library 2 (free tier)";

/// A launch pad.
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    /// "Space Launch Complex 4E".
    pub name: String,
    /// "Vandenberg SFB, CA, USA".
    pub location: String,
    pub at: LatLon,
}

/// One upcoming launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub id: String,
    /// "Falcon 9 Block 5 | USSF-317".
    pub name: String,
    /// The launch provider ("SpaceX").
    pub provider: String,
    /// "Falcon 9 Block 5".
    pub rocket: String,
    /// The mission's name, type and description (may be empty).
    pub mission: String,
    pub mission_type: String,
    pub description: String,
    /// The orbit's short name ("LEO", "SSO", "PO", "GTO") and full name;
    /// empty when not given.
    pub orbit: String,
    pub orbit_name: String,
    pub pad: Pad,
    /// No earlier than, and the window, Unix seconds.
    pub net: f64,
    pub window_start: f64,
    pub window_end: f64,
    /// The status in words ("Go for Launch", "To Be Confirmed") and its
    /// short form ("Go", "TBC", "TBD", "Hold").
    pub status: String,
    pub status_abbrev: String,
    /// Chance of good weather, percent, when given.
    pub probability: Option<f64>,
    /// The best webcast (lowest priority number; official first).
    pub webcast: Option<String>,
    pub webcast_live: bool,
}

fn s(v: Option<&serde_json::Value>) -> String {
    v.and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}

fn at(v: &serde_json::Value, path: &[&str]) -> Option<serde_json::Value> {
    path.iter()
        .try_fold(v, |v, k| v.get(*k).filter(|v| !v.is_null()))
        .cloned()
}

fn num(v: Option<serde_json::Value>) -> Option<f64> {
    let v = v?;
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// LL2's launch list ([`UPCOMING`], either mode), in time order; the
/// launches with no time or pad skipped.
pub fn parse_launches(bytes: &[u8]) -> Result<Vec<Launch>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("ll2: {e}"))?;
    if let Some(d) = v.get("detail").and_then(|d| d.as_str()) {
        return Err(format!("ll2: {d}"));
    }
    let rows = v
        .get("results")
        .and_then(|r| r.as_array())
        .ok_or("ll2: no results")?;
    let mut out: Vec<Launch> = rows
        .iter()
        .filter_map(|r| {
            let get = |p: &[&str]| s(at(r, p).as_ref());
            let t = |k: &str| at(r, &[k]).and_then(|v| v.as_str().and_then(astro::iso_unix));
            let net = t("net")?;
            let lat = num(at(r, &["pad", "latitude"]))?;
            let lon = num(at(r, &["pad", "longitude"]))?;
            let mut vids: Vec<&serde_json::Value> = r
                .get("vid_urls")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().collect())
                .unwrap_or_default();
            vids.sort_by_key(|v| {
                v.get("priority")
                    .and_then(|p| p.as_i64())
                    .unwrap_or(i64::MAX)
            });
            Some(Launch {
                id: get(&["id"]),
                name: get(&["name"]),
                provider: get(&["launch_service_provider", "name"]),
                rocket: Some(get(&["rocket", "configuration", "full_name"]))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| get(&["rocket", "configuration", "name"])),
                mission: get(&["mission", "name"]),
                mission_type: get(&["mission", "type"]),
                description: get(&["mission", "description"]),
                orbit: get(&["mission", "orbit", "abbrev"]),
                orbit_name: get(&["mission", "orbit", "name"]),
                pad: Pad {
                    name: get(&["pad", "name"]),
                    location: get(&["pad", "location", "name"]),
                    at: LatLon::new(lat, lon),
                },
                net,
                window_start: t("window_start").unwrap_or(net),
                window_end: t("window_end").unwrap_or(net),
                status: get(&["status", "name"]),
                status_abbrev: get(&["status", "abbrev"]),
                probability: num(at(r, &["probability"])),
                webcast: vids
                    .first()
                    .map(|v| s(v.get("url")))
                    .filter(|u| !u.is_empty()),
                webcast_live: at(r, &["webcast_live"])
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false),
            })
        })
        .collect();
    if out.is_empty() && !rows.is_empty() {
        return Err(format!("ll2: none of {} launches read", rows.len()));
    }
    out.sort_by(|a, b| a.net.total_cmp(&b.net));
    Ok(out)
}

/// The launches whose pad is within `km` of `home`.
pub fn near(list: &[Launch], home: LatLon, km: f64) -> Vec<&Launch> {
    list.iter().filter(|l| l.distance_km(home) <= km).collect()
}

/// How the sky will be at home at launch time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    /// The Sun 6 to 18 degrees below home's horizon: dark at home while
    /// the rocket, high up, is still in sunlight. The exhaust plume
    /// glows, spreads and can be seen from hundreds of km ("twilight
    /// jellyfish").
    Twilight,
    /// Dark: the engine is a moving star, the plume unlit.
    Night,
    /// Day (or bright twilight): a contrail and a bright point at best.
    Day,
}

/// Whether a launch may be seen from home: a hint, not a promise
/// (weather, the real path and the launch time all decide).
#[derive(Clone, Debug, PartialEq)]
pub struct Visibility {
    pub sky: Sky,
    /// The Sun's height at home at launch time, degrees.
    pub sun_deg: f64,
    pub distance_km: f64,
    /// Close enough to see it climb (within about 1000 km).
    pub in_range: bool,
    /// In words: "Twilight launch 370 km away: look ... for the glowing
    /// plume".
    pub hint: String,
}

/// Seeing distance for a rocket climbing to 150-200 km: its horizon is
/// about 1400 km away, but it is a speck long before; 1000 km.
const SEEN_KM: f64 = 1000.0;

/// A great-circle ascent path, estimated.
#[derive(Clone, Debug, PartialEq)]
pub struct Ascent {
    /// The heading flown from the pad, degrees.
    pub azimuth: f64,
    /// The inclination assumed, degrees.
    pub inclination: f64,
    /// Points along the way: where, and how high (km).
    pub points: Vec<(LatLon, f64)>,
    pub note: &'static str,
}

impl Launch {
    pub fn distance_km(&self, home: LatLon) -> f64 {
        geo::distance(home, self.pad.at) / 1000.0
    }

    /// Whether it may be seen from `home`, for a launch at the window's
    /// start.
    pub fn visibility(&self, home: LatLon) -> Visibility {
        let sun = astro::sun_height(self.window_start, home);
        let km = self.distance_km(home);
        let sky = match sun {
            s if s > -6.0 => Sky::Day,
            s if s >= -18.0 => Sky::Twilight,
            _ => Sky::Night,
        };
        let in_range = km <= SEEN_KM;
        let dir = geo::compass(geo::bearing(home, self.pad.at));
        let way = geo::compass(self.ascent(50.0, 100.0).azimuth);
        let hint = match (sky, in_range) {
            (_, false) => format!("{km:.0} km away: too far to see from home"),
            (Sky::Twilight, true) => format!(
                "Twilight launch {km:.0} km away: dark here while the rocket climbs into sunlight. Look {dir}, then {way}ward, for a glowing, spreading plume (a \"twilight jellyfish\")"
            ),
            (Sky::Night, true) => format!(
                "Night launch {km:.0} km away: look low in the {dir} for a bright moving star heading {way}"
            ),
            (Sky::Day, true) => format!(
                "Daytime launch {km:.0} km away: perhaps a contrail and a bright point low in the {dir}"
            ),
        };
        Visibility {
            sky,
            sun_deg: sun,
            distance_km: km,
            in_range,
            hint,
        }
    }

    /// An ESTIMATED ascent path: a great circle from the pad on the
    /// heading that reaches the orbit's usual inclination (sun-synchronous
    /// 97.5, polar 90, geostationary transfers due east, low orbits from
    /// the West Coast 70 to the south-south-east, elsewhere the pad's own
    /// latitude or 51.6), the Earth's turning ignored; the height rises
    /// to about 200 km. Every `step_km` to `to_km` downrange.
    pub fn ascent(&self, step_km: f64, to_km: f64) -> Ascent {
        let lat = self.pad.at.lat;
        let west_coast = self.pad.at.lon < -110.0 && self.pad.at.lon > -125.0 && lat > 30.0;
        let inc: f64 = match self.orbit.as_str() {
            "SSO" => 97.5,
            "PO" => 90.0,
            "GTO" | "GEO" | "GSO" | "MEO" => lat.abs(),
            _ if self.name.contains("ISS") || self.mission.contains("ISS") => 51.6,
            _ if west_coast => 70.0,
            _ => lat.abs().max(51.6),
        };
        let inc = inc.max(lat.abs());
        // sin(azimuth) = cos(inclination) / cos(latitude).
        let b = (inc.to_radians().cos() / lat.to_radians().cos().max(1e-6))
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees();
        // Polar orbits and the West Coast fly south over the sea; others
        // north-east.
        let south = inc >= 80.0 || west_coast;
        let azimuth = if south { 180.0 - b } else { b }.rem_euclid(360.0);
        let step = step_km.max(1.0);
        let n = (to_km.max(0.0) / step).floor() as usize;
        let points = (0..=n)
            .map(|i| {
                let d = i as f64 * step;
                let alt = 200.0 * (1.0 - (-d / 350.0).exp());
                (geo::travel(self.pad.at, azimuth, d * 1000.0), alt)
            })
            .collect();
        Ascent {
            azimuth,
            inclination: inc,
            points,
            note: "estimated path (no trajectory data): heading from the orbit, height rough",
        }
    }

    /// One line: "Falcon 9 Block 5 | USSF-317 — Vandenberg SFB, CA, USA,
    /// Go for Launch".
    pub fn describe(&self) -> String {
        format!("{} — {}, {}", self.name, self.pad.location, self.status)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::geo::SAN_DIEGO;

    fn sample() -> Vec<Launch> {
        parse_launches(
            &std::fs::read(format!(
                "{}/samples/ll2_upcoming.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn launches_read() {
        let l = sample();
        assert!(l.len() >= 3);
        assert!(l.windows(2).all(|w| w[0].net <= w[1].net));
        for x in &l {
            assert!(!x.name.is_empty() && !x.rocket.is_empty() && !x.provider.is_empty());
            assert!(!x.status.is_empty() && !x.pad.location.is_empty());
            assert!(x.window_start <= x.net + 1.0 && x.net <= x.window_end + 1.0);
            assert!(x.pad.at.lat.abs() <= 90.0);
        }
        // Webcasts where LL2 lists them, the official one first.
        let vulcan = l.iter().find(|x| x.rocket.starts_with("Vulcan")).unwrap();
        assert!(
            vulcan
                .webcast
                .as_deref()
                .is_some_and(|u| u.starts_with("https://"))
        );
        assert!(l.iter().any(|x| x.webcast.is_none()));
        assert!(parse_launches(br#"{"detail":"Request was throttled."}"#).is_err());
    }

    #[test]
    fn vandenberg_is_near_san_diego() {
        let l = sample();
        let near = near(&l, SAN_DIEGO, 500.0);
        assert!(!near.is_empty());
        for x in &near {
            assert!(x.pad.location.contains("Vandenberg"));
            let d = x.distance_km(SAN_DIEGO);
            assert!((330.0..420.0).contains(&d), "{d}");
            // West Coast launches fly south.
            let a = x.ascent(100.0, 1000.0);
            assert!((140.0..215.0).contains(&a.azimuth), "{}", a.azimuth);
            assert_eq!(a.points.len(), 11);
            assert!(
                a.points
                    .windows(2)
                    .all(|w| w[1].1 > w[0].1 && w[1].1 <= 200.0)
            );
        }
        // Polar from Vandenberg: 180 to 200 degrees.
        let mut polar = near[0].clone();
        polar.orbit = "SSO".into();
        let a = polar.ascent(100.0, 100.0).azimuth;
        assert!((180.0..200.0).contains(&a), "{a}");
        // Florida to the space station: north-east.
        let mut iss = polar.clone();
        iss.pad.at = LatLon::new(28.6, -80.6);
        iss.orbit = "LEO".into();
        iss.mission = "Crew to the ISS".into();
        let a = iss.ascent(100.0, 100.0).azimuth;
        assert!((35.0..55.0).contains(&a), "{a}");
    }

    #[test]
    fn twilight_means_dark_here_and_sunlit_up_there() {
        let mut x = sample()
            .into_iter()
            .find(|x| x.pad.location.contains("Vandenberg"))
            .unwrap();
        // Find, by scanning a day, one moment of each sky.
        let mut seen = Vec::new();
        for m in 0..(24 * 12) {
            x.window_start = 1_794_700_000.0 + f64::from(m) * 300.0;
            let v = x.visibility(SAN_DIEGO);
            match v.sky {
                Sky::Twilight => assert!((-18.0..=-6.0).contains(&v.sun_deg)),
                Sky::Night => assert!(v.sun_deg < -18.0),
                Sky::Day => assert!(v.sun_deg > -6.0),
            }
            assert!(v.in_range && !v.hint.is_empty());
            if !seen.contains(&v.sky) {
                seen.push(v.sky);
            }
        }
        assert_eq!(seen.len(), 3);
        // Cape Canaveral is too far.
        x.pad.at = LatLon::new(28.6, -80.6);
        assert!(!x.visibility(SAN_DIEGO).in_range);
    }
}
