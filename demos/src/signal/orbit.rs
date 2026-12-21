//! Where the satellites and the Sun are: CelesTrak's mean elements carried
//! forward on a Kepler orbit with the Earth's oblateness (J2) turning the
//! orbit's node and perigee, turned into the globe's Earth-fixed axes by
//! the Earth's rotation (GMST). Good to tens of kilometres over a day or
//! two from the epoch, which is all the pictures need; SGP4's drag terms
//! are left out.

use crate::signal::data::Elements;
use glam::DVec3;

const MU: f64 = 398_600.441_8;
const RE: f64 = 6378.137;
const J2: f64 = 1.082_626_68e-3;
const R_GLOBE: f64 = 6371.0;

/// Greenwich mean sidereal time at Julian date `jd`, radians.
pub fn gmst(jd: f64) -> f64 {
    let d = jd - 2_451_545.0;
    (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0).to_radians()
}

/// An inertial (equatorial: x to the equinox, z north) vector at `jd` in
/// the globe's Earth-fixed axes (y north, z through longitude 0, x through
/// 90 E).
pub fn to_globe(v: DVec3, jd: f64) -> DVec3 {
    let (s, c) = gmst(jd).sin_cos();
    // Earth-fixed X (lon 0), Y (90 E), Z (north).
    let ex = c * v.x + s * v.y;
    let ey = -s * v.x + c * v.y;
    DVec3::new(ey, v.z, ex)
}

/// The direction to the Sun at `jd` in the globe's axes (the Astronomical
/// Almanac's low-precision formula, about 0.01 degrees).
pub fn sun(jd: f64) -> DVec3 {
    let n = jd - 2_451_545.0;
    let l = (280.460 + 0.985_647_4 * n).to_radians();
    let g = (357.528 + 0.985_600_3 * n).to_radians();
    let lambda = l + 1.915f64.to_radians() * g.sin() + 0.020f64.to_radians() * (2.0 * g).sin();
    let eps = (23.439 - 0.000_000_4 * n).to_radians();
    let v = DVec3::new(lambda.cos(), eps.cos() * lambda.sin(), eps.sin() * lambda.sin());
    to_globe(v, jd).normalize_or(DVec3::Z)
}

/// The satellite's place at `jd` in the globe's axes, in Earth radii.
pub fn position(e: &Elements, jd: f64) -> DVec3 {
    let n = (e.mean_motion * std::f64::consts::TAU / 86_400.0).max(1e-9);
    let a = (MU / (n * n)).cbrt();
    let ecc = e.ecc.clamp(0.0, 0.9);
    let inc = e.inc.to_radians();
    let p = a * (1.0 - ecc * ecc);
    let k = 1.5 * J2 * (RE / p).powi(2) * n;
    let dt = (jd - e.epoch) * 86_400.0;
    let raan = e.raan.to_radians() - k * inc.cos() * dt;
    let argp = e.argp.to_radians() + 0.5 * k * (5.0 * inc.cos().powi(2) - 1.0) * dt;
    let m = (e.mean_anomaly.to_radians() + n * dt).rem_euclid(std::f64::consts::TAU);
    // Kepler's equation.
    let mut ea = m;
    for _ in 0..6 {
        ea -= (ea - ecc * ea.sin() - m) / (1.0 - ecc * ea.cos());
    }
    let nu = 2.0 * ((1.0 + ecc).sqrt() * (ea * 0.5).sin()).atan2((1.0 - ecc).sqrt() * (ea * 0.5).cos());
    let r = a * (1.0 - ecc * ea.cos());
    let u = argp + nu;
    let (su, cu) = u.sin_cos();
    let (so, co) = raan.sin_cos();
    let (si, ci) = inc.sin_cos();
    let v = DVec3::new(co * cu - so * su * ci, so * cu + co * su * ci, su * si) * r;
    to_globe(v, jd) / R_GLOBE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_overhead_at_noon_on_the_equinox() {
        // 2026-03-20 14:46 UTC is the March equinox: the Sun over the
        // equator near 41.5 W.
        let jd = crate::signal::data::julian("2026-03-20T14:46:00").unwrap_or(0.0);
        let s = sun(jd);
        let lat = s.y.asin().to_degrees();
        let lon = s.x.atan2(s.z).to_degrees();
        assert!(lat.abs() < 0.2, "lat {lat}");
        assert!((lon + 41.5).abs() < 3.0, "lon {lon}");
    }

    #[test]
    fn a_starlink_orbit_is_550_km_up_and_inclined() {
        let e = Elements {
            epoch: 2_461_000.0,
            mean_motion: 15.06,
            ecc: 0.0001,
            inc: 53.0,
            raan: 10.0,
            argp: 0.0,
            mean_anomaly: 0.0,
        };
        let mut max_lat: f64 = 0.0;
        for i in 0..200 {
            let p = position(&e, 2_461_000.0 + f64::from(i) * 0.0005);
            let alt = (p.length() - 1.0) * R_GLOBE;
            assert!((500.0..600.0).contains(&alt), "{alt}");
            max_lat = max_lat.max((p.y / p.length()).asin().to_degrees());
        }
        assert!((max_lat - 53.0).abs() < 1.0, "{max_lat}");
    }
}

