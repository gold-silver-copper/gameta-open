//! Satellite passes over home: when each satellite rises, peaks and sets
//! over the next day or two, where to look, and whether it can be seen
//! (sunlit while home is dark, the Sun at least 6 degrees down), with an
//! ESTIMATED brightness.
//!
//! Brightness: CelesTrak's elements carry no magnitudes, so a pass uses
//! a standard (intrinsic) magnitude — the brightness at 1000 km, half lit
//! — of -1.8 for the ISS and [`GENERIC_MAGNITUDE`] for anything else,
//! corrected for range and for the phase angle (a diffuse sphere). Real
//! satellites glint and tumble: treat it as an estimate.
//!
//! Elements: [`ACTIVE`] is every active satellite (about 12 000;
//! CelesTrak allows each group one download every two hours; the
//! poller fetches it). Passes are cheap: a one-minute scan (three
//! minutes while the satellite is far below the horizon), then bisection
//! for rise and set and a golden-section search for the peak; about 1500
//! propagations per satellite for 48 hours.

use crate::astro;
use crate::geo::{self, LatLon};
use crate::orbit::{self, Satellite};

/// CelesTrak's "active" group.
pub const ACTIVE_GROUP: &str = "active";
pub const ACTIVE: &str = "https://celestrak.org/NORAD/elements/gp.php?GROUP=active&FORMAT=tle";
/// The ISS's standard magnitude (1000 km, half lit).
pub const ISS_MAGNITUDE: f64 = -1.8;
/// A typical one for a satellite with none known (bright rocket bodies
/// are near 2, Starlinks near 5).
pub const GENERIC_MAGNITUDE: f64 = 4.5;
/// The Sun's height (degrees) under which home is dark enough.
pub const DARK_SUN: f64 = -6.0;

const EARTH_KM: f64 = geo::EARTH_M / 1000.0;

/// One moment of a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub unix: f64,
    pub elevation: f64,
    /// Bearing, degrees, and its compass name.
    pub azimuth: f64,
    pub compass: &'static str,
    pub range_km: f64,
}

/// One pass over home.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub norad: u32,
    pub name: String,
    /// Crossing the horizon up, highest, down.
    pub rise: Point,
    pub peak: Point,
    pub set: Point,
    /// Can it be seen at all: some part of it sunlit while home is dark.
    pub visible: bool,
    /// The part that can be seen (the satellite may enter or leave the
    /// Earth's shadow mid-pass).
    pub visible_from: Option<Point>,
    pub visible_until: Option<Point>,
    /// The brightest it gets while visible (estimate; lower is brighter),
    /// and when.
    pub magnitude: Option<f64>,
    pub brightest: Option<Point>,
}

impl Pass {
    /// "ISS (ZARYA) 03:12 UTC: rises in the SW, 67 deg up in the SE,
    /// sets in the NE, mag -3.1 (est.)".
    pub fn describe(&self) -> String {
        let mag = self
            .magnitude
            .map_or(String::new(), |m| format!(", mag {m:.1} (est.)"));
        let seen = if self.visible { "" } else { " (not visible)" };
        format!(
            "{} {} UTC: rises in the {}, {:.0} deg up in the {}, sets in the {}{mag}{seen}",
            self.name,
            astro::hhmm(astro::solar_hours(self.rise.unix, 0.0)),
            self.rise.compass,
            self.peak.elevation,
            self.peak.compass,
            self.set.compass,
        )
    }
}

fn unit(p: LatLon) -> [f64; 3] {
    let (la, lo) = (p.lat.to_radians(), p.lon.to_radians());
    [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The Sun's direction, Earth-fixed, at `unix`.
fn sun_dir(unix: f64) -> [f64; 3] {
    let (lat, lon) = astro::subsolar(unix);
    unit(LatLon::new(lat, lon))
}

/// Is a point `r` (km, Earth-fixed) in sunlight? (A cylindrical shadow:
/// the penumbra, a few km at these heights, ignored.)
pub fn sunlit(r: [f64; 3], unix: f64) -> bool {
    let s = sun_dir(unix);
    let along = dot(r, s);
    along > 0.0 || dot(r, r) - along * along > EARTH_KM * EARTH_KM
}

/// Earth-fixed position (km) of a satellite fix.
fn position(f: &orbit::Fix) -> [f64; 3] {
    scale(unit(f.at), EARTH_KM + f.alt_km)
}

/// A satellite's estimated magnitude from its standard magnitude `std`
/// (at 1000 km, phase angle 90), its range (km) and phase angle (Sun,
/// satellite, observer; degrees), as a diffuse sphere.
pub fn magnitude(std: f64, range_km: f64, phase_deg: f64) -> f64 {
    let phi = phase_deg.clamp(0.0, 180.0).to_radians();
    let f = (phi.sin() + (std::f64::consts::PI - phi) * phi.cos()) / std::f64::consts::PI;
    let f90 = 1.0 / std::f64::consts::PI;
    std + 5.0 * (range_km.max(1.0) / 1000.0).log10() - 2.5 * (f.max(1e-6) / f90).log10()
}

/// The standard magnitude used for a satellite.
pub fn standard_magnitude(norad: u32) -> f64 {
    if norad == orbit::ISS {
        ISS_MAGNITUDE
    } else {
        GENERIC_MAGNITUDE
    }
}

struct Sample {
    point: Point,
    /// Sunlit, and home dark: can be seen if above the horizon.
    seen: bool,
    mag: f64,
}

fn sample(sat: &Satellite, home: LatLon, unix: f64) -> Option<Sample> {
    let f = sat.at(unix)?;
    let l = geo::look(home, 0.0, f.at, f.alt_km * 1000.0);
    let r = position(&f);
    let obs = scale(unit(home), EARTH_KM);
    let to_obs = sub(obs, r);
    let s = sun_dir(unix);
    let d = dot(to_obs, to_obs).sqrt().max(1e-9);
    let phase = (dot(s, to_obs) / d).clamp(-1.0, 1.0).acos().to_degrees();
    let range_km = l.slant_m / 1000.0;
    Some(Sample {
        point: Point {
            unix,
            elevation: l.elevation,
            azimuth: l.bearing,
            compass: geo::compass(l.bearing),
            range_km,
        },
        seen: sunlit(r, unix) && astro::sun_height(unix, home) < DARK_SUN,
        mag: magnitude(standard_magnitude(sat.norad), range_km, phase),
    })
}

fn elevation(sat: &Satellite, home: LatLon, unix: f64) -> f64 {
    sat.look(home, unix).map_or(-90.0, |l| l.elevation)
}

/// The moment between `a` (below) and `b` (above, or the reverse) when it
/// crosses the horizon, to a second.
fn crossing(sat: &Satellite, home: LatLon, mut a: f64, mut b: f64) -> f64 {
    let up_at_a = elevation(sat, home, a) >= 0.0;
    while b - a > 1.0 {
        let m = 0.5 * (a + b);
        if (elevation(sat, home, m) >= 0.0) == up_at_a {
            a = m;
        } else {
            b = m;
        }
    }
    0.5 * (a + b)
}

/// The highest moment between `a` and `b` (one peak), to a second.
fn highest(sat: &Satellite, home: LatLon, mut a: f64, mut b: f64) -> f64 {
    const G: f64 = 0.618_033_988_75;
    let (mut c, mut d) = (b - G * (b - a), a + G * (b - a));
    let (mut ec, mut ed) = (elevation(sat, home, c), elevation(sat, home, d));
    while b - a > 1.0 {
        if ec > ed {
            b = d;
            (d, ed) = (c, ec);
            c = b - G * (b - a);
            ec = elevation(sat, home, c);
        } else {
            a = c;
            (c, ec) = (d, ed);
            d = a + G * (b - a);
            ed = elevation(sat, home, d);
        }
    }
    0.5 * (a + b)
}

/// Every pass of `sat` over `home` from `from` for `hours`, whose peak is
/// at least `min_elevation` degrees up. A pass under way at `from` starts
/// there.
pub fn passes(
    sat: &Satellite,
    home: LatLon,
    from: f64,
    hours: f64,
    min_elevation: f64,
) -> Vec<Pass> {
    let end = from + hours.max(0.0) * 3600.0;
    let mut out = Vec::new();
    let mut t = from;
    let mut el = elevation(sat, home, t);
    let mut rise = (el >= 0.0).then_some(t);
    while t < end {
        let step = if el < -15.0 { 180.0 } else { 60.0 };
        let next = (t + step).min(end);
        let e = elevation(sat, home, next);
        match (rise, e >= 0.0) {
            (None, true) => rise = Some(crossing(sat, home, t, next)),
            (Some(r), false) => {
                let s = crossing(sat, home, t, next);
                if let Some(p) = pass(sat, home, r, s, min_elevation) {
                    out.push(p);
                }
                rise = None;
            }
            _ => {}
        }
        (t, el) = (next, e);
    }
    // A pass still up at the end is cut there.
    if let Some(r) = rise
        && let Some(p) = pass(sat, home, r, end, min_elevation)
    {
        out.push(p);
    }
    out
}

/// A pass between its rise `r` and set `s`.
fn pass(sat: &Satellite, home: LatLon, r: f64, s: f64, min_elevation: f64) -> Option<Pass> {
    if s - r < 1.0 {
        return None;
    }
    let peak = sample(sat, home, highest(sat, home, r, s))?;
    if peak.point.elevation < min_elevation {
        return None;
    }
    let (rise, set) = (sample(sat, home, r)?, sample(sat, home, s)?);
    // The visible part, every 10 seconds.
    let n = ((s - r) / 10.0).ceil().max(1.0) as usize;
    let seen: Vec<Sample> = (0..=n)
        .filter_map(|i| sample(sat, home, r + (s - r) * i as f64 / n as f64))
        .filter(|x| x.seen && x.point.elevation >= 0.0)
        .collect();
    let brightest = seen.iter().min_by(|a, b| a.mag.total_cmp(&b.mag));
    Some(Pass {
        norad: sat.norad,
        name: sat.name.clone(),
        rise: rise.point,
        peak: peak.point,
        set: set.point,
        visible: !seen.is_empty(),
        visible_from: seen.first().map(|x| x.point),
        visible_until: seen.last().map(|x| x.point),
        magnitude: brightest.map(|x| x.mag),
        brightest: brightest.map(|x| x.point),
    })
}

/// The visible passes of many satellites, in time order.
pub fn visible_passes(
    sats: &[Satellite],
    home: LatLon,
    from: f64,
    hours: f64,
    min_elevation: f64,
) -> Vec<Pass> {
    let mut out: Vec<Pass> = sats
        .iter()
        .flat_map(|s| passes(s, home, from, hours, min_elevation))
        .filter(|p| p.visible)
        .collect();
    out.sort_by(|a, b| a.rise.unix.total_cmp(&b.rise.unix));
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::geo::SAN_DIEGO;

    fn stations() -> Vec<Satellite> {
        let b = std::fs::read(format!(
            "{}/samples/stations.tle",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        orbit::parse_tle(&b, "stations").unwrap()
    }

    #[test]
    fn iss_passes_are_well_formed() {
        let sats = stations();
        let iss = sats.iter().find(|s| s.norad == orbit::ISS).unwrap();
        let t0 = iss.epoch;
        let list = passes(iss, SAN_DIEGO, t0, 48.0, 10.0);
        // The ISS passes over San Diego several times in two days.
        assert!(list.len() >= 3, "{}", list.len());
        for p in &list {
            assert!(p.rise.unix < p.peak.unix && p.peak.unix < p.set.unix);
            assert!(p.set.unix - p.rise.unix < 15.0 * 60.0);
            assert!(p.peak.elevation >= 10.0 && p.peak.elevation <= 90.0);
            assert!(p.rise.elevation.abs() < 0.5 && p.set.elevation.abs() < 0.5);
            assert!(p.peak.range_km < p.rise.range_km && p.peak.range_km > 400.0);
            if p.visible {
                let (a, b) = (p.visible_from.unwrap(), p.visible_until.unwrap());
                assert!(a.unix <= b.unix);
                assert!(astro::sun_height(a.unix, SAN_DIEGO) < DARK_SUN);
                let m = p.magnitude.unwrap();
                assert!((-5.0..3.0).contains(&m), "{m}");
            } else {
                assert!(p.magnitude.is_none());
            }
        }
        // Consecutive passes are an orbit or more apart, roughly.
        assert!(
            list.windows(2)
                .all(|w| w[1].rise.unix - w[0].set.unix > 3000.0)
        );
        let vis = visible_passes(&sats, SAN_DIEGO, t0, 48.0, 10.0);
        assert!(vis.iter().all(|p| p.visible));
        assert!(vis.windows(2).all(|w| w[0].rise.unix <= w[1].rise.unix));
    }

    #[test]
    fn shadow_and_brightness() {
        let t = 1_794_700_000.0;
        let s = sun_dir(t);
        // Toward the Sun: lit; straight behind the Earth, low: dark; far
        // behind but well off the axis: lit.
        assert!(sunlit(scale(s, 6800.0), t));
        assert!(!sunlit(scale(s, -6800.0), t));
        let side = [s[1], -s[0], 0.0];
        let len = dot(side, side).sqrt();
        let off = scale(side, 7000.0 / len);
        assert!(sunlit(sub(off, scale(s, 3000.0)), t));
        // Standard magnitude at its definition; nearer and fuller is
        // brighter.
        assert!((magnitude(-1.8, 1000.0, 90.0) + 1.8).abs() < 1e-9);
        assert!(magnitude(-1.8, 500.0, 90.0) < -1.8);
        assert!(magnitude(-1.8, 1000.0, 30.0) < magnitude(-1.8, 1000.0, 150.0));
    }
}
