//! Where the Sun is: the subsolar point at a moment, to the accuracy a
//! terminator needs (a fraction of a degree: NOAA's low-precision formulae).

use glam::DVec3;

/// The subsolar point (lat, lon degrees) at `unix` seconds (UTC).
pub fn subsolar(unix: f64) -> (f64, f64) {
    let days = unix / 86400.0 - 10957.5; // since J2000.0
    let g = (357.529 + 0.985_600_28 * days).to_radians();
    let q = 280.459 + 0.985_647_36 * days;
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * days).to_radians();
    let ra = (e.cos() * l.sin()).atan2(l.cos());
    let dec = (e.sin() * l.sin()).asin();
    // Greenwich mean sidereal time, radians.
    let gmst = (280.460_618_37 + 360.985_647_366_29 * days).to_radians();
    let lon = (ra - gmst).to_degrees();
    (dec.to_degrees(), (lon + 540.0).rem_euclid(360.0) - 180.0)
}

/// The direction to the Sun (geographic, the engine's globe axes) at
/// `unix` seconds.
pub fn direction(unix: f64) -> DVec3 {
    let (lat, lon) = subsolar(unix);
    DVec3::from_array(super::proj::geo_dir(lat, lon))
}

/// Seconds since 1970 now (UTC).
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At the June solstice the Sun is over the Tropic of Cancer, and at
    /// noon UTC near the Greenwich meridian.
    #[test]
    fn the_sun_at_the_solstice() {
        // 2024-06-20 20:51 UTC, the solstice.
        let (lat, _) = subsolar(1_718_916_660.0);
        assert!((lat - 23.44).abs() < 0.1, "{lat}");
        // 2024-03-20 12:00 UTC: near the equinox, noon at Greenwich (the
        // equation of time puts it a couple of degrees off).
        let (lat, lon) = subsolar(1_710_936_000.0);
        assert!(lat.abs() < 0.5 && lon.abs() < 3.0, "{lat} {lon}");
    }
}
