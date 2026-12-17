//! Scene 05 (tunnel): a 2D wave packet (centre x 110, sigma 22 by 56 cells,
//! k0 = 0.6, so its energy on the lattice is E = 1 - cos k0 = 0.175) runs
//! at a wall higher than E (V0 = 0.235) whose thickness snakes along it
//! from 3 to 9 cells. Solved live on the GPU on 512 x 512 cells (the wave
//! engine of s04, Visscher's explicit scheme, hbar = m = 1): in front of
//! the wall the incoming and reflected waves stand in ripples half a
//! wavelength apart; behind it beams leak through where the wall is thin.
//! The transmitted fraction T is measured live on the GPU as the
//! probability beyond the wall, and set against the row-by-row estimate:
//! the exact lattice transmission of each row's own wall (a transfer
//! matrix), averaged over the packet's rows and momenta.
//!
//! The CPU Sim is the score's stand-in: the same packet's middle row in
//! 1D through the mean wall (6 cells), by Crank-Nicolson (a tridiagonal
//! solve a step, unitary), on the same clock.
//!
//! metrics: loss the probability at the wall, accuracy T over the
//! estimate, step the steps, event a pulse at the impact; extra [R, T, the
//! estimate, tau].

use super::s00::{at, pulse, set, C};
use super::s04::{orbit, smooth, Spec, Wave};
use crate::sets::ki::compute::Compute;

const N: usize = 512;
const DT: f32 = 0.25;
pub const XW: f32 = 236.0;
pub const V0: f32 = 0.235;
const X0: f32 = 110.0;
const SX: f32 = 22.0;
const SY: f32 = 56.0;
const K0: f32 = 0.6;

/// The wall's potential at cell (x, y): its half thickness 3 +- 1.5
/// cells, with edges a cell soft.
pub fn wall(x: f32, y: f32) -> f32 {
    let half = 3.0 + 1.5 * (std::f32::consts::TAU * (y - 255.5) / 128.0).cos();
    V0 * (half - (x - XW).abs() + 0.5).clamp(0.0, 1.0)
}

/// Simulated time at t of a shot len: the packet's centre reaches the
/// wall at 45% of the shot, and the shot ends at tau 540.
pub fn tau(t: f32, len: f32) -> f32 {
    let len = len.max(4.0);
    let rate = (540.0 - 223.0) / (0.55 * len - 0.5);
    let t0 = 0.45 * len - 223.0 / rate;
    (rate * (t - t0)).max(0.0)
}

/// The lattice transmission through row y's wall at wave number k:
/// psi_{j-1} = 2 (1 + V_j - E) psi_j - psi_{j+1}, from e^{ikj} on the right.
fn row_t(y: f32, k: f32) -> f32 {
    let e = 1.0 - k.cos();
    let (hi, lo) = (XW as i32 + 12, XW as i32 - 12);
    let mut b = C::expi(k * (hi + 1) as f32);
    let mut a = C::expi(k * hi as f32);
    for j in (lo..=hi).rev() {
        let next = a.scale(2.0 * (1.0 + wall(j as f32, y) - e)) - b;
        b = a;
        a = next;
    }
    // a is psi at lo - 1, b at lo: A e^{ikj} + B e^{-ikj}
    let j0 = (lo - 1) as f32;
    let amp = (b - a * C::expi(-k)) / (C::expi(k * j0) * (C::expi(k) - C::expi(-k)));
    1.0 / amp.norm2().max(1e-12)
}

/// T for the whole packet, row by row.
pub fn estimate() -> f32 {
    let sk = 1.0 / (2.0 * SX);
    let (mut num, mut tot) = (0.0, 0.0);
    for yi in 0..N {
        let y = yi as f32;
        let wy = (-(y - 255.5).powi(2) / (2.0 * SY * SY)).exp();
        for i in 0..41 {
            let k = K0 + (i as f32 / 20.0 - 1.0) * 3.0 * sk;
            let w = wy * (-(k - K0).powi(2) / (2.0 * sk * sk)).exp();
            num += w * row_t(y, k);
            tot += w;
        }
    }
    num / tot
}

pub struct Tunnel {
    psi: Vec<C>,
    cp: Vec<C>,
    den: Vec<C>,
    r: C,
    steps: usize,
    t: f32,
    tr: f32,
    rf: f32,
    near: f32,
    pred: f32,
    hit: f32,
}

/// The 1D stand-in's wall: the mean thickness (6 cells), as soft.
fn pot1(x: f32) -> f32 {
    V0 * (3.0 - (x - XW).abs() + 0.5).clamp(0.0, 1.0)
}

impl Tunnel {
    fn fresh() -> Tunnel {
        let mut psi: Vec<C> = (0..N).map(|j| C::expi(K0 * j as f32).scale((-(j as f32 - X0).powi(2) / (4.0 * SX * SX)).exp())).collect();
        let n = psi.iter().map(|c| c.norm2()).sum::<f32>().sqrt();
        for c in psi.iter_mut() {
            *c = c.scale(1.0 / n);
        }
        let r = C::new(0.0, DT / 4.0);
        let a = C::default() - r;
        let mut cp = vec![C::default(); N];
        let mut den = vec![C::default(); N];
        let mut prev = C::default();
        for j in 0..N {
            let b = C::new(1.0, 0.0) + r.scale(2.0) + C::new(0.0, DT * pot1(j as f32) / 2.0);
            let m = b - a * prev;
            let c = a / m;
            set(&mut den, j, m);
            set(&mut cp, j, c);
            prev = c;
        }
        let mut me = Tunnel { psi, cp, den, r, steps: 0, t: -1.0, tr: 0.0, rf: 1.0, near: 0.0, pred: estimate(), hit: -1.0 };
        me.measure();
        me
    }

    fn step(&mut self) {
        let r = self.r;
        let a = C::default() - r;
        let mut dprev = C::default();
        let mut dp = vec![C::default(); N];
        for j in 0..N {
            let left = if j > 0 { at(&self.psi, j - 1) } else { C::default() };
            let right = at(&self.psi, j + 1);
            let d = (C::new(1.0, 0.0) - r.scale(2.0) - C::new(0.0, DT * pot1(j as f32) / 2.0)) * at(&self.psi, j) + r * (left + right);
            let dj = (d - a * dprev) / at(&self.den, j);
            set(&mut dp, j, dj);
            dprev = dj;
        }
        let mut next = C::default();
        for j in (0..N).rev() {
            let x = at(&dp, j) - at(&self.cp, j) * next;
            set(&mut self.psi, j, x);
            next = x;
        }
        self.steps += 1;
    }

    fn measure(&mut self) {
        let (mut r, mut t, mut n) = (0.0, 0.0, 0.0);
        for (j, c) in self.psi.iter().enumerate() {
            let x = j as f32;
            if x < XW - 12.0 {
                r += c.norm2();
            } else if x > XW + 12.0 {
                t += c.norm2();
            } else {
                n += c.norm2();
            }
        }
        self.rf = r;
        self.tr = t;
        self.near = n;
    }
}

impl super::Sim for Tunnel {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Tunnel::fresh();
        }
        self.t = t;
        let want = (tau(t, len) / DT) as usize;
        if want > self.steps {
            while self.steps < want {
                self.step();
            }
            self.measure();
        }
        if self.hit < 0.0 && tau(t, len) >= 223.0 {
            self.hit = t;
        }
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        super::Metrics {
            loss: self.near,
            accuracy: (self.tr / self.pred.max(1e-6)).clamp(0.0, 1.5),
            step: self.steps as f32,
            event: pulse(self.t, self.hit),
            extra: [self.rf, self.tr, self.pred, self.steps as f32 * DT],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Tunnel::fresh())
}

const SRC: &str = r#"
const N: u32 = 512u;
const DT: f32 = 0.25;
const SPONGE: f32 = 12.0;
const XW: f32 = 236.0;
const V0: f32 = 0.235;
fn z_v(x: f32, y: f32) -> f32 {
    let half = 3.0 + 1.5 * cos(6.2831853 * (y - 255.5) / 128.0);
    return V0 * clamp(half - abs(x - XW) + 0.5, 0.0, 1.0);
}
fn z_psi0(x: f32, y: f32) -> vec2<f32> {
    let sx = 22.0;
    let sy = 56.0;
    let a = inverseSqrt(6.2831853 * sx * sy) * exp(-(x - 110.0) * (x - 110.0) / (4.0 * sx * sx) - (y - 255.5) * (y - 255.5) / (4.0 * sy * sy));
    return vec2<f32>(a * cos(0.6 * x), a * sin(0.6 * x));
}
fn z_zone(x: f32, y: f32) -> u32 {
    if (x < XW - 12.0) { return 0u; }
    if (x > XW + 12.0) { return 2u; }
    return 1u;
}
fn z_height(v: f32, rho: f32) -> f32 { return v * 2.2 + rho * 1700.0; }
fn z_col(re: f32, im: f32, v: f32, rho: f32) -> vec4<f32> {
    let h0 = 0.5 + 0.5 * cos(atan2(im, re) + vec3<f32>(0.0, -2.1, -4.2));
    let hue = h0 * h0 * 1.3;
    return vec4<f32>(hue, sqrt(rho / 3.0e-4));
}
fn z_finish(a: array<f32, 9>) {
    let tau = par[3];
    let t = a[2];
    mt[0] = a[1];
    mt[1] = clamp(t / max(par[4], 1e-6), 0.0, 1.5);
    mt[2] = par[2];
    mt[3] = select(0.0, exp(-(tau - 223.0) / 60.0), tau >= 223.0);
    // R: what is not through nor at the wall (the sponge swallows the far
    // reflected tail at the very end)
    mt[4] = max(1.0 - t - a[1], 0.0);
    mt[5] = t;
    mt[6] = par[4];
    mt[7] = tau;
    st[12] = t;
    st[13] = par[4];
    st[14] = a[1];
    st[15] = mt[3];
}
"#;

fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = tau(t, len);
    // behind the packet, low; craning up over the wall at the impact; then
    // round to the far side, looking back through the beams
    let follow = (-2.27 + 0.0088 * s).min(-0.3);
    let up = smooth(150.0, 260.0, s);
    let round = smooth(300.0, 500.0, s);
    let a = -1.15 + 0.5 * up + 2.0 * round + 0.05 * t;
    let r = 5.2 - 0.6 * up + 0.4 * round;
    let y = 1.5 + 2.6 * up - 1.0 * round;
    let at = [follow * (1.0 - up) - 0.3 * up + 0.9 * round, 0.15 + 0.1 * up, 0.0];
    orbit(a, r, y, at, 1.0)
}

/// The packet tunnels on the GPU; the CPU Sim above is the score's stand-in.
pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Wave::new(Spec { label: "quanten tunnel", src: SRC, n: 512, dt: DT, size: 8.0, tau, camera, cap: 24, extra: [estimate(), 0.0, 0.0, 0.0] })))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn part_tunnels_and_the_norm_holds() {
        let mut a = super::Tunnel::fresh();
        a.step_to(20.0, 20.0);
        let m = a.metrics();
        let norm: f32 = a.psi.iter().map(|c| c.norm2()).sum();
        assert!((norm - 1.0).abs() < 1e-3, "{norm}");
        assert!(m.extra[1] > 0.02 && m.extra[0] > 0.5, "{m:?}");
        assert!(m.extra.iter().all(|v| v.is_finite()));
        let mut b = super::Tunnel::fresh();
        b.step_to(7.0, 20.0);
        b.step_to(20.0, 20.0);
        assert_eq!(b.metrics(), m);
    }

    #[test]
    fn the_lattice_transmission_is_physical() {
        // no wall: all through; a thicker wall lets less through
        let thin = super::row_t(255.5 + 64.0, 0.6);
        let thick = super::row_t(255.5, 0.6);
        assert!(thin > thick && thin < 1.0 && thick > 1e-4, "{thin} {thick}");
        let e = super::estimate();
        assert!(e > 0.01 && e < 0.5, "{e}");
    }

    #[test]
    fn the_wave_engine_compiles() {
        let src = format!("{}\n{}", super::SRC, include_str!("s04_wave.wgsl"));
        if let Err(e) = gpu::wgsl::check(&src) {
            panic!("{e}");
        }
    }
}
