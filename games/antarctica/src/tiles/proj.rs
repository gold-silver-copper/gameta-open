//! EPSG:3031: the WGS 84 ellipsoid seen from the north pole onto a plane
//! through latitude 71 S (true scale there), longitude 0 pointing north on
//! the map (+y), 90 E pointing east (+x). Snyder, "Map Projections: A
//! Working Manual" (1987), equations 15-9, 21-33, 21-34 and 7-9.

use std::f64::consts::FRAC_PI_2;

const A: f64 = 6_378_137.0;
const F: f64 = 1.0 / 298.257_223_563;
const LAT_TRUE: f64 = -71.0;

fn e() -> f64 {
    (F * (2.0 - F)).sqrt()
}

fn t(phi: f64) -> f64 {
    let e = e();
    let s = phi.sin();
    (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0)
}

fn m(phi: f64) -> f64 {
    let e = e();
    phi.cos() / (1.0 - e * e * phi.sin().powi(2)).sqrt()
}

/// The scale: map metres per unit of `t`.
fn k() -> f64 {
    let pc = -LAT_TRUE.to_radians();
    A * m(pc) / t(pc)
}

/// Degrees south-negative latitude and east-positive longitude to map metres (x east, y north).
pub fn to_map(lat: f64, lon: f64) -> (f64, f64) {
    let rho = k() * t(-lat.to_radians());
    let l = lon.to_radians();
    (rho * l.sin(), rho * l.cos())
}

/// Map metres back to degrees latitude and longitude.
pub fn to_geo(x: f64, y: f64) -> (f64, f64) {
    let rho = x.hypot(y);
    let tt = rho / k();
    let e = e();
    let mut phi = FRAC_PI_2 - 2.0 * tt.atan();
    for _ in 0..8 {
        let s = phi.sin();
        phi = FRAC_PI_2 - 2.0 * (tt * ((1.0 - e * s) / (1.0 + e * s)).powf(e / 2.0)).atan();
    }
    (-phi.to_degrees(), x.atan2(y).to_degrees())
}

/// True north on the map at `x`, `y`: the unit vector straight away from the pole.
pub fn north(x: f64, y: f64) -> (f64, f64) {
    let r = x.hypot(y);
    if r < 1e-6 { (0.0, 1.0) } else { (x / r, y / r) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_true_at_71_south() {
        // Along the meridian at 71 S a map metre is a metre on the ellipsoid
        // (its meridian radius of curvature times the angle).
        let (lat, d) = (-71.0f64, 1e-4f64);
        let (x0, y0) = to_map(lat - d / 2.0, 30.0);
        let (x1, y1) = to_map(lat + d / 2.0, 30.0);
        let e2 = F * (2.0 - F);
        let radius = A * (1.0 - e2) / (1.0 - e2 * lat.to_radians().sin().powi(2)).powf(1.5);
        let ground = radius * d.to_radians();
        let map = (x1 - x0).hypot(y1 - y0);
        assert!((map / ground - 1.0).abs() < 1e-6, "{map} {ground}");
        assert_eq!(to_map(-90.0, 0.0), (0.0, 0.0));
        // Longitude 90 E is +x, 0 is +y.
        assert!(to_map(-80.0, 90.0).0 > 1e5 && to_map(-80.0, 0.0).1 > 1e5);
    }

    #[test]
    fn there_and_back() {
        for (lat, lon) in [
            (-77.6, 163.0),
            (-78.525, -85.617),
            (-62.0, 10.0),
            (-89.9, 120.0),
        ] {
            let (x, y) = to_map(lat, lon);
            let (la, lo) = to_geo(x, y);
            assert!(
                (la - lat).abs() < 1e-7 && (lo - lon).abs() < 1e-7,
                "{lat} {lon} -> {la} {lo}"
            );
        }
    }
}
