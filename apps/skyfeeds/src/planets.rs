//! The planets as seen from home now: how high and in which direction,
//! how bright, when they next rise and set, and whether they can be seen
//! (above the horizon while the Sun is at least 6 degrees down).
//!
//! Positions from Standish's mean Keplerian elements (JPL, "Keplerian
//! Elements for Approximate Positions of the Major Planets", 1800-2050:
//! a few arc-minutes), light time counted, precessed to the date;
//! magnitudes from a simple phase law (Saturn's rings ignored: an
//! estimate, within a few tenths). The elements, the Kepler solver and
//! the magnitudes are copied from this workspace's
//! `ephemeris/src/astro.rs` (plain `[f64; 3]` here, no graphics), the
//! Earth taken at the Earth-Moon barycentre (under 0.01 degrees off).

use crate::astro;
use crate::geo::{self, LatLon};

/// A planet seen from the Earth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Planet {
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
}

pub const PLANETS: [Planet; 7] = [
    Planet::Mercury,
    Planet::Venus,
    Planet::Mars,
    Planet::Jupiter,
    Planet::Saturn,
    Planet::Uranus,
    Planet::Neptune,
];

/// (a AU, e, I, L, long. perihelion, long. node; degrees) at J2000 and
/// their rates per century (Standish, table 1).
type Elements = ([f64; 6], [f64; 6]);

const EMB: Elements = (
    [
        1.000_002_61,
        0.016_711_23,
        -0.000_015_31,
        100.464_571_66,
        102.937_681_93,
        0.0,
    ],
    [
        0.000_005_62,
        -0.000_043_92,
        -0.012_946_68,
        35_999.372_449_81,
        0.323_273_64,
        0.0,
    ],
);

impl Planet {
    pub fn name(self) -> &'static str {
        match self {
            Planet::Mercury => "MERCURY",
            Planet::Venus => "VENUS",
            Planet::Mars => "MARS",
            Planet::Jupiter => "JUPITER",
            Planet::Saturn => "SATURN",
            Planet::Uranus => "URANUS",
            Planet::Neptune => "NEPTUNE",
        }
    }

    fn elements(self) -> Elements {
        match self {
            Planet::Mercury => (
                [
                    0.387_099_27,
                    0.205_635_93,
                    7.004_979_02,
                    252.250_323_50,
                    77.457_796_28,
                    48.330_765_93,
                ],
                [
                    0.000_000_37,
                    0.000_019_06,
                    -0.005_947_49,
                    149_472.674_111_75,
                    0.160_476_89,
                    -0.125_340_81,
                ],
            ),
            Planet::Venus => (
                [
                    0.723_335_66,
                    0.006_776_72,
                    3.394_676_05,
                    181.979_099_50,
                    131.602_467_18,
                    76.679_842_55,
                ],
                [
                    0.000_003_90,
                    -0.000_041_07,
                    -0.000_788_90,
                    58_517.815_387_29,
                    0.002_683_29,
                    -0.277_694_18,
                ],
            ),
            Planet::Mars => (
                [
                    1.523_710_34,
                    0.093_394_10,
                    1.849_691_42,
                    -4.553_432_05,
                    -23.943_629_59,
                    49.559_538_91,
                ],
                [
                    0.000_018_47,
                    0.000_078_82,
                    -0.008_131_31,
                    19_140.302_684_99,
                    0.444_410_88,
                    -0.292_573_43,
                ],
            ),
            Planet::Jupiter => (
                [
                    5.202_887_00,
                    0.048_386_24,
                    1.304_396_95,
                    34.396_440_51,
                    14.728_479_83,
                    100.473_909_09,
                ],
                [
                    -0.000_116_07,
                    -0.000_132_53,
                    -0.001_837_14,
                    3_034.746_127_75,
                    0.212_526_68,
                    0.204_691_06,
                ],
            ),
            Planet::Saturn => (
                [
                    9.536_675_94,
                    0.053_861_79,
                    2.485_991_87,
                    49.954_244_23,
                    92.598_878_31,
                    113.662_424_48,
                ],
                [
                    -0.001_250_60,
                    -0.000_509_91,
                    0.001_936_09,
                    1_222.493_622_01,
                    -0.418_972_16,
                    -0.288_677_94,
                ],
            ),
            Planet::Uranus => (
                [
                    19.189_164_64,
                    0.047_257_44,
                    0.772_637_83,
                    313.238_104_51,
                    170.954_276_30,
                    74.016_925_03,
                ],
                [
                    -0.001_961_76,
                    -0.000_043_97,
                    -0.002_429_39,
                    428.482_027_85,
                    0.408_052_81,
                    0.042_405_89,
                ],
            ),
            Planet::Neptune => (
                [
                    30.069_922_76,
                    0.008_590_48,
                    1.770_043_47,
                    -55.120_029_69,
                    44.964_762_27,
                    131.784_225_74,
                ],
                [
                    0.000_262_91,
                    0.000_051_05,
                    0.000_353_72,
                    218.459_453_25,
                    -0.322_414_64,
                    -0.005_086_64,
                ],
            ),
        }
    }

    /// Absolute magnitude (at 1 AU from the Sun and the Earth, full).
    fn h(self) -> f64 {
        match self {
            Planet::Mercury => -0.6,
            Planet::Venus => -4.47,
            Planet::Mars => -1.52,
            Planet::Jupiter => -9.40,
            Planet::Saturn => -8.88,
            Planet::Uranus => -7.19,
            Planet::Neptune => -6.87,
        }
    }
}

const AU_KM: f64 = 149_597_870.7;
const C_KMS: f64 = 299_792.458;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// Julian centuries of TT since J2000 (TT = UT + 69 s).
fn centuries(unix: f64) -> f64 {
    (astro::julian(unix) + 69.0 / 86_400.0 - 2_451_545.0) / 36_525.0
}

/// Eccentric anomaly for mean anomaly `m` (radians; Newton's method).
fn kepler(m: f64, e: f64) -> f64 {
    let mut ea = m + e * m.sin();
    for _ in 0..12 {
        let d = (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
        ea -= d;
        if d.abs() < 1e-13 {
            break;
        }
    }
    ea
}

/// Heliocentric position, AU, ecliptic J2000.
fn helio((e0, rate): Elements, unix: f64) -> [f64; 3] {
    let t = centuries(unix);
    let el = |i: usize| e0.get(i).copied().unwrap_or(0.0) + rate.get(i).copied().unwrap_or(0.0) * t;
    let (a, e) = (el(0), el(1));
    let (inc, l, peri, node) = (
        el(2).to_radians(),
        el(3).to_radians(),
        el(4).to_radians(),
        el(5).to_radians(),
    );
    let w = peri - node;
    let pi = std::f64::consts::PI;
    let m = (l - peri + pi).rem_euclid(std::f64::consts::TAU) - pi;
    let ea = kepler(m, e);
    let xp = a * (ea.cos() - e);
    let yp = a * (1.0 - e * e).sqrt() * ea.sin();
    let (sw, cw) = w.sin_cos();
    let (sn, cn) = node.sin_cos();
    let (si, ci) = inc.sin_cos();
    [
        (cw * cn - sw * sn * ci) * xp + (-sw * cn - cw * sn * ci) * yp,
        (cw * sn + sw * cn * ci) * xp + (-sw * sn + cw * cn * ci) * yp,
        sw * si * xp + cw * si * yp,
    ]
}

/// A planet from the Earth's centre (AU, ecliptic J2000), light time
/// counted, and its distance from the Sun.
fn geocentric(p: Planet, unix: f64) -> ([f64; 3], f64) {
    let earth = helio(EMB, unix);
    let mut h = helio(p.elements(), unix);
    for _ in 0..2 {
        let lt = len(sub(h, earth)) * AU_KM / C_KMS;
        h = helio(p.elements(), unix - lt);
    }
    (sub(h, earth), len(h))
}

/// Right ascension and declination of date (degrees) of an ecliptic
/// J2000 direction: precessed along the ecliptic, then turned equatorial.
fn radec(v: [f64; 3], unix: f64) -> (f64, f64) {
    let years = (astro::julian(unix) - 2_451_545.0) / 365.25;
    let (lam, beta) = (
        v[1].atan2(v[0]) + (50.290_966 / 3600.0 * years).to_radians(),
        (v[2] / len(v).max(1e-12)).clamp(-1.0, 1.0).asin(),
    );
    let eps = 23.439_291_f64.to_radians();
    let (x, y, z) = (
        beta.cos() * lam.cos(),
        eps.cos() * beta.cos() * lam.sin() - eps.sin() * beta.sin(),
        eps.sin() * beta.cos() * lam.sin() + eps.cos() * beta.sin(),
    );
    (
        y.atan2(x).to_degrees().rem_euclid(360.0),
        z.clamp(-1.0, 1.0).asin().to_degrees(),
    )
}

/// Altitude and azimuth (degrees) at `home` of right ascension `ra` and
/// declination `dec` (degrees) at `unix`.
fn horizon(ra: f64, dec: f64, home: LatLon, unix: f64) -> (f64, f64) {
    let ha = (astro::gmst(unix) + home.lon - ra).to_radians();
    let (lat, dec) = (home.lat.to_radians(), dec.to_radians());
    let alt = (lat.sin() * dec.sin() + lat.cos() * dec.cos() * ha.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let az =
        (-dec.cos() * ha.sin()).atan2(dec.sin() * lat.cos() - dec.cos() * ha.cos() * lat.sin());
    (alt.to_degrees(), az.to_degrees().rem_euclid(360.0))
}

/// A planet's altitude at `home`.
fn altitude(p: Planet, home: LatLon, unix: f64) -> f64 {
    let (ra, dec) = radec(geocentric(p, unix).0, unix);
    horizon(ra, dec, home, unix).0
}

/// A planet as seen from home at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighting {
    pub planet: Planet,
    pub unix: f64,
    /// Degrees above the horizon (refraction not counted) and bearing.
    pub altitude: f64,
    pub azimuth: f64,
    pub compass: &'static str,
    /// Apparent magnitude (estimate; lower is brighter; the eye sees to
    /// about 6 in a dark sky, 3 or 4 in a city).
    pub magnitude: f64,
    /// Distance from the Earth, AU.
    pub distance_au: f64,
    /// Angle from the Sun, degrees.
    pub elongation: f64,
    /// Of date, degrees.
    pub ra: f64,
    pub dec: f64,
    /// The next rise and set within a day (Unix seconds; none for a
    /// planet up, or down, all day).
    pub rise: Option<f64>,
    pub set: Option<f64>,
    /// Above the horizon while the Sun is at least 6 degrees down, and
    /// bright enough for the eye.
    pub visible_now: bool,
}

impl Sighting {
    /// "JUPITER mag -2.6, 34 deg up in the ESE" / "MARS below the horizon".
    pub fn describe(&self) -> String {
        if self.altitude < 0.0 {
            return format!("{} below the horizon", self.planet.name());
        }
        format!(
            "{} mag {:.1}, {:.0} deg up in the {}",
            self.planet.name(),
            self.magnitude,
            self.altitude,
            self.compass
        )
    }
}

/// The apparent altitude (degrees) at which a planet rises and sets:
/// refraction lifts it about half a degree.
const HORIZON: f64 = -0.57;

/// The next moment within `hours` that `p` crosses `HORIZON` going up
/// (`up`) or down, to a few seconds.
fn next_crossing(p: Planet, home: LatLon, from: f64, hours: f64, up: bool) -> Option<f64> {
    let step = 600.0;
    let n = (hours * 3600.0 / step).ceil() as usize;
    let above = |t: f64| altitude(p, home, t) > HORIZON;
    let mut was = above(from);
    for i in 1..=n {
        let t = from + i as f64 * step;
        let now = above(t);
        if now != was && now == up {
            let (mut a, mut b) = (t - step, t);
            while b - a > 5.0 {
                let m = 0.5 * (a + b);
                if above(m) == was {
                    a = m;
                } else {
                    b = m;
                }
            }
            return Some(0.5 * (a + b));
        }
        was = now;
    }
    None
}

/// Where `p` is from `home` at `unix`.
pub fn sighting(p: Planet, home: LatLon, unix: f64) -> Sighting {
    let (g, r) = geocentric(p, unix);
    let d = len(g);
    let sun = sub([0.0; 3], helio(EMB, unix));
    let elongation = (dot(g, sun) / (d * len(sun)).max(1e-12))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    // Phase angle: Sun-planet-Earth.
    let helio_now = sub(g, sun);
    let phase = (dot(helio_now, g) / (len(helio_now) * d).max(1e-12))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    let magnitude = p.h() + 5.0 * (r * d).log10() + 0.015 * phase;
    let (ra, dec) = radec(g, unix);
    let (alt, az) = horizon(ra, dec, home, unix);
    let dark = astro::sun_height(unix, home) < -6.0;
    Sighting {
        planet: p,
        unix,
        altitude: alt,
        azimuth: az,
        compass: geo::compass(az),
        magnitude,
        distance_au: d,
        elongation,
        ra,
        dec,
        rise: next_crossing(p, home, unix, 24.0, true),
        set: next_crossing(p, home, unix, 24.0, false),
        visible_now: alt > 0.0 && dark && magnitude < 6.0,
    }
}

/// Every planet from `home` at `unix`, brightest first.
pub fn sky(home: LatLon, unix: f64) -> Vec<Sighting> {
    let mut v: Vec<Sighting> = PLANETS.iter().map(|p| sighting(*p, home, unix)).collect();
    v.sort_by(|a, b| a.magnitude.total_cmp(&b.magnitude));
    v
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::geo::SAN_DIEGO;

    fn at(y: i64, m: u32, d: u32, h: f64) -> f64 {
        astro::days_from_civil(y, m, d) as f64 * 86_400.0 + h * 3600.0
    }

    #[test]
    fn planets_keep_their_dates() {
        // Jupiter at opposition 10 Jan 2026, Mars 19 Feb 2027: opposite
        // the Sun. Venus at inferior conjunction 24 Oct 2026: beside it;
        // at greatest eastern elongation 15 Aug 2026: 46 degrees out.
        let e = |p, t| sighting(p, SAN_DIEGO, t).elongation;
        assert!(e(Planet::Jupiter, at(2026, 1, 10, 0.0)) > 175.0);
        assert!(e(Planet::Mars, at(2027, 2, 19, 0.0)) > 175.0);
        assert!(e(Planet::Venus, at(2026, 10, 24, 0.0)) < 8.0);
        let gee = e(Planet::Venus, at(2026, 8, 15, 0.0));
        assert!((44.0..48.0).contains(&gee), "{gee}");
        // Mercury and Venus never stray far from the Sun.
        for d in 0..365 {
            let t = at(2026, 1, 1, 0.0) + f64::from(d) * 86_400.0;
            assert!(e(Planet::Mercury, t) < 29.0 && e(Planet::Venus, t) < 48.0);
        }
    }

    #[test]
    fn magnitudes_are_about_right() {
        let t = at(2026, 8, 15, 3.0);
        let m = |p| sighting(p, SAN_DIEGO, t).magnitude;
        assert!(
            (-4.8..-3.8).contains(&m(Planet::Venus)),
            "{}",
            m(Planet::Venus)
        );
        assert!(
            (-2.9..-1.6).contains(&m(Planet::Jupiter)),
            "{}",
            m(Planet::Jupiter)
        );
        assert!(
            (5.5..6.2).contains(&m(Planet::Uranus)),
            "{}",
            m(Planet::Uranus)
        );
        assert!(m(Planet::Neptune) > 7.5);
        let s = sky(SAN_DIEGO, t);
        assert_eq!(s.len(), 7);
        assert!(s.windows(2).all(|w| w[0].magnitude <= w[1].magnitude));
    }

    #[test]
    fn rise_set_and_visibility_agree() {
        let t = at(2026, 11, 15, 6.0);
        for s in sky(SAN_DIEGO, t) {
            assert!((0.0..360.0).contains(&s.azimuth) && s.altitude.abs() <= 90.0);
            if let Some(r) = s.rise {
                assert!(r > t && r < t + 86_400.0);
                assert!(altitude(s.planet, SAN_DIEGO, r + 600.0) > HORIZON);
            }
            if let Some(x) = s.set {
                assert!(altitude(s.planet, SAN_DIEGO, x + 600.0) < HORIZON);
            }
            // Up now means it sets before it rises, and down the reverse.
            if let (Some(r), Some(x)) = (s.rise, s.set) {
                assert_eq!(s.altitude > HORIZON, x < r, "{s:?}");
            }
            if s.visible_now {
                assert!(s.altitude > 0.0 && astro::sun_height(t, SAN_DIEGO) < -6.0);
            }
        }
        // Noon in San Diego: nothing is visible.
        assert!(
            sky(SAN_DIEGO, at(2026, 11, 15, 20.0))
                .iter()
                .all(|s| !s.visible_now)
        );
    }
}
