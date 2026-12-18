//! The sky for a moment: globe-space wrappers over [`skyfeeds::astro`], plus
//! its subsolar/sublunar, phase, sidereal and calendar helpers.

use glam::DVec3;

pub use skyfeeds::astro::{
    clock, date, gmst, hhmm, moon_phase, phase_name, solar_hours, sublunar, subsolar,
};

/// The globe's direction of (lat, lon) (the engine's globe space).
pub fn dir(lat: f64, lon: f64) -> DVec3 {
    DVec3::from_array(engine::world::Geodetic::new(lat, lon, 0.0).to_globe())
}

/// The Sun's direction in the globe space at `unix`.
pub fn sun_dir(unix: f64) -> DVec3 {
    let (lat, lon) = subsolar(unix);
    dir(lat, lon)
}

/// The Moon's centre in the globe space (Earth radii) at `unix`.
pub fn moon_pos(unix: f64) -> DVec3 {
    let (lat, lon, d) = sublunar(unix);
    dir(lat, lon) * d
}

/// The Sun's height over the horizon at (lat, lon), degrees.
pub fn sun_height(unix: f64, lat: f64, lon: f64) -> f64 {
    sun_dir(unix).dot(dir(lat, lon)).clamp(-1.0, 1.0).asin().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globe_helpers_match_skyfeeds_astro() {
        let equinox_noon = skyfeeds::astro::days_from_civil(2024, 3, 20) as f64 * 86_400.0 + 12.0 * 3600.0;
        assert!(sun_height(equinox_noon, 51.5, 0.0) > 30.0);
        assert!(sun_height(equinox_noon - 12.0 * 3600.0, 51.5, 0.0) < -30.0);
        assert!((sun_dir(equinox_noon).length() - 1.0).abs() < 1e-12);
        let d = moon_pos(equinox_noon).length();
        assert!((55.0..65.0).contains(&d), "{d}");
    }
}
