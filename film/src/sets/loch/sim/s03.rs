//! Scene 03 (schatten): the shadow as the Event Horizon Telescope would
//! image it. The GPU (s03_eht.wgsl) ray-traces a 256x256 image of a hot,
//! optically thin flow round a Schwarzschild hole seen 17 degrees off its
//! axis (like M87*), every frame, then blurs it with the telescope's beam:
//! 20 micro-arcseconds FWHM, about 5.3 M for M87* (M ~ 3.8 uas). The
//! shadow's edge is the critical curve, radius 3 sqrt(3) M (diameter 10.4
//! M, ~40 uas for M87*), so a 20 uas beam smears it into the famous orange
//! donut. Then the beam shrinks to nothing (a telescope far bigger than the
//! Earth): the razor-thin photon ring appears, and the camera closes in.
//!
//! metrics: loss the beam's FWHM in M, accuracy how many beams fit across
//! the shadow (resolving power), step the beat, event a pulse on it, extra
//! [shadow diameter in M, in uas for M87*, beam FWHM in uas, field of view
//! in M].

use crate::sets::ki::compute::{self, Compute};

/// M87*'s mass in micro-arcseconds (6.5e9 solar masses at 16.8 Mpc).
const M_UAS: f32 = 3.8;
const BEAM_UAS: f32 = 20.0;
const N: usize = 256;

pub struct Beam {
    t: f32,
    fwhm: f32,
    fov: f32,
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// The beam's FWHM in M and the half field of view in M at t.
pub fn schedule(t: f32, len: f32) -> (f32, f32) {
    let s = (t / len.max(1.0)).clamp(0.0, 1.0);
    let beam = BEAM_UAS / M_UAS;
    let k = ss(0.36, 0.74, s);
    let fwhm = beam * (1.0 - k).powi(2);
    let fov = 14.0 - 4.5 * ss(0.7, 1.0, s);
    (fwhm, fov)
}

impl super::Sim for Beam {
    fn step_to(&mut self, t: f32, len: f32) {
        self.t = t;
        (self.fwhm, self.fov) = schedule(t, len);
    }
    fn data(&self, _out: &mut [f32]) {}
    fn metrics(&self) -> super::Metrics {
        let d = 2.0 * super::s00::B_CRIT as f32;
        let beat = self.t * 2.0;
        super::Metrics {
            loss: self.fwhm,
            accuracy: (d / self.fwhm.max(0.05)).min(200.0),
            step: beat.floor(),
            event: 1.0 - beat.fract(),
            extra: [d, d * M_UAS, self.fwhm * M_UAS, self.fov],
        }
    }
}

pub fn new() -> Box<dyn super::Sim> {
    Box::new(new_beam())
}

struct Res {
    state: wgpu::Buffer,
    metrics: wgpu::Buffer,
    pipes: Vec<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

#[derive(Default)]
pub struct Eht {
    res: Option<Res>,
    sim: Option<Beam>,
}

impl Compute for Eht {
    fn open(&mut self, gpu: &gpu::Gpu) -> Result<(), String> {
        let state = compute::storage(gpu, "loch eht state", 16 + N * N * 3);
        let metrics = compute::storage(gpu, "loch eht metrics", 8);
        let src = include_str!("s03_eht.wgsl");
        let mut pipes = Vec::new();
        for e in ["render", "blur_h", "blur_v"] {
            let p = compute::pipeline(gpu, "loch eht", src, e);
            let entries = [wgpu::BindGroupEntry { binding: 0, resource: state.as_entire_binding() }];
            let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("loch eht"), layout: &p.get_bind_group_layout(0), entries: &entries });
            pipes.push((p, bg));
        }
        self.res = Some(Res { state, metrics, pipes });
        self.sim = Some(new_beam());
        Ok(())
    }

    fn step(&mut self, gpu: &gpu::Gpu, encoder: &mut wgpu::CommandEncoder, t: f32, len: f32) {
        let (Some(r), Some(sim)) = (&self.res, &mut self.sim) else { return };
        use super::Sim;
        sim.step_to(t, len);
        let (fwhm, fov) = schedule(t, len);
        let px_per_m = N as f32 / (2.0 * fov);
        let sigma = fwhm / 2.355 * px_per_m;
        let head = [t, sigma, fov, 17.0f32.to_radians()];
        gpu.queue.write_buffer(&r.state, 0, bytemuck::cast_slice(&head));
        let m = sim.metrics();
        let mf = [m.loss, m.accuracy, m.step, m.event, m.extra[0], m.extra[1], m.extra[2], m.extra[3]];
        gpu.queue.write_buffer(&r.metrics, 0, bytemuck::cast_slice(&mf));
        for (p, g) in &r.pipes {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("loch eht"), timestamp_writes: None });
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(N as u32 / 8, N as u32 / 8, 1);
        }
    }

    fn state(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.state,
            None => std::process::abort(),
        }
    }

    fn metrics(&self) -> &wgpu::Buffer {
        match &self.res {
            Some(r) => &r.metrics,
            None => std::process::abort(),
        }
    }
}

fn new_beam() -> Beam {
    Beam { t: 0.0, fwhm: BEAM_UAS / M_UAS, fov: 14.0 }
}

pub fn compute() -> Option<Box<dyn Compute>> {
    Some(Box::new(Eht::default()))
}

#[cfg(test)]
mod tests {
    use super::super::Sim;

    #[test]
    fn the_beam_shrinks_until_the_ring_is_resolved() {
        let mut a = super::new();
        a.step_to(2.0, 20.0);
        let blurred = a.metrics();
        a.step_to(18.0, 20.0);
        let sharp = a.metrics();
        // the shadow is 2 x 3 sqrt(3) M across, ~40 uas for M87*
        assert!((blurred.extra[0] - 10.392).abs() < 0.01 && (blurred.extra[1] - 39.5).abs() < 0.5);
        assert!(blurred.accuracy < 3.0 && sharp.accuracy > 100.0, "{blurred:?} {sharp:?}");
        assert!(sharp.extra.iter().all(|v| v.is_finite()));
        let mut b = super::new();
        b.step_to(18.0, 20.0);
        assert_eq!(b.metrics(), sharp);
    }
}
