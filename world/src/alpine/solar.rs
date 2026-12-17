//! Where the sun and the moon are for a place and a moment, and the clock
//! the game keeps (real time by default).
//!
//! The sun: NOAA's solar position algorithm (after Meeus, "Astronomical
//! Algorithms"), good to about a hundredth of a degree for centuries around
//! now. The moon: Meeus's low-precision series (its largest terms), good to
//! a few tenths of a degree, ample for where it stands in the sky.

/// Seconds since 1970-01-01 00:00 UTC.
pub type Unix = f64;

fn rad(d: f64) -> f64 {
    d.to_radians()
}

fn deg(r: f64) -> f64 {
    r.to_degrees()
}

/// Julian centuries since J2000.0.
fn centuries(t: Unix) -> f64 {
    (t / 86400.0 + 2_440_587.5 - 2_451_545.0) / 36525.0
}

/// A body's place in the sky: degrees above the horizon (refraction
/// included) and degrees clockwise from true north.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub elevation: f64,
    pub azimuth: f64,
}

/// Right ascension and declination (radians) to the local sky.
fn local(t: Unix, lat: f64, lon: f64, ra: f64, dec: f64) -> Place {
    let d = t / 86400.0 + 2_440_587.5 - 2_451_545.0;
    // Greenwich mean sidereal time, degrees.
    let gmst = (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0);
    let ha = rad(gmst + lon) - ra;
    let phi = rad(lat);
    let sin_alt = phi.sin() * dec.sin() + phi.cos() * dec.cos() * ha.cos();
    let alt = sin_alt.clamp(-1.0, 1.0).asin();
    let az = (-ha.sin()).atan2(dec.tan() * phi.cos() - phi.sin() * ha.cos());
    Place {
        elevation: deg(alt) + refraction(deg(alt)),
        azimuth: deg(az).rem_euclid(360.0),
    }
}

/// Bennett's atmospheric refraction, degrees, for a true altitude in degrees.
fn refraction(alt: f64) -> f64 {
    if alt < -2.0 {
        return 0.0;
    }
    let r = 1.0 / rad(alt + 7.31 / (alt + 4.4)).tan() / 60.0;
    r.max(0.0)
}

/// The sun's right ascension and declination, radians.
fn sun_equatorial(t: Unix) -> (f64, f64) {
    let jc = centuries(t);
    let l0 = (280.466_46 + jc * (36_000.769_83 + jc * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.529_11 + jc * (35_999.050_29 - 0.000_153_7 * jc);
    let c = rad(m).sin() * (1.914_602 - jc * (0.004_817 + 0.000_014 * jc))
        + rad(2.0 * m).sin() * (0.019_993 - 0.000_101 * jc)
        + rad(3.0 * m).sin() * 0.000_289;
    let omega = 125.04 - 1934.136 * jc;
    let lambda = l0 + c - 0.005_69 - 0.004_78 * rad(omega).sin();
    let eps0 =
        23.0 + (26.0 + (21.448 - jc * (46.815 + jc * (0.000_59 - jc * 0.001_813))) / 60.0) / 60.0;
    let eps = rad(eps0 + 0.002_56 * rad(omega).cos());
    let lam = rad(lambda);
    let ra = (eps.cos() * lam.sin()).atan2(lam.cos());
    let dec = (eps.sin() * lam.sin()).asin();
    (ra, dec)
}

/// The sun seen from `lat`, `lon` (degrees, south and west negative) at `t`.
pub fn sun(t: Unix, lat: f64, lon: f64) -> Place {
    let (ra, dec) = sun_equatorial(t);
    local(t, lat, lon, ra, dec)
}

/// The moon seen from `lat`, `lon` at `t`, and how much of its face is lit (0 new, 1 full).
pub fn moon(t: Unix, lat: f64, lon: f64) -> (Place, f64) {
    let d = t / 86400.0 + 2_440_587.5 - 2_451_545.0;
    // Mean elements, degrees (Meeus ch. 47, first terms).
    let lp = 218.316 + 13.176_396 * d;
    let mm = rad(134.963 + 13.064_993 * d);
    let ms = rad(357.529 + 0.985_600_28 * d);
    let dd = rad(297.850 + 12.190_749 * d);
    let f = rad(93.272 + 13.229_350 * d);
    let lon_e = lp
        + 6.289 * mm.sin()
        + 1.274 * (2.0 * dd - mm).sin()
        + 0.658 * (2.0 * dd).sin()
        + 0.214 * (2.0 * mm).sin()
        - 0.186 * ms.sin()
        - 0.114 * (2.0 * f).sin();
    let lat_e = 5.128 * f.sin()
        + 0.281 * (mm + f).sin()
        + 0.278 * (mm - f).sin()
        + 0.173 * (2.0 * dd - f).sin();
    let eps = rad(23.439 - 0.000_000_4 * d);
    let (l, b) = (rad(lon_e), rad(lat_e));
    let ra = (l.sin() * eps.cos() - b.tan() * eps.sin()).atan2(l.cos());
    let dec = (b.sin() * eps.cos() + b.cos() * eps.sin() * l.sin()).asin();
    // Parallax is under a degree; the lit share from the elongation.
    let (sra, sdec) = sun_equatorial(t);
    let cos_e = sdec.sin() * dec.sin() + sdec.cos() * dec.cos() * (sra - ra).cos();
    let lit = (1.0 - cos_e.clamp(-1.0, 1.0)) / 2.0;
    (local(t, lat, lon, ra, dec), lit)
}

/// The southern geomagnetic (dipole) pole, degrees (IGRF, 2025).
const MAGNETIC_POLE: (f64, f64) = (-80.0, 107.8);

/// The aurora australis seen from `lat`, `lon` at `t` with the sun `sun`
/// degrees up: how bright (0 to about 1), the height of the middle of its
/// band (degrees) and its azimuth (degrees from true north). The aurora is
/// an oval about 18 degrees around the geomagnetic pole; from under it the
/// band is overhead, from further away it stands lower towards it. How
/// active it is changes from night to night (the same for everyone).
pub fn aurora(t: Unix, lat: f64, lon: f64, sun: f64) -> (f64, f64, f64) {
    let (p1, l1) = (rad(lat), rad(lon));
    let (p2, l2) = (rad(MAGNETIC_POLE.0), rad(MAGNETIC_POLE.1));
    let colat = deg(
        (p1.sin() * p2.sin() + p1.cos() * p2.cos() * (l2 - l1).cos())
            .clamp(-1.0, 1.0)
            .acos(),
    );
    let toward = deg(((l2 - l1).sin() * p2.cos())
        .atan2(p1.cos() * p2.sin() - p1.sin() * p2.cos() * (l2 - l1).cos()))
    .rem_euclid(360.0);
    // Degrees from the observer to the oval: positive outside it (equatorward).
    let off = colat - 18.0;
    // About 110 km up: seen from `off` degrees (111 km each) away, its height in the sky.
    let ground = off.abs() * 111.0;
    let height = deg(110f64.atan2(ground.max(1.0))).clamp(4.0, 90.0);
    let azimuth = if off >= 0.0 {
        toward
    } else {
        (toward + 180.0).rem_euclid(360.0)
    };
    let night = (t / 86400.0).floor();
    let activity =
        0.25 + 0.75 * (0.5 + 0.5 * (night * 12.9898).sin() * (night * 0.618).cos()).powi(2);
    let dark = ((-sun - 8.0) / 6.0).clamp(0.0, 1.0);
    let near = (-(off / (6.0 + 6.0 * activity)).powi(2)).exp();
    (activity * dark * near, height, azimuth)
}

/// A sky place as a unit vector in the walker's frame: east, north, up.
pub fn vector(p: Place) -> [f64; 3] {
    let (e, a) = (rad(p.elevation), rad(p.azimuth));
    [e.cos() * a.sin(), e.cos() * a.cos(), e.sin()]
}

/// The calendar date and time of `t` (UTC): year, month, day, hour, minute.
pub fn calendar(t: Unix) -> (i64, u32, u32, u32, u32) {
    let days = (t / 86400.0).floor() as i64;
    let secs = (t - days as f64 * 86400.0) as u32;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, secs / 3600, secs / 60 % 60)
}

/// Seconds since 1970 of a UTC calendar date and time.
pub fn unix_of(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> Unix {
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * i64::from(m) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days as f64 * 86400.0 + f64::from(hour * 3600 + minute * 60)
}

/// `2026-12-21T14:30Z` (or without the `Z`, or `:SS`) to seconds since 1970.
pub fn parse(s: &str) -> Option<Unix> {
    let s = s.trim_end_matches('Z');
    let (date, time) = s.split_once('T').unwrap_or((s, "00:00"));
    let mut d = date.split('-').map(str::parse::<i64>);
    let (y, m, dd) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let mut tt = time.split(':').map(str::parse::<u32>);
    let (h, mi) = (tt.next()?.ok()?, tt.next().unwrap_or(Ok(0)).ok()?);
    let ok = (1..=12).contains(&m) && (1..=31).contains(&dd) && h < 24 && mi < 60;
    ok.then(|| unix_of(y, m as u32, dd as u32, h, mi))
}

/// The game's clock: the real time unless the player moved it, running at a
/// chosen rate from there.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// Seconds the shown time is ahead of the real one.
    pub offset: f64,
    /// Game seconds per real second (1: real time).
    pub rate: f64,
    /// The real time this clock last read.
    real: Unix,
    /// Accumulated faster-than-real time.
    extra: f64,
}

impl Clock {
    pub fn real(now: Unix) -> Clock {
        Clock {
            offset: 0.0,
            rate: 1.0,
            real: now,
            extra: 0.0,
        }
    }

    /// Fixed at `t` and running at real speed from now (a script's `--at`).
    pub fn at(t: Unix, now: Unix) -> Clock {
        Clock {
            offset: t - now,
            ..Clock::real(now)
        }
    }

    /// The real time has advanced to `now`.
    pub fn tick(&mut self, now: Unix) {
        let dt = (now - self.real).max(0.0);
        self.extra += dt * (self.rate - 1.0);
        self.real = now;
    }

    pub fn time(&self) -> Unix {
        self.real + self.offset + self.extra
    }

    pub fn shift(&mut self, secs: f64) {
        self.offset += secs;
    }

    /// Whether the clock shows the real time at real speed (not moved, and
    /// nothing gained while it ran fast).
    pub fn is_now(&self) -> bool {
        self.offset == 0.0 && self.extra == 0.0 && self.rate <= 1.0
    }

    /// Back to the real time, at real speed.
    pub fn now(&mut self) {
        self.offset = 0.0;
        self.extra = 0.0;
        self.rate = 1.0;
    }
}

/// The real time now.
pub fn wall() -> Unix {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Hours of local solar time (noon when the sun is highest), 0 to 24.
pub fn solar_hours(t: Unix, lon: f64) -> f64 {
    let jc = centuries(t);
    let l0 = rad((280.466_46 + jc * 36_000.769_83).rem_euclid(360.0));
    let m = rad(357.529_11 + jc * 35_999.050_29);
    let e = 0.016_708_634;
    let y = (rad(23.44) / 2.0).tan().powi(2);
    let eq_time =
        4.0 * deg(y * (2.0 * l0).sin() - 2.0 * e * m.sin()
            + 4.0 * e * y * m.sin() * (2.0 * l0).cos()
            - 0.5 * y * y * (4.0 * l0).sin()
            - 1.25 * e * e * (2.0 * m).sin());
    let utc_min = (t / 60.0).rem_euclid(1440.0);
    ((utc_min + eq_time + 4.0 * lon).rem_euclid(1440.0)) / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_the_pole_the_sun_stands_at_the_tilt_on_the_solstice() {
        // December solstice 2025: 21 Dec 15:03 UTC. At the pole the sun's
        // height is its declination, -23.44 (south), all day.
        let t = unix_of(2025, 12, 21, 15, 3);
        for h in [0.0, 6.0 * 3600.0, 12.0 * 3600.0] {
            let p = sun(t + h, -90.0, 0.0);
            assert!(
                (p.elevation - 23.44 - refraction(23.44)).abs() < 0.05,
                "{p:?}"
            );
        }
    }

    #[test]
    fn mcmurdo_has_polar_night_in_june_and_midnight_sun_in_december() {
        let (lat, lon) = (-77.85, 166.67);
        let highest = |y, m, d| {
            (0..96)
                .map(|q| sun(unix_of(y, m, d, 0, 0) + f64::from(q) * 900.0, lat, lon).elevation)
                .fold(f64::MIN, f64::max)
        };
        let lowest = |y, m, d| {
            (0..96)
                .map(|q| sun(unix_of(y, m, d, 0, 0) + f64::from(q) * 900.0, lat, lon).elevation)
                .fold(f64::MAX, f64::min)
        };
        assert!(highest(2026, 6, 21) < 0.0);
        assert!(lowest(2026, 12, 21) > 0.0);
        // Highest at local solar noon, from the north.
        let noon = (0..96)
            .map(|q| unix_of(2026, 12, 21, 0, 0) + f64::from(q) * 900.0)
            .max_by(|a, b| {
                sun(*a, lat, lon)
                    .elevation
                    .total_cmp(&sun(*b, lat, lon).elevation)
            })
            .unwrap_or(0.0);
        let p = sun(noon, lat, lon);
        assert!(p.azimuth < 5.0 || p.azimuth > 355.0, "{p:?}");
        assert!((solar_hours(noon, lon) - 12.0).abs() < 0.3);
        assert!((p.elevation - (90.0 - 77.85 + 23.44)).abs() < 0.5, "{p:?}");
    }

    #[test]
    fn the_aurora_is_seen_on_the_coast_at_night_and_not_by_day_or_at_the_pole_of_the_oval() {
        let t = unix_of(2026, 6, 21, 18, 0);
        // Mawson (67.6 S, 62.9 E) sits under the oval.
        let (coast, h, _) = aurora(t, -67.6, 62.9, -20.0);
        assert!(coast > 0.05 && h > 30.0, "{coast} {h}");
        let (day, _, _) = aurora(t, -67.6, 62.9, 10.0);
        assert_eq!(day, 0.0);
        // Under the geomagnetic pole itself the oval is far off and low.
        let (inside, hi, _) = aurora(t, -80.0, 107.8, -20.0);
        assert!(inside < coast && hi < 20.0, "{inside} {hi}");
    }

    #[test]
    fn the_calendar_reads_back() {
        for (y, m, d, h, mi) in [
            (1970, 1, 1, 0, 0),
            (2026, 11, 11, 1, 5),
            (2000, 2, 29, 23, 59),
        ] {
            assert_eq!(calendar(unix_of(y, m, d, h, mi)), (y, m, d, h, mi));
        }
        assert_eq!(
            parse("2026-12-21T14:30Z"),
            Some(unix_of(2026, 12, 21, 14, 30))
        );
        assert_eq!(parse("2026-13-01"), None);
    }

    #[test]
    fn the_moon_is_full_opposite_the_sun() {
        // Full moon of 2025-11-05 13:19 UTC; new moon 2025-11-20 06:47.
        let (_, full) = moon(unix_of(2025, 11, 5, 13, 19), -77.85, 166.67);
        let (_, new) = moon(unix_of(2025, 11, 20, 6, 47), -77.85, 166.67);
        assert!(full > 0.97 && new < 0.03, "{full} {new}");
    }

    #[test]
    fn a_clock_moved_and_sped_up_keeps_counting() {
        let mut c = Clock::real(1000.0);
        c.shift(3600.0);
        c.rate = 60.0;
        c.tick(1010.0);
        assert!((c.time() - (1010.0 + 3600.0 + 590.0)).abs() < 1e-6);
        c.now();
        assert!((c.time() - 1010.0).abs() < 1e-6);
    }

    #[test]
    fn a_clock_run_fast_and_slowed_again_is_not_now() {
        let mut c = Clock::real(1000.0);
        assert!(c.is_now());
        c.rate = 10_000.0;
        c.tick(1060.0);
        c.rate = 1.0;
        c.tick(1061.0);
        // A week ahead at real speed, with no offset: not now.
        assert!(!c.is_now());
        c.now();
        assert!(c.is_now());
    }
}
