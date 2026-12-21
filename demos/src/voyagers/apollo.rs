//! Apollo 11's path, computed: the real mission times (NASA's mission
//! report) and the real Moon (JPL Horizons), and between them the path
//! Earth's and the Moon's gravity give. The parking orbit is a circle at
//! the real height and launch azimuth; from translunar injection the
//! spacecraft coasts, its velocity found by shooting (Newton's method) so
//! that it reaches 111 km above the Moon at lunar orbit insertion; it then
//! circles the Moon until transearth injection, and coasts home to the
//! splashdown point. The burns are instantaneous and the Sun's pull is
//! left out: the shape is gravity's, the details are a model.

use crate::voyagers::data::{Ephem, jd};
use engine::world::{EARTH_RADIUS_M, Geodetic, Space};
use glam::DVec3;

pub const GM_EARTH: f64 = 398_600.44;
pub const GM_MOON: f64 = 4_902.8;
pub const MOON_RADIUS_KM: f64 = 1_737.4;
const EARTH_KM: f64 = EARTH_RADIUS_M / 1000.0;

/// The mission's moments (UTC), as Julian dates.
pub struct Times {
    pub launch: f64,
    pub orbit: f64,
    pub tli: f64,
    pub loi: f64,
    pub landing: f64,
    pub step: f64,
    pub liftoff: f64,
    pub tei: f64,
    pub splash: f64,
}

pub fn times() -> Times {
    let h = |d: i64, hh: f64, mm: f64, ss: f64| jd(1969, 7, d, hh + mm / 60.0 + ss / 3600.0);
    Times {
        launch: h(16, 13.0, 32.0, 0.0),
        orbit: h(16, 13.0, 43.0, 49.0),
        tli: h(16, 16.0, 22.0, 13.0),
        loi: h(19, 17.0, 21.0, 50.0),
        landing: h(20, 20.0, 17.0, 40.0),
        step: h(21, 2.0, 56.0, 15.0),
        liftoff: h(21, 17.0, 54.0, 0.0),
        tei: h(22, 4.0, 55.0, 42.0),
        splash: h(24, 16.0, 50.0, 35.0),
    }
}

/// The Moon round the Earth through the mission (JPL Horizons, km).
pub const MOON: crate::voyagers::data::Query = crate::voyagers::data::Query {
    name: "moon_1969",
    command: "301",
    center: "500@399",
    start: "1969-07-15",
    stop: "1969-07-26",
    step: "20 m",
    units: "KM-S",
};

/// Kennedy Space Center's pad 39A, Tranquility Base, and the splashdown.
pub const PAD: (f64, f64) = (28.608, -80.604);
pub const TRANQUILITY: (f64, f64) = (0.674, 23.473);
pub const SPLASH: (f64, f64) = (13.3, -169.15);
const PARKING_KM: f64 = 185.0;
const AZIMUTH_DEG: f64 = 72.06;
/// Degrees round the Earth from the pad to orbit insertion.
const ASCENT_DEG: f64 = 24.0;
const PERISELENE_KM: f64 = 111.0;

/// The Earth's rotation angle at Julian date (UT) `jd`, radians.
pub fn era(jd: f64) -> f64 {
    std::f64::consts::TAU
        * (0.779_057_273_264 + 1.002_737_811_911_354_5 * (jd - 2_451_545.0)).rem_euclid(1.0)
}

/// A place on the Earth at `jd`, geocentric ecliptic km.
pub fn on_earth(lat: f64, lon: f64, alt_km: f64, jd: f64) -> DVec3 {
    let g = DVec3::from_array(Geodetic::new(lat, lon, alt_km * 1000.0).to_globe());
    Space::Ecliptic { era: era(jd) }.from_globe(g) * EARTH_KM
}

/// The direction from the Earth to the Sun at `jd` (a low-precision solar
/// position: good to a hundredth of a degree), engine ecliptic axes.
pub fn sun_dir(jd: f64) -> DVec3 {
    let d = jd - 2_451_545.0;
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let q = 280.459 + 0.985_647_36 * d;
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    crate::voyagers::data::ecl(l.cos(), l.sin(), 0.0)
}

fn accel(p: DVec3, moon: DVec3) -> DVec3 {
    let r3 = |v: DVec3| {
        let l = v.length().max(1.0);
        l * l * l
    };
    let to_moon = moon - p;
    -p * GM_EARTH / r3(p) + to_moon * GM_MOON / r3(to_moon)
}

/// Integrates a coast from (`p`, `v`) at `jd0` for `secs` seconds (RK4),
/// calling `each` with every step's date and position.
fn coast(
    moon: &Ephem,
    p: DVec3,
    v: DVec3,
    jd0: f64,
    secs: f64,
    each: &mut dyn FnMut(f64, DVec3),
) -> (DVec3, DVec3) {
    let n = (secs.abs() / 15.0).ceil().max(1.0) as usize;
    let h = secs / n as f64;
    let (mut p, mut v) = (p, v);
    let m = |s: f64| moon.at(jd0 + s / 86_400.0);
    for i in 0..n {
        let s = i as f64 * h;
        let (m0, m1, m2) = (m(s), m(s + h * 0.5), m(s + h));
        let k1v = accel(p, m0);
        let k1p = v;
        let k2v = accel(p + k1p * (h * 0.5), m1);
        let k2p = v + k1v * (h * 0.5);
        let k3v = accel(p + k2p * (h * 0.5), m1);
        let k3p = v + k2v * (h * 0.5);
        let k4v = accel(p + k3p * h, m2);
        let k4p = v + k3v * h;
        p += (k1p + k2p * 2.0 + k3p * 2.0 + k4p) * (h / 6.0);
        v += (k1v + k2v * 2.0 + k3v * 2.0 + k4v) * (h / 6.0);
        each(jd0 + (s + h) / 86_400.0, p);
    }
    (p, v)
}

/// The velocity from `p` at `jd0` that coasts to `target` at `jd1`,
/// starting from `guess`, by Newton's method.
fn shoot(
    moon: &Ephem,
    p: DVec3,
    guess: DVec3,
    jd0: f64,
    jd1: f64,
    target: DVec3,
) -> Result<DVec3, String> {
    let secs = (jd1 - jd0) * 86_400.0;
    let end = |v: DVec3| coast(moon, p, v, jd0, secs, &mut |_, _| {}).0;
    let mut v = guess;
    for _ in 0..80 {
        let miss = end(v) - target;
        if !miss.is_finite() {
            return Err("apollo: the coast diverged".into());
        }
        if miss.length() < 0.5 {
            return Ok(v);
        }
        let e = 1e-4;
        let cols: Vec<DVec3> = [DVec3::X, DVec3::Y, DVec3::Z]
            .iter()
            .map(|d| (end(v + *d * e) - target - miss) / e)
            .collect();
        let (Some(a), Some(b), Some(c)) = (cols.first(), cols.get(1), cols.get(2)) else {
            return Err("apollo: no jacobian".into());
        };
        let jac = glam::DMat3::from_cols(*a, *b, *c);
        if jac.determinant().abs() < 1e-12 {
            return Err("apollo: singular jacobian".into());
        }
        let mut step = jac.inverse() * miss;
        let l = step.length();
        if l > 0.3 {
            step *= 0.3 / l;
        }
        v -= step;
    }
    Err("apollo: the shooting did not converge".into())
}

/// The computed path.
pub struct Path {
    /// (Julian date, geocentric ecliptic km), launch to splashdown.
    pub geo: Vec<(f64, DVec3)>,
    /// The same, from the Moon's centre (for the close-ups).
    pub selene: Vec<(f64, DVec3)>,
    /// Speed after translunar injection (km/s), and the closest approach
    /// to the Moon's surface on the way out (km).
    pub tli_speed: f64,
    pub periselene_km: f64,
}

impl Path {
    /// Where the spacecraft is at `jd`, geocentric km.
    pub fn at(&self, jd: f64) -> DVec3 {
        let i = self.geo.partition_point(|s| s.0 <= jd);
        match (
            i.checked_sub(1).and_then(|k| self.geo.get(k)),
            self.geo.get(i),
        ) {
            (Some(a), Some(b)) => {
                a.1.lerp(b.1, ((jd - a.0) / (b.0 - a.0).max(1e-12)).clamp(0.0, 1.0))
            }
            (Some(a), None) => a.1,
            (None, Some(b)) => b.1,
            (None, None) => DVec3::ZERO,
        }
    }

    /// Speed at `jd`, km/s.
    pub fn speed(&self, jd: f64) -> f64 {
        let dt = 30.0 / 86_400.0;
        (self.at(jd + dt) - self.at(jd - dt)).length() / 60.0
    }
}

/// Apollo 11's path round the real Moon `moon` (geocentric km).
pub fn path(moon: &Ephem) -> Result<Path, String> {
    let t = times();
    let mut geo: Vec<(f64, DVec3)> = Vec::new();
    // The ascent and parking orbit: a circle through the pad along the
    // launch azimuth, in inertial space at the launch.
    let pad = on_earth(PAD.0, PAD.1, 0.0, t.launch);
    let (east, north) = {
        let up = pad.normalize();
        let a = on_earth(PAD.0, PAD.1 + 0.01, 0.0, t.launch) - pad;
        let east = a.normalize();
        (east, up.cross(east))
    };
    let az = AZIMUTH_DEG.to_radians();
    let heading = north * az.cos() + east * az.sin();
    let axis = pad.normalize().cross(heading).normalize();
    let r = EARTH_KM + PARKING_KM;
    let rate = (GM_EARTH / (r * r * r)).sqrt();
    let parked = |jd: f64| {
        let s = (jd - t.launch) * 86_400.0;
        let ins = (t.orbit - t.launch) * 86_400.0;
        let (angle, radius) = if s < ins {
            let u = s / ins;
            (
                ASCENT_DEG.to_radians() * u * u,
                EARTH_KM + PARKING_KM * (1.0 - (1.0 - u).powi(3)),
            )
        } else {
            (ASCENT_DEG.to_radians() + rate * (s - ins), r)
        };
        glam::DQuat::from_axis_angle(axis, angle) * pad.normalize() * radius
    };
    let mut j = t.launch;
    while j < t.tli {
        geo.push((j, parked(j)));
        j += 30.0 / 86_400.0;
    }
    // Translunar injection: from the parking orbit, the velocity that
    // reaches the periselene at lunar orbit insertion.
    let p0 = parked(t.tli);
    let prograde = axis.cross(p0).normalize();
    let moon1 = moon.at(t.loi);
    let r_peri = MOON_RADIUS_KM + PERISELENE_KM;
    // The periselene lies off the Moon's far side, ahead of it or behind:
    // try both and keep the coast that never comes nearer the Moon.
    let normal = moon1.cross(moon.at(t.loi + 0.1)).normalize();
    let mut best: Option<(DVec3, f64)> = None;
    for side in [-1.0f64, 1.0] {
        let dir = glam::DQuat::from_axis_angle(normal, side * 1.1) * moon1.normalize();
        let Ok(v) = shoot(
            moon,
            p0,
            prograde * 10.85,
            t.tli,
            t.loi,
            moon1 + dir * r_peri,
        ) else {
            continue;
        };
        let mut nearest = f64::MAX;
        coast(
            moon,
            p0,
            v,
            t.tli,
            (t.loi - t.tli) * 86_400.0 - 600.0,
            &mut |jd, p| {
                nearest = nearest.min((p - moon.at(jd)).length());
            },
        );
        if nearest > r_peri - 1.0 && best.is_none_or(|b| v.length() < b.0.length()) {
            best = Some((v, nearest));
        }
    }
    let (v0, _) = best.ok_or("apollo: no coast to the Moon")?;
    let (p1, v1) = coast(
        moon,
        p0,
        v0,
        t.tli,
        (t.loi - t.tli) * 86_400.0,
        &mut |jd, p| geo.push((jd, p)),
    );
    // Lunar orbit: a circle through the arrival point in the arrival's
    // plane, until transearth injection.
    let rel = p1 - moon1;
    let mvel = (moon.at(t.loi + 1e-3) - moon.at(t.loi - 1e-3)) / (2e-3 * 86_400.0);
    let relv = v1 - mvel;
    let orbit_axis = rel.cross(relv).normalize();
    let w = (GM_MOON / rel.length().powi(3)).sqrt();
    let around =
        |jd: f64| glam::DQuat::from_axis_angle(orbit_axis, w * (jd - t.loi) * 86_400.0) * rel;
    let mut j = t.loi;
    while j < t.tei {
        geo.push((j, moon.at(j) + around(j)));
        j += 60.0 / 86_400.0;
    }
    // Home: shot backwards from the splashdown to the orbit at transearth
    // injection (forwards, the Moon's pull makes the aim chaotic).
    let p2 = moon.at(t.tei) + around(t.tei);
    let target = on_earth(SPLASH.0, SPLASH.1, 0.0, t.splash);
    let plane = target.cross(moon.at(t.tei)).normalize();
    let mut home: Option<DVec3> = None;
    for side in [1.0f64, -1.0] {
        let guess = plane.cross(target).normalize() * (side * 11.0);
        let Ok(v) = shoot(moon, target, guess, t.splash, t.tei, p2) else {
            continue;
        };
        let mut nearest = f64::MAX;
        coast(
            moon,
            target,
            v,
            t.splash,
            (t.tei - t.splash) * 86_400.0 + 600.0,
            &mut |jd, p| {
                nearest = nearest.min((p - moon.at(jd)).length());
            },
        );
        if nearest > MOON_RADIUS_KM + 20.0 && home.is_none_or(|h| v.length() < h.length()) {
            home = Some(v);
        }
    }
    let v3 = home.ok_or("apollo: no coast home")?;
    let mut back = Vec::new();
    coast(
        moon,
        target,
        v3,
        t.splash,
        (t.tei - t.splash) * 86_400.0,
        &mut |jd, p| back.push((jd, p)),
    );
    back.reverse();
    geo.extend(back.into_iter().filter(|s| s.0 > t.tei));
    geo.push((t.splash, target));
    let mut out_peri = f64::MAX;
    for (jd, p) in &geo {
        if *jd > t.tli && *jd <= t.loi {
            out_peri = out_peri.min((*p - moon.at(*jd)).length() - MOON_RADIUS_KM);
        }
    }
    let selene = geo.iter().map(|&(jd, p)| (jd, p - moon.at(jd))).collect();
    Ok(Path {
        geo,
        selene,
        tli_speed: v0.length(),
        periselene_km: out_peri,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moon() -> Ephem {
        crate::voyagers::data::horizons(&MOON).unwrap()
    }

    /// The coast reaches the Moon at the real insertion time and the
    /// return reaches the Earth at splashdown, at speeds like the real
    /// mission's.
    #[test]
    fn the_path_goes_there_and_back() {
        let m = moon();
        let p = path(&m).unwrap();
        let t = times();
        let at_loi = (p.at(t.loi) - m.at(t.loi)).length();
        assert!(
            (at_loi - (MOON_RADIUS_KM + PERISELENE_KM)).abs() < 5.0,
            "{at_loi}"
        );
        assert!((p.at(t.splash).length() - EARTH_KM).abs() < 5.0);
        assert!(
            (10.0..11.5).contains(&p.tli_speed),
            "TLI {} km/s",
            p.tli_speed
        );
        assert!(p.periselene_km > 50.0, "{}", p.periselene_km);
        assert!(p.geo.windows(2).all(|w| matches!(w, [a, b] if b.0 >= a.0)));
    }

    #[test]
    fn the_sun_is_where_it_should_be() {
        // At the June solstice the Sun is near ecliptic longitude 90.
        let s = sun_dir(jd(2000, 6, 21, 0.0));
        assert!(s.dot(crate::voyagers::data::ecl(0.0, 1.0, 0.0)) > 0.999, "{s:?}");
    }
}
