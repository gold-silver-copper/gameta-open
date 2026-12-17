//! Scene 10 (pulsar): a millisecond pulsar, its tilted dipole and its
//! magnetosphere of 131,072 charges on the GPU (s10_sim.wgsl says the
//! physics). The spin is shown 500 times slower than the real 1 ms: one
//! turn a beat; the beam sweeps the observer once a turn, and that pulse is
//! the score's click (event). The CPU Sim gives the same pulses: it is
//! the same geometry.

use super::s06::{orbit, ss, Kit, Run, Spec};
use crate::sets::ki::compute::Compute;

const N: u32 = 131_072;
const ALPHA: f32 = 0.6;
/// One turn a beat at 120 bpm: 2 Hz shown for 1000 Hz (500x slower).
const SPIN: f32 = std::f32::consts::TAU * 2.0;
/// The observer: where the beam's cone (magnetic axis) passes closest,
/// 0.08 rad off it, at spin phase 0 + a beat's start.
pub fn observer() -> [f32; 3] {
    let zeta = ALPHA + 0.08;
    [zeta.sin(), zeta.cos(), 0.0]
}

/// The spin phase at t: the magnetic axis faces the observer on each beat.
pub fn phase(t: f32) -> f32 {
    SPIN * t
}

fn magaxis(ph: f32) -> [f32; 3] {
    [ALPHA.sin() * ph.cos(), ALPHA.cos(), ALPHA.sin() * ph.sin()]
}

/// How much of the beam the observer gets at t (1 on the pulse).
pub fn pulse(t: f32) -> f32 {
    let m = magaxis(phase(t));
    let o = observer();
    let n = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt();
    let d = (m[0] * o[0] + m[1] * o[1] + m[2] * o[2]) / n;
    let a = d.clamp(-1.0, 1.0).acos();
    (-a * a / (0.12 * 0.12)).exp()
}

/// The camera: wide on the star and its light cylinder, closing in, then
/// riding onto the observer's line so the beam sweeps through the lens on
/// every beat, then out again to the whole magnetosphere.
pub fn camera(t: f32, len: f32) -> [f32; 8] {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let on = ss(0.35, 0.55, s) * (1.0 - ss(0.8, 0.95, s));
    let o = observer();
    let (oaz, oel) = (o[0].atan2(o[2]), o[1].asin());
    let az = 1.2 + 0.8 * s;
    let el = 0.2 + 0.1 * s;
    let d = 2.6 - 1.1 * ss(0.0, 0.4, s) + 1.4 * ss(0.8, 1.0, s);
    let a = orbit([0.0, 0.0, 0.0], az, el, d, 0.95);
    let b = orbit([0.0, 0.0, 0.0], oaz, oel, 2.2, 0.9);
    let mut c = [0.0; 8];
    for (dst, (&av, &bv)) in c.iter_mut().zip(a.iter().zip(&b)) {
        *dst = av * (1.0 - on) + bv * on;
    }
    c
}

fn frame(k: &Kit, gpu: &gpu::Gpu, enc: &mut wgpu::CommandEncoder, t: f32, len: f32, fresh: bool, keep: &mut [f32; 8]) {
    let mut p = [0.0f32; 16];
    p[..8].copy_from_slice(&camera(t, len));
    p[8] = t;
    p[9] = if fresh { 0.0 } else { (t - keep[0]).clamp(0.0, 0.1) };
    p[11] = phase(t);
    p[12..15].copy_from_slice(&observer());
    keep[0] = t;
    k.params(gpu, &p);
    if fresh {
        k.clear_all(enc);
        k.run(enc, "init", N);
    }
    k.clear_img(enc);
    k.run(enc, "draw", N);
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Run::boxed(Spec {
        label: "kosmos pulsar",
        src: include_str!("s10_sim.wgsl"),
        entries: &["init", "draw"],
        a: N as usize,
        v: N as usize,
        w: 4,
        x: 4,
        extra: 0,
        frame,
    }))
}

pub struct Pulsar {
    t: f32,
}

impl super::Sim for Pulsar {
    fn step_to(&mut self, t: f32, _len: f32) {
        self.t = t;
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let p = pulse(self.t);
        let ph = phase(self.t);
        super::Metrics { loss: 1.0 - p, accuracy: p, step: (ph / std::f32::consts::TAU).floor(), event: p, extra: [ph, 0.57 / 0.12, ALPHA, 1.0 - p] }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(Pulsar { t: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_pulsar_turns() {
        super::super::s06::tests::sane(super::new, 24.0);
    }

    #[test]
    fn a_pulse_arrives_on_every_beat() {
        let mut s = super::new();
        for beat in 0..48 {
            s.step_to(beat as f32 * 0.5, 24.0);
            assert!(s.metrics().event > 0.5, "beat {beat}: {:?}", s.metrics());
            s.step_to(beat as f32 * 0.5 + 0.25, 24.0);
            assert!(s.metrics().event < 0.05, "between beats {beat}: {:?}", s.metrics());
        }
    }

    #[test]
    fn the_gpu_magnetosphere_validates() {
        super::super::s06::tests::valid(include_str!("s10_sim.wgsl"));
    }
}
