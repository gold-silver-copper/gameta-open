use play::{Knob, Out, Source};
pub struct Sound {
    pub rain: Knob,
    pub step: Knob,
    pub shot: Knob,
    _voice: play::Sound,
    _out: Out,
}
impl Sound {
    pub fn new() -> Self {
        let out = Out::start();
        let rain = Knob::default();
        let step = Knob::default();
        let shot = Knob::default();
        let voice = out.add(Ridge {
            rain: rain.clone(),
            step: step.clone(),
            shot: shot.clone(),
            seed: 17,
            low: 0.,
            step_env: 0.,
            shot_env: 0.,
            phase: 0.,
        });
        Self {
            rain,
            step,
            shot,
            _voice: voice,
            _out: out,
        }
    }
}
struct Ridge {
    rain: Knob,
    step: Knob,
    shot: Knob,
    seed: u32,
    low: f32,
    step_env: f32,
    shot_env: f32,
    phase: f32,
}
impl Source for Ridge {
    fn add(&mut self, out: &mut [f32]) {
        let rain = self.rain.get();
        self.step_env = self.step_env.max(self.step.take());
        self.shot_env = self.shot_env.max(self.shot.take());
        for pair in out.chunks_exact_mut(2) {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (self.seed >> 8) as f32 / 8388608. - 1.;
            self.low += 0.083 * (n - self.low);
            self.phase = (self.phase + 82.41 / play::SR).fract();
            let ring = (self.phase * std::f32::consts::TAU).sin();
            let sample = rain * (0.034 * n + 0.062 * self.low)
                + self.step_env * (0.13 * self.low + 0.06 * ring)
                + self.shot_env * (0.44 * n + 0.22 * ring);
            self.shot_env *= 0.99945;
            self.step_env *= 0.9991;
            for s in pair {
                *s += sample;
            }
        }
    }
}
