//! Satellites from their two-line elements: SGP4 (the `sgp4` crate) in the
//! TEME frame, turned Earth-fixed by the sidereal angle (polar motion, a
//! few metres, ignored). Elements come from CelesTrak's groups, or from
//! SatNOGS when CelesTrak refuses. Grown from `live`'s, from the
//! ISS alone to whole groups.

use crate::astro;
use crate::geo::{self, LatLon, Look};

/// J2000 (2000-01-01 12:00 UTC), Unix seconds.
const J2000: f64 = 946_728_000.0;
const EARTH_KM: f64 = 6371.0;
pub const ISS: u32 = 25544;

/// One satellite, ready to fly.
pub struct Satellite {
    pub name: String,
    pub norad: u32,
    /// The CelesTrak group it came in ("stations", "visual", "starlink").
    pub group: &'static str,
    /// The elements' epoch, Unix seconds.
    pub epoch: f64,
    constants: sgp4::Constants,
}

impl std::fmt::Debug for Satellite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Satellite({} {} {})", self.norad, self.name, self.group)
    }
}

/// Where a satellite is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub at: LatLon,
    pub alt_km: f64,
    /// Speed, km/h (inertial).
    pub speed_kmh: f64,
}

impl Satellite {
    pub fn new(name: &str, l1: &str, l2: &str, group: &'static str) -> Result<Satellite, String> {
        let el = sgp4::Elements::from_tle(Some(name.to_string()), l1.as_bytes(), l2.as_bytes())
            .map_err(|e| format!("tle {name}: {e}"))?;
        let constants =
            sgp4::Constants::from_elements(&el).map_err(|e| format!("tle {name}: {e}"))?;
        Ok(Satellite {
            name: name.trim().to_string(),
            norad: el.norad_id as u32,
            group,
            epoch: J2000 + el.epoch() * 365.25 * 86_400.0,
            constants,
        })
    }

    /// Where it is at Unix seconds `unix` (none once SGP4 gives up, for a
    /// decayed orbit).
    pub fn at(&self, unix: f64) -> Option<Fix> {
        let p = self
            .constants
            .propagate(sgp4::MinutesSinceEpoch((unix - self.epoch) / 60.0))
            .ok()?;
        let [x, y, z] = p.position;
        let [vx, vy, vz] = p.velocity;
        let (s, c) = astro::gmst(unix).to_radians().sin_cos();
        let (ex, ey) = (x * c + y * s, -x * s + y * c);
        let r = (ex * ex + ey * ey + z * z).sqrt().max(1.0);
        Some(Fix {
            at: LatLon::new((z / r).asin().to_degrees(), ey.atan2(ex).to_degrees()),
            alt_km: r - EARTH_KM,
            speed_kmh: (vx * vx + vy * vy + vz * vz).sqrt() * 3600.0,
        })
    }

    /// How it looks from `home` at `unix`.
    pub fn look(&self, home: LatLon, unix: f64) -> Option<Look> {
        let f = self.at(unix)?;
        Some(geo::look(home, 0.0, f.at, f.alt_km * 1000.0))
    }
}

/// Every satellite of a TLE text (two- or three-line), the unreadable
/// ones skipped.
pub fn parse_tle(text: &[u8], group: &'static str) -> Result<Vec<Satellite>, String> {
    let text = std::str::from_utf8(text).map_err(|e| format!("tle: {e}"))?;
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(l) = lines.get(i) {
        if l.starts_with("1 ")
            && let Some(l2) = lines.get(i + 1).filter(|l| l.starts_with("2 "))
        {
            let name = i
                .checked_sub(1)
                .and_then(|j| lines.get(j))
                .filter(|n| !n.starts_with("1 ") && !n.starts_with("2 "));
            let name = name.map_or("", |n| n.trim_start_matches("0 "));
            if let Ok(s) = Satellite::new(name, l, l2, group) {
                out.push(s);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    if out.is_empty() {
        return Err(format!("tle: no satellites in {} lines", lines.len()));
    }
    Ok(out)
}

/// SatNOGS DB's TLE list (JSON: tle0, tle1, tle2).
pub fn parse_satnogs(bytes: &[u8]) -> Result<Vec<Satellite>, String> {
    let v: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("satnogs: {e}"))?;
    let list = v.as_array().ok_or("satnogs: not a list")?;
    let s = |x: &serde_json::Value, k: &str| {
        x.get(k)
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let out: Vec<Satellite> = list
        .iter()
        .filter_map(|x| {
            Satellite::new(
                s(x, "tle0").trim_start_matches("0 "),
                &s(x, "tle1"),
                &s(x, "tle2"),
                "satnogs",
            )
            .ok()
        })
        .collect();
    if out.is_empty() {
        return Err("satnogs: no satellites".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../samples/stations.tle");

    /// The recorded ISS flies at its height and speed, inside its
    /// inclination, round the Earth in about 93 minutes.
    #[test]
    fn the_station_flies() {
        let sats = parse_tle(SAMPLE, "stations").unwrap();
        let iss = sats.iter().find(|s| s.norad == ISS).unwrap();
        assert_eq!(iss.name, "ISS (ZARYA)");
        let t = iss.epoch + 3600.0;
        let a = iss.at(t).unwrap();
        assert!((380.0..460.0).contains(&a.alt_km), "{}", a.alt_km);
        assert!(
            (27_000.0..28_500.0).contains(&a.speed_kmh),
            "{}",
            a.speed_kmh
        );
        let max_lat = (0..100)
            .filter_map(|m| iss.at(t + f64::from(m) * 60.0))
            .map(|f| f.at.lat.abs())
            .fold(0.0, f64::max);
        assert!((50.0..52.0).contains(&max_lat), "{max_lat}");
        let b = iss.at(t + 92.9 * 60.0).unwrap();
        assert!((b.at.lat - a.at.lat).abs() < 3.0);
        assert!(sats.len() > 3);
    }

    #[test]
    fn satnogs_reads() {
        let j = br#"[{"tle0":"0 ISS (ZARYA)","tle1":"1 25544U 98067A   26318.30312735  .00009396  00000-0  17615-3 0  9994","tle2":"2 25544  51.6324 277.2306 0007380  24.2289 335.9045 15.49368089595028"},{"tle0":"bad","tle1":"x","tle2":"y"}]"#;
        let s = parse_satnogs(j).unwrap();
        assert_eq!(
            (s.len(), s[0].norad, s[0].name.as_str()),
            (1, ISS, "ISS (ZARYA)")
        );
    }
}
