//! The ISS from its two-line elements: SGP4 (the `sgp4` crate) in the TEME
//! frame, turned into the Earth-fixed globe by the sidereal angle (polar
//! motion, a few metres, ignored).

use crate::live::sky;
use glam::DVec3;

/// J2000 (2000-01-01 12:00 UTC), Unix seconds.
const J2000: f64 = 946_728_000.0;
const EARTH_KM: f64 = 6371.0;

pub struct Orbit {
    constants: sgp4::Constants,
    /// The elements' epoch, Unix seconds.
    epoch: f64,
}

/// Where the ISS is: its place over the ground and its speed.
#[derive(Clone, Copy, Debug)]
pub struct Fix {
    /// Globe space (Earth radii).
    pub pos: DVec3,
    pub lat: f64,
    pub lon: f64,
    pub alt_km: f64,
    /// Speed, km/h (inertial).
    pub speed_kmh: f64,
}

impl Orbit {
    pub fn new(tle: &[String; 2]) -> Result<Orbit, String> {
        let el = sgp4::Elements::from_tle(None, tle[0].as_bytes(), tle[1].as_bytes()).map_err(|e| format!("tle: {e}"))?;
        let constants = sgp4::Constants::from_elements(&el).map_err(|e| format!("tle: {e}"))?;
        Ok(Orbit {
            constants,
            epoch: J2000 + el.epoch() * 365.25 * 86_400.0,
        })
    }

    /// The ISS at Unix seconds `unix`.
    pub fn at(&self, unix: f64) -> Option<Fix> {
        let p = self.constants.propagate(sgp4::MinutesSinceEpoch((unix - self.epoch) / 60.0)).ok()?;
        let [x, y, z] = p.position;
        let [vx, vy, vz] = p.velocity;
        let (s, c) = sky::gmst(unix).to_radians().sin_cos();
        // TEME to Earth-fixed: turn back by the sidereal angle.
        let (ex, ey) = (x * c + y * s, -x * s + y * c);
        let r = (ex * ex + ey * ey + z * z).sqrt().max(1.0);
        let lat = (z / r).clamp(-1.0, 1.0).asin().to_degrees();
        let lon = ey.atan2(ex).to_degrees();
        let alt_km = r - EARTH_KM;
        Some(Fix {
            pos: sky::dir(lat, lon) * (r / EARTH_KM),
            lat,
            lon,
            alt_km,
            speed_kmh: (vx * vx + vy * vy + vz * vz).sqrt() * 3600.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recorded TLE flies at the ISS's height and speed, inside its
    /// inclination, and round the Earth in about 93 minutes.
    #[test]
    fn the_station_flies() {
        let f = crate::live::feeds::snapshot(0.0).unwrap();
        let o = Orbit::new(&f.tle).unwrap();
        let a = o.at(f.time).unwrap();
        assert!((380.0..460.0).contains(&a.alt_km), "{}", a.alt_km);
        assert!((27_000.0..28_500.0).contains(&a.speed_kmh), "{}", a.speed_kmh);
        let mut max_lat: f64 = 0.0;
        for m in 0..100 {
            let b = o.at(f.time + f64::from(m) * 60.0).unwrap();
            max_lat = max_lat.max(b.lat.abs());
        }
        assert!((50.0..52.0).contains(&max_lat), "{max_lat}");
        // One orbit on, it is back at nearly the same latitude.
        let b = o.at(f.time + 92.9 * 60.0).unwrap();
        assert!((b.lat - a.lat).abs() < 3.0, "{} {}", a.lat, b.lat);
    }

    /// Where wheretheiss.at saw it four seconds after the snapshot's
    /// elements were fetched (-32.26, 73.87).
    #[test]
    fn the_station_is_where_it_was_seen() {
        let f = crate::live::feeds::snapshot(0.0).unwrap();
        let a = Orbit::new(&f.tle).unwrap().at(1_794_699_762.0).unwrap();
        assert!((a.lat + 32.257).abs() < 0.5 && (a.lon - 73.871).abs() < 0.5, "{} {}", a.lat, a.lon);
    }
}
