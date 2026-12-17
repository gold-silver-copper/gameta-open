//! Scene 05 (kerr): a test particle round a Kerr hole (a = 0.9 M) on an
//! eccentric orbit tilted 30 degrees to the equator, integrated from
//! Hamilton's equations for a timelike geodesic in Boyer-Lindquist
//! coordinates (RK4 in proper time, f64). It starts at apoapsis r = 11 M
//! with 93% of the circular orbit's angular momentum; its orbit precesses:
//! the periapsis advances by roughly 6 pi M / p per turn and the orbital
//! plane turns round the spin axis (Lense-Thirring). The shader traces
//! every pixel's photon through the same metric and draws the particle,
//! the beads it left and its periapses, lensed.
//!
//! data (in the shader's Cartesian, spin along +y): [0] beads, [1]
//! periapses; beads [x, y, z, w] from 4 (128, newest first, every 4.5 M of
//! coordinate time); chunk bounds [x, y, z, r] from 1024 (24 of 4 beads);
//! periapses [x, y, z, w] from 560 (16, newest first); the particle [x, y,
//! z, 1] at 630; the shell all of them lie in [r min, r max] (padded by
//! their glow) at 636; the periapses' shell, padded the same, at 638.
//! metrics: loss r, accuracy how far the periapsis has advanced (turns),
//! step the periapses passed, event a pulse at each, extra [r, theta in
//! degrees, periapsis advance per turn in degrees, the node's longitude in
//! degrees].

const A: f64 = 0.9;
const R0: f64 = 11.0;
const INC: f64 = 30.0;
/// Coordinate time shown per second.
const SPEED: f64 = 42.0;
const H: f64 = 0.1;
const BEADS: usize = 96;
const GAP: f64 = 5.5;

/// Boyer-Lindquist state: t, r, theta, phi, p_r, p_theta.
type S = [f64; 6];

fn rhs(s: &S, e: f64, l: f64) -> S {
    let [_, r, th, _, pr, pth] = *s;
    let sn = th.sin().abs().max(1e-6);
    let cs = th.cos();
    let sg = r * r + A * A * cs * cs;
    let dl = r * r - 2.0 * r + A * A;
    let p = e * (r * r + A * A) - A * l;
    let ar = 2.0 * (r - 1.0) * pr * pr - (4.0 * r * e * p * dl - 2.0 * (r - 1.0) * p * p) / (dl * dl);
    [
        (-A * (A * e * sn * sn - l) + (r * r + A * A) * p / dl) / sg,
        dl * pr / sg,
        pth / sg,
        ((l - A * e * sn * sn) / (sn * sn) + A * p / dl) / sg,
        -(ar + 2.0 * r) / (2.0 * sg),
        cs * (l * l / (sn * sn * sn) - A * A * (e * e - 1.0) * sn) / sg,
    ]
}

fn cart(s: &S) -> [f32; 3] {
    let q = (s[1] * s[1] + A * A).sqrt() * s[2].sin();
    [(q * s[3].cos()) as f32, (s[1] * s[2].cos()) as f32, (q * s[3].sin()) as f32]
}

pub struct Orbit {
    s: S,
    e: f64,
    l: f64,
    hist: Vec<(f64, [f32; 3])>,
    peri: Vec<[f32; 3]>,
    peri_phi: Vec<f64>,
    last_pr: f64,
    t: f32,
}

impl Orbit {
    pub fn fresh() -> Orbit {
        let r = R0;
        let x = r.sqrt();
        let lc = (r * r - 2.0 * A * x + A * A) / (r.powf(0.75) * (r * x - 3.0 * x + 2.0 * A).sqrt());
        let ltot = 0.93 * lc;
        let l = ltot * INC.to_radians().cos();
        let pth = -ltot * INC.to_radians().sin();
        // E from the mass shell at a turning point on the equator
        let dl = r * r - 2.0 * r + A * A;
        let ra = r * r + A * A;
        let qa = A * A - ra * ra / dl;
        let qb = -2.0 * A * l + 2.0 * A * l * ra / dl;
        let qc = l * l - A * A * l * l / dl + pth * pth + r * r;
        let disc = (qb * qb - 4.0 * qa * qc).max(0.0).sqrt();
        let (e1, e2) = ((-qb + disc) / (2.0 * qa), (-qb - disc) / (2.0 * qa));
        let e = if e1 > 0.0 && e1 < 1.0 { e1 } else { e2 };
        let s = [0.0, r, std::f64::consts::FRAC_PI_2, 0.0, 0.0, pth];
        Orbit { s, e, l, hist: vec![(0.0, cart(&s))], peri: Vec::new(), peri_phi: Vec::new(), last_pr: 0.0, t: 0.0 }
    }

    fn step(&mut self) {
        let (e, l) = (self.e, self.l);
        let add = |s: &S, d: &S, h: f64| -> S {
            [
                s[0] + d[0] * h,
                s[1] + d[1] * h,
                s[2] + d[2] * h,
                s[3] + d[3] * h,
                s[4] + d[4] * h,
                s[5] + d[5] * h,
            ]
        };
        let k1 = rhs(&self.s, e, l);
        let k2 = rhs(&add(&self.s, &k1, 0.5 * H), e, l);
        let k3 = rhs(&add(&self.s, &k2, 0.5 * H), e, l);
        let k4 = rhs(&add(&self.s, &k3, H), e, l);
        self.s = [
            self.s[0] + H / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]),
            self.s[1] + H / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]),
            self.s[2] + H / 6.0 * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]),
            self.s[3] + H / 6.0 * (k1[3] + 2.0 * k2[3] + 2.0 * k3[3] + k4[3]),
            self.s[4] + H / 6.0 * (k1[4] + 2.0 * k2[4] + 2.0 * k3[4] + k4[4]),
            self.s[5] + H / 6.0 * (k1[5] + 2.0 * k2[5] + 2.0 * k3[5] + k4[5]),
        ];
        let pr = self.s[4];
        if self.last_pr < 0.0 && pr >= 0.0 {
            self.peri.push(cart(&self.s));
            self.peri_phi.push(self.s[3]);
        }
        self.last_pr = pr;
        if self.hist.last().is_none_or(|h| self.s[0] - h.0 >= 1.0) {
            self.hist.push((self.s[0], cart(&self.s)));
        }
    }

    /// The position at coordinate time `tc` from the history.
    fn at(&self, tc: f64) -> Option<[f32; 3]> {
        let i = self.hist.partition_point(|h| h.0 < tc);
        self.hist.get(i).map(|h| h.1)
    }

    fn advance(&self) -> f64 {
        // periapsis advance per radial period, from the last two periapses
        match self.peri_phi.as_slice() {
            [.., a, b] => (b - a - std::f64::consts::TAU).to_degrees(),
            _ => 0.0,
        }
    }
}

impl super::Sim for Orbit {
    fn step_to(&mut self, t: f32, _len: f32) {
        if t < self.t {
            *self = Orbit::fresh();
        }
        self.t = t;
        let want = t as f64 * SPEED;
        let mut n = 0;
        while self.s[0] < want && n < 200_000 && self.s[1] > 1.5 {
            self.step();
            n += 1;
        }
    }

    fn data(&self, out: &mut [f32]) {
        let now = self.s[0];
        let mut put = |at: usize, v: [f32; 4]| {
            if let Some(o) = out.get_mut(at..at + 4) {
                o.copy_from_slice(&v);
            }
        };
        let mut beads = Vec::new();
        for k in 0..BEADS {
            let tc = now - k as f64 * GAP;
            if tc < 0.0 {
                break;
            }
            if let Some(p) = self.at(tc) {
                beads.push([p[0], p[1], p[2], (1.0 - k as f32 / BEADS as f32).powf(1.5)]);
            }
        }
        for (i, b) in beads.iter().enumerate() {
            put(4 + i * 4, *b);
        }
        // small chunks: a chunk's bounding sphere is a short arc of the
        // orbit, so a photon's step tests only the few beads it passes near
        for (k, ch) in beads.chunks(4).enumerate() {
            let n = ch.len() as f32;
            let c = ch.iter().fold([0.0f32; 3], |a, b| [a[0] + b[0] / n, a[1] + b[1] / n, a[2] + b[2] / n]);
            let r = ch.iter().map(|b| ((b[0] - c[0]).powi(2) + (b[1] - c[1]).powi(2) + (b[2] - c[2]).powi(2)).sqrt()).fold(0.0f32, f32::max);
            put(1024 + k * 4, [c[0], c[1], c[2], r + 0.01]);
        }
        let np = self.peri.len().min(16);
        for (i, p) in self.peri.iter().rev().take(16).enumerate() {
            put(560 + i * 4, [p[0], p[1], p[2], 1.0 - i as f32 / 16.0]);
        }
        let me = cart(&self.s);
        put(630, [me[0], me[1], me[2], 1.0]);
        let len = |p: &[f32]| p.iter().take(3).map(|v| v * v).sum::<f32>().sqrt();
        let rs = beads.iter().map(|b| len(b)).chain(self.peri.iter().rev().take(16).map(|p| len(p))).chain([len(&me)]);
        let (lo, hi) = rs.fold((f32::MAX, 0.0f32), |(lo, hi), r| (lo.min(r), hi.max(r)));
        let (plo, phi) = self.peri.iter().rev().take(16).map(|p| len(p)).fold((f32::MAX, 0.0f32), |(lo, hi), r| (lo.min(r), hi.max(r)));
        if let Some(o) = out.get_mut(636..640) {
            o.copy_from_slice(&[lo - 1.2, hi + 1.2, plo - 0.8, phi + 0.8]);
        }
        if let Some(o) = out.get_mut(0..2) {
            o.copy_from_slice(&[beads.len() as f32, np as f32]);
        }
    }

    fn metrics(&self) -> super::Metrics {
        let n = self.peri.len() as f32;
        let since = self.peri.last().map_or(1.0, |_| 0.0);
        let _ = since;
        let node = (-self.s[3]).to_degrees().rem_euclid(360.0);
        super::Metrics {
            loss: self.s[1] as f32,
            accuracy: (self.advance() * n as f64 / 360.0) as f32,
            step: n,
            event: if self.last_pr >= 0.0 && self.s[1] < 7.0 { 1.0 } else { 0.0 },
            extra: [self.s[1] as f32, self.s[2].to_degrees() as f32, self.advance() as f32, node as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Orbit::fresh())
}

/// The shader traces the Kerr metric per pixel; the orbit runs here.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_orbit_is_bound_and_its_periapsis_advances() {
        let mut a = super::Orbit::fresh();
        assert!(a.e > 0.9 && a.e < 1.0, "E {}", a.e);
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        assert!(m.extra.iter().all(|v| v.is_finite()), "{m:?}");
        assert!(a.s[1] > 3.0 && a.s[1] < 11.5, "bound: r {}", a.s[1]);
        assert!(a.peri.len() >= 3, "periapses {}", a.peri.len());
        // relativity: the periapsis moves forward a good deal each turn
        assert!(m.extra[2] > 20.0, "advance {}", m.extra[2]);
        let mut b = super::Orbit::fresh();
        b.step_to(6.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), m);
        let mut out = vec![0.0; 1200];
        a.data(&mut out);
        assert!(out[0] > 10.0 && out.iter().all(|v| v.is_finite()));
    }
}
