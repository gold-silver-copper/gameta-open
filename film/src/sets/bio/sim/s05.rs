//! Scene 05 (muskel): a sarcomere and its cross-bridge cycle. Three thick
//! (myosin) filaments in the middle, thin (actin) filaments from the two
//! Z-discs between them. 144 myosin heads, each a three-state machine:
//! detached and cocked (ADP.Pi) -> bound to actin (only where thin
//! filament overlaps, only while calcium is up) -> power stroke (Pi
//! leaves, the lever swings 10 nm) -> ATP binds and it lets go and
//! recocks. A bound head is a spring: its strain pulls the thin filament
//! to the centre. The Z-disc moves overdamped under the heads' summed
//! force against titin's spring; as it slides every bound head's strain
//! drops. Calcium comes in a twitch every four seconds.

use super::s00::{pulse, put};
use seed::Rng;

const DT: f32 = 1.0 / 240.0;
const PER: usize = 12;
const HEADS: usize = 3 * 2 * 2 * PER;
pub(crate) const Z0: f32 = 1.3;
const THIN: f32 = 1.0;
const STROKE: f32 = 0.03;
const ATTACH: f32 = 30.0;
const STROKE_RATE: f32 = 80.0;
const DETACH: f32 = 25.0;

#[derive(Clone, Copy, Default)]
struct Head {
    /// 0 detached, 1 bound, 2 stroked.
    state: u8,
    strain: f32,
}

pub struct Sarcomere {
    heads: [Head; HEADS],
    z: f32,
    ca: f32,
    rng: Rng,
    steps: u32,
    strokes: u32,
    last: f32,
}

fn head_x(k: usize) -> f32 {
    0.14 + k as f32 * 0.055
}

impl Sarcomere {
    fn fresh() -> Sarcomere {
        Sarcomere { heads: [Head::default(); HEADS], z: Z0, ca: 0.0, rng: Rng::new(55), steps: 0, strokes: 0, last: -10.0 }
    }

    fn tick(&mut self) {
        let now = self.steps as f32 * DT;
        let ph = (now + 3.5) % 4.0;
        let target = if ph < 2.2 { 1.0 } else { 0.0 };
        // Calcium rises fast (release) and falls slower (SERCA pumps).
        self.ca += DT * (target - self.ca) * if target > self.ca { 20.0 } else { 6.0 };
        let mut pull = 0.0;
        let z = self.z;
        for (h, head) in self.heads.iter_mut().enumerate() {
            let x = head_x(h % PER);
            let overlap = x > z - THIN;
            match head.state {
                0 => {
                    if overlap && self.rng.chance(ATTACH * self.ca * DT) {
                        head.state = 1;
                        head.strain = 0.0;
                    }
                }
                1 => {
                    if self.rng.chance(STROKE_RATE * DT) {
                        head.state = 2;
                        head.strain += STROKE;
                        self.strokes += 1;
                        self.last = now;
                    }
                }
                _ => {
                    // ATP release; strained-negative heads tear off faster.
                    let k = DETACH * if head.strain < 0.0 { 4.0 } else { 1.0 };
                    if self.rng.chance(k * DT) || !overlap {
                        head.state = 0;
                        head.strain = 0.0;
                    }
                }
            }
            if head.state > 0 {
                pull += head.strain;
            }
        }
        // The Z-disc: heads pull it in (each half has half the heads),
        // titin pushes back to rest length.
        let titin = 1.5 * (Z0 - self.z);
        let dz = DT * (-(pull / 2.0) * 0.7 + titin) / 0.35;
        let dz = dz.max(1.02 - self.z);
        self.z += dz;
        for head in self.heads.iter_mut() {
            if head.state > 0 {
                head.strain += dz;
            }
        }
        self.steps += 1;
    }
}

impl super::Sim for Sarcomere {
    fn step_to(&mut self, t: f32, _len: f32) {
        let want = (t.max(0.0) / DT) as u32;
        if want < self.steps {
            *self = Sarcomere::fresh();
        }
        while self.steps < want {
            self.tick();
        }
    }
    /// 0 the Z-disc's distance from the centre; 1 calcium 0..1; 16 + 2h
    /// head h (state, strain), h = ((filament * 2 + side) * 2 + half) * 12
    /// + k, the head at x = 0.14 + 0.055 k from the centre.
    fn data(&self, out: &mut [f32]) {
        put(out, 0, self.z);
        put(out, 1, self.ca);
        for (h, head) in self.heads.iter().enumerate() {
            put(out, 16 + 2 * h, head.state as f32);
            put(out, 17 + 2 * h, head.strain);
        }
    }
    fn metrics(&self) -> super::Metrics {
        let bound = self.heads.iter().filter(|h| h.state > 0).count() as f32 / HEADS as f32;
        super::Metrics {
            loss: ((self.z - 1.02) / (Z0 - 1.02)).clamp(0.0, 1.0) * self.ca,
            accuracy: ((Z0 - self.z) / (Z0 - 1.02)).clamp(0.0, 1.0),
            step: self.strokes as f32,
            event: pulse(self.steps as f32 * DT - self.last) * self.ca,
            extra: [self.ca, bound, self.z, 0.0],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Sarcomere::fresh())
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn it_contracts_and_relaxes_deterministically() {
        let mut a = super::Sarcomere::fresh();
        let mut zmin = 9.0f32;
        for k in 1..=40 {
            a.step_to(k as f32 * 0.1, 10.0);
            zmin = zmin.min(a.z);
        }
        eprintln!("sarcomere zmin {zmin} z now {}", a.z);
        assert!(zmin < super::Z0 - 0.1);
        assert!(a.z > zmin + 0.05);
        let mut b = super::Sarcomere::fresh();
        b.step_to(1.3, 10.0);
        b.step_to(4.0, 10.0);
        assert_eq!(a.metrics(), b.metrics());
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
