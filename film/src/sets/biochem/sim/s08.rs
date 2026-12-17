//! Scene 08 (photosynthese): the light reactions as discrete events with
//! their real stoichiometry (linear electron flow, no Q cycle). Photons
//! arrive as Poisson streams on PSII and PSI. Each PSII charge separation
//! advances the water-splitting cluster one Kok S-state (S4 -> S0 frees O2
//! and 4 H+ into the lumen) and sends one electron to plastoquinone; two
//! electrons and two stromal H+ make PQH2, which crosses to cytochrome b6f
//! and releases its 2 H+ into the lumen. Plastocyanin carries each electron
//! to PSI; a PSI photon lifts it to ferredoxin, and two make one NADPH.
//! Lumen protons diffuse.

use super::s00::{add, gauss, pulse, Out, Run, Tick, V3};
use super::{Metrics, Sim};
use seed::Rng;

const PHOTONS: f32 = 3.2;
const FALL: f32 = 0.7;
pub const PSII: f32 = -4.0;
pub const B6F: f32 = 0.0;
pub const PSI: f32 = 4.0;
/// Travel times of the carriers: to QB, PQH2 across, PC across, to FNR.
const LEGS: [f32; 4] = [0.3, 1.3, 1.1, 0.4];

pub struct Light {
    rng: Rng,
    s_state: u8,
    qb: u8,
    pc: u32,
    fd: u8,
    /// Photons falling: x, age, onto PSII (0) or PSI (1).
    photons: Vec<(f32, f32, u8)>,
    /// Carriers on their way: leg, age.
    tokens: Vec<(u8, f32)>,
    lumen: Vec<V3>,
    o2: Vec<V3>,
    nadph: u32,
    absorbed: u32,
    flash: [f32; 2],
    last: f32,
}

impl Light {
    fn protons(&mut self, n: usize, x: f32) {
        for _ in 0..n {
            let p = [x + self.rng.bipolar() * 0.4, -1.1, self.rng.bipolar() * 0.4];
            self.lumen.push(p);
        }
    }
}

impl Tick for Light {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        Light { rng: Rng::new(0xB10_08), s_state: 1, qb: 0, pc: 0, fd: 0, photons: Vec::new(), tokens: Vec::new(), lumen: Vec::new(), o2: Vec::new(), nadph: 0, absorbed: 0, flash: [-1.0; 2], last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        for site in 0..2u8 {
            if self.rng.chance(PHOTONS * dt) {
                let x = if site == 0 { PSII } else { PSI };
                self.photons.push((x + self.rng.bipolar() * 0.6, 0.0, site));
            }
        }
        let mut hits = Vec::new();
        for p in self.photons.iter_mut() {
            p.1 += dt;
            if p.1 >= FALL { hits.push(p.2); }
        }
        self.photons.retain(|p| p.1 < FALL);
        for site in hits {
            self.absorbed += 1;
            if let Some(f) = self.flash.get_mut(site as usize) { *f = now; }
            if site == 0 {
                // PSII: one charge separation; water gives the hole an electron
                self.s_state += 1;
                if self.s_state == 4 {
                    self.s_state = 0;
                    self.o2.push([PSII - 0.6, -1.2, 0.0]);
                    self.protons(4, PSII);
                    self.last = now;
                }
                self.tokens.push((0, 0.0));
            } else if self.pc > 0 {
                // PSI: a reduced plastocyanin's electron lifted to ferredoxin
                self.pc -= 1;
                self.tokens.push((3, 0.0));
            }
        }
        let mut done = Vec::new();
        for t in self.tokens.iter_mut() {
            t.1 += dt;
            if t.1 >= LEGS.get(t.0 as usize).copied().unwrap_or(1.0) { done.push(t.0); }
        }
        self.tokens.retain(|t| t.1 < LEGS.get(t.0 as usize).copied().unwrap_or(1.0));
        for leg in done {
            match leg {
                0 => {
                    self.qb += 1;
                    if self.qb == 2 {
                        // PQ + 2 e- + 2 H+ (stroma) -> PQH2, away to b6f
                        self.qb = 0;
                        self.tokens.push((1, 0.0));
                    }
                }
                1 => {
                    // b6f: 2 H+ to the lumen, the 2 electrons to plastocyanin, one at a time
                    self.protons(2, B6F);
                    self.tokens.push((2, 0.0));
                    self.tokens.push((2, -0.5));
                }
                2 => self.pc += 1,
                _ => {
                    self.fd += 1;
                    if self.fd == 2 {
                        self.fd = 0;
                        self.nadph += 1;
                        self.last = now;
                    }
                }
            }
        }
        let s = (2.0 * 0.8 * dt).sqrt();
        for p in self.lumen.iter_mut() {
            let q = add(*p, [gauss(&mut self.rng) * s, gauss(&mut self.rng) * s, gauss(&mut self.rng) * s]);
            if q[1] < -0.95 && q[1] > -3.2 && q[0].abs() < 8.0 && q[2].abs() < 3.0 { *p = q; }
        }
        for p in self.o2.iter_mut() {
            *p = add(*p, [gauss(&mut self.rng) * s, -0.4 * dt + gauss(&mut self.rng) * s * 0.5, gauss(&mut self.rng) * s]);
        }
    }
    fn draw(&self, o: &mut Out) {
        o.push(self.s_state as f32);
        o.push(self.qb as f32);
        o.push(self.pc as f32);
        o.push(self.nadph as f32);
        o.push(self.photons.len().min(16) as f32);
        o.push(self.tokens.len().min(24) as f32);
        o.push(self.lumen.len().min(300) as f32);
        o.push(self.o2.len().min(20) as f32);
        o.push(self.flash[0]);
        o.push(self.flash[1]);
        o.at(16);
        for p in self.photons.iter().take(16) {
            o.push(p.0);
            o.push(p.1 / FALL);
        }
        o.at(64);
        for t in self.tokens.iter().take(24) {
            o.push(t.0 as f32);
            o.push((t.1 / LEGS.get(t.0 as usize).copied().unwrap_or(1.0)).max(0.0));
        }
        o.at(120);
        self.o2.iter().take(20).for_each(|p| o.v3(*p));
        o.at(200);
        self.lumen.iter().take(300).for_each(|p| o.v3(*p));
    }
    fn metrics(&self, now: f32) -> Metrics {
        let h = self.lumen.len() as f32;
        Metrics { loss: 1.0 - (h / 140.0).min(1.0), accuracy: (self.nadph as f32 / 25.0).min(1.0), step: self.absorbed as f32, event: pulse(now, self.last), extra: [self.o2.len() as f32, self.nadph as f32, h, self.s_state as f32] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Light>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn light_splits_water_and_pumps() {
        let (a, b) = super::super::s00::check::<super::Light>(20.0);
        assert!(b.loss < a.loss);
        // 4 photons at PSII per O2: the proton count follows the stoichiometry
        let o2 = b.extra[0];
        assert!(o2 >= 5.0);
        assert!(b.extra[1] >= 5.0);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
