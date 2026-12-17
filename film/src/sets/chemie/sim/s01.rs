//! Scene 01 (orbitale): the aufbau principle, H to Zn. Electrons are added
//! one at a time; each goes into the lowest free subshell by the Madelung
//! (n + l) order, spread over a subshell's orbitals singly first (Hund's
//! rule), with chromium's and copper's real exceptions (4s1 3d5, 4s1 3d10).
//! For every subshell the effective nuclear charge comes from Slater's
//! rules, and the shader draws the hydrogen-like |psi|^2 with that Z_eff.
//!
//! Data: 0..15 occupancy of the orbitals (1s 2s 2px 2py 2pz 3s 3px 3py 3pz
//! 4s 3dxy 3dyz 3dxz 3dx2-y2 3dz2); 16..31 each orbital's Z_eff; 32 Z;
//! 33 the display scale (bohr per world unit); 34 the newest orbital.

use super::s00::{pulse, put};

/// Subshells in Madelung order: (n, l, first orbital index, orbitals).
const SUB: [(u32, u32, usize, usize); 7] = [(1, 0, 0, 1), (2, 0, 1, 1), (2, 1, 2, 3), (3, 0, 5, 1), (3, 1, 6, 3), (4, 0, 9, 1), (3, 2, 10, 5)];
const ZMAX: u32 = 30;

pub struct Aufbau {
    t: f32,
    z: u32,
    occ: [u32; 15],
    newest: usize,
    last: f32,
}

/// Electrons per subshell for atomic number z, by Madelung's order with
/// the two real exceptions of the first transition row.
fn config(z: u32) -> [u32; 7] {
    let mut c = [0u32; 7];
    let mut left = z;
    for (k, s) in SUB.iter().enumerate() {
        let cap = 2 * s.3 as u32;
        let n = left.min(cap);
        if let Some(v) = c.get_mut(k) {
            *v = n;
        }
        left -= n;
    }
    if z == 24 || z == 29 {
        // one 4s electron moves to 3d: a half-full or full d shell
        if let Some(v) = c.get_mut(5) { *v = 1; }
        if let Some(v) = c.get_mut(6) { *v += 1; }
    }
    c
}

/// Slater's effective nuclear charge for an electron of subshell k.
fn zeff(z: u32, c: &[u32; 7], k: usize) -> f32 {
    let Some(&(n, l, _, _)) = SUB.get(k) else { return 1.0 };
    // groups: [1s] [2s2p] [3s3p] [3d] [4s]
    let group = |j: usize| -> u32 { [0, 1, 1, 2, 2, 4, 3].get(j).copied().unwrap_or(3) };
    let g = group(k);
    let mut s = 0.0f32;
    for (j, &e) in c.iter().enumerate() {
        let gj = group(j);
        let Some(&(nj, _, _, _)) = SUB.get(j) else { continue };
        let e = e as f32 - if j == k { 1.0 } else { 0.0 };
        if e <= 0.0 {
            continue;
        }
        let w = if gj == g {
            if n == 1 { 0.30 } else { 0.35 }
        } else if l >= 2 {
            // d: everything in groups before shields fully
            if gj < g { 1.0 } else { 0.0 }
        } else if gj > g || (nj > n) {
            0.0
        } else if nj + 1 == n || (g == 4 && gj == 3) {
            0.85
        } else if nj < n {
            if g == 4 && nj == 3 { 0.85 } else { 1.0 }
        } else {
            0.0
        };
        s += w * e;
    }
    (z as f32 - s).max(1.0)
}

impl Aufbau {
    fn fresh() -> Aufbau {
        Aufbau { t: 0.0, z: 0, occ: [0; 15], newest: 0, last: -10.0 }
    }
    fn fill(&mut self) {
        let c = config(self.z);
        let old = self.occ;
        self.occ = [0; 15];
        for (k, s) in SUB.iter().enumerate() {
            let e = c.get(k).copied().unwrap_or(0);
            // Hund: one in each orbital first, then pair up
            for i in 0..e as usize {
                let o = s.2 + i % s.3;
                if let Some(v) = self.occ.get_mut(o) {
                    *v += 1;
                }
            }
        }
        for (i, (a, b)) in self.occ.iter().zip(old.iter()).enumerate() {
            if a > b {
                self.newest = i;
            }
        }
    }
    fn scale(&self) -> f32 {
        // the outermost occupied subshell's mean radius n^2 / Z_eff fills the frame
        let c = config(self.z);
        let mut r = 1.0f32;
        for (k, s) in SUB.iter().enumerate() {
            if c.get(k).copied().unwrap_or(0) > 0 {
                let ze = zeff(self.z, &c, k);
                let (n, l) = (s.0 as f32, s.1 as f32);
                r = r.max((3.0 * n * n - l * (l + 1.0)) / (2.0 * ze));
            }
        }
        r
    }
}

impl super::Sim for Aufbau {
    fn step_to(&mut self, t: f32, len: f32) {
        if t < self.t {
            *self = Aufbau::fresh();
        }
        self.t = t;
        // electron by electron, the last one at 90% of the shot
        let per = (0.9 * len.max(1.0)) / ZMAX as f32;
        let z = ((t / per).floor() as u32 + 1).min(ZMAX);
        while self.z < z {
            self.z += 1;
            self.fill();
            self.last = self.z as f32 * per - per;
        }
    }
    fn data(&self, out: &mut [f32]) {
        let c = config(self.z);
        for (k, s) in SUB.iter().enumerate() {
            let ze = zeff(self.z, &c, k);
            for i in 0..s.3 {
                put(out, s.2 + i, self.occ.get(s.2 + i).copied().unwrap_or(0) as f32);
                put(out, 16 + s.2 + i, ze);
            }
        }
        put(out, 32, self.z as f32);
        put(out, 33, self.scale());
        put(out, 34, self.newest as f32);
    }
    fn metrics(&self) -> super::Metrics {
        let c = config(self.z);
        // the energy of the outermost electron, -13.6 Z_eff^2 / n^2 eV
        let mut e = 0.0f32;
        for (k, s) in SUB.iter().enumerate() {
            if c.get(k).copied().unwrap_or(0) > 0 {
                let ze = zeff(self.z, &c, k);
                e = -13.6 * ze * ze / (s.0 * s.0) as f32;
            }
        }
        super::Metrics {
            loss: 1.0 - self.z as f32 / ZMAX as f32,
            accuracy: self.z as f32 / ZMAX as f32,
            step: self.z as f32,
            event: pulse(self.t - self.last),
            extra: [self.z as f32, e, self.newest as f32, self.scale()],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Aufbau::fresh())
}

#[cfg(test)]
mod tests {
    #[test]
    fn iron_and_copper() {
        assert_eq!(super::config(26), [2, 2, 6, 2, 6, 2, 6]);
        assert_eq!(super::config(29), [2, 2, 6, 2, 6, 1, 10]);
        // Slater: Z_eff of carbon's 2p is 3.25
        let c = super::config(6);
        assert!((super::zeff(6, &c, 2) - 3.25).abs() < 1e-4);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
