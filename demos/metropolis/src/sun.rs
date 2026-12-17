//! Where the Sun is: the NOAA solar position algorithm (after Meeus), good
//! to a fraction of a degree, for any place and moment.

use glam::Vec3;

/// A moment as UTC calendar fields; `hour` may be fractional and may run
/// past 24 or below 0 (it rolls the day).
#[derive(Clone, Copy, Debug)]
pub struct Utc {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: f64,
}

/// Julian day of a UTC moment.
pub fn julian(t: Utc) -> f64 {
    let (mut y, mut m) = (f64::from(t.year), f64::from(t.month));
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + f64::from(t.day) + b - 1524.5
        + t.hour / 24.0
}

/// The Sun's declination and the equation of time (minutes) at Julian day `jd`.
fn declination_eot(jd: f64) -> (f64, f64) {
    let c = (jd - 2_451_545.0) / 36_525.0;
    let l0 = (280.466_46 + c * (36_000.769_83 + c * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.529_11 + c * (35_999.050_29 - 0.000_153_7 * c);
    let e = 0.016_708_634 - c * (0.000_042_037 + 0.000_000_126_7 * c);
    let mr = m.to_radians();
    let center = mr.sin() * (1.914_602 - c * (0.004_817 + 0.000_014 * c))
        + (2.0 * mr).sin() * (0.019_993 - 0.000_101 * c)
        + (3.0 * mr).sin() * 0.000_289;
    let true_long = l0 + center;
    let omega = 125.04 - 1934.136 * c;
    let lambda = true_long - 0.005_69 - 0.004_78 * omega.to_radians().sin();
    let eps0 =
        23.0 + (26.0 + (21.448 - c * (46.815 + c * (0.000_59 - c * 0.001_813))) / 60.0) / 60.0;
    let eps = eps0 + 0.002_56 * omega.to_radians().cos();
    let decl = (eps.to_radians().sin() * lambda.to_radians().sin()).asin();
    let y = (eps.to_radians() / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eot = 4.0
        * (y * (2.0 * l0r).sin() - 2.0 * e * mr.sin() + 4.0 * e * y * mr.sin() * (2.0 * l0r).cos()
            - 0.5 * y * y * (4.0 * l0r).sin()
            - 1.25 * e * e * (2.0 * mr).sin())
        .to_degrees();
    (decl, eot)
}

/// The Sun's azimuth (degrees clockwise from true north) and elevation
/// (degrees above the horizon, with refraction) seen from `lat`, `lon`.
pub fn position(lat: f64, lon: f64, t: Utc) -> (f64, f64) {
    let jd = julian(t);
    let (decl, eot) = declination_eot(jd);
    let minutes = (t.hour * 60.0 + eot + 4.0 * lon).rem_euclid(1440.0);
    let ha = (minutes / 4.0 - 180.0).to_radians();
    let la = lat.to_radians();
    let cos_z = (la.sin() * decl.sin() + la.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0);
    let zenith = cos_z.acos();
    let el = 90.0 - zenith.to_degrees();
    let az_num = ha.sin();
    let az_den = ha.cos() * la.sin() - decl.tan() * la.cos();
    let az = (az_num.atan2(az_den).to_degrees() + 180.0).rem_euclid(360.0);
    // Refraction (Bennett), which lifts the Sun at the horizon.
    let refr = if el > -2.0 {
        1.02 / ((el + 10.3 / (el + 5.11)).to_radians().tan()) / 60.0
    } else {
        0.0
    };
    (az, el + refr)
}

/// Unit vector towards the Sun in a city's frame: x east, y up, z south.
pub fn direction(az: f64, el: f64) -> Vec3 {
    let (a, e) = (az.to_radians() as f32, el.to_radians() as f32);
    Vec3::new(a.sin() * e.cos(), e.sin(), -a.cos() * e.cos())
}

/// The subsolar point (lat, lon in degrees) at a UTC moment: where the
/// Sun stands overhead, for the globe's day and night.
pub fn subsolar(t: Utc) -> (f64, f64) {
    let (decl, eot) = declination_eot(julian(t));
    let lon = -15.0 * (t.hour - 12.0 + eot / 60.0);
    (decl.to_degrees(), (lon + 540.0).rem_euclid(360.0) - 180.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(day: u32, hour: f64) -> Utc {
        Utc {
            year: 2026,
            month: 7,
            day,
            hour,
        }
    }

    /// Paris at solar noon in July: the Sun stands due south, about 64 degrees up.
    #[test]
    fn paris_noon() {
        let (az, el) = position(48.858, 2.294, utc(12, 11.9));
        assert!((az - 180.0).abs() < 4.0, "azimuth {az}");
        assert!((el - 64.0).abs() < 1.5, "elevation {el}");
    }

    /// Sunrise in Tokyo on 12 July is about 04:36 JST (19:36 UTC the day
    /// before), in the east-north-east.
    #[test]
    fn tokyo_sunrise() {
        let (az, el) = position(35.69, 139.70, utc(11, 19.6));
        assert!(el.abs() < 1.0, "elevation {el}");
        assert!((az - 62.0).abs() < 4.0, "azimuth {az}");
    }

    /// Manhattanhenge: around 12 July the setting Sun lines up with the
    /// cross streets, which run 29 degrees off east-west (azimuth ~299).
    #[test]
    fn manhattanhenge() {
        // Find sunset on 12 July (EDT = UTC-4): the minute elevation crosses 0.
        let mut sunset = None;
        for m in 0..240 {
            let hour = 23.0 + f64::from(m) / 60.0;
            let (az, el) = position(40.757, -73.986, utc(12, hour));
            if el < 0.0 {
                sunset = Some(az);
                break;
            }
        }
        let az = sunset.unwrap_or(0.0);
        assert!((az - 299.0).abs() < 2.0, "sunset azimuth {az}");
    }

    #[test]
    fn subsolar_in_july_is_north_of_the_equator() {
        let (lat, lon) = subsolar(utc(12, 12.0));
        assert!((lat - 22.0).abs() < 1.5, "lat {lat}");
        assert!(lon.abs() < 3.0, "lon {lon}");
    }
}
