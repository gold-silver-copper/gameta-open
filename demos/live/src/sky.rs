//! The sky for a moment: where the Sun and the Moon stand over the Earth
//! (the subsolar and sublunar points), the Moon's distance and phase, the
//! Earth's sidereal angle, and the calendar. Low-precision formulas of the
//! Astronomical Almanac (the Sun to about 0.01 degrees, the Moon to about
//! 0.3), which is far finer than a pixel of the globe.

use glam::DVec3;

/// Julian date of Unix seconds `unix`.
pub fn julian(unix: f64) -> f64 {
    unix / 86_400.0 + 2_440_587.5
}

/// Greenwich mean sidereal time, degrees (0..360).
pub fn gmst(unix: f64) -> f64 {
    let n = julian(unix) - 2_451_545.0;
    (280.460_618_37 + 360.985_647_366_29 * n).rem_euclid(360.0)
}

fn sin(d: f64) -> f64 {
    d.to_radians().sin()
}

fn cos(d: f64) -> f64 {
    d.to_radians().cos()
}

/// Right ascension and declination (degrees) of ecliptic longitude `lam`
/// and latitude `beta` at obliquity `eps`.
fn equatorial(lam: f64, beta: f64, eps: f64) -> (f64, f64) {
    let x = cos(beta) * cos(lam);
    let y = cos(eps) * cos(beta) * sin(lam) - sin(eps) * sin(beta);
    let z = sin(eps) * cos(beta) * sin(lam) + cos(eps) * sin(beta);
    (y.atan2(x).to_degrees(), z.clamp(-1.0, 1.0).asin().to_degrees())
}

fn obliquity(unix: f64) -> f64 {
    23.439 - 0.000_000_4 * (julian(unix) - 2_451_545.0)
}

/// The Sun's ecliptic longitude, degrees.
fn sun_longitude(unix: f64) -> f64 {
    let n = julian(unix) - 2_451_545.0;
    let l = 280.460 + 0.985_647_4 * n;
    let g = 357.528 + 0.985_600_3 * n;
    l + 1.915 * sin(g) + 0.020 * sin(2.0 * g)
}

/// Where a body at right ascension `ra` and declination `dec` stands
/// overhead: latitude and longitude, degrees.
fn overhead(ra: f64, dec: f64, unix: f64) -> (f64, f64) {
    let lon = (ra - gmst(unix) + 540.0).rem_euclid(360.0) - 180.0;
    (dec, lon)
}

/// The subsolar point (lat, lon), degrees.
pub fn subsolar(unix: f64) -> (f64, f64) {
    let (ra, dec) = equatorial(sun_longitude(unix), 0.0, obliquity(unix));
    overhead(ra, dec, unix)
}

/// The Moon: its ecliptic longitude and latitude (degrees) and distance
/// (Earth radii).
fn moon_ecliptic(unix: f64) -> (f64, f64, f64) {
    let t = (julian(unix) - 2_451_545.0) / 36_525.0;
    let lam = 218.32 + 481_267.881 * t + 6.29 * sin(135.0 + 477_198.87 * t) - 1.27 * sin(259.3 - 413_335.36 * t)
        + 0.66 * sin(235.7 + 890_534.22 * t)
        + 0.21 * sin(269.9 + 954_397.74 * t)
        - 0.19 * sin(357.5 + 35_999.05 * t)
        - 0.11 * sin(186.5 + 966_404.03 * t);
    let beta = 5.13 * sin(93.3 + 483_202.02 * t) + 0.28 * sin(228.2 + 960_400.89 * t) - 0.28 * sin(318.3 + 6_003.15 * t) - 0.17 * sin(217.6 - 407_332.21 * t);
    let par = 0.9508
        + 0.0518 * cos(135.0 + 477_198.87 * t)
        + 0.0095 * cos(259.3 - 413_335.36 * t)
        + 0.0078 * cos(235.7 + 890_534.22 * t)
        + 0.0028 * cos(269.9 + 954_397.74 * t);
    (lam, beta, 1.0 / sin(par))
}

/// The sublunar point (lat, lon, degrees) and the Moon's distance (Earth
/// radii).
pub fn sublunar(unix: f64) -> (f64, f64, f64) {
    let (lam, beta, dist) = moon_ecliptic(unix);
    let (ra, dec) = equatorial(lam, beta, obliquity(unix));
    let (lat, lon) = overhead(ra, dec, unix);
    (lat, lon, dist)
}

/// The Moon's phase: the fraction of its disc lit (0..1), and whether it
/// is waxing.
pub fn moon_phase(unix: f64) -> (f64, bool) {
    let (lam, beta, _) = moon_ecliptic(unix);
    let sun = sun_longitude(unix);
    let elong = (cos(beta) * cos(lam - sun)).clamp(-1.0, 1.0).acos();
    ((1.0 - elong.cos()) * 0.5, (lam - sun).rem_euclid(360.0) < 180.0)
}

/// The phase's name.
pub fn phase_name(lit: f64, waxing: bool) -> &'static str {
    match (lit, waxing) {
        (l, _) if l < 0.03 => "NEW MOON",
        (l, _) if l > 0.97 => "FULL MOON",
        (l, true) if l < 0.45 => "WAXING CRESCENT",
        (l, true) if l < 0.55 => "FIRST QUARTER",
        (_, true) => "WAXING GIBBOUS",
        (l, false) if l < 0.45 => "WANING CRESCENT",
        (l, false) if l < 0.55 => "LAST QUARTER",
        (_, false) => "WANING GIBBOUS",
    }
}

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

/// Mean solar time at longitude `lon`, hours (0..24).
pub fn solar_hours(unix: f64, lon: f64) -> f64 {
    (unix / 3600.0 + lon / 15.0).rem_euclid(24.0)
}

// ---------------------------------------------------------------- the calendar

/// (year, month, day) of a count of days since 1970-01-01 (Hinnant's
/// civil-from-days).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];

/// "14 NOV 2026".
pub fn date(unix: f64) -> String {
    let (y, m, d) = civil((unix / 86_400.0).floor() as i64);
    let name = MONTHS.get(m.saturating_sub(1) as usize).copied().unwrap_or("");
    format!("{d} {name} {y}")
}

/// "15:42:07" UTC.
pub fn clock(unix: f64) -> String {
    let s = unix.rem_euclid(86_400.0) as u32;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// "15:42" of `hours` (0..24).
pub fn hhmm(hours: f64) -> String {
    let m = (hours.rem_euclid(24.0) * 60.0) as u32;
    format!("{:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unix seconds of a UTC date and time.
    fn at(y: i64, mo: u32, d: u32, h: f64) -> f64 {
        // Days from civil by search on `civil` (tests only).
        let mut days = (y - 1970) * 365 + (y - 1969) / 4 - 2;
        while civil(days) < (y, mo, d) {
            days += 1;
        }
        while civil(days) > (y, mo, d) {
            days -= 1;
        }
        days as f64 * 86_400.0 + h * 3600.0
    }

    #[test]
    fn the_calendar_reads() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(date(1_794_699_758.0), "14 NOV 2026");
        assert_eq!(clock(3661.0), "01:01:01");
        assert_eq!(hhmm(23.999), "23:59");
    }

    #[test]
    fn the_sun_stands_where_it_should() {
        // The June solstice of 2024 (20 June 20:51 UTC): the Sun over the
        // Tropic of Cancer.
        let (lat, _) = subsolar(at(2024, 6, 20, 20.85));
        assert!((lat - 23.44).abs() < 0.05, "{lat}");
        // Noon at Greenwich, give or take the equation of time.
        let (_, lon) = subsolar(at(2024, 3, 20, 12.0));
        assert!(lon.abs() < 3.0, "{lon}");
        // Sunset in the evening at Greenwich, midday on the date line.
        assert!(sun_height(at(2024, 3, 20, 12.0), 51.5, 0.0) > 30.0);
        assert!(sun_height(at(2024, 3, 20, 0.0), 51.5, 0.0) < -30.0);
    }

    #[test]
    fn the_moon_keeps_its_phases() {
        // Full moon 25 Jan 2024 17:54 UTC, new moon 11 Jan 2024 11:57 UTC,
        // first quarter 18 Jan 2024 03:53 UTC.
        let (full, _) = moon_phase(at(2024, 1, 25, 17.9));
        let (new, _) = moon_phase(at(2024, 1, 11, 12.0));
        let (quarter, waxing) = moon_phase(at(2024, 1, 18, 3.9));
        assert!(full > 0.99 && new < 0.01, "{full} {new}");
        assert!((quarter - 0.5).abs() < 0.03 && waxing, "{quarter}");
        let (lat, _, d) = sublunar(at(2024, 1, 25, 17.9));
        assert!((55.0..65.0).contains(&d) && lat.abs() < 29.0);
    }
}
