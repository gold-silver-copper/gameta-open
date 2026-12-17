//! The Earth by depth: PREM, the Preliminary Reference Earth Model
//! (Dziewonski & Anderson 1981, Phys. Earth Planet. Inter. 25, 297-356),
//! as its published polynomials in the normalised radius x = r / 6371 km
//! (the isotropic version); gravity and pressure integrated from its
//! density (hydrostatic, so they follow from the model, not a table); a
//! labelled temperature estimate (PREM has none); and seismic rays traced
//! through it by Snell's law in a sphere, so the shadow zones behind the
//! liquid core come out of the model on their own.

/// The Earth's radius in PREM, km.
pub const R_EARTH: f64 = 6371.0;
/// The core-mantle boundary and the inner-core boundary, km of radius.
pub const R_CMB: f64 = 3480.0;
pub const R_ICB: f64 = 1221.5;
/// The bottoms of the transition zone's two jumps, km of radius.
pub const R_410: f64 = 5971.0;
pub const R_660: f64 = 5701.0;
/// The solid surface under PREM's 3 km ocean, km of radius: where the
/// rays arrive.
pub const R_SOLID: f64 = 6368.0;
/// PREM's own Moho (its crust is one global average), km of radius.
pub const R_MOHO: f64 = 6346.6;

/// A shell of PREM: from `r0` to `r1` km of radius, density (g/cm3),
/// P and S speed (km/s) as cubics in x.
struct Shell {
    r0: f64,
    r1: f64,
    rho: [f64; 4],
    vp: [f64; 4],
    vs: [f64; 4],
}

const LOWER_RHO: [f64; 4] = [7.9565, -6.4761, 5.5283, -3.0807];
const SHELLS: [Shell; 13] = [
    Shell {
        r0: 0.0,
        r1: R_ICB,
        rho: [13.0885, 0.0, -8.8381, 0.0],
        vp: [11.2622, 0.0, -6.3640, 0.0],
        vs: [3.6678, 0.0, -4.4475, 0.0],
    },
    Shell {
        r0: R_ICB,
        r1: R_CMB,
        rho: [12.5815, -1.2638, -3.6426, -5.5281],
        vp: [11.0487, -4.0362, 4.8023, -13.5732],
        vs: [0.0; 4],
    },
    Shell {
        r0: R_CMB,
        r1: 3630.0,
        rho: LOWER_RHO,
        vp: [15.3891, -5.3181, 5.5242, -2.5514],
        vs: [6.9254, 1.4672, -2.0834, 0.9783],
    },
    Shell {
        r0: 3630.0,
        r1: 5600.0,
        rho: LOWER_RHO,
        vp: [24.9520, -40.4673, 51.4832, -26.6419],
        vs: [11.1671, -13.7818, 17.4575, -9.2777],
    },
    Shell {
        r0: 5600.0,
        r1: R_660,
        rho: LOWER_RHO,
        vp: [29.2766, -23.6027, 5.5242, -2.5514],
        vs: [22.3459, -17.2473, -2.0834, 0.9783],
    },
    Shell {
        r0: R_660,
        r1: 5771.0,
        rho: [5.3197, -1.4836, 0.0, 0.0],
        vp: [19.0957, -9.8672, 0.0, 0.0],
        vs: [9.9839, -4.9324, 0.0, 0.0],
    },
    Shell {
        r0: 5771.0,
        r1: R_410,
        rho: [11.2494, -8.0298, 0.0, 0.0],
        vp: [39.7027, -32.6166, 0.0, 0.0],
        vs: [22.3512, -18.5856, 0.0, 0.0],
    },
    Shell {
        r0: R_410,
        r1: 6151.0,
        rho: [7.1089, -3.8045, 0.0, 0.0],
        vp: [20.3926, -12.2569, 0.0, 0.0],
        vs: [8.9496, -4.4597, 0.0, 0.0],
    },
    Shell {
        r0: 6151.0,
        r1: 6291.0,
        rho: [2.6910, 0.6924, 0.0, 0.0],
        vp: [4.1875, 3.9382, 0.0, 0.0],
        vs: [2.1519, 2.3481, 0.0, 0.0],
    },
    Shell {
        r0: 6291.0,
        r1: R_MOHO,
        rho: [2.6910, 0.6924, 0.0, 0.0],
        vp: [4.1875, 3.9382, 0.0, 0.0],
        vs: [2.1519, 2.3481, 0.0, 0.0],
    },
    Shell {
        r0: R_MOHO,
        r1: 6356.0,
        rho: [2.9, 0.0, 0.0, 0.0],
        vp: [6.8, 0.0, 0.0, 0.0],
        vs: [3.9, 0.0, 0.0, 0.0],
    },
    Shell {
        r0: 6356.0,
        r1: 6368.0,
        rho: [2.6, 0.0, 0.0, 0.0],
        vp: [5.8, 0.0, 0.0, 0.0],
        vs: [3.2, 0.0, 0.0, 0.0],
    },
    Shell {
        r0: 6368.0,
        r1: R_EARTH,
        rho: [1.02, 0.0, 0.0, 0.0],
        vp: [1.45, 0.0, 0.0, 0.0],
        vs: [0.0; 4],
    },
];

fn poly(c: &[f64; 4], x: f64) -> f64 {
    c[0] + x * (c[1] + x * (c[2] + x * c[3]))
}

/// The shell holding radius `r` km; at a boundary, the one below it
/// (`above` false) or above it.
fn shell(r: f64, above: bool) -> &'static Shell {
    let i = SHELLS
        .iter()
        .position(|s| {
            if above {
                r >= s.r0 && r < s.r1
            } else {
                r > s.r0 && r <= s.r1
            }
        })
        .unwrap_or(if r <= 0.0 { 0 } else { SHELLS.len() - 1 });
    SHELLS.get(i).unwrap_or(&SHELLS[0])
}

/// The model at a radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// g/cm3, km/s, km/s.
    pub rho: f64,
    pub vp: f64,
    pub vs: f64,
}

/// PREM at radius `r` km (just below a boundary when `r` is on one).
pub fn at(r: f64) -> Point {
    at_side(r, false)
}

/// PREM at radius `r` km, on the side `above` of a boundary.
pub fn at_side(r: f64, above: bool) -> Point {
    let s = shell(r, above);
    let x = r / R_EARTH;
    Point {
        rho: poly(&s.rho, x),
        vp: poly(&s.vp, x),
        vs: poly(&s.vs, x),
    }
}

// ---------------------------------------------------------------- gravity and pressure

/// Gravity (m/s2) and pressure (GPa) by radius, integrated once from the
/// density: g = G M(r) / r2 and dP/dr = -rho g.
pub struct Profile {
    /// Every kilometre of radius, 0..=6371: (g, P).
    rows: Vec<(f64, f64)>,
    /// The Earth's mass from the model, kg.
    pub mass: f64,
}

const G: f64 = 6.674_30e-11;

impl Profile {
    pub fn new() -> Profile {
        let n = R_EARTH as usize;
        let mut mass = vec![0.0f64; n + 1];
        let mut m = 0.0;
        for (i, slot) in mass.iter_mut().enumerate().skip(1) {
            let r = i as f64 - 0.5;
            let rho = at(r).rho * 1000.0;
            m += 4.0 * std::f64::consts::PI * (r * 1000.0).powi(2) * rho * 1000.0;
            *slot = m;
        }
        let gravity = |i: usize| {
            let r = i as f64 * 1000.0;
            if r <= 0.0 {
                0.0
            } else {
                G * mass.get(i).copied().unwrap_or(0.0) / (r * r)
            }
        };
        let mut rows = vec![(0.0, 0.0); n + 1];
        let mut p = 0.0;
        for i in (0..=n).rev() {
            if let Some(row) = rows.get_mut(i) {
                *row = (gravity(i), p / 1e9);
            }
            if i > 0 {
                let r = i as f64 - 0.5;
                let g = 0.5 * (gravity(i) + gravity(i - 1));
                p += at(r).rho * 1000.0 * g * 1000.0;
            }
        }
        Profile { rows, mass: m }
    }

    /// Gravity and pressure at radius `r` km.
    pub fn at(&self, r: f64) -> (f64, f64) {
        let i = r.clamp(0.0, R_EARTH);
        let (a, b) = (i.floor() as usize, i.ceil() as usize);
        let k = i - i.floor();
        match (self.rows.get(a), self.rows.get(b)) {
            (Some(x), Some(y)) => (x.0 + (y.0 - x.0) * k, x.1 + (y.1 - x.1) * k),
            _ => (0.0, 0.0),
        }
    }
}

impl Default for Profile {
    fn default() -> Profile {
        Profile::new()
    }
}

/// An estimated temperature (deg C) at `depth` km: not part of PREM, a
/// rounded geotherm through commonly cited anchors (the base of the
/// lithosphere, the 410 and 660 phase changes, the core-mantle and
/// inner-core boundaries). Uncertain by hundreds of degrees at depth.
pub fn temperature(depth: f64) -> f64 {
    const ANCHORS: [(f64, f64); 9] = [
        (0.0, 15.0),
        (35.0, 500.0),
        (100.0, 1300.0),
        (410.0, 1500.0),
        (660.0, 1650.0),
        (2700.0, 2500.0),
        (2891.0, 3800.0),
        (5150.0, 5300.0),
        (6371.0, 5500.0),
    ];
    for w in ANCHORS.windows(2) {
        if let [(d0, t0), (d1, t1)] = w
            && depth <= *d1
        {
            let u = ((depth - d0) / (d1 - d0)).clamp(0.0, 1.0);
            return t0 + (t1 - t0) * u;
        }
    }
    5500.0
}

// ---------------------------------------------------------------- rays

/// A body wave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    P,
    S,
}

/// A ray in the plane of a great circle from the source: points of
/// (radius km, angle from the source in radians, time s), and where it
/// ended.
#[derive(Clone, Debug)]
pub struct Ray {
    pub wave: Wave,
    pub path: Vec<[f64; 3]>,
    pub end: End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// Back at the surface at this distance (radians) and time (s).
    Surface { delta: f64, time: f64 },
    /// An S wave stopped at the liquid core (shear cannot cross liquid).
    Liquid { delta: f64, time: f64 },
    /// Ran out of steps.
    Lost,
}

fn speed(wave: Wave, r: f64, above: bool) -> f64 {
    let p = at_side(r, above);
    match wave {
        Wave::P => p.vp,
        Wave::S => p.vs,
    }
}

/// Traces one ray leaving a source at radius `r0` km downwards at
/// `takeoff` radians from the vertical, by Snell's law in a sphere: the
/// ray parameter r sin(i) / v is the same all along it, so the ray bends
/// as the speed changes, turns where sin(i) reaches 1, and stops where
/// the shear speed is zero.
pub fn trace(wave: Wave, r0: f64, takeoff: f64) -> Ray {
    let v0 = speed(wave, r0, false);
    let p = r0 * takeoff.sin() / v0.max(1e-6);
    let (mut r, mut theta, mut t) = (r0, 0.0f64, 0.0f64);
    let mut down = true;
    let mut path = vec![[r, theta, t]];
    let ds = 4.0;
    let mut since = 0.0;
    for _ in 0..20_000 {
        let v = speed(wave, r, !down);
        if v <= 1e-6 {
            return Ray {
                wave,
                path,
                end: End::Liquid {
                    delta: theta,
                    time: t,
                },
            };
        }
        let s = p * v / r.max(1.0);
        if s >= 1.0 {
            // A turning point (or total reflection off a faster layer).
            if down {
                down = false;
                r += 1e-3;
                continue;
            }
            return Ray {
                wave,
                path,
                end: End::Lost,
            };
        }
        let c = (1.0 - s * s).sqrt();
        let step = if c < 0.05 { ds * 0.5 } else { ds };
        let dr = if down { -c * step } else { c * step };
        let next = r + dr;
        // Never step over a boundary: stop on it and look again from there.
        let boundary = SHELLS
            .iter()
            .map(|s| s.r0)
            .filter(|&b| b > 0.0 && (b - r) * (b - next) < 0.0)
            .next();
        let (nr, frac) = match boundary {
            Some(b) => (b, ((b - r) / dr).clamp(0.0, 1.0)),
            None => (next, 1.0),
        };
        let used = step * frac;
        theta += s / r.max(1.0) * used;
        t += used / v;
        r = nr;
        if boundary.is_some() {
            // Cross it only if the wave exists on the other side.
            let beyond = speed(wave, r, !down);
            if beyond <= 1e-6 {
                path.push([r, theta, t]);
                return Ray {
                    wave,
                    path,
                    end: End::Liquid {
                        delta: theta,
                        time: t,
                    },
                };
            }
            r += if down { -1e-3 } else { 1e-3 };
        }
        since += used;
        if since >= 25.0 || boundary.is_some() {
            path.push([r, theta, t]);
            since = 0.0;
        }
        if r >= R_SOLID - 0.5 && !down {
            path.push([R_SOLID, theta, t]);
            return Ray {
                wave,
                path,
                end: End::Surface {
                    delta: theta,
                    time: t,
                },
            };
        }
        if r <= 1.0 {
            // Straight through the centre.
            down = false;
        }
    }
    Ray {
        wave,
        path,
        end: End::Lost,
    }
}

/// A fan of rays from a source `depth` km deep: `n` takeoff angles from
/// straight down to horizontal, for each wave.
pub fn fan(depth: f64, n: usize) -> Vec<Ray> {
    let r0 = R_EARTH - depth;
    let mut out = Vec::new();
    for wave in [Wave::P, Wave::S] {
        for k in 0..n {
            let takeoff = ((k as f64 + 0.5) / n as f64 * 90.0).to_radians();
            out.push(trace(wave, r0, takeoff));
        }
    }
    out
}

/// The surface arrivals of `rays`: (wave, distance in degrees, time s),
/// in time order.
pub fn arrivals(rays: &[Ray]) -> Vec<(Wave, f64, f64)> {
    let mut v: Vec<(Wave, f64, f64)> = rays
        .iter()
        .filter_map(|r| match r.end {
            End::Surface { delta, time } => Some((r.wave, delta.to_degrees(), time)),
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.2.total_cmp(&b.2));
    v
}

/// Did `ray` pass through the core?
pub fn cored(ray: &Ray) -> bool {
    ray.path.iter().any(|p| p[0] < R_CMB - 1.0)
}

/// The shadow behind the core: from the farthest direct P arrival to
/// the nearest P arrival through the core (degrees).
pub fn p_shadow(rays: &[Ray]) -> (f64, f64) {
    let reach = |core: bool| {
        rays.iter()
            .filter(move |r| r.wave == Wave::P && cored(r) == core)
            .filter_map(|r| match r.end {
                End::Surface { delta, .. } => Some(delta.to_degrees()),
                _ => None,
            })
    };
    (
        reach(false).fold(0.0, f64::max),
        reach(true).fold(180.0, f64::min),
    )
}

/// The farthest any direct S wave reaches the surface, degrees.
pub fn s_reach(rays: &[Ray]) -> f64 {
    arrivals(rays)
        .iter()
        .filter(|a| a.0 == Wave::S)
        .map(|a| a.1)
        .fold(0.0, f64::max)
}

/// The fan the demo shows and plays: Tohoku's depth, computed once.
pub fn tohoku_fan(depth: f64) -> &'static [Ray] {
    static FAN: std::sync::OnceLock<Vec<Ray>> = std::sync::OnceLock::new();
    FAN.get_or_init(|| fan(depth, 180))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prem_values_match_the_paper() {
        let near = |a: f64, b: f64, e: f64| (a - b).abs() < e;
        assert!(near(at(0.0).rho, 13.0885, 1e-4), "the centre's density");
        assert!(
            near(at_side(R_CMB, true).vp, 13.716, 0.01),
            "P above the CMB"
        );
        assert!(
            near(at_side(R_CMB, false).vp, 8.065, 0.01),
            "P below the CMB"
        );
        assert_eq!(at_side(R_CMB, false).vs, 0.0, "the outer core is liquid");
        assert!(
            near(at_side(R_ICB, false).vs, 3.50, 0.02),
            "the inner core is solid"
        );
        assert!(
            near(at_side(R_MOHO, false).vp, 8.11, 0.01),
            "Pn under the Moho"
        );
    }

    #[test]
    fn gravity_and_pressure_follow_from_the_density() {
        let p = Profile::new();
        assert!((p.mass / 5.972e24 - 1.0).abs() < 0.003, "mass {}", p.mass);
        let (g0, p0) = p.at(R_EARTH);
        assert!((g0 - 9.82).abs() < 0.05 && p0 == 0.0, "{g0} {p0}");
        let (gc, pc) = p.at(R_CMB);
        assert!((gc - 10.68).abs() < 0.1, "gravity peaks near the CMB: {gc}");
        assert!((pc - 135.8).abs() < 2.0, "{pc}");
        let (g, centre) = p.at(0.0);
        assert!(g == 0.0 && (centre - 363.9).abs() < 3.0, "{centre}");
    }

    #[test]
    fn the_shadow_zones_emerge() {
        let rays = fan(29.0, 180);
        let (a, b) = p_shadow(&rays);
        println!(
            "P shadow {a:.1}-{b:.1} deg, S reaches {:.1} deg",
            s_reach(&rays)
        );
        assert!(
            (95.0..=106.0).contains(&a) && b > a + 8.0,
            "P shadow {a}-{b}"
        );
        let s = s_reach(&rays);
        assert!((95.0..=106.0).contains(&s), "S stops near 100 degrees: {s}");
        assert!(
            rays.iter()
                .any(|r| r.wave == Wave::S && matches!(r.end, End::Liquid { .. }))
        );
        // P reaches 90 degrees in about 13 minutes (the tables say 13:00).
        let at90 = arrivals(&rays)
            .iter()
            .filter(|a| a.0 == Wave::P)
            .min_by(|x, y| (x.1 - 90.0).abs().total_cmp(&(y.1 - 90.0).abs()))
            .map(|a| (a.1, a.2));
        println!("P near 90 deg: {at90:?}");
        assert!(at90.is_some_and(|(d, t)| (d - 90.0).abs() < 3.0 && (t / 60.0 - 13.0).abs() < 0.7));
    }

    #[test]
    fn temperatures_climb() {
        assert!(
            temperature(0.0) < temperature(2891.0) && temperature(2891.0) < temperature(6371.0)
        );
    }
}
