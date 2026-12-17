//! The ephemeris: where the Sun, Moon and planets are at a moment, and
//! how the sky turns over an observer.
//!
//! Frames: everything is in the J2000 mean equator ("world": x towards
//! RA 0h, y towards RA 6h, z the north celestial pole, as the HYG
//! catalogue has it). Planets come from JPL's approximate Keplerian
//! elements (E. M. Standish, "Approximate Positions of the Planets",
//! table 1, 1800-2050), the Moon from the main terms of Meeus'
//! "Astronomical Algorithms" chapter 47 (ELP-2000/82).

use glam::{DMat3, DVec3};

pub const DEG: f64 = std::f64::consts::PI / 180.0;
pub const AU_KM: f64 = 149_597_870.7;
pub const EARTH_RADIUS_KM: f64 = 6378.137;
pub const MOON_RADIUS_KM: f64 = 1737.4;
pub const SUN_RADIUS_KM: f64 = 696_000.0;
/// The obliquity of the ecliptic at J2000.
pub const OBLIQUITY: f64 = 23.439_291 * DEG;
/// General precession in longitude, radians per Julian year.
pub const PRECESSION_RATE: f64 = 50.290_966 / 3600.0 * DEG;

/// Julian date of a UT calendar moment (Gregorian).
pub fn julian(year: i32, month: u32, day: u32, hour: f64) -> f64 {
    let (y, m) = if month <= 2 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let a = (f64::from(y) / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (f64::from(y) + 4716.0)).floor()
        + (30.6001 * f64::from(m + 1)).floor()
        + f64::from(day)
        + hour / 24.0
        + b
        - 1524.5
}

/// (year, month, day, hour) of a Julian date, for the on-screen clock.
pub fn calendar(jd: f64) -> (i64, u32, u32, f64) {
    let z = (jd + 0.5).floor();
    let f = jd + 0.5 - z;
    let a = if z < 2_299_161.0 {
        z
    } else {
        let alpha = ((z - 1_867_216.25) / 36524.25).floor();
        z + 1.0 + alpha - (alpha / 4.0).floor()
    };
    let b = a + 1524.0;
    let c = ((b - 122.1) / 365.25).floor();
    let d = (365.25 * c).floor();
    let e = ((b - d) / 30.6001).floor();
    let day = b - d - (30.6001 * e).floor();
    let month = if e < 14.0 { e - 1.0 } else { e - 13.0 };
    let year = if month > 2.0 { c - 4716.0 } else { c - 4715.0 };
    (year as i64, month as u32, day as u32, f * 24.0)
}

pub const J2000: f64 = 2_451_545.0;

/// Julian centuries of TT since J2000 (TT = UT + 69 s, near enough for 2026).
fn centuries(jd_ut: f64) -> f64 {
    (jd_ut + 69.0 / 86400.0 - J2000) / 36525.0
}

/// Ecliptic (J2000) to the world's equatorial frame.
pub fn ecl_to_eq(v: DVec3) -> DVec3 {
    let (s, c) = OBLIQUITY.sin_cos();
    DVec3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
}

/// Unit vector of right ascension and declination (radians).
pub fn radec(ra: f64, dec: f64) -> DVec3 {
    DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
}

/// (right ascension 0..2pi, declination) of a direction.
pub fn to_radec(v: DVec3) -> (f64, f64) {
    let v = v.normalize_or_zero();
    (
        v.y.atan2(v.x).rem_euclid(std::f64::consts::TAU),
        v.z.clamp(-1.0, 1.0).asin(),
    )
}

// ---------------------------------------------------------------- planets

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Planet {
    Mercury,
    Venus,
    Earth,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
}

pub const PLANETS: [Planet; 8] = [
    Planet::Mercury,
    Planet::Venus,
    Planet::Earth,
    Planet::Mars,
    Planet::Jupiter,
    Planet::Saturn,
    Planet::Uranus,
    Planet::Neptune,
];

/// (a AU, e, I deg, L deg, long. perihelion deg, long. node deg) at J2000
/// and their rates per century (Standish, table 1; Earth = the
/// Earth-Moon barycentre).
type Elements = ([f64; 6], [f64; 6]);

impl Planet {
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
            Planet::Earth => (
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

    pub fn name(self) -> &'static str {
        match self {
            Planet::Mercury => "MERCURY",
            Planet::Venus => "VENUS",
            Planet::Earth => "EARTH",
            Planet::Mars => "MARS",
            Planet::Jupiter => "JUPITER",
            Planet::Saturn => "SATURN",
            Planet::Uranus => "URANUS",
            Planet::Neptune => "NEPTUNE",
        }
    }

    /// Equatorial radius, km.
    pub fn radius_km(self) -> f64 {
        match self {
            Planet::Mercury => 2439.7,
            Planet::Venus => 6051.8,
            Planet::Earth => 6378.1,
            Planet::Mars => 3396.2,
            Planet::Jupiter => 71_492.0,
            Planet::Saturn => 60_268.0,
            Planet::Uranus => 25_559.0,
            Planet::Neptune => 24_764.0,
        }
    }

    /// Sidereal orbital period, years.
    pub fn period_years(self) -> f64 {
        let (_, r) = self.elements();
        36000.0 / r.get(3).copied().unwrap_or(36000.0)
    }

    /// Geometric albedo-ish brightness and colour, for drawing it as a
    /// point of light: (absolute magnitude H at 1 AU from Sun and Earth,
    /// rgb).
    pub fn look(self) -> (f64, [f32; 3]) {
        match self {
            Planet::Mercury => (-0.6, [1.0, 0.92, 0.85]),
            Planet::Venus => (-4.47, [1.0, 0.97, 0.88]),
            Planet::Earth => (-3.99, [0.6, 0.8, 1.0]),
            Planet::Mars => (-1.52, [1.0, 0.62, 0.42]),
            Planet::Jupiter => (-9.40, [1.0, 0.93, 0.82]),
            Planet::Saturn => (-8.88, [1.0, 0.9, 0.7]),
            Planet::Uranus => (-7.19, [0.75, 0.95, 1.0]),
            Planet::Neptune => (-6.87, [0.6, 0.75, 1.0]),
        }
    }

    /// Heliocentric position, AU, in the world (equatorial J2000) frame.
    pub fn helio(self, jd: f64) -> DVec3 {
        ecl_to_eq(self.helio_ecliptic(jd))
    }

    /// Heliocentric position, AU, ecliptic J2000.
    pub fn helio_ecliptic(self, jd: f64) -> DVec3 {
        let t = centuries(jd);
        let (e0, r) = self.elements();
        let el =
            |i: usize| e0.get(i).copied().unwrap_or(0.0) + r.get(i).copied().unwrap_or(0.0) * t;
        let (a, e, inc, l, peri, node) = (
            el(0),
            el(1),
            el(2) * DEG,
            el(3) * DEG,
            el(4) * DEG,
            el(5) * DEG,
        );
        let w = peri - node;
        let m = (l - peri + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        let ea = kepler(m, e);
        let xp = a * (ea.cos() - e);
        let yp = a * (1.0 - e * e).sqrt() * ea.sin();
        let (sw, cw) = w.sin_cos();
        let (sn, cn) = node.sin_cos();
        let (si, ci) = inc.sin_cos();
        DVec3::new(
            (cw * cn - sw * sn * ci) * xp + (-sw * cn - cw * sn * ci) * yp,
            (cw * sn + sw * cn * ci) * xp + (-sw * sn + cw * cn * ci) * yp,
            sw * si * xp + cw * si * yp,
        )
    }
}

/// Eccentric anomaly for mean anomaly `m` (Newton's method).
pub fn kepler(m: f64, e: f64) -> f64 {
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

/// The Earth's heliocentric position (AU, world frame): the barycentre
/// less the Moon's share.
pub fn earth(jd: f64) -> DVec3 {
    Planet::Earth.helio(jd) - moon_geocentric_km(jd) / AU_KM / 82.300_57
}

/// The Sun as seen from the Earth's centre, AU, world frame.
pub fn sun_geocentric(jd: f64) -> DVec3 {
    -earth(jd)
}

/// A planet as seen from the Earth's centre, AU, world frame, corrected
/// for the time its light takes to arrive.
pub fn planet_geocentric(p: Planet, jd: f64) -> DVec3 {
    let e = earth(jd);
    let mut v = p.helio(jd) - e;
    for _ in 0..2 {
        let lt = v.length() * AU_KM / 299_792.458 / 86400.0;
        v = p.helio(jd - lt) - e;
    }
    v
}

/// Apparent magnitude of a planet seen from the Earth (a simple phase law).
pub fn planet_magnitude(p: Planet, jd: f64) -> f64 {
    let r = p.helio(jd).length();
    let g = planet_geocentric(p, jd);
    let d = g.length();
    let sun = p.helio(jd);
    let phase = (sun.dot(g) / (r * d)).clamp(-1.0, 1.0).acos() / DEG;
    p.look().0 + 5.0 * (r * d).log10() + 0.015 * phase
}

// ---------------------------------------------------------------- moon

/// Periodic terms: (D, M, M', F multiples, sine coefficient of longitude
/// in 1e-6 degrees, cosine coefficient of distance in metres).
const MOON_LR: [(i8, i8, i8, i8, i32, i32); 46] = [
    (0, 0, 1, 0, 6_288_774, -20_905_355),
    (2, 0, -1, 0, 1_274_027, -3_699_111),
    (2, 0, 0, 0, 658_314, -2_955_968),
    (0, 0, 2, 0, 213_618, -569_925),
    (0, 1, 0, 0, -185_116, 48_888),
    (0, 0, 0, 2, -114_332, -3_149),
    (2, 0, -2, 0, 58_793, 246_158),
    (2, -1, -1, 0, 57_066, -152_138),
    (2, 0, 1, 0, 53_322, -170_733),
    (2, -1, 0, 0, 45_758, -204_586),
    (0, 1, -1, 0, -40_923, -129_620),
    (1, 0, 0, 0, -34_720, 108_743),
    (0, 1, 1, 0, -30_383, 104_755),
    (2, 0, 0, -2, 15_327, 10_321),
    (0, 0, 1, 2, -12_528, 0),
    (0, 0, 1, -2, 10_980, 79_661),
    (4, 0, -1, 0, 10_675, -34_782),
    (0, 0, 3, 0, 10_034, -23_210),
    (4, 0, -2, 0, 8_548, -21_636),
    (2, 1, -1, 0, -7_888, 24_208),
    (2, 1, 0, 0, -6_766, 30_824),
    (1, 0, -1, 0, -5_163, -8_379),
    (1, 1, 0, 0, 4_987, -16_675),
    (2, -1, 1, 0, 4_036, -12_831),
    (2, 0, 2, 0, 3_994, -10_445),
    (4, 0, 0, 0, 3_861, -11_650),
    (2, 0, -3, 0, 3_665, 14_403),
    (0, 1, -2, 0, -2_689, -7_003),
    (2, 0, -1, 2, -2_602, 0),
    (2, -1, -2, 0, 2_390, 10_056),
    (1, 0, 1, 0, -2_348, 6_322),
    (2, -2, 0, 0, 2_236, -9_884),
    (0, 1, 2, 0, -2_120, 5_751),
    (0, 2, 0, 0, -2_069, 0),
    (2, -2, -1, 0, 2_048, -4_950),
    (2, 0, 1, -2, -1_773, 4_130),
    (2, 0, 0, 2, -1_595, 0),
    (4, -1, -1, 0, 1_215, -3_958),
    (0, 0, 2, 2, -1_110, 0),
    (3, 0, -1, 0, -892, 3_258),
    (2, 1, 1, 0, -810, 2_616),
    (4, -1, -2, 0, 759, -1_897),
    (0, 2, -1, 0, -713, -2_117),
    (2, 2, -1, 0, -700, 2_354),
    (2, 1, -2, 0, 691, 0),
    (2, -1, 0, -2, 596, 0),
];

/// Latitude terms: (D, M, M', F, sine coefficient in 1e-6 degrees).
const MOON_B: [(i8, i8, i8, i8, i32); 30] = [
    (0, 0, 0, 1, 5_128_122),
    (0, 0, 1, 1, 280_602),
    (0, 0, 1, -1, 277_693),
    (2, 0, 0, -1, 173_237),
    (2, 0, -1, 1, 55_413),
    (2, 0, -1, -1, 46_271),
    (2, 0, 0, 1, 32_573),
    (0, 0, 2, 1, 17_198),
    (2, 0, 1, -1, 9_266),
    (0, 0, 2, -1, 8_822),
    (2, -1, 0, -1, 8_216),
    (2, 0, -2, -1, 4_324),
    (2, 0, 1, 1, 4_200),
    (2, 1, 0, -1, -3_359),
    (2, -1, -1, 1, 2_463),
    (2, -1, 0, 1, 2_211),
    (2, -1, -1, -1, 2_065),
    (0, 1, -1, -1, -1_870),
    (4, 0, -1, -1, 1_828),
    (0, 1, 0, 1, -1_794),
    (0, 0, 0, 3, -1_749),
    (0, 1, -1, 1, -1_565),
    (1, 0, 0, 1, -1_491),
    (0, 1, 1, 1, -1_475),
    (0, 1, 1, -1, -1_410),
    (0, 1, 0, -1, -1_344),
    (1, 0, 0, -1, -1_335),
    (0, 0, 3, 1, 1_107),
    (4, 0, 0, -1, 1_021),
    (4, 0, -1, 1, 833),
];

/// The Moon from the Earth's centre, km, world frame (J2000 equator).
pub fn moon_geocentric_km(jd: f64) -> DVec3 {
    let t = centuries(jd);
    let poly = |c: [f64; 5]| c[0] + t * (c[1] + t * (c[2] + t * (c[3] + t * c[4])));
    let lp = poly([
        218.316_447_7,
        481_267.881_234_21,
        -0.001_578_6,
        1.0 / 538_841.0,
        -1.0 / 65_194_000.0,
    ]) * DEG;
    let d = poly([
        297.850_192_1,
        445_267.111_403_4,
        -0.001_881_9,
        1.0 / 545_868.0,
        -1.0 / 113_065_000.0,
    ]) * DEG;
    let m = poly([
        357.529_109_2,
        35_999.050_290_9,
        -0.000_153_6,
        1.0 / 24_490_000.0,
        0.0,
    ]) * DEG;
    let mp = poly([
        134.963_396_4,
        477_198.867_505_5,
        0.008_741_4,
        1.0 / 69_699.0,
        -1.0 / 14_712_000.0,
    ]) * DEG;
    let f = poly([
        93.272_095_0,
        483_202.017_523_3,
        -0.003_653_9,
        -1.0 / 3_526_000.0,
        1.0 / 863_310_000.0,
    ]) * DEG;
    let a1 = (119.75 + 131.849 * t) * DEG;
    let a2 = (53.09 + 479_264.290 * t) * DEG;
    let a3 = (313.45 + 481_266.484 * t) * DEG;
    let ecc = 1.0 - 0.002_516 * t - 0.000_007_4 * t * t;
    let efac = |mm: i8| match mm.unsigned_abs() {
        1 => ecc,
        2 => ecc * ecc,
        _ => 1.0,
    };
    let (mut sl, mut sr, mut sb) = (0.0, 0.0, 0.0);
    for &(cd, cm, cmp, cf, l, r) in &MOON_LR {
        let arg = f64::from(cd) * d + f64::from(cm) * m + f64::from(cmp) * mp + f64::from(cf) * f;
        let e = efac(cm);
        sl += f64::from(l) * e * arg.sin();
        sr += f64::from(r) * e * arg.cos();
    }
    for &(cd, cm, cmp, cf, b) in &MOON_B {
        let arg = f64::from(cd) * d + f64::from(cm) * m + f64::from(cmp) * mp + f64::from(cf) * f;
        sb += f64::from(b) * efac(cm) * arg.sin();
    }
    sl += 3958.0 * a1.sin() + 1962.0 * (lp - f).sin() + 318.0 * a2.sin();
    sb += -2235.0 * lp.sin()
        + 382.0 * a3.sin()
        + 175.0 * (a1 - f).sin()
        + 175.0 * (a1 + f).sin()
        + 127.0 * (lp - mp).sin()
        - 115.0 * (lp + mp).sin();
    // Longitude of the mean equinox of date, brought back to J2000.
    let years = t * 100.0;
    let lon = lp + sl * 1e-6 * DEG - years * PRECESSION_RATE;
    let lat = sb * 1e-6 * DEG;
    let dist = 385_000.56 + sr / 1000.0;
    ecl_to_eq(DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()) * dist)
}

// ---------------------------------------------------------------- the turning sky

/// Greenwich mean sidereal time, radians.
pub fn gmst(jd_ut: f64) -> f64 {
    let d = jd_ut - J2000;
    let t = d / 36525.0;
    ((280.460_618_37 + 360.985_647_366_29 * d + 0.000_387_933 * t * t) * DEG)
        .rem_euclid(std::f64::consts::TAU)
}

/// Rotation from the J2000 world frame to the mean equator of a date
/// `years` from J2000: the pole circles the ecliptic pole (a rotation
/// about the ecliptic axis by the accumulated precession). Exact enough
/// for the demo's millennia; obliquity is held at its J2000 value.
pub fn precession(years: f64) -> DMat3 {
    let p = years * PRECESSION_RATE;
    let to_ecl = DMat3::from_rotation_x(-OBLIQUITY);
    let to_eq = DMat3::from_rotation_x(OBLIQUITY);
    // The equinox moves backwards along the ecliptic: coordinates of
    // fixed stars gain longitude.
    to_eq * DMat3::from_rotation_z(p) * to_ecl
}

/// An observer on the Earth.
#[derive(Clone, Copy)]
pub struct Site {
    pub lat: f64,
    pub lon: f64,
}

/// The local horizon frame at `jd` for `site`, as rows (east, north, up) of
/// world vectors: `horizon(...) * world_dir` = (east, north, up) components.
pub fn horizon(site: Site, jd: f64) -> DMat3 {
    let years = (jd - J2000) / 365.25;
    let lst = gmst(jd) + site.lon;
    let (sl, cl) = site.lat.sin_cos();
    let (st, ct) = lst.sin_cos();
    // In the equator of date: zenith, east and north unit vectors.
    let up = DVec3::new(cl * ct, cl * st, sl);
    let east = DVec3::new(-st, ct, 0.0);
    let north = up.cross(east);
    let date = precession(years);
    DMat3::from_cols(
        date.transpose() * east,
        date.transpose() * north,
        date.transpose() * up,
    )
    .transpose()
}

/// The observer's position relative to the Earth's centre, km, world frame.
pub fn site_km(site: Site, jd: f64) -> DVec3 {
    let h = horizon(site, jd);
    h.row(2) * EARTH_RADIUS_KM
}

/// The Moon from the observer, km, world frame.
pub fn moon_topocentric_km(site: Site, jd: f64) -> DVec3 {
    moon_geocentric_km(jd) - site_km(site, jd)
}

/// The Sun from the observer, km, world frame.
pub fn sun_topocentric_km(site: Site, jd: f64) -> DVec3 {
    sun_geocentric(jd) * AU_KM - site_km(site, jd)
}

/// Angle between two directions, radians.
pub fn separation(a: DVec3, b: DVec3) -> f64 {
    a.normalize_or_zero()
        .dot(b.normalize_or_zero())
        .clamp(-1.0, 1.0)
        .acos()
}

/// Altitude (radians) of a world direction for an observer.
pub fn altitude(site: Site, jd: f64, dir: DVec3) -> f64 {
    let h = horizon(site, jd) * dir.normalize_or_zero();
    h.z.clamp(-1.0, 1.0).asin()
}

/// The moment of least Sun-Moon separation seen from `site` within
/// `hours` of `jd`: (jd, separation radians).
pub fn closest_approach(site: Site, jd: f64, hours: f64) -> (f64, f64) {
    let sep = |t: f64| separation(moon_topocentric_km(site, t), sun_topocentric_km(site, t));
    let (mut a, mut b) = (jd - hours / 24.0, jd + hours / 24.0);
    // Golden-section search on a single dip.
    let g = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..80 {
        let c = b - g * (b - a);
        let d = a + g * (b - a);
        if sep(c) < sep(d) {
            b = d;
        } else {
            a = c;
        }
    }
    let t = (a + b) / 2.0;
    (t, sep(t))
}

// ---------------------------------------------------------------- rotation

/// A body's orientation from the IAU (WGCCRE 2009) model: its north pole
/// and the direction of its prime meridian, world frame.
fn iau_frame(ra0: f64, dec0: f64, w: f64) -> (DVec3, DVec3) {
    let pole = radec(ra0 * DEG, dec0 * DEG);
    // The ascending node of the body's equator on the world's equator.
    let node = radec((ra0 + 90.0) * DEG, 0.0);
    let w = w.rem_euclid(360.0) * DEG;
    (pole, node * w.cos() + pole.cross(node) * w.sin())
}

/// The Moon's orientation (IAU, mean Earth/polar axis): pole and prime
/// meridian. Its physical and optical libration follow: the near side
/// nods and turns by several degrees through the month.
pub fn moon_orientation(jd: f64) -> (DVec3, DVec3) {
    let d = jd + 69.0 / 86400.0 - J2000;
    let t = d / 36525.0;
    let e = |a: f64, b: f64| (a + b * d) * DEG;
    let e1 = e(125.045, -0.052_992_1);
    let e2 = e(250.089, -0.105_984_2);
    let e3 = e(260.008, 13.012_000_9);
    let e4 = e(176.625, 13.340_715_4);
    let e5 = e(357.529, 0.985_600_3);
    let e6 = e(311.589, 26.405_708_4);
    let e7 = e(134.963, 13.064_993_0);
    let e8 = e(276.617, 0.328_714_6);
    let e9 = e(34.226, 1.748_487_7);
    let e10 = e(15.134, -0.158_976_3);
    let e11 = e(119.743, 0.003_609_6);
    let e12 = e(239.961, 0.164_357_3);
    let e13 = e(25.053, 12.959_008_8);
    let ra = 269.9949 + 0.0031 * t - 3.8787 * e1.sin() - 0.1204 * e2.sin() + 0.0700 * e3.sin()
        - 0.0172 * e4.sin()
        + 0.0072 * e6.sin()
        - 0.0052 * e10.sin()
        + 0.0043 * e13.sin();
    let dec = 66.5392 + 0.0130 * t + 1.5419 * e1.cos() + 0.0239 * e2.cos() - 0.0278 * e3.cos()
        + 0.0068 * e4.cos()
        - 0.0029 * e6.cos()
        + 0.0009 * e7.cos()
        + 0.0008 * e10.cos()
        - 0.0009 * e13.cos();
    let w = 38.3213 + 13.176_358_15 * d - 1.4e-12 * d * d + 3.5610 * e1.sin() + 0.1208 * e2.sin()
        - 0.0642 * e3.sin()
        + 0.0158 * e4.sin()
        + 0.0252 * e5.sin()
        - 0.0066 * e6.sin()
        - 0.0047 * e7.sin()
        - 0.0046 * e8.sin()
        + 0.0028 * e9.sin()
        + 0.0052 * e10.sin()
        + 0.0040 * e11.sin()
        + 0.0019 * e12.sin()
        - 0.0044 * e13.sin();
    iau_frame(ra, dec, w)
}

/// Jupiter's orientation (IAU, System III): pole and prime meridian.
pub fn jupiter_orientation(jd: f64) -> (DVec3, DVec3) {
    let d = jd + 69.0 / 86400.0 - J2000;
    let t = d / 36525.0;
    iau_frame(
        268.056_595 - 0.006_499 * t,
        64.495_303 + 0.002_413 * t,
        284.95 + 870.536 * d,
    )
}

// ---------------------------------------------------------------- Jupiter's moons

pub const JUPITER_RADIUS_KM: f64 = 71_492.0;

/// Io, Europa, Ganymede, Callisto.
pub const GALILEANS: [&str; 4] = ["IO", "EUROPA", "GANYMEDE", "CALLISTO"];
/// Their radii, km.
pub const GALILEAN_RADII_KM: [f64; 4] = [1821.6, 1560.8, 2634.1, 2410.3];

/// The Galilean moons from Jupiter's centre, km, world frame (Meeus,
/// "Astronomical Algorithms" ch. 44, the low-accuracy theory: mean
/// motions relative to the Sun's direction and the main perturbations),
/// placed in Jupiter's equator plane.
pub fn galilean_moons(jd: f64) -> [DVec3; 4] {
    let d = jd + 69.0 / 86400.0 - J2000;
    let n = (20.020 + 0.083_085_3 * d + 0.329 * ((172.74 + 0.001_115_88 * d) * DEG).sin()) * DEG;
    // Jupiter's equation of centre: from the mean to the true Sun.
    let b = 5.555 * n.sin() + 0.168 * (2.0 * n).sin();
    let mut u = [
        163.8069 + 203.405_864_6 * d - b,
        358.4140 + 101.291_633_5 * d - b,
        5.7176 + 50.234_518_0 * d - b,
        224.8092 + 21.487_980_0 * d - b,
    ]
    .map(|x| x * DEG);
    let g = (331.18 + 50.310_482 * d) * DEG;
    let h = (87.45 + 21.569_231 * d) * DEG;
    let [u1, u2, u3, u4] = u;
    u = [
        u1 + 0.473 * DEG * (2.0 * (u1 - u2)).sin(),
        u2 + 1.065 * DEG * (2.0 * (u2 - u3)).sin(),
        u3 + 0.165 * DEG * g.sin(),
        u4 + 0.843 * DEG * h.sin(),
    ];
    let r = [
        5.9057 - 0.0244 * (2.0 * (u1 - u2)).cos(),
        9.3966 - 0.0882 * (2.0 * (u2 - u3)).cos(),
        14.9883 - 0.0216 * g.cos(),
        26.3627 - 0.1939 * h.cos(),
    ];
    // u is measured from the Sun's direction (the moon between Jupiter
    // and the Sun at u = 0), prograde about Jupiter's pole.
    let (pole, _) = jupiter_orientation(jd);
    let to_sun = -Planet::Jupiter.helio(jd);
    let x = (to_sun - pole * to_sun.dot(pole)).normalize_or_zero();
    let y = pole.cross(x);
    let mut out = [DVec3::ZERO; 4];
    for ((o, ui), ri) in out.iter_mut().zip(u).zip(r) {
        *o = (x * ui.cos() + y * ui.sin()) * ri * JUPITER_RADIUS_KM;
    }
    out
}

/// Shadow transits: when a moon's shadow lies on Jupiter's disc, from
/// `jd0` for `days`. Each is (moon, first, middle, last), the middle being
/// when the shadow passes closest to the disc's centre.
pub fn shadow_transits(jd0: f64, days: f64) -> Vec<(usize, f64, f64, f64)> {
    let step = 5.0 / 1440.0;
    let mut out = Vec::new();
    let mut open: [Option<(f64, f64, f64)>; 4] = [None; 4];
    let mut jd = jd0;
    while jd < jd0 + days {
        let to_sun = (-Planet::Jupiter.helio(jd)).normalize();
        for (i, p) in galilean_moons(jd).iter().enumerate() {
            let along = p.dot(to_sun);
            let off = (*p - to_sun * along).length();
            let on = along > 0.0 && off < JUPITER_RADIUS_KM;
            let Some(slot) = open.get_mut(i) else {
                continue;
            };
            match (*slot, on) {
                (None, true) => *slot = Some((jd, jd, off)),
                (Some((first, _, best)), true) if off < best => *slot = Some((first, jd, off)),
                (Some((first, mid, _)), false) => {
                    out.push((i, first, mid, jd));
                    *slot = None;
                }
                _ => {}
            }
        }
        jd += step;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deg(x: f64) -> f64 {
        x / DEG
    }

    #[test]
    fn julian_dates_round_trip() {
        assert!((julian(2000, 1, 1, 12.0) - J2000).abs() < 1e-9);
        let (y, m, d, h) = calendar(julian(2026, 8, 12, 17.75));
        assert_eq!((y, m, d), (2026, 8, 12));
        assert!((h - 17.75).abs() < 1e-6);
    }

    /// The model reproduces two real total solar eclipses: at greatest
    /// eclipse the Moon's disc covers the Sun's (centres closer than the
    /// difference of their radii).
    #[test]
    fn the_moon_covers_the_sun_at_real_eclipses() {
        for (name, jd, lat, lon) in [
            (
                "2024-04-08",
                julian(2024, 4, 8, 18.0 + 17.0 / 60.0),
                25.29,
                -104.14,
            ),
            (
                "2026-08-12",
                julian(2026, 8, 12, 17.0 + 46.0 / 60.0),
                65.16,
                -25.24,
            ),
        ] {
            let site = Site {
                lat: lat * DEG,
                lon: lon * DEG,
            };
            let (t, sep) = closest_approach(site, jd, 1.0);
            let moon = moon_topocentric_km(site, t).length();
            let sun = sun_topocentric_km(site, t).length();
            let r_moon = (MOON_RADIUS_KM / moon).asin();
            let r_sun = (SUN_RADIUS_KM / sun).asin();
            println!(
                "{name}: least separation {:.2}' at {:+.1} min, moon {:.2}' sun {:.2}'",
                deg(sep) * 60.0,
                (t - jd) * 1440.0,
                deg(r_moon) * 60.0,
                deg(r_sun) * 60.0
            );
            assert!(
                r_moon > r_sun,
                "{name}: the Moon is too small to cover the Sun"
            );
            assert!(
                sep < r_moon - r_sun + 0.3 * DEG / 60.0,
                "{name}: not total ({:.2}')",
                deg(sep) * 60.0
            );
            assert!(
                ((t - jd) * 1440.0).abs() < 6.0,
                "{name}: {:.1} minutes off",
                (t - jd) * 1440.0
            );
        }
    }

    /// Mars at its 2027 opposition (19 February) stands opposite the Sun.
    #[test]
    fn mars_opposition_2027() {
        let jd = julian(2027, 2, 19, 0.0);
        let elong = separation(planet_geocentric(Planet::Mars, jd), sun_geocentric(jd));
        assert!(deg(elong) > 175.0, "elongation {:.1}", deg(elong));
    }

    /// Precession carries the pole from near Thuban (alpha Draconis) in
    /// 2800 BC to near Polaris now and near Vega around AD 14000.
    #[test]
    fn the_pole_star_changes() {
        let pole_at = |year: f64| precession(year - 2000.0).transpose() * DVec3::Z;
        let polaris = radec(37.95 * DEG, 89.26 * DEG);
        let thuban = radec(211.10 * DEG, 64.38 * DEG);
        let vega = radec(279.23 * DEG, 38.78 * DEG);
        assert!(deg(separation(pole_at(2100.0), polaris)) < 0.6);
        assert!(deg(separation(pole_at(-2800.0), thuban)) < 2.0);
        assert!(deg(separation(pole_at(14000.0), vega)) < 6.0);
    }

    /// The Galilean moons where JPL Horizons has them (geometric, from
    /// Jupiter's centre, J2000): within a degree on their orbits.
    #[test]
    fn galilean_moons_match_horizons() {
        let cases = [
            (
                julian(2026, 11, 20, 0.0),
                [
                    [-4.232_050e5, 1.541_153e4, 6.279_248e2],
                    [-8.231_439e4, -6.027_026e5, -2.848_880e5],
                    [8.852_598e5, 5.337_300e5, 2.704_088e5],
                    [-1.532_995e6, -9.985_309e5, -4.933_694e5],
                ],
            ),
            (
                julian(2026, 11, 21, 6.0),
                [
                    [1.231_457e5, 3.632_417e5, 1.753_177e5],
                    [5.967_867e5, 2.813_188e5, 1.453_363e5],
                    [-1.304_507e5, 9.597_896e5, 4.583_247e5],
                    [-8.683_643e5, -1.514_364e6, -7.265_898e5],
                ],
            ),
        ];
        for (jd, want) in cases {
            for (i, (got, w)) in galilean_moons(jd).iter().zip(want).enumerate() {
                let w = DVec3::from_array(w);
                let err = deg(separation(*got, w));
                println!(
                    "{}: {err:.2} deg, r {:.3}",
                    GALILEANS.get(i).unwrap_or(&"?"),
                    got.length() / w.length()
                );
                assert!(
                    err < 1.0,
                    "{}: {err:.2} deg off",
                    GALILEANS.get(i).unwrap_or(&"?")
                );
                assert!((got.length() / w.length() - 1.0).abs() < 0.02);
            }
        }
    }

    /// Io's shadow crosses Jupiter once an orbit, for a little over two
    /// hours; print the next few months' events.
    #[test]
    fn io_shadow_transits() {
        let ev = shadow_transits(julian(2026, 11, 14, 0.0), 30.0);
        for (i, a, m, b) in &ev {
            let (y, mo, d, h) = calendar(*m);
            println!(
                "{} {y}-{mo:02}-{d:02} {h:05.2} UT, {:.0} min",
                GALILEANS.get(*i).unwrap_or(&"?"),
                (b - a) * 1440.0
            );
        }
        let io: Vec<_> = ev.iter().filter(|e| e.0 == 0).collect();
        assert!(
            io.len() >= 15 && io.len() <= 18,
            "{} Io transits in 30 days",
            io.len()
        );
        for e in &io {
            let mins = (e.3 - e.1) * 1440.0;
            assert!(
                mins > 100.0 && mins < 160.0,
                "Io's shadow on the disc {mins:.0} min"
            );
        }
    }

    /// The Moon librates: over a year the sub-Earth point wanders by
    /// several degrees in longitude and latitude, but never far from the
    /// centre of the near side.
    #[test]
    fn the_moon_librates() {
        let (mut lon, mut lat) = (Vec::new(), Vec::new());
        for i in 0..365 {
            let jd = julian(2026, 1, 1, 0.0) + f64::from(i);
            let (pole, meridian) = moon_orientation(jd);
            let to_earth = -moon_geocentric_km(jd).normalize();
            let east = pole.cross(meridian);
            lat.push(deg(to_earth.dot(pole).asin()));
            lon.push(deg(to_earth.dot(east).atan2(to_earth.dot(meridian))));
        }
        let span = |v: &[f64]| {
            let lo = v.iter().copied().fold(f64::MAX, f64::min);
            let hi = v.iter().copied().fold(f64::MIN, f64::max);
            (lo, hi)
        };
        let (l0, l1) = span(&lon);
        let (b0, b1) = span(&lat);
        println!("sub-Earth longitude {l0:.1}..{l1:.1}, latitude {b0:.1}..{b1:.1}");
        assert!(
            l0 > -9.0 && l1 < 9.0 && l1 - l0 > 10.0,
            "longitude {l0:.1}..{l1:.1}"
        );
        assert!(
            b0 > -7.5 && b1 < 7.5 && b1 - b0 > 10.0,
            "latitude {b0:.1}..{b1:.1}"
        );
    }

    #[test]
    fn sidereal_time_at_j2000() {
        assert!((deg(gmst(J2000)) - 280.460_618_37).abs() < 1e-6);
    }
}
