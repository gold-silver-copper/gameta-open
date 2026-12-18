//! The magnetic field: the International Geomagnetic Reference Field
//! (IGRF-14, IAGA Working Group V-MOD, 2024), its Schmidt
//! semi-normalised Gauss coefficients for epoch 2025.0 to degree 13. The
//! potential is summed directly; the field is minus its gradient. Field
//! lines are traced through it from footpoints on the surface, or on the
//! core-mantle boundary (continuing the field down through the mantle as
//! the model allows, the mantle taken as an insulator).
//!
//! Positions are on the engine's globe: Earth radii, y to the north pole,
//! z through (0, 0), x through (0, 90 E).

use glam::DVec3;

/// The IGRF's reference radius, km, in Earth radii of 6371 km.
const A: f64 = 6371.2 / 6371.0;
pub const N: usize = 13;

/// The Gauss coefficients (nT): g and h by degree n and order m.
#[derive(Clone, Debug)]
pub struct Model {
    pub g: [[f64; N + 1]; N + 1],
    pub h: [[f64; N + 1]; N + 1],
    pub epoch: f64,
}

/// Reads NOAA's `igrf14coeffs.txt` at the column for `epoch`.
pub fn parse(text: &str, epoch: f64) -> Result<Model, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    lines.next();
    let header = lines.next().ok_or("IGRF: no header")?;
    let col = header
        .split_whitespace()
        .position(|w| w.parse::<f64>().is_ok_and(|y| (y - epoch).abs() < 1e-6))
        .ok_or(format!("IGRF: no column for {epoch}"))?;
    let mut m = Model {
        g: [[0.0; N + 1]; N + 1],
        h: [[0.0; N + 1]; N + 1],
        epoch,
    };
    let mut count = 0;
    for l in lines {
        let w: Vec<&str> = l.split_whitespace().collect();
        let (Some(kind), Some(n), Some(o), Some(v)) = (w.first(), w.get(1), w.get(2), w.get(col))
        else {
            continue;
        };
        let (n, o, v): (usize, usize, f64) = (
            n.parse().map_err(|e| format!("IGRF: {l}: {e}"))?,
            o.parse().map_err(|e| format!("IGRF: {l}: {e}"))?,
            v.parse().map_err(|e| format!("IGRF: {l}: {e}"))?,
        );
        let table = match *kind {
            "g" => &mut m.g,
            "h" => &mut m.h,
            other => return Err(format!("IGRF: unknown row {other}")),
        };
        if let Some(slot) = table.get_mut(n).and_then(|r| r.get_mut(o)) {
            *slot = v;
            count += 1;
        }
    }
    // Degree 1..13: 13 * 15 coefficients (g for m = 0..n, h for m = 1..n).
    if count != 195 {
        return Err(format!("IGRF: {count} coefficients, expected 195"));
    }
    Ok(m)
}

impl Model {
    /// The potential (nT x Earth radii) at `p`.
    pub fn potential(&self, p: DVec3) -> f64 {
        let r = p.length().max(1e-6);
        let ct = (p.y / r).clamp(-1.0, 1.0);
        let st = (1.0 - ct * ct).sqrt().max(1e-9);
        let phi = p.x.atan2(p.z);
        // Schmidt semi-normalised associated Legendre functions.
        let mut pn = [[0.0f64; N + 1]; N + 1];
        pn[0][0] = 1.0;
        for n in 1..=N {
            for m in 0..=n {
                let v = if m == n {
                    let prev = pn
                        .get(n - 1)
                        .and_then(|r| r.get(n - 1))
                        .copied()
                        .unwrap_or(0.0);
                    if n == 1 {
                        st
                    } else {
                        (((2 * n - 1) as f64) / ((2 * n) as f64)).sqrt() * st * prev
                    }
                } else {
                    let a = pn.get(n - 1).and_then(|r| r.get(m)).copied().unwrap_or(0.0);
                    let b = if n >= 2 {
                        pn.get(n - 2).and_then(|r| r.get(m)).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let (nf, mf) = (n as f64, m as f64);
                    let k = ((nf - 1.0).powi(2) - mf * mf).max(0.0).sqrt();
                    ((2.0 * nf - 1.0) * ct * a - k * b) / (nf * nf - mf * mf).sqrt()
                };
                if let Some(slot) = pn.get_mut(n).and_then(|r| r.get_mut(m)) {
                    *slot = v;
                }
            }
        }
        let mut v = 0.0;
        let ar = A / r;
        let mut arn = ar;
        for n in 1..=N {
            arn *= ar;
            let mut s = 0.0;
            for m in 0..=n {
                let (mp, g, h) = (
                    pn.get(n).and_then(|r| r.get(m)).copied().unwrap_or(0.0),
                    self.g.get(n).and_then(|r| r.get(m)).copied().unwrap_or(0.0),
                    self.h.get(n).and_then(|r| r.get(m)).copied().unwrap_or(0.0),
                );
                let mphi = m as f64 * phi;
                s += (g * mphi.cos() + h * mphi.sin()) * mp;
            }
            v += arn * s;
        }
        A * v
    }

    /// The field (nT) at `p`, minus the gradient of the potential.
    pub fn field(&self, p: DVec3) -> DVec3 {
        let e = 1e-4;
        let d =
            |axis: DVec3| (self.potential(p + axis * e) - self.potential(p - axis * e)) / (2.0 * e);
        -DVec3::new(d(DVec3::X), d(DVec3::Y), d(DVec3::Z))
    }

    /// The dipole's axis (where it leaves the north geomagnetic pole) and
    /// its tilt from the spin axis, degrees.
    pub fn dipole(&self) -> (DVec3, f64) {
        let (g10, g11, h11) = (self.g[1][0], self.g[1][1], self.h[1][1]);
        // The dipole moment points along (-g11, -g10, -h11) in (x to 0 E,
        // z to the pole, y to 90 E) terms; its north pole is opposite.
        let m = DVec3::new(-h11, -g10, -g11);
        let axis = m.normalize_or(DVec3::Y);
        (axis, axis.y.clamp(-1.0, 1.0).acos().to_degrees())
    }
}

/// A field line: points (globe units) and the arc length to each.
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub points: Vec<(DVec3, f64)>,
}

/// Traces the field line through `start` along the field (or against it,
/// `sign` -1) until it falls inside radius `floor`, passes `ceiling`, or
/// reaches `max_len`.
pub fn trace(
    model: &Model,
    start: DVec3,
    sign: f64,
    floor: f64,
    ceiling: f64,
    max_len: f64,
) -> Line {
    let dir = |p: DVec3| model.field(p).normalize_or(DVec3::ZERO) * sign;
    let mut p = start;
    let mut s = 0.0;
    let mut line = Line {
        points: vec![(p, 0.0)],
    };
    for _ in 0..4000 {
        let h = (0.012 * p.length()).clamp(0.004, 0.08);
        let k1 = dir(p);
        let k2 = dir(p + k1 * h * 0.5);
        let k3 = dir(p + k2 * h * 0.5);
        let k4 = dir(p + k3 * h);
        let step = (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (h / 6.0);
        if step.length_squared() < 1e-14 {
            break;
        }
        p += step;
        s += step.length();
        line.points.push((p, s));
        let r = p.length();
        if r < floor || r > ceiling || s > max_len {
            break;
        }
    }
    line
}

/// Field lines from footpoints on the sphere of radius `r0`: a grid of
/// `lats` x `lons`, each traced outwards (the way the field leaves the
/// surface there) until it comes back down or leaves `ceiling`.
pub fn lines_from(model: &Model, r0: f64, lats: &[f64], lons: usize, ceiling: f64) -> Vec<Line> {
    let mut out = Vec::new();
    for &lat in lats {
        for k in 0..lons {
            let lon = -180.0 + (k as f64 + 0.5 * (lat.abs() / 10.0).fract()) * 360.0 / lons as f64;
            let p = engine::world::Geodetic::new(lat, lon, 0.0).to_globe();
            let start = DVec3::from_array(p) * r0;
            let up = start.normalize_or(DVec3::Y);
            let sign = if model.field(start).dot(up) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let line = trace(model, start + up * 1e-3, sign, r0 * 0.999, ceiling, 40.0);
            if line.points.len() > 4 {
                out.push(line);
            }
        }
    }
    out
}

/// Value (nT), latitude and longitude of an extremum on the surface.
pub type Extremum = (f64, f64, f64);

/// The field's strength (nT) on the surface, `w` x `h` cells (rows north
/// first, columns west first, cell centres), with its weakest and
/// strongest cells: (value, lat, lon).
pub fn surface_strength(
    model: &Model,
    w: usize,
    h: usize,
) -> (Vec<f32>, Extremum, Extremum) {
    let mut out = Vec::with_capacity(w * h);
    let (mut lo, mut hi) = ((f64::MAX, 0.0, 0.0), (0.0f64, 0.0, 0.0));
    for y in 0..h {
        let lat = 90.0 - (y as f64 + 0.5) * 180.0 / h as f64;
        for x in 0..w {
            let lon = -180.0 + (x as f64 + 0.5) * 360.0 / w as f64;
            let p = DVec3::from_array(engine::world::Geodetic::new(lat, lon, 0.0).to_globe());
            let b = model.field(p).length();
            if b < lo.0 {
                lo = (b, lat, lon);
            }
            if b > hi.0 {
                hi = (b, lat, lon);
            }
            out.push(b as f32);
        }
    }
    (out, lo, hi)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A dipole-only model (g10 alone), for tests without the download.
    pub fn dipole_only(g10: f64) -> Model {
        let mut m = Model {
            g: [[0.0; N + 1]; N + 1],
            h: [[0.0; N + 1]; N + 1],
            epoch: 2025.0,
        };
        m.g[1][0] = g10;
        m
    }

    #[test]
    fn a_dipole_is_twice_as_strong_at_the_poles() {
        let m = dipole_only(-30000.0);
        let pole = m.field(DVec3::Y).length();
        let equator = m.field(DVec3::Z).length();
        assert!((pole / equator - 2.0).abs() < 1e-3, "{pole} {equator}");
        // Southward at the equator? No: a negative g10 points the field
        // north there (into the north pole), and down in the north.
        let b = m.field(DVec3::Z);
        assert!(b.y > 0.0, "{b}");
        assert!(m.field(DVec3::Y).y < 0.0, "down at the north pole");
        assert!((equator - 30000.0 * A.powi(3)).abs() < 5.0, "{equator}");
    }

    #[test]
    fn dipole_lines_close_where_the_l_shell_says() {
        // A line from 60 degrees comes back down at -60 and reaches out
        // to L = 1 / cos2(60) = 4 radii at the equator.
        let m = dipole_only(-30000.0);
        let lines = lines_from(&m, 1.0, &[60.0], 1, 10.0);
        let line = lines.first().map(|l| l.points.clone()).unwrap_or_default();
        let far = line.iter().map(|(p, _)| p.length()).fold(0.0, f64::max);
        let end = line.last().map(|(p, _)| p.y / p.length()).unwrap_or(0.0);
        assert!((far - 4.0).abs() < 0.05, "L {far}");
        assert!((end.asin().to_degrees() + 60.0).abs() < 1.5, "{end}");
    }
}
