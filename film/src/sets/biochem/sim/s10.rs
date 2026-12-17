//! Scene 10 (motor): kinesin-1 walking a microtubule hand over hand, by a
//! two-state chemomechanical cycle: ATP binds the leading head (Poisson,
//! k_on [ATP]), then neck-linker docking throws the trailing head 16 nm
//! forward to the next free beta-tubulin site, at a rate slowed by the load
//! as k exp(-F d/kT) (d 3 nm, kT 4.1 pN nm); one ATP per 8 nm step of the
//! cargo, and now and then a back step. The vesicle hangs on its stalk as
//! a tethered Brownian particle (an Ornstein-Uhlenbeck process, its
//! relaxation slowed to film time with everything else, x50).

use super::s00::{gauss, pulse, Out, Run, Tick};
use super::{Metrics, Sim};
use seed::Rng;

const K_ATP: f32 = 3.0;
const K_STEP: f32 = 9.0;
const BACK: f32 = 0.03;
const KT: f32 = 4.1;
const KAPPA: f32 = 0.05;
const SWING: f32 = 0.14;

pub struct Kinesin {
    rng: Rng,
    /// The two heads' sites on the protofilament, in nm.
    head: [f32; 2],
    /// Which head leads.
    lead: usize,
    /// 0 waiting for ATP, 1 ATP bound.
    state: u8,
    swing: f32,
    from: f32,
    moved: usize,
    cargo: [f32; 3],
    steps: i32,
    atp: u32,
    last: f32,
}

impl Kinesin {
    fn center(&self) -> f32 {
        (self.head[0] + self.head[1]) * 0.5
    }
    fn load(&self) -> f32 {
        (KAPPA * (self.center() - self.cargo[0])).max(0.0)
    }
}

impl Tick for Kinesin {
    const DT: f32 = 1.0 / 120.0;
    fn fresh() -> Self {
        Kinesin { rng: Rng::new(0xB10_10), head: [0.0, 8.0], lead: 1, state: 0, swing: 0.0, from: 0.0, moved: 0, cargo: [4.0, 0.0, 0.0], steps: 0, atp: 0, last: -1.0 }
    }
    fn tick(&mut self, now: f32, _len: f32) {
        let dt = Self::DT;
        if self.swing > 0.0 {
            self.swing -= dt;
        } else if self.state == 0 {
            if self.rng.chance(K_ATP * dt) {
                self.state = 1;
                self.atp += 1;
            }
        } else {
            let k = K_STEP * (-self.load() * 3.0 / KT).exp();
            if self.rng.chance(k * dt) {
                let trail = 1 - self.lead;
                let back = self.rng.chance(BACK);
                let lead_x = self.head.get(self.lead).copied().unwrap_or(0.0);
                let trail_x = self.head.get(trail).copied().unwrap_or(0.0);
                // forward: the trailing head passes to the next site; back: the leading head lands behind
                let (mover, to) = if back { (self.lead, trail_x - 8.0) } else { (trail, lead_x + 8.0) };
                if let Some(h) = self.head.get_mut(mover) {
                    self.from = *h;
                    *h = to;
                }
                self.moved = mover;
                self.lead = trail;
                self.steps += if back { -1 } else { 1 };
                self.swing = SWING;
                self.state = 0;
                self.last = now;
            }
        }
        // the cargo: tethered Brownian motion round the motor
        let tau = 0.15;
        let sd = (KT / KAPPA).sqrt();
        let c = self.center();
        let target = [c - 6.0, 0.0, 0.0];
        for (x, t) in self.cargo.iter_mut().zip(target) {
            *x += (t - *x) * dt / tau + sd * (2.0 * dt / tau).sqrt() * gauss(&mut self.rng) * 0.25;
        }
    }
    fn draw(&self, o: &mut Out) {
        let f = if self.swing > 0.0 { 1.0 - self.swing / SWING } else { 1.0 };
        for (i, h) in self.head.iter().enumerate() {
            o.push(if i == self.moved { self.from + (h - self.from) * f } else { *h });
        }
        o.push(if self.swing > 0.0 { (f * std::f32::consts::PI).sin() } else { 0.0 });
        o.push(self.state as f32);
        o.push(self.lead as f32);
        o.push(self.moved as f32);
        o.v3(self.cargo);
        o.push(self.steps as f32);
        o.push(self.atp as f32);
    }
    fn metrics(&self, now: f32) -> Metrics {
        Metrics { loss: (self.load() / 2.0).min(1.0), accuracy: (self.steps as f32 / 40.0).clamp(0.0, 1.0), step: self.steps as f32, event: pulse(now, self.last), extra: [self.atp as f32, self.center(), self.state as f32, 0.0] }
    }
}

pub fn new() -> Box<dyn Sim> {
    Box::new(Run::<Kinesin>::new())
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_walks_8nm_per_atp() {
        let (_, b) = super::super::s00::check::<super::Kinesin>(20.0);
        eprintln!("steps {} atp {} centre {}", b.step, b.extra[0], b.extra[1]);
        assert!(b.step > 10.0);
        // the centre moves 8 nm per net step from its start at 4 nm
        assert!((b.extra[1] - 4.0 - 8.0 * b.step).abs() < 8.1);
        assert!(b.extra[0] >= b.step);
    }
}

/// No GPU Compute: this scene runs on the CPU.
pub fn compute() -> Option<Box<dyn crate::sets::ki::compute::Compute>> {
    None
}
