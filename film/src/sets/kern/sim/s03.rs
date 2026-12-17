//! Scene 03 (nebelkammer): a cloud chamber, 1 unit = 4 cm, a magnetic
//! field through it. A source on a needle emits alpha particles (5 MeV)
//! and beta electrons (a spectrum up to 0.3 MeV); cosmic muons (300 MeV
//! to 2 GeV) cross from above. Each is integrated in steps of 0.01 units:
//! it loses energy by the Bethe formula, dE/dx = K z²/β² (ln(2 mₑc²β²γ²/I)
//! - β²), with I = 86 eV (air), so alphas stop after about 4 cm in a Bragg
//! peak, slow electrons curl into spirals (r = p / zB: one field bends all
//! three, the alpha's momentum is ~140 times the electron's), and muons
//! barely ionise. Electrons also scatter. The ionisation each deposits
//! seeds droplets on a 160 x 90 field which grow, diffuse, slowly fall and
//! evaporate (τ 1.8 s).

use super::s00::{pulse, put, steps};
use seed::Rng;

pub const W: usize = 160;
pub const H: usize = 90;
/// The chamber's half size in units.
pub const HX: f32 = 3.2;
pub const HY: f32 = 1.8;
const DT: f32 = 1.0 / 60.0;
const ME: f32 = 0.511;
const MA: f32 = 3727.0;
const MMU: f32 = 105.7;
/// MeV/c of momentum per unit of radius per unit charge.
const BFIELD: f32 = 0.6;
/// Scaled Bethe constant (MeV per unit at z = 1, β = 1, before the log).
const K: f32 = 0.0006;
const DS: f32 = 0.01;
/// Units travelled per second on screen (the real flight takes nanoseconds).
const SPEED: f32 = 9.0;

#[derive(Clone, Copy)]
struct Track {
    x: f32,
    y: f32,
    dir: f32,
    e: f32,
    m: f32,
    z: f32,
    /// -1 electron, +2 alpha, -1/+1 muon (charge sign and size).
    charge: f32,
    kind: u8,
}

pub struct Kammer {
    field: Vec<f32>,
    tracks: Vec<Track>,
    rng: Rng,
    done: u32,
    counts: [u32; 3],
    last: f32,
}

fn bethe(e: f32, m: f32, z: f32) -> f32 {
    let p2 = e * e + 2.0 * e * m;
    let g = (e + m) / m;
    let b2 = p2 / ((e + m) * (e + m));
    let bg2 = b2 * g * g;
    let l = (2.0 * ME * 1e6 * bg2 / 86.0).ln() - b2;
    K * z * z / b2.max(1e-6) * l.max(1.0)
}

impl Kammer {
    fn fresh() -> Kammer {
        Kammer { field: vec![0.0; W * H], tracks: Vec::new(), rng: Rng::new(1911), done: 0, counts: [0; 3], last: -10.0 }
    }

    fn time(&self) -> f32 {
        self.done as f32 * DT
    }

    fn deposit(&mut self, x: f32, y: f32, amount: f32) {
        let gx = ((x + HX) / (2.0 * HX) * W as f32) as i64;
        let gy = ((y + HY) / (2.0 * HY) * H as f32) as i64;
        if gx < 0 || gy < 0 || gx >= W as i64 || gy >= H as i64 {
            return;
        }
        if let Some(f) = self.field.get_mut(gy as usize * W + gx as usize) {
            *f += amount;
        }
    }

    fn emit(&mut self) {
        let t = self.time();
        let r = &mut self.rng;
        // The source: 2.5 alphas and 2 betas a second; muons 0.6 a second.
        let mut new = Vec::new();
        if r.chance(1.0 * DT) {
            new.push(Track { x: -2.6, y: 0.0, dir: r.range(-1.2, 1.2), e: 5.0 + r.bipolar() * 0.3, m: MA, z: 2.0, charge: 2.0, kind: 0 });
        }
        if r.chance(2.0 * DT) {
            // An allowed beta spectrum's rough shape: most electrons slow.
            let e = 0.3 * r.unit() * r.unit().sqrt() + 0.02;
            new.push(Track { x: -2.6, y: 0.0, dir: r.range(-1.6, 1.6), e, m: ME, z: 1.0, charge: -1.0, kind: 1 });
        }
        if r.chance(0.6 * DT) {
            let x = r.range(-2.8, 2.8);
            let e = 300.0 + r.unit() * 1700.0;
            let sign = if r.chance(0.55) { 1.0 } else { -1.0 };
            new.push(Track { x, y: HY, dir: -std::f32::consts::FRAC_PI_2 + r.bipolar() * 0.5, e, m: MMU, z: 1.0, charge: sign, kind: 2 });
        }
        for n in new {
            if let Some(c) = self.counts.get_mut(n.kind as usize) {
                *c += 1;
            }
            self.tracks.push(n);
            self.last = t;
        }
    }

    fn update(&mut self) {
        self.emit();
        // Every track flies SPEED * DT units this frame.
        let n = (SPEED * DT / DS) as usize;
        let mut tracks = std::mem::take(&mut self.tracks);
        for tr in tracks.iter_mut() {
            for _ in 0..n {
                if tr.e <= 0.002 || tr.x.abs() > HX || tr.y.abs() > HY {
                    tr.e = 0.0;
                    break;
                }
                let de = (bethe(tr.e, tr.m, tr.z) * DS).min(tr.e);
                tr.e -= de;
                // Droplets: ion pairs, about one per 34 eV, seen as fog.
                self.deposit(tr.x, tr.y, de);
                let p = (tr.e * tr.e + 2.0 * tr.e * tr.m).sqrt();
                let radius = p / (tr.charge.abs() * BFIELD);
                tr.dir += tr.charge.signum() * DS / radius.max(1e-3);
                if tr.kind == 1 {
                    // Multiple scattering: the slow electron's kinks.
                    tr.dir += self.rng.bipolar() * 0.12 * (0.05 / p.max(0.05)).sqrt();
                }
                tr.x += tr.dir.cos() * DS;
                tr.y += tr.dir.sin() * DS;
            }
        }
        tracks.retain(|t| t.e > 0.0);
        self.tracks = tracks;
        // The droplets grow and diffuse, fall a little, evaporate.
        let decay = (-DT / 1.8).exp();
        let old = self.field.clone();
        let at = |x: usize, y: usize| old.get(y * W + x).copied().unwrap_or(0.0);
        for (i, f) in self.field.iter_mut().enumerate() {
            let (x, y) = (i % W, i / W);
            let c = at(x, y);
            let l = if x > 0 { at(x - 1, y) } else { c };
            let r = if x + 1 < W { at(x + 1, y) } else { c };
            let d = if y > 0 { at(x, y - 1) } else { c };
            let u = if y + 1 < H { at(x, y + 1) } else { c };
            // falling: what is above drifts down by a few percent a frame
            *f = (c + 0.015 * (l + r + d + u - 4.0 * c) + 0.02 * (u - c)) * decay;
        }
        self.done += 1;
    }

    fn fog(&self) -> f32 {
        self.field.iter().sum()
    }
}

impl super::Sim for Kammer {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = steps(t, DT);
        if want < self.done {
            *self = Kammer::fresh();
        }
        while self.done < want {
            self.update();
        }
    }
    /// 0..14400 the droplet field (MeV deposited a cell), row by row from
    /// y = -HY; 14400.. the live tracks' heads, 4 each: x, y, kind, energy.
    fn data(&self, out: &mut [f32]) {
        for (i, f) in self.field.iter().enumerate() {
            put(out, i, *f);
        }
        for (i, t) in self.tracks.iter().take(32).enumerate() {
            let b = W * H + 16 + i * 4;
            put(out, b, t.x);
            put(out, b + 1, t.y);
            put(out, b + 2, t.kind as f32);
            put(out, b + 3, t.e);
        }
        put(out, W * H, self.tracks.len().min(32) as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let total: u32 = self.counts.iter().sum();
        super::Metrics {
            loss: (self.fog() * 0.1).min(4.0),
            accuracy: (total as f32 / 60.0).min(1.0),
            step: total as f32,
            event: pulse(self.time(), self.last, 7.0),
            extra: [self.counts[0] as f32, self.counts[1] as f32, self.counts[2] as f32, self.tracks.len() as f32],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Kammer::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    /// The range of a particle in the chamber, integrated as the sim does.
    fn range(e0: f32, m: f32, z: f32) -> f32 {
        let mut e = e0;
        let mut s = 0.0;
        while e > 0.002 && s < 100.0 {
            e -= super::bethe(e, m, z) * super::DS;
            s += super::DS;
        }
        s
    }

    #[test]
    fn alphas_stop_short_and_tracks_appear() {
        let alpha = range(5.0, super::MA, 2.0);
        let beta = range(0.1, super::ME, 1.0);
        eprintln!("nebelkammer: alpha range {alpha} units, 0.1 MeV beta {beta}");
        // 5 MeV alphas go about 3.7 cm in air: about one unit.
        assert!(alpha > 0.6 && alpha < 1.5);
        assert!(beta > alpha);
        let mut a = super::Kammer::fresh();
        let mut b = super::Kammer::fresh();
        a.step_to(10.0, 20.0);
        let m = a.metrics();
        eprintln!("nebelkammer t 10: {m:?}");
        assert!(m.extra.iter().take(3).all(|c| *c >= 1.0));
        assert!(a.field.iter().all(|f| f.is_finite()));
        b.step_to(4.0, 20.0);
        b.step_to(10.0, 20.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
