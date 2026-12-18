//! The sphere: distances, bearings, moving along a great circle, and how a
//! thing up in the sky looks from a place on the ground.

/// The Earth's mean radius, metres.
pub const EARTH_M: f64 = 6_371_000.0;
pub const FT: f64 = 0.3048;
pub const KT: f64 = 1852.0 / 3600.0;
pub const NM: f64 = 1852.0;

/// A place: latitude and longitude, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    pub const fn new(lat: f64, lon: f64) -> LatLon {
        LatLon { lat, lon }
    }
}

/// San Diego, the default home.
pub const SAN_DIEGO: LatLon = LatLon::new(32.72, -117.16);

/// Longitude into -180..180.
pub fn wrap_lon(lon: f64) -> f64 {
    (lon + 540.0).rem_euclid(360.0) - 180.0
}

/// Great-circle distance, metres.
pub fn distance(a: LatLon, b: LatLon) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon - a.lon).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_M * h.sqrt().min(1.0).asin()
}

/// Initial bearing from `a` to `b`, degrees clockwise from north (0..360).
pub fn bearing(a: LatLon, b: LatLon) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    y.atan2(x).to_degrees().rem_euclid(360.0)
}

/// Where `d` metres along bearing `brg` (degrees) from `a` ends.
pub fn travel(a: LatLon, brg: f64, d: f64) -> LatLon {
    let (p1, l1) = (a.lat.to_radians(), a.lon.to_radians());
    let (t, r) = (brg.to_radians(), d / EARTH_M);
    let p2 = (p1.sin() * r.cos() + p1.cos() * r.sin() * t.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let l2 = l1 + (t.sin() * r.sin() * p1.cos()).atan2(r.cos() - p1.sin() * p2.sin());
    LatLon::new(p2.to_degrees(), wrap_lon(l2.to_degrees()))
}

/// The eight-point compass name of a bearing.
pub fn compass(brg: f64) -> &'static str {
    const P: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let i = ((brg.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8;
    P.get(i).copied().unwrap_or("N")
}

/// Unit vector of a place, Earth-fixed (x to 0 N 0 E, z to the pole).
fn unit(p: LatLon) -> [f64; 3] {
    let (la, lo) = (p.lat.to_radians(), p.lon.to_radians());
    [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()]
}

/// How a thing at `p`, `alt` metres up, looks from `home` (`home_alt`
/// metres up): ground distance, straight-line distance (metres), bearing
/// and elevation above the horizon (degrees; the Earth's curve counted,
/// refraction not).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub ground_m: f64,
    pub slant_m: f64,
    pub bearing: f64,
    pub elevation: f64,
}

pub fn look(home: LatLon, home_alt: f64, p: LatLon, alt: f64) -> Look {
    let (u, v) = (unit(home), unit(p));
    let (ro, rp) = (EARTH_M + home_alt, EARTH_M + alt);
    let d = [
        v[0] * rp - u[0] * ro,
        v[1] * rp - u[1] * ro,
        v[2] * rp - u[2] * ro,
    ];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let up = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
    let elevation = if len > 0.0 {
        (up / len).clamp(-1.0, 1.0).asin().to_degrees()
    } else {
        90.0
    };
    Look {
        ground_m: distance(home, p),
        slant_m: len,
        bearing: bearing(home, p),
        elevation,
    }
}

/// Is `p` inside the polygon `ring` (lat/lon vertices; even-odd, with
/// longitudes unwrapped continuously so rings over the antimeridian work)?
pub fn inside(p: LatLon, ring: &[LatLon]) -> bool {
    let (Some(first), Some(last)) = (ring.first(), ring.last()) else {
        return false;
    };
    if ring.len() < 3 || !p.lat.is_finite() || !p.lon.is_finite() {
        return false;
    }
    // Pass 1: unwrap longitudes continuously to find bounds and the final
    // vertex's unwrapped longitude without allocating.
    let (mut prev, mut x) = (first.lon, first.lon);
    let (mut lo_x, mut hi_x) = (x, x);
    let (mut lo_lat, mut hi_lat) = (first.lat, first.lat);
    for q in ring.iter().skip(1) {
        x += wrap_lon(q.lon - prev);
        prev = q.lon;
        lo_x = lo_x.min(x);
        hi_x = hi_x.max(x);
        lo_lat = lo_lat.min(q.lat);
        hi_lat = hi_lat.max(q.lat);
    }
    if !(lo_lat..=hi_lat).contains(&p.lat) {
        return false;
    }
    let mid = (lo_x + hi_x) * 0.5;
    let px = mid + wrap_lon(p.lon - mid);
    if !(lo_x..=hi_x).contains(&px) {
        return false;
    }
    // Pass 2: even-odd ray cast in the same unwrapped coordinates.
    let mut hit = false;
    let mut b = (x, last.lat);
    let (mut prev, mut ax) = (first.lon, first.lon);
    for (i, q) in ring.iter().enumerate() {
        if i > 0 {
            ax += wrap_lon(q.lon - prev);
            prev = q.lon;
        }
        let a = (ax, q.lat);
        if (a.1 > p.lat) != (b.1 > p.lat) {
            let cx = a.0 + (p.lat - a.1) * (b.0 - a.0) / (b.1 - a.1);
            if cx > px {
                hit = !hit;
            }
        }
        b = a;
    }
    hit
}

/// The places that may be within a distance of a centre, as a box of
/// latitudes and longitudes: a test of a few comparisons that is never
/// false for a place within it (true for some just outside, so a caller
/// that needs the exact distance still measures it, for far fewer places).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub centre: LatLon,
    pub radius_m: f64,
    /// Half the box's height and width, degrees (`None`: every longitude,
    /// near a pole or for a reach of a quarter of the world).
    dlat: f64,
    dlon: Option<f64>,
}

impl Reach {
    pub fn new(centre: LatLon, radius_m: f64) -> Reach {
        let r = (radius_m.max(0.0) / EARTH_M).min(std::f64::consts::PI);
        let dlat = r.to_degrees();
        // A cap of angular radius r about latitude c spans at most
        // asin(sin r / cos c) of longitude either way.
        let cos_c = centre.lat.to_radians().cos();
        let dlon = (centre.lat.abs() + dlat < 89.0 && r.sin() < cos_c)
            .then(|| (r.sin() / cos_c).asin().to_degrees());
        Reach {
            centre,
            radius_m,
            dlat: dlat + 1e-9,
            dlon: dlon.map(|d| d + 1e-9),
        }
    }

    /// The latitudes the box spans (degrees, clamped to the poles).
    pub fn lats(&self) -> (f64, f64) {
        (
            (self.centre.lat - self.dlat).max(-90.0),
            (self.centre.lat + self.dlat).min(90.0),
        )
    }

    /// The longitudes the box spans (degrees; the ends may pass ±180 and
    /// wrap), or `None` for all of them.
    pub fn lons(&self) -> Option<(f64, f64)> {
        self.dlon
            .map(|d| (self.centre.lon - d, self.centre.lon + d))
    }

    /// Whether `p` may be within the reach (never false when it is).
    pub fn may_hold(&self, p: LatLon) -> bool {
        (p.lat - self.centre.lat).abs() <= self.dlat
            && self
                .dlon
                .is_none_or(|d| wrap_lon(p.lon - self.centre.lon).abs() <= d)
    }

    /// The same reach, `m` metres wider.
    pub fn wider(&self, m: f64) -> Reach {
        Reach::new(self.centre, self.radius_m + m)
    }

    /// Whether `p` is within it (the exact distance).
    pub fn holds(&self, p: LatLon) -> bool {
        self.may_hold(p) && distance(self.centre, p) <= self.radius_m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_and_bearings() {
        let lax = LatLon::new(33.9425, -118.4081);
        let d = distance(SAN_DIEGO, lax);
        assert!((d / 1000.0 - 179.0).abs() < 3.0, "{d}");
        let b = bearing(SAN_DIEGO, lax);
        assert!((b - 319.0).abs() < 3.0, "{b}");
        assert_eq!(compass(b), "NW");
        let p = travel(SAN_DIEGO, b, d);
        assert!(distance(p, lax) < 10.0);
        assert_eq!(compass(359.0), "N");
        assert_eq!(compass(90.0), "E");
    }

    /// An aircraft 11 km up and 11 km away along the ground stands about 44
    /// degrees up; straight overhead is 90; far off it sinks below 0.
    #[test]
    fn elevation_angles() {
        let p = travel(SAN_DIEGO, 45.0, 11_000.0);
        let l = look(SAN_DIEGO, 0.0, p, 11_000.0);
        assert!((l.elevation - 44.9).abs() < 0.5, "{}", l.elevation);
        assert!((l.bearing - 45.0).abs() < 0.1);
        assert!(look(SAN_DIEGO, 0.0, SAN_DIEGO, 5000.0).elevation > 89.9);
        let far = travel(SAN_DIEGO, 0.0, 500_000.0);
        assert!(look(SAN_DIEGO, 0.0, far, 10_000.0).elevation < 0.0);
    }

    #[test]
    fn polygons_contain() {
        let sq = [
            LatLon::new(0.0, 0.0),
            LatLon::new(0.0, 10.0),
            LatLon::new(10.0, 10.0),
            LatLon::new(10.0, 0.0),
        ];
        assert!(inside(LatLon::new(5.0, 5.0), &sq));
        assert!(!inside(LatLon::new(5.0, 15.0), &sq));
        let date = [
            LatLon::new(0.0, 170.0),
            LatLon::new(0.0, -170.0),
            LatLon::new(10.0, -170.0),
            LatLon::new(10.0, 170.0),
        ];
        assert!(inside(LatLon::new(5.0, 179.0), &date));
        assert!(inside(LatLon::new(5.0, -179.0), &date));
        assert!(!inside(LatLon::new(5.0, 0.0), &date), "opposite side of earth");
        assert!(!inside(LatLon::new(f64::NAN, 0.0), &date));
    }

    /// No place within the distance is ever left out: around home, near
    /// the poles, across the date line, and for reaches of half the world.
    #[test]
    fn a_reach_never_leaves_out_a_place_within_it() {
        let centres = [
            SAN_DIEGO,
            LatLon::new(0.0, 179.9),
            LatLon::new(-0.5, -179.5),
            LatLon::new(84.0, 10.0),
            LatLon::new(-89.0, -60.0),
            LatLon::new(60.0, -150.0),
        ];
        let mut tried = 0;
        for c in centres {
            for radius in [1_000.0, 50_000.0, 300_000.0, 2_000_000.0, 9_000_000.0] {
                let r = Reach::new(c, radius);
                for i in 0..360 {
                    for k in [0.0, 0.3, 0.7, 0.999] {
                        let p = travel(c, f64::from(i), radius * k);
                        assert!(
                            r.may_hold(p),
                            "{p:?} at {} of {radius} from {c:?}",
                            radius * k
                        );
                        tried += 1;
                    }
                }
                // And it does leave out far places (it is a filter).
                if radius < 1_000_000.0 && c.lat.abs() < 70.0 {
                    assert!(!r.may_hold(travel(c, 45.0, radius * 3.0 + 100_000.0)));
                }
            }
        }
        assert!(tried > 40_000);
        let r = Reach::new(SAN_DIEGO, 100_000.0);
        assert!(r.holds(travel(SAN_DIEGO, 10.0, 99_000.0)));
        assert!(!r.holds(travel(SAN_DIEGO, 10.0, 101_000.0)));
        assert!(r.wider(5_000.0).holds(travel(SAN_DIEGO, 10.0, 104_000.0)));
    }
}
